//! Engine: capture -> gate -> ring -> WAV clip -> (online) AudD lookup.
//!
//! Threading model (all communication is via channels):
//!
//!   supervisor thread  — starts/stops the pipeline on EngineCmd::Listen
//!   capture thread     — parec subprocess loop (mono S16LE 44.1 kHz)
//!   analysis thread    — music gate + RAM ring + onset/change detection;
//!                        on music, cuts a WAV clip and sends it over a RAM
//!                        channel (audio never touches disk)
//!   lookup worker      — receives clips when online, identifies them via
//!                        AudD, dedups results, stores metadata
//!                        (spawned once, lives for the app's lifetime)
//!
//! Events flow back to the main thread through a channel sink drained on
//! the GTK main loop.
//!
//! Why AudD replaced AcoustID (research/acoustid-api.md + on-device tests
//! 2026-12-28): AcoustID's chromaprint index is start-of-track aligned and
//! could not match mid-song snippets; AudD's constellation fingerprinting
//! identifies a clip from anywhere in a track. See src/audd.rs.

pub mod capture;
pub mod gate;

use crate::audd;
use crate::store::{self, Store};
use gtk4::gio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// Base interval between AudD requests triggered by song-CHANGE detection
/// while music plays continuously. The change detector misfires badly on this
/// device's quiet mic (measured ~52 TrackChanged vs 4 genuine TrackStart in a
/// 12-minute window), so change-triggered captures are throttled — and the
/// throttle ADAPTS: every change query that returns a song we already
/// identified doubles the spacing (capped at MAX_CHANGE_BACKOFF), and a
/// genuinely new identification resets it to this base. Track starts (a
/// genuine new track after silence) bypass the throttle entirely — see
/// analysis_loop.
const MIN_QUERY_INTERVAL: Duration = Duration::from_secs(60);
/// Upper bound on the adaptive change-query back-off (10 min). Caps how sparse
/// the queries get during one long continuous track.
const MAX_CHANGE_BACKOFF: Duration = Duration::from_secs(600);

/// Adaptive throttle for change-triggered AudD queries, shared between the
/// analysis loop (reads `current()` before sending a change clip) and the
/// lookup worker (calls `reset()` / `penalize()` from the recognition result).
///
/// Rationale: the song-change detector cannot reliably tell "same song" from
/// "new song" on this mic, so it fires constantly. Rather than trust it, we
/// let the AUDD RESULTS drive the budget — a query that keeps returning the
/// same track backs off exponentially; a new track resets the back-off so a
/// real (even gapless) change is picked up promptly afterwards.
#[derive(Debug)]
pub struct ChangeBackoff {
    interval: Mutex<Duration>,
}

impl ChangeBackoff {
    pub fn new() -> Self {
        ChangeBackoff {
            interval: Mutex::new(MIN_QUERY_INTERVAL),
        }
    }
    /// Current minimum spacing between change-triggered queries.
    pub fn current(&self) -> Duration {
        *self.interval.lock().expect("backoff lock")
    }
    /// A new song was identified — snap back to the base interval.
    pub fn reset(&self) {
        *self.interval.lock().expect("backoff lock") = MIN_QUERY_INTERVAL;
    }
    /// A change query returned a track we already had — double the spacing,
    /// capped at MAX_CHANGE_BACKOFF.
    pub fn penalize(&self) {
        let mut g = self.interval.lock().expect("backoff lock");
        *g = (*g * 2).min(MAX_CHANGE_BACKOFF);
    }
}

impl Default for ChangeBackoff {
    fn default() -> Self {
        Self::new()
    }
}

/// Events the engine emits for the UI / notification layer.
#[derive(Debug, Clone)]
pub enum EngineEvent {
    /// Status-line text (transient state changes).
    Status(String),
    /// A track was identified and stored.
    TrackIdentified(store::IdentifiedTrack),
    /// Informational note (dedup skip, unresolved track, mic warning…).
    Note(String),
    /// Capture is producing pure digital silence — likely the hardware
    /// microphone kill switch (research/device-target.md).
    MicSilence,
}

/// Commands to the supervisor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EngineCmd {
    Listen(bool),
}

/// Thread-safe event emitter (wraps the channel sender).
#[derive(Clone)]
pub struct EventSink(Arc<dyn Fn(EngineEvent) + Send + Sync>);

impl EventSink {
    pub fn new(f: Arc<dyn Fn(EngineEvent) + Send + Sync>) -> Self {
        EventSink(f)
    }
    pub fn emit(&self, ev: EngineEvent) {
        (self.0)(ev)
    }
}

/// Plain-data snapshot of the settings the analysis loop needs (kept out of
/// gio objects so threads never touch GSettings directly).
#[derive(Clone, Debug)]
pub struct EngineParams {
    pub gate_sensitivity: f64,
    pub ring_secs: u32,
}

/// Config the lookup worker reads per attempt (user can edit the token while
/// running; the main thread updates this on settings changes).
#[derive(Clone, Debug, Default)]
pub struct LookupConfig {
    pub audd_token: String,
    pub dedup_cooldown_secs: i64,
}

