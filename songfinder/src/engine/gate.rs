//! The music gate — stage 1+2 detection from research/detection-strategies.md.
//!
//! Answers "is there music right now?" from tiny per-frame features, so the
//! expensive identifier (AudD) only runs on events:
//!
//!   - per ~23 ms frame: RMS energy + zero-crossing rate (negligible cost);
//!   - every ~93 ms: 1024-point FFT -> spectral centroid, flux, entropy and
//!     a 12-bin chroma vector (music vs speech/noise discrimination, cf.
//!     SoundSense Mobisys'09: music = sustained structure / low entropy);
//!   - hysteresis state machine (Waiting <-> Tracking) with:
//!       * onset capture: silence gap >= silence_gap_secs then music
//!         confirmed for onset_confirm_secs => TrackStart (a genuine new
//!         track after silence — clips from the estimated start, though
//!         AudD identifies from anywhere in a track);
//!       * song-change detection: sustained chroma divergence across the
//!         Tracking state => TrackChanged (rewinds to the change point).
//!         Misfires on this quiet mic, so change queries use an adaptive
//!         back-off (engine::ChangeBackoff);
//!       * mic kill-switch suspicion: N seconds of pure digital silence.
//!
//! All thresholds here are HEURISTIC STARTING POINTS to be tuned on-device;
//! the phase-2 plan replaces the score heuristic with a small log-Mel NN
//! (detection-strategies.md option 3) behind a proposal.

use crate::engine::capture::CAPTURE_RATE;
use rustfft::{num_complex::Complex, FftPlanner};
use std::collections::VecDeque;

pub const SAMPLE_RATE: u32 = CAPTURE_RATE; // 44_100

/// Frame size for feature extraction (~23 ms at 44.1 kHz).
pub const FRAME: usize = 1024;
/// Run the FFT every Nth frame (~93 ms).
const SPECTRUM_EVERY: usize = 4;

/// Software gain applied to the gate's FEATURE domain only (not the ring /
/// clip). This FLX1's mic path is ~10x quieter than a typical phone
/// mic — ALSA capture volume and pulse source are both maxed, yet loud music
/// pressed against the mic only reaches RMS ~0.06 (peak 0.0626 measured). The
/// gain brings the signal into the range the thresholds expect. The ring (and
/// therefore the WAV clip handed to AudD) stays at the original level — AudD
/// identifies the quiet mic clip cleanly. f32 feature domain => no clipping.
const FEATURE_GAIN: f32 = 20.0;

#[derive(Debug, Clone)]
pub struct GateConfig {
    pub music_threshold: f32,
    pub silence_threshold: f32,
    /// Continuous "music" score needed to confirm a track start.
    pub onset_confirm_secs: f32,
    /// Near-silence this long counts as a track boundary.
    pub silence_gap_secs: f32,
    /// Sustained chroma divergence needed to call a song change.
    pub change_hold_secs: f32,
    /// Chroma window length for change detection.
    pub chroma_window_secs: f32,
    /// Pure digital silence this long => mic kill-switch suspicion.
    pub zero_warn_secs: f32,
    pub ring_secs: u32,
}

