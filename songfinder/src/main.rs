// Song Finder — ambient song recognition for Phosh (FuriLabs FLX phones).
//
// Architecture (see research/ for the evidence behind each choice):
//
//   Phosh quick-settings tile ──┐
//   in-app switch ──────────────┴─> GSettings org.songfinder.SongFinder `listening`
//                                        │ (watched)
//                                        v
//   supervisor thread: start/stop the pipeline
//     ├─ capture thread (PipeWire mic, S16LE 44.1 kHz mono)  [engine::capture]
//     │     └─ mpsc<Vec<i16>> ─> analysis loop
//     ├─ analysis loop: music gate (RMS/ZCR/spectral + hysteresis),
//     │     RAM ring (≤ ring-secs, never on disk), onset & track-change
//     │     detection                                             [engine::gate]
//     │     └─ on track start: ring window -> Chromaprint fingerprint
//     │        (PCM discarded immediately)                  [engine::fingerprint]
//     │        -> dedup check -> SQLite pending-lookup queue      [store]
//     └─ lookup worker thread: when online (gio::NetworkMonitor),
//        drain the queue against api.acoustid.org (<=3 req/s,
//        backoff on 429, user-key aware)                    [acoustid::client]
//
//   main thread: AdwApplication UI (switch, current-song card, identified
//   list, settings) + libnotify now-playing notification     [app, notify]
//
// Privacy/retention invariants (research/detection-strategies.md):
//   - audio lives only in the bounded RAM ring, overwritten continuously;
//   - PCM is discarded right after fingerprinting; nothing audio-derived
//     reaches disk (only metadata + fingerprint hashes + short-lived
//     pending fingerprints in KB);
//   - AcoustID receives fingerprints, never audio, and only when online.

mod acoustid;
mod app;
mod engine;
mod netwatch;
mod notify;
mod settings;
mod store;

fn main() {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,song_finder=debug"),
    )
    .init();

    // Network connectivity watcher must attach on the main thread (gio).
    let online = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    netwatch::watch(online.clone());

    app::run(online);
}