impl LookupConfig {
    pub fn from_settings(s: &gio::Settings) -> Self {
        LookupConfig {
            audd_token: crate::settings::audd_token(s),
            dedup_cooldown_secs: crate::settings::dedup_cooldown_secs(s),
        }
    }
}

/// Long-running supervisor: owns the capture/analysis pipeline lifetime.
pub fn spawn_supervisor(
    cmd_rx: mpsc::Receiver<EngineCmd>,
    sink: EventSink,
    params: Arc<Mutex<EngineParams>>,
    audd_tx: mpsc::Sender<Vec<u8>>,
    backoff: Arc<ChangeBackoff>,
) {
    let mut pipeline: Option<Pipeline> = None;

    loop {
        match cmd_rx.recv() {
            Ok(EngineCmd::Listen(true)) => {
                if pipeline.is_none() {
                    match start_pipeline(&sink, &params, audd_tx.clone(), backoff.clone()) {
                        Ok(p) => {
                            log::info!("engine: pipeline started");
                            pipeline = Some(p);
                        }
                        Err(e) => {
                            log::error!("engine: pipeline start failed: {e}");
                            sink.emit(EngineEvent::Status(format!(
                                "Could not start capture: {e}"
                            )));
                        }
                    }
                }
            }
            Ok(EngineCmd::Listen(false)) => {
                if let Some(p) = pipeline.take() {
                    p.stop();
                    log::info!("engine: pipeline stopped");
                    sink.emit(EngineEvent::Status("Stopped.".into()));
                }
            }
            // Channel disconnected (the app is exiting): tear down the
            // pipeline and stop.
            Err(_) => {
                if let Some(p) = pipeline.take() {
                    p.stop();
                }
                break;
            }
        }
    }
}

/// A running capture+analysis pipeline.
struct Pipeline {
    capture: capture::CaptureHandle,
    analysis_ctrl: mpsc::Sender<()>,
    analysis: Option<std::thread::JoinHandle<()>>,
}

impl Pipeline {
    fn stop(mut self) {
        // Ask the analysis loop to drain and exit, then tear down capture.
        let _ = self.analysis_ctrl.send(());
        self.capture.stop();
        if let Some(h) = self.analysis.take() {
            let _ = h.join();
        }
    }
}

fn start_pipeline(
    sink: &EventSink,
    params: &Arc<Mutex<EngineParams>>,
    audd_tx: mpsc::Sender<Vec<u8>>,
    backoff: Arc<ChangeBackoff>,
) -> Result<Pipeline, String> {
    let (chunk_tx, chunk_rx) = mpsc::channel::<Vec<i16>>();
    let capture = capture::start_mic(chunk_tx)?;

    let (ctrl_tx, ctrl_rx) = mpsc::channel::<()>();
    let sink2 = sink.clone();
    let params_snap = params.lock().expect("params lock").clone();

    let analysis = std::thread::spawn(move || {
        analysis_loop(chunk_rx, ctrl_rx, sink2, params_snap, audd_tx, backoff);
    });

    sink.emit(EngineEvent::Status("Listening for music…".into()));
    Ok(Pipeline {
        capture,
        analysis_ctrl: ctrl_tx,
        analysis: Some(analysis),
    })
}

