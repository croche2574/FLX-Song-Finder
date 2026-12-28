# Phosh integration — quick-settings toggle, notifications, packaging

Research date: 2026-12-28. Primary sources cited inline. Device
context: `device-target.md`.

## The quick-settings toggle: Phosh's plugin system

Phosh has an official, documented plugin system for extending the
quick-settings panel (the Wi-Fi/Bluetooth toggle box) and the
lock screen — no fork of Phosh internals required:

- Source: "Build Your Own Quick-Setting or Lock-Screen Widget",
  https://phosh.mobi/posts/custom-plugins-dev/ (accessed 2026-12-28).
- Quick-setting plugins appear in the quick-settings box; they toggle
  an action (the canonical example: caffeine mode).
- Plugins are loaded via GModule — "technically you can write it in
  any language as long as you can compile to a form loadable by
  GModule", but the in-tree plugins and the API are C/GTK3.
- **Out-of-tree development is supported**: `phosh-plugin.h` is
  locatable via `pkg-config --cflags --libs phosh-plugins` without
  cloning the Phosh repo.
- In-tree reference: `plugins/simple-custom-quick-setting` in the
  Phosh repo (meson.build, `*.desktop.in.in` with `Types=
  quick-setting;`, `qs.ui` GTK builder UI, gresources XML, and a
  `.c`/`.h` pair implementing the `PhoshQuickSetting` interface —
  `phosh_quick_setting_get_active/set_active`, an `on_clicked`
  handler, and a `PhoshStatusIcon` for icon/info text).
- Enabling a plugin: `gsettings set sm.puri.phosh.plugins
  quick-settings "['<plugin-name>']"`; standalone testing is possible
  with Phosh's `tools/custom-quick-settings` harness.
- Plugins can expose preferences that show up in Phosh Mobile
  Settings (unified config portal).

**Design decision for Song Finder**: ship a small C quick-setting
plugin (`song-finder-quick-setting`, template in
`packaging/phosh-plugin/`) whose tile toggles the app's GSettings
key `listening`. The tile's active state mirrors the key (read at
init + watched), so the toggle reflects reality no matter which side
changed it (plugin tile, in-app switch, or another process).

Why GSettings as the contract instead of a D-Bus method call:

- It is the same mechanism Phosh itself uses to enable plugins, and
  both sides (C plugin, Rust app via `gio::Settings`, already in the
  GTK dep tree) speak it natively — no D-Bus service scaffolding, no
  async runtime, no name ownership issues.
- The setting persists: if the app is not running when the tile is
  flipped, the key is still written and the app honors it at next
  start (the app is XDG-autostarted, so this window is rare).
- A D-Bus service (`org.songfinder.Daemon` with `SetListening` +
  `NowPlaying` signals) remains a documented future option if richer
  integration is ever wanted (e.g. exposing now-playing to other
  apps); it is more moving parts for no current benefit.

**Open on-device question**: whether FuriOS's Phosh provides
`pkg-config phosh-plugins` (out-of-tree build) or whether the plugin
must be built against a Phosh fork/source tree. Verify on-device
before packaging; the template in `packaging/phosh-plugin/` is written
against the documented in-tree sample structure either way.

## The GSettings contract

Schema `org.songfinder.SongFinder` (file:
`songfinder/data/org.songfinder.SongFinder.gschema.xml`):

| Key | Type | Default | Meaning |
|---|---|---|---|
| `listening` | b | false | THE toggle — quick-settings plugin and in-app switch both drive it; engine starts/stops on change |
| `app-key` | s | '' | AcoustID application key (shipped default can be overridden) |
| `user-key` | s | '' | AcoustID end-user key (required for lookups from 2027-01-01 — see `acoustid-api.md`) |
| `gate-sensitivity` | d | 0.5 | gate trigger threshold (0..1) |
| `min-score` | d | 0.8 | minimum AcoustID match score to record |
| `dedup-cooldown-secs` | i | 21600 | skip lookups for a fingerprint seen within this window |
| `capture-source` | s | 'mic' | 'mic' now; 'playback' reserved for the optional PipeWire sink-monitor mode |
| `ring-secs` | i | 45 | RAM ring length (retention bound — see `detection-strategies.md`) |

## Notifications (the now-playing notification)

Requirement: while the toggle is on, create and keep updated a
notification listing the currently recognized song.

- Implementation: libnotify via the `notify-rust` crate, one stable
  notification id (`song-finder-now-playing`), `persistent` hint.
- Update policy: on each identification → close the previous
  notification and send a new one with the same id ("♪ Artist —
  Title"); while listening with nothing identified → "Listening for
  music…"; on toggle-off → close it. ( gnome-shell/phosh replacement
  semantics for same-id notifications are not guaranteed by the
  freedesktop spec — close-then-send is the portable approach;
  verify on-device.)
- Fallback if libnotify misbehaves on FuriOS:
  `AdwApplicationNotification` (remove + re-add; libadwaita is
  already a dependency).
- The notification carries NO audio-derived data beyond the resolved
  metadata (title/artist), consistent with the retention policy.

## App lifecycle and packaging on FuriOS

- Single GTK4/libadwaita process: UI (window with the listening
  switch, current-song card, identified-tracks list, settings) +
  engine threads (capture, gate, fingerprint, network queue, store,
  notifier). Target idle RSS < 150 MB (`device-target.md`).
- **Autostart**: XDG autostart `.desktop`
  (`$XDG_CONFIG_HOME/autostart/org.songfinder.SongFinder.desktop`) so
  the app is running (and watching `listening`) after boot.
  `AdwApplication` also makes the app D-Bus activatable for free
  (org.freedesktop.Application), so the quick-settings plugin could
  activate it on demand if ever needed.
- **Install layout** (FuriOS ≈ Debian trixie userland):
  - binary: `/usr/bin/song-finder` (or `~/.local/bin` for a
    per-user install);
  - GSettings schema: `/usr/share/glib-2.0/schemas/` +
    `glib-compile-schemas` (postinst);
  - `.desktop` + icon: `/usr/share/applications/`,
    `/usr/share/icons/hicolor/`;
  - quick-settings plugin: Phosh's plugin dir
    (`/usr/lib/*/phosh/plugins/` or the documented location for the
    installed Phosh version — verify on-device);
  - autostart entry: `/etc/xdg/autostart/` (system) or
    `~/.config/autostart/` (per-user).
- **Build**: `cargo build --release` on-device, or cross-compile
  `aarch64-unknown-linux-gnu` from the dev sandbox. Native deps:
  GTK4, libadwaita-1, PipeWire (libpipewire-0.3), libchromaprint
  (or the statically built copy via `chromaprint-sys-next`), SQLite
  (crate-bundled amalgamation — no system dep).
- **Mic kill switch**: when the hardware switch cuts the mic, capture
  yields digital silence (or no device). The engine detects sustained
  all-zero frames and surfaces a warning (notification + UI status)
  instead of silently "listening". Exact behavior per FLX model is an
  on-device verification item.

## Privacy notes worth stating in the app

- Audio never leaves the device as audio: only Chromaprint
  fingerprints (a few KB, not reconstructible into listenable audio)
  are sent to AcoustID, and only when the toggle is on and
  connectivity allows.
- Nothing audio-derived is written to disk (RAM ring only, ≤ ring
  length); persisted data is metadata + fingerprint hashes.
- The AcoustID service is non-commercial-use only
  (`acoustid-api.md`); a public release should email info@acoustid.org
  per their guideline.
