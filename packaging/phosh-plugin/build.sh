#!/usr/bin/env bash
# Build the Song Finder Phosh quick-settings plugin OUT-OF-TREE (no meson,
# no Phosh source clone). Produces libphosh-plugin-song-finder-quick-setting.so
# in this directory.
#
# Deps (FuriOS/Debian): libphosh-0.45-dev, phosh-plugins (pkg-config),
# libgtk-3-dev (gtk+-3.0), glib-compile-resources, cc. All present once
# libphosh-0.45-dev is installed.
#
# Install (needs sudo): see the echo at the end, or packaging/phosh-plugin/README.md.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

PLUGIN_ID="song-finder-quick-setting"
SO="libphosh-plugin-${PLUGIN_ID}.so"
RES_C="phosh-plugin-song-finder-resources.c"

# 1. Embed qs.ui as a GResource, compiled to a C source file.
glib-compile-resources \
    --target="${RES_C}" \
    --generate-source \
    "phosh-plugin-${PLUGIN_ID}.gresources.xml"

# 2. Compile + link the plugin as a GModule-loadable shared library.
#    phosh-plugins  -> phosh-plugin.h (extension-point defines)
#    libphosh-0.45  -> PhoshQuickSetting / PhoshStatusIcon API
#    gtk+-3.0/gio-2.0 -> the rest (Phosh plugins are GTK3, not GTK4)
cc -shared -fPIC \
    $(pkg-config --cflags libphosh-0.45 phosh-plugins gtk+-3.0 gio-2.0) \
    "-DPLUGIN_NAME=\"${PLUGIN_ID}\"" \
    song-finder-quick-setting.c \
    "phosh-plugin-${PLUGIN_ID}.c" \
    "${RES_C}" \
    $(pkg-config --libs libphosh-0.45 gtk+-3.0 gio-2.0) \
    -o "${SO}"

echo "Built ${SO}"
echo
echo "Install (sudo):"
echo "  sudo install -Dm755 ${SO} /usr/lib/aarch64-linux-gnu/phosh/plugins/${SO}"
echo "  sudo install -Dm644 ${PLUGIN_ID}.plugin /usr/lib/aarch64-linux-gnu/phosh/plugins/${PLUGIN_ID}.plugin"
echo "  sudo gio-querymodules /usr/lib/aarch64-linux-gnu/phosh/plugins"
echo
echo "Then enable + reload (as your user):"
echo "  gsettings set sm.puri.phosh.plugins quick-settings \"\$(gsettings get sm.puri.phosh.plugins quick-settings | sed 's/]/, '\"${PLUGIN_ID}\"']/')\""
echo "  # then log out / in (or restart Phosh) to load the plugin"