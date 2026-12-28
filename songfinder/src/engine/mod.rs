//! Engine: capture -> gate -> fingerprint -> queue -> (online) lookup.
//!
//! Threading model (all PipeWire objects stay on the capture thread; all
//! communication is via channels — see engine/capture.rs and
//! research/detection-strategies.md):
//!
//!   supervisor thread  — starts/stops the pipeline on EngineCmd::Listen
//!   capture thread     — PipeWire mic loop (owns all pw objects)
//!   analysis thread    — music gate + RAM ring + onset/change detection;
//!                        fingerprints clips and queues them for lookup
//!   lookup worker      — drains the pending queue when online (spawned once,
//!                        lives for the app's lifetime)
//!
//! Events flow back to the main thread through a glib channel sink.

pub mod capture;
pub mod fingerprint;
pub mod gate;

use crate::acoustid::client;
use crate::store::{self, Store};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};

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
    Shutdown,
}

/// Thread-safe event emitter (wraps the glib channel sender).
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

/// Plain-data snapshot of the settings the engine needs (kept out of
/// gio objects so threads never touch GSettings directly).
#[derive(Clone, Debug)]
pub struct EngineParams {
    pub gate_sensitivity: f64,
    pub ring_secs: u32,
    pub dedup_cooldown_secs: i64,
}

/// Config the lookup worker reads per attempt (user can edit keys while
/// running; the main thread updates this on settings changes).
#[derive(Clone, Debug, Default)]
pub struct LookupConfig {
    pub app_key: String,
    pub user_key: String,
    pub min_score: f64,
}

impl LookupConfig {
    pub fn from_settings(s: &gio::Settings) -> Self {
        LookupConfig {
            app_key: crate::settings::app_key(s),
            user_key: crate::settings::user_key(s),
            min_score: crate::settings::min_score(s),
        }
    }
}

use gtk4::gio;

