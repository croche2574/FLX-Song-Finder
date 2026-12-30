# Song Finder

Ambient song-recognition app for **Phosh** on **FuriLabs FLX** phones
(FuriOS = Debian-based, aarch64; the oldest FLX1 has 6 GB RAM). A
quick-settings toggle arms a low-power audio gate; when music is detected
the app captures a short clip **in memory** and identifies it with
**AudD** (Shazam-style constellation fingerprinting — recognizes a clip
from anywhere in a track, not just the start) when connectivity allows,
and records each identified track (title, artist, time/date) in a local
list. While the toggle is on, a persistent notification shows the
currently recognized song. The app runs as a **background service**:
headless at login, window on demand. **No audio is ever written to disk.**

Governance (proposals, reports, command classification): `AGENT_GUIDE.md`
(agent entry point) and `USER_GUIDE.md` (operator quick-start). This README
is the app project's front page.

## Screenshots

| Main window — listening, newest-first identified list | Lock-screen now-playing notification |
|---|---|
| ![Song Finder main window](docs/screenshots/app-main-listening.png) | ![Lock-screen now-playing notification](docs/screenshots/lock-screen-notification.png) |

The persistent now-playing notification stays visible on the lock screen while
listening; more screenshots live in [`docs/screenshots/`](docs/screenshots/).

## Install