/// The analysis thread: gate -> ring -> (on music) WAV clip -> AudD channel.
fn analysis_loop(
    chunk_rx: mpsc::Receiver<Vec<i16>>,
    ctrl_rx: mpsc::Receiver<()>,
    sink: EventSink,
    params: EngineParams,
    audd_tx: mpsc::Sender<Vec<u8>>,
    backoff: Arc<ChangeBackoff>,
) {
    let mut gate = gate::Gate::new(&gate::GateConfig::from_sensitivity(
        params.gate_sensitivity,
        params.ring_secs,
    ));

    // Pending capture: the ring position (absolute sample index) of a
    // track start / change we want to clip once enough audio has
    // accumulated. `pending_priority` marks a capture triggered by a genuine
    // track start (after silence), which bypasses the request throttle.
    let mut pending_start: Option<u64> = None;
    let mut pending_priority = false;
    let mut mic_silence_reported = false;
    // Throttle bookkeeping: when the last AudD request went out.
    let mut last_query: Option<Instant> = None;

    loop {
        // Non-blocking ctrl poll, then block on audio with a timeout so
        // shutdown is prompt even in silence.
        if ctrl_rx.try_recv().is_ok() {
            break;
        }
        let samples = match chunk_rx.recv_timeout(Duration::from_millis(500)) {
            Ok(s) => s,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };

        for action in gate.push_chunk(&samples) {
            match action {
                gate::GateAction::MicSilence => {
                    if !mic_silence_reported {
                        mic_silence_reported = true;
                        sink.emit(EngineEvent::MicSilence);
                    }
                }
                gate::GateAction::AudioResumed => {
                    mic_silence_reported = false;
                }
                gate::GateAction::TrackStart { start_abs } => {
                    // A genuine new track began after silence: always
                    // identify it (bypass the throttle).
                    pending_start = Some(start_abs);
                    pending_priority = true;
                }
                gate::GateAction::TrackChanged { start_abs } => {
                    // Mid-stream song change: misfire-prone on this device,
                    // so this capture respects the request throttle.
                    pending_start = Some(start_abs);
                    pending_priority = false;
                    sink.emit(EngineEvent::Note(
                        "Song change detected — capturing from the change point.".into(),
                    ));
                }
            }
        }

        // Try to fulfil a pending capture as the ring grows.
        if let Some(start_abs) = pending_start {
            let written = gate.written_samples();
            let oldest = written.saturating_sub(gate.ring_capacity() as u64);
            let start = start_abs.max(oldest);
            let available = written.saturating_sub(start);
            let min_samples = (12.0 * gate.sample_rate() as f64) as u64;
            if available >= min_samples {
                pending_start = None;
                // Adaptive throttle: change-triggered captures go out at most
                // once per the CURRENT back-off interval (which grows when
                // queries keep returning the same song, resets on a new one).
                // Track starts (priority) always bypass this.
                if !pending_priority {
                    if let Some(lq) = last_query {
                        let interval = backoff.current();
                        if lq.elapsed() < interval {
                            log::debug!(
                                "change-capture throttled ({:?} since last query, back-off {:?})",
                                lq.elapsed(),
                                interval
                            );
                            continue;
                        }
                    }
                }
                // AudD's standard endpoint analyses the first 12 s, so a
                // 12 s clip is the right size. Mid-song is fine now.
                let clip = gate.ring_slice(start, min_samples as usize);
                if clip.is_empty() {
                    continue;
                }
                let wav = audd::pcm_to_wav(&clip, gate.sample_rate());
                last_query = Some(Instant::now());
                sink.emit(EngineEvent::Status(
                    "Captured 12s of audio — sending for identification.".into(),
                ));
                if audd_tx.send(wav).is_err() {
                    log::warn!("lookup worker channel closed; clip dropped");
                }
                // The clip (and the ring's PCM) are dropped here — audio is
                // never written to disk.
            }
            // else: not enough audio yet — keep pending_start and retry
            // on the next chunk (the ring will grow).
        }
    }

    sink.emit(EngineEvent::Status("Analysis stopped.".into()));
}

/// The lookup worker: receives WAV clips over the channel and identifies
/// them via AudD when the phone is online. Runs for the app's whole
/// lifetime. Audio is transient (RAM only) and never persisted.
pub fn spawn_lookup_worker(
    online: Arc<AtomicBool>,
    sink: EventSink,
    cfg: Arc<Mutex<LookupConfig>>,
    audd_rx: mpsc::Receiver<Vec<u8>>,
    backoff: Arc<ChangeBackoff>,
) {
    std::thread::spawn(move || {
        let store = match Store::open(store::default_path()) {
            Ok(s) => s,
            Err(e) => {
                log::error!("lookup worker: store open failed: {e}");
                return;
            }
        };

        loop {
            // Block for a clip (with a timeout so we re-check `online`).
            let wav = match audd_rx.recv_timeout(Duration::from_secs(2)) {
                Ok(w) => w,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };

            if !online.load(Ordering::Relaxed) {
                log::info!("offline — dropping clip (not persisted)");
                continue;
            }

            let (token, cooldown) = {
                let c = cfg.lock().expect("lookup cfg lock");
                (c.audd_token.clone(), c.dedup_cooldown_secs)
            };

            match audd::recognize(&token, &wav) {
                Ok(Some(track)) => {
                    log::info!(
                        "AudD MATCHED: {} — {} (timecode {})",
                        track.artist,
                        track.title,
                        track.timecode.as_deref().unwrap_or("?")
                    );
                    // Result dedup: don't re-add the same song within the
                    // cooldown — it's just the one still playing. This is also
                    // the signal that drives the adaptive change-query
                    // back-off: a repeat means the change detector false-fired,
                    // so we space the next change query further out.
                    if store.identified_recent(&track.artist, &track.title, cooldown) {
                        log::info!(
                            "dedup: '{}' already identified recently — skipped",
                            track.title
                        );
                        backoff.penalize();
                        sink.emit(EngineEvent::Note(
                            "Same track as a recent identification — skipped (dedup).".into(),
                        ));
                    } else {
                        let new = store::NewIdentified {
                            title: track.title,
                            artist: track.artist,
                            album: track.album,
                            // AudD returns a definitive match (no 0..1 score).
                            score: 1.0,
                            source: "audd".into(),
                        };
                        match store.insert_identified(&new) {
                            Ok(t) => {
                                // A genuinely new track: reset the change-query
                                // back-off so the next (even gapless) change is
                                // picked up promptly.
                                backoff.reset();
                                sink.emit(EngineEvent::TrackIdentified(t));
                            }
                            Err(e) => log::error!("store insert failed: {e}"),
                        }
                    }
                }
                Ok(None) => {
                    log::info!("AudD: no match for this clip");
                    sink.emit(EngineEvent::Note(
                        "No match (not in AudD's database, or too noisy).".into(),
                    ));
                }
                Err(e) => {
                    log::warn!("AudD lookup error: {e}");
                    sink.emit(EngineEvent::Note(format!("Recognition error: {e}")));
                }
            }
        }
    });
}