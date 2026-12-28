# On-device test plan — FuriLabs FLX (Phosh / FuriOS)

Written 2026-12-28. The sandbox compile gate passed on x86_64; everything
below is the first real-device validation. Work top-to-bottom; each phase
gates the next. Record results here (dated) as you go.

## Phase 0 — get the code on the phone

- Transfer artifacts (from the dev sandbox): `song-finder.bundle` (git
  history) or `song-finder-src.tar.gz` (source only). Any transfer route
  works: scp through a computer (SSH-to-device is documented in the
  community FLX1s guide), or push to a git remote and `git clone` on the
  phone.
- On the phone: `git clone song-finder.bundle song-finder` (or unpack the
  tarball).

## Phase 1 — toolchain + deps

FuriOS 13 = Debian trixie-based. Two catches:

1. **apt rustc (1.85) is too old** for the current binding generation
   (gtk4-sys 0.11.x needs rustc >= 1.92). Use rustup:
   `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal`
   then restart the shell (or `. "$HOME/.cargo/env"`).
   Alternative if you insist on apt rustc: downgrade the crate generation
   (gtk4 0.9 / libadwaita 0.7 / gio 0.20) — requires re-adapting the API
   usage; not recommended.
2. Dev packages (trixie names; on-device -dev installs are proven by the
   Tweak-FLX1s community builds):
   `sudo apt update && sudo apt install -y build-essential pkg-config libgtk-4-dev libadwaita-1-dev libpipewire-0.3-dev libchromaprint-dev`
   Optional Furi extras: `furios-devtools` (SSH etc.).

Record: `rustc --version`, `phosh --version` (or `dpkg -l phosh`),
`pkg-config --modversion gtk4 libadwaita-1 pipewire-0.3 chromaprint`.

## Phase 2 — build + install

- `cd song-finder && ./packaging/install.sh`
  (release build; binary -> ~/.local/bin; GSettings schema compiled into
  ~/.local/share; .desktop + autostart installed).
- First build on-device: expect ~10-25 min (big dep tree, 8 cores, 6 GB
  RAM is sufficient). This is also the **first aarch64 compile** of the
  crate — any arch-specific breakage surfaces here.
- Record: build time, any warnings/errors, final binary size.

## Phase 3 — keys + first run

- Register an AcoustID **application key**
  (https://acoustid.org/new-application) and **user key**
  (https://acoustid.org/api-key — REQUIRED for lookups since 2027-01-01).
- Set them: `gsettings set org.songfinder.SongFinder app-key "…"` /
  `… user-key "…"` (or the in-app Settings window).
- Run from a terminal to see logs: `song-finder` (default log filter
  already includes `song_finder=debug`; `RUST_LOG=debug` for more).
- Verify: window renders (libadwaita), schema loads (no GSettings errors),
  status label sane, empty track list.

## Phase 4 — toggle contract (the QS-tile interface)

The quick-settings tile will flip the GSettings key `listening`; that
contract is testable today without the plugin:

- In-app switch on/off -> engine starts/stops (log lines; capture stream
  up/down).
- `gsettings set org.songfinder.SongFinder listening true/false` from a
  second shell while the app runs -> same effect (this is exactly what the
  Phosh plugin will do).
- Toggle while app is closed -> state persists, applies at next start.

## Phase 5 — recognition pipeline

- Play music near the phone (a known track, e.g. from a streaming app or
  a local file). Expect, in order: gate TrackStart (log) -> fingerprint
  computed -> pending queue -> lookup sent (needs network + keys) ->
  song appears in the list (title/artist/album/time/score) + now-playing
  notification updates.
- **Song change**: play two tracks back-to-back with a silence gap; the
  second should be identified via onset detection.
- **Mid-track join**: start listening while a song is already mid-playback
  (no silence gap). Expected: NO match (AcoustID only matches from track
  start — research/acoustid-api.md). Confirm it fails gracefully (no
  crash, no infinite retry storm; dedup cooldown should prevent lookup
  spam).
- **Dedup**: replay the same track within the cooldown window
  (default 6 h) -> second sighting skipped (log), no duplicate list entry.
- **Offline**: airplane mode -> identifications queue in `pending`;
  re-enable network -> queue drains, matches arrive.
- **Score tuning**: mic captures score lower than clean rips; if matches
  miss, lower `min-score` (default 0.8) via the Settings window or
  `gsettings set org.songfinder.SongFinder min-score 0.6`.

## Phase 6 — hardware behavior (open questions)

- **Mic kill switch**: flip the hardware privacy switch while listening.
  Expected: sustained-silence detection -> MicSilence warning (status
  label + notification). Verify what the FLX actually delivers (digital
  silence vs. device vanishing) and that the app surfaces it instead of
  silently "listening".
- **Battery**: leave the toggle on ~1 h (screen off, music occasionally).
  Record drain. Reference architecture claims < 1 %/day for the always-on
  gate; the gate here runs on application cores (no DSP path on this
  kernel) — measure and, if too high, tune gate-sensitivity / spectrum
  cadence.
- **RAM**: `ps -o rss= -p $(pidof song-finder)` — target < 150 MB.
- **Notifications on Phosh**: confirm the now-playing notification
  replaces (not stacks) — close-then-resend semantics; if Phosh stacks
  them, switch to notification-id reuse (notify-rust `id()`).

## Phase 7 — quick-settings plugin (final integration)

The tile template in `packaging/phosh-plugin/` has never been built (no
Phosh in the dev sandbox). On-device:

1. `pkg-config --exists phosh-plugins` — if yes, out-of-tree route
   (meson.build as-is, adjust install dir/triplet).
2. If no: in-tree/forked route per `packaging/phosh-plugin/README.md`.
3. Finalize the registration macro (marked TODO in the template) against
   the device's Phosh version; rebuild; log out/in; the tile should appear
   in quick settings and flip the same `listening` key tested in Phase 4.

## Results log

(append dated entries as phases complete)
