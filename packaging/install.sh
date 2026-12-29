#!/usr/bin/env bash
# Song Finder — per-user (dev) install for Phosh/FuriOS.
#
# Installs: the binary, the GSettings schema (compiled), the app icon, the
# .desktop file (app drawer) and an autostart entry so the app is running
# (and watching the `listening` toggle) after boot.
#
# System-wide install (sudo, /usr/...): same steps with root paths; a .deb
# packaging (postinst: glib-compile-schemas) is the release-grade option —
# tracked as future work.
#
# Build deps (Debian/FuriOS): rustc+cargo (>=1.92), libgtk-4-dev,
# libadwaita-1-dev. (cc/cargo handle the rest; SQLite is crate-bundled;
# audio capture shells out to `parec`, recognition is AudD over HTTPS — no
# native audio/fingerprint libs.) Runtime deps: libgtk-4-0, libadwaita-1-0,
# pulseaudio-utils (parec). See songfinder/Cargo.toml.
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

echo "==> Installing app icon…"
icon_dir="$HOME/.local/share/icons/hicolor/scalable/apps"
install -Dm644 "$app_dir/data/org.songfinder.SongFinder.svg" \
    "$icon_dir/org.songfinder.SongFinder.svg"
# Nudge the icon cache so the drawer picks the new icon up without a relog
# (harmless if it declines to cache the user hicolor dir).
gtk-update-icon-cache -f "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true

echo "==> Installing desktop entry + autostart…"
# Rewrite Exec to an ABSOLUTE path: the app drawer's launcher does not
# guarantee ~/.local/bin is on its PATH, so a bare `Exec=song-finder` can
# silently fail to launch.
desktop_src="$app_dir/data/org.songfinder.SongFinder.desktop"
app_exec="$HOME/.local/bin/song-finder"
desktop_tmp="$(mktemp)"

# App-drawer entry: a plain launch shows the window.
sed "s|^Exec=song-finder$|Exec=$app_exec|" \
    "$desktop_src" > "$desktop_tmp"
install -Dm644 "$desktop_tmp" \
    "$HOME/.local/share/applications/org.songfinder.SongFinder.desktop"

# Autostart entry: launch HEADLESS (SONGFINDER_BACKGROUND=1) so login
# starts the recognition service + now-playing notification without
# popping a window. The window appears on demand (drawer icon, QS-tile
# long-press, notification activation) — those activate the running
# instance, which then presents the window.
mkdir -p "$HOME/.config/autostart"
# Strip DBusActivatable (autostart execs directly, headless — never via
# D-Bus activation, whose .service Exec lacks SONGFINDER_BACKGROUND).
sed -e "s|^Exec=song-finder$|Exec=env SONGFINDER_BACKGROUND=1 $app_exec|" \
    -e "/^DBusActivatable=true$/d" \
    "$desktop_src" > "$desktop_tmp"
install -Dm644 "$desktop_tmp" \
    "$HOME/.config/autostart/org.songfinder.SongFinder.desktop"

# D-Bus activation service (~/.local/share/dbus-1/services): with
# DBusActivatable=true in the .desktop, drawer / QS / notification launches
# route Activate to the running instance instead of exec'ing a duplicate
# that would linger. Exec is rewritten to the per-user binary path.
mkdir -p "$HOME/.local/share/dbus-1/services"
sed "s|^Exec=song-finder$|Exec=$app_exec|" \
    "$app_dir/data/org.songfinder.SongFinder.service" \
    > "$HOME/.local/share/dbus-1/services/org.songfinder.SongFinder.service"

rm -f "$desktop_tmp"

echo "==> Done."
echo "    Open it:        find \"Song Finder\" in the app drawer, or run: song-finder"
echo "    Quick-settings: see packaging/phosh-plugin/README.md"
echo "    First run:      set your AudD API token in Settings -> AudD"
echo "                    (free tier at dashboard.audd.io, 300 requests)."