impl GateConfig {
    /// Map the 0..1 sensitivity setting to thresholds. Higher sensitivity =>
    /// lower RMS threshold (quieter music triggers identification).
    pub fn from_sensitivity(sens: f64, ring_secs: u32) -> Self {
        let sens = (sens.clamp(0.0, 1.0)) as f32;
        // Calibrated for this device's low-output mic path WITH FEATURE_GAIN=20
        // applied (measured on the FLX1: listening-distance music lands at
        // amplified RMS ~0.02-0.16, ambient ~0.02-0.05). The old mapping
        // (music_thr 0.08-0.30) assumed a normal-gain mic and never let this
        // mic's music past the energy gate. Sensitivity still maps 0..1 ->
        // less/more sensitive. Ambient is rejected by the structure heuristic
        // (entropy < 0.92), NOT by these level thresholds — music entropy is
        // ~0.85, room noise ~0.95+ — so lowering the level gate is safe.
        let music_thr = 0.06 + (0.02 - 0.06) * sens;
        GateConfig {
            music_threshold: music_thr,
            silence_threshold: music_thr * 0.35,
            onset_confirm_secs: 1.5,
            silence_gap_secs: 2.0,
            change_hold_secs: 8.0,
            chroma_window_secs: 2.0,
            zero_warn_secs: 5.0,
            ring_secs,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GateAction {
    /// Audio resumed after a digital-silence stretch (clears the mic
    /// kill-switch suspicion).
    AudioResumed,
    /// Pure digital silence for zero_warn_secs — hardware mic switch?
    MicSilence,
    /// A track START was estimated (silence->music transition, or a song
    /// change point). `start_abs` is the absolute sample index of the
    /// estimated start, for clipping from the RAM ring.
    TrackStart { start_abs: u64 },
    /// Song changed mid-stream (chroma divergence); `start_abs` rewinds to
    /// the estimated change point (the new track's start).
    TrackChanged { start_abs: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Waiting,
    Tracking,
}

pub struct Gate {
    cfg: GateConfig,
    ring: VecDeque<i16>,
    ring_cap: usize,
    /// Total samples ever pushed (absolute timeline for ring positions).
    written: u64,

    frame: Vec<f32>,
    spectrum_counter: usize,
    hann: Vec<f32>,
    fft_buf: Vec<Complex<f32>>,
    /// rustfft 6.4: plan_fft_forward returns Arc<dyn Fft>; Fft::process
    /// takes &self, so the Arc is all we need.
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    prev_mags: Option<Vec<f32>>,

    // chroma change detection
    chroma_acc: [f32; 12],
    chroma_secs: f32,
    chroma_prev: Option<[f32; 12]>,
    change_run: f32,

    // hysteresis state
    state: State,
    music_run: f32,
    silence_run: f32,
    zero_run: f32,
    mic_silence_reported: bool,
    /// Frame counter for periodic diagnostic logging.
    frame_idx: u64,
    /// Last computed spectral features, persisted so the structure heuristic
    /// reads consistent values on EVERY frame. The per-frame locals are only
    /// computed on the ~93 ms spectrum frames; on the 3-of-4 inter-spectrum
    /// frames they fall back to placeholders (entropy=1.0) that forced
    /// structure=0.35 and decayed music_run faster than it accumulated —
    /// a hard blocker to ever confirming a track.
    last_entropy: f32,
    last_flux: f32,
    last_centroid: f32,
}

impl Gate {
    pub fn new(cfg: &GateConfig) -> Self {
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(FRAME);
        let hann: Vec<f32> = (0..FRAME)
            .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FRAME - 1) as f32).cos()))
            .collect();
        Gate {
            cfg: cfg.clone(),
            ring: VecDeque::with_capacity(cfg.ring_secs as usize * SAMPLE_RATE as usize),
            ring_cap: cfg.ring_secs as usize * SAMPLE_RATE as usize,
            written: 0,
            frame: Vec::with_capacity(FRAME),
            spectrum_counter: 0,
            hann,
            fft_buf: vec![Complex::new(0.0, 0.0); FRAME],
            fft,
            prev_mags: None,
            chroma_acc: [0.0; 12],
            chroma_secs: 0.0,
            chroma_prev: None,
            change_run: 0.0,
            state: State::Waiting,
            music_run: 0.0,
            silence_run: 0.0,
            zero_run: 0.0,
            mic_silence_reported: false,
            frame_idx: 0,
            last_entropy: 1.0,
            last_flux: 1.0,
            last_centroid: 0.0,
        }
    }

    pub fn written_samples(&self) -> u64 {
        self.written
    }
    pub fn ring_capacity(&self) -> usize {
        self.ring_cap
    }
    pub fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    /// Copy `len` samples starting at absolute position `start_abs` out of
    /// the ring (clamped to what the ring still holds).
    pub fn ring_slice(&self, start_abs: u64, len: usize) -> Vec<i16> {
        let newest = self.written;
        let oldest = newest.saturating_sub(self.ring.len() as u64);
        let s = start_abs.max(oldest);
        let e = (s + len as u64).min(newest);
        if e <= s {
            return Vec::new();
        }
        let si = (s - oldest) as usize;
        let cnt = (e - s) as usize;
        self.ring.iter().skip(si).take(cnt).copied().collect()
    }

    /// Feed captured audio; returns any gate actions triggered.
    pub fn push_chunk(&mut self, samples: &[i16]) -> Vec<GateAction> {
        let mut actions = Vec::new();
        let dt = FRAME as f32 / SAMPLE_RATE as f32;

        for &s in samples {
            // RAM ring: bounded, continuously overwritten (retention policy).
            self.ring.push_back(s);
            if self.ring.len() > self.ring_cap {
                self.ring.pop_front();
            }
            self.written += 1;

            // Gain applies to the feature domain only; the ring keeps the
            // original samples (the clip sent to AudD is unamplified).
            self.frame.push(s as f32 / 32768.0 * FEATURE_GAIN);
            if self.frame.len() == FRAME {
                let frame = std::mem::take(&mut self.frame);
                actions.extend(self.process_frame(&frame, dt));
                self.frame = frame; // reuse the allocation
                self.frame.clear();
            }
        }
        actions
    }