/// Long-running supervisor: owns the capture/analysis pipeline lifetime.
pub fn spawn_supervisor(
    cmd_rx: mpsc::Receiver<EngineCmd>,
    sink: EventSink,
    params: Arc<Mutex<EngineParams>>,
) {
    let mut pipeline: Option<Pipeline> = None;

    loop {
        match cmd_rx.recv() {
            Ok(EngineCmd::Listen(true)) => {
                if pipeline.is_none() {
                    match start_pipeline(&sink, &params) {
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
            Ok(EngineCmd::Shutdown) | Err(_) => {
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

fn start_pipeline(sink: &EventSink, params: &Arc<Mutex<EngineParams>>) -> Result<Pipeline, String> {
    let (chunk_tx, chunk_rx) = mpsc::channel::<Vec<i16>>();
    let capture = capture::start_mic(chunk_tx)?;

    let (ctrl_tx, ctrl_rx) = mpsc::channel::<()>();
    let sink2 = sink.clone();
    let params_snap = params.lock().expect("params lock").clone();

    let analysis = std::thread::spawn(move || {
        analysis_loop(chunk_rx, ctrl_rx, sink2, params_snap);
    });

    sink.emit(EngineEvent::Status("Listening for music…".into()));
    Ok(Pipeline {
        capture,
        analysis_ctrl: ctrl_tx,
        analysis: Some(analysis),
    })
}

/// The analysis thread: gate -> ring -> fingerprint -> queue.
fn analysis_loop(
    chunk_rx: mpsc::Receiver<Vec<i16>>,
    ctrl_rx: mpsc::Receiver<()>,
    sink: EventSink,
    params: EngineParams,
) {
    // One Store connection per thread (SQLite WAL handles multi-connection).
    let store = match Store::open(store::default_path()) {
        Ok(s) => s,
        Err(e) => {
            sink.emit(EngineEvent::Status(format!("store error: {e}")));
            return;
        }
    };

    let mut gate = gate::Gate::new(&gate::GateConfig::from_sensitivity(
        params.gate_sensitivity,
        params.ring_secs,
    ));

    // Pending capture: the ring position (absolute sample index) of an
    // estimated track start we want to fingerprint once enough audio has
    // accumulated (AcoustID needs a reasonably long from-start clip).
    let mut pending_start: Option<u64> = None;
    let mut mic_silence_reported = false;

    loop {
        // Non-blocking ctrl poll, then block on audio with a timeout so
        // shutdown is prompt even in silence.
        if ctrl_rx.try_recv().is_ok() {
            break;
        }
        let samples = match chunk_rx.recv_timeout(std::time::Duration::from_millis(500)) {
            Ok(s) => s,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };

        for action in gate.push_chunk(&samples) {
            match action {
                gate::GateAction::Nothing => {}
                gate::GateAction::MicSilence => {
                    if !mic_silence_reported {
                        mic_silence_reported = true;
                        sink.emit(EngineEvent::MicSilence);
                    }
                }
                gate::GateAction::AudioResumed => {
                    mic_silence_reported = false;
                }
                gate::GateAction::TrackStart { start_abs }
                | gate::GateAction::TrackChanged { start_abs } => {
                    pending_start = Some(start_abs);
                    if matches!(action, gate::GateAction::TrackChanged { .. }) {
                        sink.emit(EngineEvent::Note(
                            "Song change detected — capturing from the change point.".into(),
                        ));
                    }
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
                // Take up to 45 s from the start point (longer clips add
                // little to AcoustID matching and cost more CPU).
                let max_samples = (45.0 * gate.sample_rate() as f64) as u64;
                let take = available.min(max_samples);
                let clip = gate.ring_slice(start, take as usize);
                pending_start = None;
                if clip.is_empty() {
                    continue;
                }
                match fingerprint::fingerprint(&clip, gate.sample_rate()) {
                    Some((fp, duration)) => {
                        let fp_key = fp.clone(); // base64 fp is short; use as dedup key
                        if store.seen_recent(&fp_key, params.dedup_cooldown_secs) {
                            sink.emit(EngineEvent::Note(
                                "Same fingerprint as a recent capture — skipped (dedup).".into(),
                            ));
                        } else if store.queue_lookup(&fp_key, &fp, duration) {
                            sink.emit(EngineEvent::Status(format!(
                                "Captured {:.0}s of audio — queued for identification.",
                                duration as f64
                            )));
                        }
                    }
                    None => {
                        sink.emit(EngineEvent::Note(
                            "Fingerprinting failed for this clip.".into(),
                        ));
                    }
                }
            }
            // else: not enough audio yet — keep pending_start and retry
            // on the next chunk (the ring will grow).
        }
    }

    sink.emit(EngineEvent::Status("Analysis stopped.".into()));
}

/// The lookup worker: drains the pending queue when the phone is online.
/// Runs for the app's whole lifetime; rate-limited and backoff-aware
/// (research/acoustid-api.md: ~3 req/s max, 429 -> wait longer).
pub fn spawn_lookup_worker(
    online: Arc<AtomicBool>,
    sink: EventSink,
    cfg: Arc<Mutex<LookupConfig>>,
) {
    std::thread::spawn(move || {
        let store = match Store::open(store::default_path()) {
            Ok(s) => s,
            Err(e) => {
                log::error!("lookup worker: store open failed: {e}");
                return;
            }
        };
        let mut last_attempt = std::time::Instant::now()
            - std::time::Duration::from_secs(10);
        let mut rate_limit = std::time::Duration::from_millis(400);
        let mut dead_letters = 0u32;

        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));

            if !online.load(Ordering::Relaxed) {
                continue;
            }
            let Some(pending) = store.next_pending() else {
                continue;
            };
            // Respect the global rate limit (>= ~400 ms between requests,
            // service guideline is 3 req/s per user).
            let since = last_attempt.elapsed();
            if since < rate_limit {
                std::thread::sleep(rate_limit - since);
            }
            last_attempt = std::time::Instant::now();

            let (app_key, user_key, min_score) = {
                let c = cfg.lock().expect("lookup cfg lock");
                (c.app_key.clone(), c.user_key.clone(), c.min_score)
            };

            match client::lookup(
                &app_key,
                &user_key,
                &pending.fingerprint,
                pending.duration,
                min_score,
            ) {
                client::LookupOutcome::Matched(m) => {
                    log::info!(
                        "lookup MATCHED: {:?} — {:?} (score {:.3}, {}s clip)",
                        m.title,
                        m.artist,
                        m.score,
                        pending.duration
                    );
                    let track = store::NewIdentified {
                        title: m.title,
                        artist: m.artist,
                        album: m.album,
                        score: m.score,
                        acoustid: m.acoustid,
                        mbid: m.mbid,
                        fp_key: pending.fp_key.clone(),
                        source: "mic".into(),
                    };
                    match store.insert_identified(&track) {
                        Ok(t) => {
                            store.finish_pending(pending.id, true);
                            dead_letters = 0;
                            rate_limit = std::time::Duration::from_millis(400);
                            sink.emit(EngineEvent::TrackIdentified(t));
                        }
                        Err(e) => log::error!("store insert failed: {e}"),
                    }
                }
                client::LookupOutcome::NoMatch => {
                    log::info!(
                        "lookup NoMatch (fp={}, {}s clip, min_score={:.2})",
                        pending.fp_key,
                        pending.duration,
                        min_score
                    );
                    // NoMatch is DEFINITIVE — the fingerprint matches nothing
                    // (or nothing above min_score). Retrying the same
                    // fingerprint returns the same answer, so delete it
                    // instead of keeping it for retry (was wasting 4x lookups).
                    store.finish_pending(pending.id, true);
                    sink.emit(EngineEvent::Note(
                        "No confident match (below min-score or not in database).".into(),
                    ));
                }
                client::LookupOutcome::RateLimited => {
                    // Documented behavior: wait, and wait LONGER on repeat.
                    rate_limit = (rate_limit * 2).min(std::time::Duration::from_secs(300));
                    store.finish_pending(pending.id, false);
                    log::info!("AcoustID rate-limited; backing off to {rate_limit:?}");
                }
                client::LookupOutcome::UserKeyRequired => {
                    // From 2027-01-01 lookups require a user key (error 21).
                    store.finish_pending(pending.id, false);
                    sink.emit(EngineEvent::Note(
                        "AcoustID requires your user key — add it in Settings \
                         (acoustid.org/api-key).".into(),
                    ));
                    std::thread::sleep(std::time::Duration::from_secs(120));
                }
                client::LookupOutcome::Error(e) => {
                    dead_letters += 1;
                    store.finish_pending(pending.id, dead_letters >= 3);
                    if dead_letters >= 3 {
                        dead_letters = 0;
                    }
                    log::warn!("lookup error: {e}");
                }
            }
        }
    });
}