Grab the latest `song-finder_*_arm64.deb` from
[GitHub Releases](https://github.com/croche2574/FLX-Song-Finder/releases) and,
on the phone:

```bash
sudo apt install ./song-finder_1.2.1_arm64.deb
```

Then log out / in so Phosh loads the quick-settings tile. **You need an AudD
API token** (free tier at dashboard.audd.io) for recognition to work — see the
release notes for details.

## Requirements → design

| Requirement (operator) | Where it's addressed |
|---|---|
| Linux mobile app, Rust + libadwaita, Phosh on Furi FLX (6 GB floor) | `songfinder/` (GTK4 + libadwaita-rs crate); target notes: `research/device-target.md` |
| Song recognition | **AudD** client `songfinder/src/audd.rs` — mid-song-capable constellation fingerprinting (replaced AcoustID; see Key findings). The retired AcoustID constraint is documented in `research/acoustid-api.md` |
| Toggle in the phone's quick-settings menu | Phosh quick-settings plugin `packaging/phosh-plugin/` (built + installed on the FLX1), driven by the GSettings key `org.songfinder.SongFinder.listening` (`songfinder/data/*.gschema.xml`) |
| Record mic clips when on; send for ID when online | `songfinder/src/engine/capture.rs` (`parec` subprocess → mono S16LE 44.1 kHz PCM); connectivity-gated lookup worker (`engine/mod.rs` + `netwatch.rs`) |
| List of recognized music with time/date | SQLite `identified` table (`store.rs`), shown newest-first in the UI (`app.rs`) |
| Notification listing the current song while on | `songfinder/src/notify.rs` — one persistent card, updated in place |
| Detect music / song changes WITHOUT constantly recording + checking clips | Staged gate: `research/detection-strategies.md` (cheap always-on gate → event-driven identification; chroma-divergence song-change detection) |
| Fast, low battery drain | Gate is µs-scale math per ~23 ms frame; identification only on confirmed events; rate-limited lookups; reference architecture: `research/detection-strategies.md`. On-device battery measurement is an open question |
| No audio clips stored longer than necessary | RAM-only ring (≤ `ring-secs`, default 45 s, continuously overwritten); PCM discarded right after the clip is cut; disk holds only metadata (`research/detection-strategies.md` §retention) |

## Key findings that shaped the design

1. **AcoustID matches only from a track's START.** Its server index covers
   a ~15 s window near the beginning of each stored track, so mid-track
   snippets never match — fatal for ambient "what's this song?" use, where
   you rarely catch a track at 0:00. The app therefore uses **AudD**, whose
   constellation fingerprinting is position-INDEPENDENT: on the FLX1 a 14 s
   clip taken ~2 minutes into a track was identified correctly ("Foster the
   People — Houdini", matched timecode 01:58). Details:
   `research/acoustid-api.md`, `songfinder/src/audd.rs`.
2. **FuriOS's mic path is unusual.** Raw PipeWire AUTOCONNECT never links
   without a session manager, and the FuriOS libpulse fork's simple API
   (`pa_simple`) returns "Invalid argument" for every sample spec. Capture
   therefore drives **`parec`** (async pulse) as a subprocess and reads raw
   PCM from stdout — verified on the FLX1. The mic is the pulse source
   `audio-manager-input`; pipewire-pulse routes pulse clients to the
   default source.

## Architecture

```
Phosh quick-settings tile ──┐
in-app switch ──────────────┴─> GSettings org.songfinder.SongFinder `listening`
                                     │ watched
                                     v
background service (headless at login; window built once, shown on demand)
  supervisor thread ─ start/stop pipeline
  ├─ capture: `parec` subprocess → mono S16LE 44.1 kHz PCM     engine/capture.rs
  │    └─ mpsc<Vec<i16>> → analysis loop
  ├─ analysis loop: music gate (RMS/ZCR/spectral + hysteresis),
  │    RAM ring (≤ ring-secs, never on disk), onset & song-change
  │    detection                                                engine/gate.rs
  │    └─ on confirmed music: cut a 12 s WAV clip (PCM dropped
  │       immediately) → RAM channel                           engine/mod.rs
  └─ lookup worker: when online (gio::NetworkMonitor), POST the
     clip to api.audd.io (hand-rolled multipart over ureq),
     dedup results, store metadata                 audd.rs, store.rs
main thread: AdwApplication — stays alive after the window closes
             (gio hold); drawer icon / QS-tile long-press present it
             + one persistent libnotify now-playing card     app.rs, notify.rs
```

## Status (2026-12-30)

**Working on a real FuriPhone FLX1** (FuriOS forky 14.0). Verified on device:

- **Recognition pipeline end-to-end**: `parec` capture → music gate → 12 s
  clip → AudD → stored result. Mid-song identification confirmed (e.g.
  "Foster the People — Houdini" from ~2 min into the track).
- **Music gate** detects reliably on this device's low-output mic
  (thresholds calibrated on-device).
- **Quick-settings tile** built + installed (`packaging/phosh-plugin/`):
  tap toggles listening, long-press opens the app.
- **Persistent now-playing notification** — updated in place (no pile-up),
  re-posted while listening so it isn't swiped away.
- **Background service** — headless at login, survives window close, shows
  the window on demand.
- **`.deb` packaging** (`packaging/deb/`) — system-wide install
  (`sudo apt install ./…deb`); postinst compiles the schema, enables the
  tile, and migrates off a per-user `install.sh` layout.

Not yet verified / open:

- Real battery drain of the gate + capture loop (target < 2 %/hour).
- Hardware mic kill-switch behavior per FLX model.
- Notification-tap → open app (Phosh-level behavior; long-press + drawer
  both work).

## Build & run

**Recommended — `.deb` (system-wide, built + installed on the phone):**

```bash
cd ~/FLX-Song-Finder
bash packaging/deb/build-deb.sh        # builds app + plugin + .deb (on the phone)
sudo apt install ./packaging/deb/song-finder_1.2.1_arm64.deb
# then log out / in so Phosh loads the quick-settings tile
```

**Per-user dev install** (no root; the `.deb` supersedes it):

```bash
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev
./packaging/install.sh
```

Build deps: rustc/cargo ≥ 1.92 (FuriOS's apt rustc is too old — use
rustup), libgtk-4-dev, libadwaita-1-dev. SQLite is crate-bundled; capture
shells out to `parec`; recognition is AudD over HTTPS — **no native
audio/fingerprint libs**. The quick-settings plugin is built separately
(`packaging/phosh-plugin/build.sh`; needs libphosh-0.45-dev + libgtk-3-dev).

Runtime deps on the phone: GTK4 (libgtk-4-1), libadwaita-1 (libadwaita-1-0),
**pulseaudio-utils** (`parec`); the tile needs libphosh + GTK3.

First run: set your **AudD API token** in Settings (free tier at
dashboard.audd.io, 300 requests; the free `test` token works without an
account). Then flip the toggle (in-app switch or the quick-settings tile).

## Repo layout

```
songfinder/            the app (Rust cargo crate; AudD backend)
research/              the evidence base (cited, dated; index: README.md)
packaging/             deb/ (.deb build) + install.sh (per-user dev install)
                       + phosh-plugin/ (QS toggle, built + installed)
reports/               living reports (01 timeline, 04 work-hours) + daily cron
proposals/             change-control proposals (PROPOSAL_FORMAT.md)
AGENT_GUIDE.md         agent entry point (structure, rules, conventions)
USER_GUIDE.md          operator quick-start
```