    fn process_frame(&mut self, frame: &[f32], dt: f32) -> Vec<GateAction> {
        let mut actions = Vec::new();
        let n = frame.len();

        // --- stage 1: energy + zero-crossing rate (negligible cost) ---
        let sum_sq: f32 = frame.iter().map(|x| x * x).sum();
        let rms = (sum_sq / n as f32).sqrt();
        let mut crossings = 0usize;
        for w in frame.windows(2) {
            if (w[0] < 0.0) != (w[1] < 0.0) {
                crossings += 1;
            }
        }
        let zcr = crossings as f32 / n as f32;

        // --- mic kill-switch suspicion: pure digital silence ---
        let max_abs = frame.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        if max_abs < 1e-4 {
            self.zero_run += dt;
            if self.zero_run >= self.cfg.zero_warn_secs && !self.mic_silence_reported {
                self.mic_silence_reported = true;
                log::warn!(
                    "gate: MicSilence — pure digital silence for {:.1}s (hardware mic switch?)",
                    self.zero_run
                );
                actions.push(GateAction::MicSilence);
            }
        } else {
            if self.zero_run > 0.0 && self.mic_silence_reported {
                actions.push(GateAction::AudioResumed);
            }
            self.zero_run = 0.0;
            self.mic_silence_reported = false;
        }

        // --- stage 2: spectral features every ~93 ms ---
        self.spectrum_counter += 1;
        if self.spectrum_counter >= SPECTRUM_EVERY {
            self.spectrum_counter = 0;

            for (i, slot) in self.fft_buf.iter_mut().enumerate() {
                slot.re = frame[i] * self.hann[i];
                slot.im = 0.0;
            }
            self.fft.process(&mut self.fft_buf);

            let bins = FRAME / 2;
            let mut mags = Vec::with_capacity(bins + 1);
            let mut total = 0.0f32;
            for k in 0..=bins {
                let c = self.fft_buf[k];
                let m = (c.re * c.re + c.im * c.im).sqrt();
                total += m;
                mags.push(m);
            }
            if total > 1e-9 {
                for m in mags.iter_mut() {
                    *m /= total;
                }

                // spectral centroid (Hz)
                let centroid = mags
                    .iter()
                    .enumerate()
                    .fold(0.0f32, |acc, (k, m)| {
                        acc + m * (k as f32 * SAMPLE_RATE as f32 / FRAME as f32)
                    });
                self.last_centroid = centroid;

                // spectral flux (L1 distance between normalized spectra)
                let flux = match &self.prev_mags {
                    Some(prev) if prev.len() == mags.len() => {
                        prev.iter().zip(mags.iter()).map(|(a, b)| (a - b).abs()).sum()
                    }
                    _ => 1.0,
                };
                self.last_flux = flux;
                self.prev_mags = Some(mags.clone());

                // normalized spectral entropy (music: structured => lower)
                let entropy = mags
                    .iter()
                    .filter(|m| **m > 1e-9)
                    .fold(0.0f32, |acc, m| acc - m * m.log2())
                    / ((bins + 1) as f32).log2();
                self.last_entropy = entropy;

                // chroma accumulation (12 pitch classes, 60..4000 Hz)
                for k in 1..=bins {
                    let freq = k as f32 * SAMPLE_RATE as f32 / FRAME as f32;
                    if !(60.0..=4000.0).contains(&freq) {
                        continue;
                    }
                    let semis = 12.0 * (freq / 440.0).log2();
                    let pc = ((semis.round() as i64 % 12) + 12) as usize % 12;
                    self.chroma_acc[pc] += mags[k];
                }
                self.chroma_secs += SPECTRUM_EVERY as f32 * dt;
                if self.chroma_secs >= self.cfg.chroma_window_secs {
                    self.update_chroma_window();
                }
            }
        }

        // --- music score heuristic (tune on-device; NN replaces it later) ---
        let energy = ((rms - self.cfg.silence_threshold)
            / (self.cfg.music_threshold - self.cfg.silence_threshold).max(1e-6))
            .clamp(0.0, 1.0);
        // NB: read the PERSISTED spectral features (self.last_*), not the
        // per-frame locals — the locals are placeholders on the 3-of-4
        // inter-spectrum frames. flux relaxed 0.6 -> 0.9: this music's flux
        // measured 0.45-0.86, so <0.6 rejected ~60% of genuine music frames.
        let structure = if self.last_entropy < 0.92
            && self.last_flux < 0.9
            && self.last_centroid > 60.0
            && zcr < 0.45
        {
            1.0
        } else {
            0.35
        };
        let score = energy * structure;

        // --- hysteresis ---
        if score > 0.55 {
            self.music_run += dt;
        } else if score < 0.30 {
            self.music_run = (self.music_run - dt * 2.0).max(0.0);
        }
        if rms < self.cfg.silence_threshold {
            self.silence_run += dt;
        } else {
            self.silence_run = 0.0;
        }

        match self.state {
            State::Waiting => {
                if self.music_run >= self.cfg.onset_confirm_secs {
                    // Estimated track start: music_run seconds ago (+ a small
                    // safety margin for gate latency).
                    let backtrack = ((self.music_run + 0.3) * SAMPLE_RATE as f32) as u64;
                    let start_abs = self.written.saturating_sub(backtrack);
                    self.state = State::Tracking;
                    self.change_run = 0.0;
                    self.chroma_prev = None;
                    log::info!(
                        "gate: TrackStart (music_run={:.2}s, start_abs={start_abs})",
                        self.music_run
                    );
                    actions.push(GateAction::TrackStart { start_abs });
                }
            }
            State::Tracking => {
                if self.silence_run >= self.cfg.silence_gap_secs {
                    // Track ended; next music is a new track start.
                    self.state = State::Waiting;
                    self.music_run = 0.0;
                } else if self.change_run >= self.cfg.change_hold_secs {
                    // Song changed mid-stream: rewind to the estimated change
                    // point and treat it as the new track's start.
                    let rewind = (self.cfg.change_hold_secs + self.cfg.chroma_window_secs + 1.0)
                        * SAMPLE_RATE as f32;
                    let start_abs = self.written.saturating_sub(rewind as u64);
                    self.change_run = 0.0;
                    self.chroma_prev = None;
                    log::debug!("gate: TrackChanged (start_abs={start_abs})");
                    actions.push(GateAction::TrackChanged { start_abs });
                }
            }
        }

        // Periodic diagnostic (~1/s, debug-level): mic level vs the gate
        // thresholds, for tuning sensitivity against real on-device numbers.
        self.frame_idx += 1;
        if self.frame_idx % 43 == 0 {
            log::debug!(
                "gate: rms={rms:.4} score={score:.3} music_run={:.2}s state={:?} structure={structure:.2} ent={:.3} flux={:.3} cen={:.0} zcr={:.3}",
                self.music_run,
                self.state,
                self.last_entropy,
                self.last_flux,
                self.last_centroid,
                zcr
            );
        }

        actions
    }

