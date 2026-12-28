#!/usr/bin/env bash
# Song Finder — per-user (dev) install for Phosh/FuriOS.
#
# Installs: the binary, the GSettings schema (compiled), the .desktop file
# (app drawer), and an autostart entry so the app is running (and watching
# the `listening` toggle) after boot.
#
# System-wide install (sudo, /usr/...): same steps with root paths; a .deb
# packaging (postinst: glib-compile-schemas) is the release-grade option —
# tracked as future work.
#
# Build deps (Debian/FuriOS): rustc+cargo, libgtk-4-dev, libadwaita-1-dev,
# libpipewire-0.3-dev, libchromaprint-dev, (cc/cargo handle the rest;
# SQLite is crate-bundled). Runtime deps: libchromaprint1 (Debian).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && cd .. && pwd)"
app_dir="$here/songfinder"

echo "==> Building (release)…"
cd "$app_dir"
cargo build --release

echo "==> Installing binary…"
install -Dm755 target/release/song-finder "$HOME/.local/bin/song-finder"

echo "==> Installing + compiling GSettings schema…"
schema_dir="$HOME/.local/share/glib-2.0/schemas"
# NB: explicit target filename. `install -D` with a trailing-slash directory
# destination fails with ENOTDIR ("cannot create regular file …: Not a
# directory") — found on the FLX1 during first on-device install.
install -Dm644 "$app_dir/data/org.songfinder.SongFinder.gschema.xml" \
    "$schema_dir/org.songfinder.SongFinder.gschema.xml"
glib-compile-schemas "$schema_dir"

echo "==> Installing desktop entry + autostart…"
install -Dm644 "$app_dir/data/org.songfinder.SongFinder.desktop" \
    "$HOME/.local/share/applications/org.songfinder.SongFinder.desktop"
mkdir -p "$HOME/.config/autostart"
install -Dm644 "$app_dir/data/org.songfinder.SongFinder.desktop" \
    "$HOME/.config/autostart/org.songfinder.SongFinder.desktop"

echo "==> Done."
echo "    Run now:        song-finder"
echo "    Quick-settings: see packaging/phosh-plugin/README.md (template —"
echo "                    finalize against the device's Phosh version)"
echo "    First run:      set the AcoustID app + user keys in Settings"
echo "                    (user key REQUIRED for lookups since 2027-01-01)."
