# Song Finder

Ambient song-recognition app for **Phosh** on **FuriLabs FLX** phones
(FuriOS = Debian-based, aarch64; the oldest FLX1 has 6 GB RAM). A
quick-settings toggle arms a low-power audio gate; when music is detected
the app fingerprints a short clip **in memory** with Chromaprint, queries
the **AcoustID** web service when connectivity allows, and records each
identified track (title, artist, time/date) in a local list. While the
toggle is on, a persistent notification shows the currently recognized
song. **No audio is ever written to disk.**

Governance (proposals, reports, command classification): `AGENT_GUIDE.md`
(agent entry point) and `USER_GUIDE.md` (operator quick-start). This README
is the app project's front page.

## Requirements → design

| Requirement (operator) | Where it's addressed |
|---|---|
| Linux mobile app, Rust + libadwaita, Phosh on Furi FLX (6 GB floor) | `songfinder/` (GTK4 + libadwaita-rs crate); target notes: `research/device-target.md` |
| AcoustID song recognition | `songfinder/src/acoustid/` (client), `songfinder/src/engine/fingerprint.rs` (Chromaprint, probe-verified); API facts: `research/acoustid-api.md` |
| Toggle in the phone's quick-settings menu | Phosh quick-settings plugin: `packaging/phosh-plugin/` (template; Phosh's official plugin system), driven by the GSettings key `org.songfinder.SongFinder.listening` (`songfinder/data/*.gschema.xml`) |
| Record mic clips when on; send for ID when online | `songfinder/src/engine/capture.rs` (PipeWire mic, S16LE 44.1 kHz mono), connectivity-gated lookup queue (`store.rs` + `netwatch.rs` + lookup worker) |
| List of recognized music with time/date | SQLite `identified` table (`store.rs`), shown newest-first in the UI (`app.rs`) |
| Notification listing the current song while on | `songfinder/src/notify.rs` (libnotify; close+resend for portable updates) |
| Detect song changes / music WITHOUT constantly recording + checking clips | Staged gate design: `research/detection-strategies.md` (cheap always-on gate → event-driven identification; chroma-divergence song-change detection; onset capture) |
| Fast, low battery drain | Gate runs µs-scale math per ~23 ms frame; fingerprinting only on events; rate-limited lookups; reference architecture (Google "Now Playing", < 1 % battery/day): `research/detection-strategies.md`; on-device battery measurement is an open question |
| No audio clips stored longer than necessary | RAM-only ring (≤ `ring-secs`, default 45 s, continuously overwritten); PCM discarded right after fingerprinting; disk holds only metadata + KB-scale fingerprint hashes/queue: `research/detection-strategies.md` §retention |

## Two findings that shape everything

1. **AcoustID matches only from a track's START.** Its server index covers
   a ~15 s window near the beginning of each stored track; snippet/mid-track
   lookups do not match (chromaprint issue #146, 2025). So the app detects
   **track onsets** (silence gaps) and captures from the start point;
   mid-track captures are marked unresolved instead of burning doomed
   lookups. Details + mitigations: `research/acoustid-api.md`.
2. **AcoustID user keys are REQUIRED for lookups from 2027-01-01** (error
   21), and the service is rate-limited to ~3 req/s (429 → back off). The
   app ships user-key settings from day one and implements backoff.

## Architecture

```
Phosh quick-settings tile ──┐
in-app switch ──────────────┴─> GSettings org.songfinder.SongFinder `listening`
                                     │ watched
                                     v
supervisor thread ─ start/stop pipeline
  ├─ capture thread (PipeWire mic, S16LE 44.1 kHz mono)   engine/capture.rs
  │    └─ mpsc<Vec<i16>> → analysis loop
  ├─ analysis loop: music gate (RMS/ZCR/spectral + hysteresis),
  │    RAM ring (≤ ring-secs, never on disk), onset & song-change
  │    detection                                            engine/gate.rs
  │    └─ track start: ring window → Chromaprint fingerprint
  │       (PCM discarded immediately)                   engine/fingerprint.rs
  │       → dedup check → SQLite pending queue              store.rs
  └─ lookup worker: when online (gio::NetworkMonitor), drain queue
     vs api.acoustid.org (≤3 req/s, 429 backoff, user-key aware)
                                    acoustid/client.rs
main thread: AdwApplication UI (switch, current song, list, settings)
             + libnotify now-playing notification            app.rs, notify.rs
```

## Status (2026-12-28)

**Scaffold — compiles clean, not yet run on a phone.** What exists and
what's verified:

- `research/` — cited, dated findings (device, AcoustID, detection, Phosh,
  probes). Read `research/README.md` first.
- `songfinder/` — full crate scaffold: capture → gate → fingerprint → queue
  → lookup pipeline, GSettings toggle contract, UI, notifier, store.
- **Compile gate PASSED**: `cargo check` clean against GTK4 4.18 /
  libadwaita 1.7 / PipeWire 1.4 / libchromaprint 1.5 / bundled SQLite
  (rustc 1.101). Binding-generation notes in AGENT_GUIDE.md §1 current
  state.
- **Probe-verified** (`research/probe-results.md`): the Chromaprint FFI
  reproduces `fpcalc` fingerprints byte-for-byte; `feed` size = sample count;
  rate-sensitivity rules. (The `chromaprint-sys-next` crate was rejected —
  its latest release has a broken build script.)
- **NOT verified** (needs a real phone): runtime behavior, gate thresholds
  (heuristic starting points — tune on-device), battery drain, the
  quick-settings plugin (template — finalize against the device's Phosh
  version), mic kill-switch behavior, notification replacement on Phosh.
- Open on-device questions: `research/README.md` §open questions.

## Build & run

Dev sandbox / desktop Linux (build check only — no Phosh here):

```bash
cd songfinder
cargo check            # compile gate
```

On a Phosh phone (FuriOS ≈ Debian trixie userland):

```bash
sudo apt install libgtk-4-dev libadwaita-1-dev libpipewire-0.3-dev libchromaprint-dev
./packaging/install.sh   # build + install binary, schema, autostart (per-user)
```

First run: set the AcoustID **application key** (register at
acoustid.org/new-application) and **user key** (acoustid.org/api-key —
required for lookups since 2027-01-01) in Settings. Then flip the toggle
(in-app switch; the quick-settings tile once the plugin is finalized).

Runtime deps on the phone: GTK4, libadwaita-1, PipeWire, **libchromaprint1**
(Debian package; SQLite is crate-bundled).

## Repo layout

```
songfinder/            the app (Rust cargo crate)
research/              the evidence base (cited, dated; index: README.md)
packaging/             install.sh (dev install) + phosh-plugin/ (QS toggle template)
reports/               living reports (01 timeline, 04 work-hours) + daily cron
proposals/             change-control proposals (PROPOSAL_FORMAT.md)
AGENT_GUIDE.md         agent entry point (structure, rules, conventions)
USER_GUIDE.md          operator quick-start
```