    /// Normalize the accumulated chroma window and compare it against the
    /// previous window (cosine similarity); sustained divergence feeds
    /// `change_run`, which the state machine turns into TrackChanged.
    fn update_chroma_window(&mut self) {
        let norm: f32 = self
            .chroma_acc
            .iter()
            .map(|x: &f32| f32::sqrt(*x))
            .sum::<f32>()
            .max(1e-9);
        let vec: [f32; 12] = self.chroma_acc.iter().map(|x| x / norm).collect::<Vec<f32>>().try_into().unwrap_or([0.0; 12]);
        self.chroma_acc = [0.0; 12];
        self.chroma_secs = 0.0;

        if let Some(prev) = self.chroma_prev {
            if self.state == State::Tracking {
                let sim: f32 = prev.iter().zip(vec.iter()).map(|(a, b)| a * b).sum();
                // Diagnostic (debug-level): real chroma-similarity values for
                // tuning the song-change threshold. The detector misfires on
                // continuous music on this mic — which is exactly why the
                // AudD query back-off (engine::ChangeBackoff) exists.
                log::debug!(
                    "gate: chroma sim={sim:.3} change_run={:.1}s",
                    self.change_run
                );
                if sim < 0.5 {
                    self.change_run += self.cfg.chroma_window_secs;
                } else {
                    self.change_run = (self.change_run - self.cfg.chroma_window_secs * 0.5).max(0.0);
                }
            }
        }
        self.chroma_prev = Some(vec);
    }
}
