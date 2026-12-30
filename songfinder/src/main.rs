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
//     │     └─ on music: ring window -> WAV clip -> RAM channel
//     │        (PCM discarded immediately; audio never on disk)
//     └─ lookup worker thread: when online (gio::NetworkMonitor),
//        send clips to api.audd.io (mid-song capable; rate-throttled,
//        result-deduped)                                             [audd]
//
//   main thread: AdwApplication UI (switch, current-song card, identified
//   list, settings) + libnotify now-playing notification     [app, notify]
//
// Privacy/retention invariants (research/detection-strategies.md):
//   - audio lives only in the bounded RAM ring, overwritten continuously;
//   - the WAV clip is sent to AudD over HTTPS and discarded — nothing
//     audio-derived reaches disk (only track metadata: artist/title/album);
//   - AudD receives the clip (transiently) and only when online. AcoustID
//     was replaced because its chromaprint index is start-of-track aligned
//     and could not match mid-song snippets (verified on-device).

mod app;
mod audd;
mod engine;
mod netwatch;
mod notify;
mod settings;
mod store;

fn main() {
    // Default to `info`: the gate's per-frame diagnostics and throttle traces
    // are debug-level and would otherwise flood the log during normal background
    // operation. Run with RUST_LOG=song_finder=debug for the verbose trace.
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info"),
    )
    .init();

    // Network connectivity watcher must attach on the main thread (gio).
    let online = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    netwatch::watch(online.clone());

    app::run(online);
}
