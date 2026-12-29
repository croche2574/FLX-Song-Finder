#!/usr/bin/env bash
# Build the Song Finder .deb (app + Phosh quick-settings plugin) ON THE PHONE.
#
# Run on the FuriOS device (needs the arm64 toolchain, the source tree, and
# dpkg-deb). Produces packaging/deb/song-finder_<version>_<arch>.deb.
#
#   Usage:  bash packaging/deb/build-deb.sh
#           VERSION=1.1.0 bash packaging/deb/build-deb.sh   # optional override
#
# Install (on the phone):
#   sudo apt install ./packaging/deb/song-finder_1.0.0_arm64.deb
#   (or: sudo dpkg -i ./packaging/deb/song-finder_1.0.0_arm64.deb)
# Then log out / in so Phosh loads the quick-settings tile.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"   # packaging/deb
repo="$(cd "$here/../.." && pwd)"                       # repo root
app_dir="$repo/songfinder"
plugin_dir="$repo/packaging/phosh-plugin"

VERSION="${VERSION:-1.0.0}"
ARCH="$(dpkg --print-architecture)"                    # arm64 on the phone
PLUGIN_SO="libphosh-plugin-song-finder-quick-setting.so"
PLUGIN_ID="song-finder-quick-setting"
MULTIARCH="aarch64-linux-gnu"                          # matches the .plugin Plugin= path
OUT="$here/song-finder_${VERSION}_${ARCH}.deb"

# ---- 1. Build the app (release) --------------------------------------------
echo "==> Building app (cargo build --release)…"
( cd "$app_dir" && cargo build --release )

# ---- 2. Build the quick-settings plugin ------------------------------------
echo "==> Building quick-settings plugin…"
( cd "$plugin_dir" && bash build.sh >/dev/null )
[ -f "$plugin_dir/$PLUGIN_SO" ] || { echo "plugin .so missing after build" >&2; exit 1; }

# ---- 3. Assemble the staging tree ------------------------------------------
STAGE="$(mktemp -d)"
PKG="$STAGE/song-finder"
trap 'rm -rf "$STAGE"' EXIT

mkdir -p "$PKG/DEBIAN"
mkdir -p "$PKG/usr/bin"
mkdir -p "$PKG/usr/share/glib-2.0/schemas"
mkdir -p "$PKG/usr/share/applications"
mkdir -p "$PKG/usr/share/dbus-1/services"
mkdir -p "$PKG/usr/share/icons/hicolor/scalable/apps"
mkdir -p "$PKG/etc/xdg/autostart"
mkdir -p "$PKG/usr/lib/$MULTIARCH/phosh/plugins"

# app binary
install -Dm755 "$app_dir/target/release/song-finder" "$PKG/usr/bin/song-finder"
# GSettings schema (XML; compiled system-wide in postinst)
install -Dm644 "$app_dir/data/org.songfinder.SongFinder.gschema.xml" \
    "$PKG/usr/share/glib-2.0/schemas/org.songfinder.SongFinder.gschema.xml"
# app icon
install -Dm644 "$app_dir/data/org.songfinder.SongFinder.svg" \
    "$PKG/usr/share/icons/hicolor/scalable/apps/org.songfinder.SongFinder.svg"
# drawer desktop entry — absolute Exec
sed "s|^Exec=song-finder$|Exec=/usr/bin/song-finder|" \
    "$app_dir/data/org.songfinder.SongFinder.desktop" \
    > "$PKG/usr/share/applications/org.songfinder.SongFinder.desktop"
# D-Bus activation service — absolute Exec. With DBusActivatable=true in the
# .desktop, launches route Activate to the running instance (single instance)
# instead of exec'ing a duplicate that would linger.
sed "s|^Exec=song-finder$|Exec=/usr/bin/song-finder|" \
    "$app_dir/data/org.songfinder.SongFinder.service" \
    > "$PKG/usr/share/dbus-1/services/org.songfinder.SongFinder.service"
# system-wide headless autostart. Strip DBusActivatable: autostart must exec
# directly with SONGFINDER_BACKGROUND=1 (headless) and never route through
# D-Bus activation — the .service Exec has no SONGFINDER_BACKGROUND, so an
# activated autostart would pop a window at login.
sed -e "s|^Exec=song-finder$|Exec=env SONGFINDER_BACKGROUND=1 /usr/bin/song-finder|" \
    -e "/^DBusActivatable=true$/d" \
    "$app_dir/data/org.songfinder.SongFinder.desktop" \
    > "$PKG/etc/xdg/autostart/org.songfinder.SongFinder.desktop"
# quick-settings plugin
install -Dm755 "$plugin_dir/$PLUGIN_SO" \
    "$PKG/usr/lib/$MULTIARCH/phosh/plugins/$PLUGIN_SO"
install -Dm644 "$plugin_dir/$PLUGIN_ID.plugin" \
    "$PKG/usr/lib/$MULTIARCH/phosh/plugins/$PLUGIN_ID.plugin"

# ---- 4. DEBIAN metadata ----------------------------------------------------
sed "s/^Version: .*/Version: $VERSION/; s/^Architecture: .*/Architecture: $ARCH/" \
    "$here/DEBIAN/control" > "$PKG/DEBIAN/control"
install -m755 "$here/DEBIAN/postinst" "$PKG/DEBIAN/postinst"
install -m755 "$here/DEBIAN/postrm"   "$PKG/DEBIAN/postrm"

# ---- 5. Build the .deb (root-owned files) ----------------------------------
echo "==> Building $OUT …"
dpkg-deb --build --root-owner-group "$PKG" "$OUT"

# ---- 6. Dependency sanity check (informational) ----------------------------
echo
echo "==> Direct library dependencies (check against control Depends):"
if command -v objdump >/dev/null 2>&1; then
    objdump -p "$PKG/usr/bin/song-finder" 2>/dev/null | awk '/NEEDED/{print "  app:    " $2}'
    objdump -p "$PKG/usr/lib/$MULTIARCH/phosh/plugins/$PLUGIN_SO" 2>/dev/null | awk '/NEEDED/{print "  plugin: " $2}'
else
    echo "  (objdump not available — skipped)"
fi

echo
echo "==> Done: $OUT"
echo "    Install:  sudo apt install ./packaging/deb/$(basename "$OUT")"
echo "    Then log out / in so Phosh loads the quick-settings tile."