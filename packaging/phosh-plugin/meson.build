# Song Finder quick-settings plugin — TEMPLATE build wiring.
#
# STATUS: assumptions marked TODO; finalize against the Phosh build on the
# target device. Two integration routes (packaging/phosh-plugin/README.md):
#
# 1. OUT-OF-TREE (if `pkg-config --exists phosh-plugins` succeeds on-device):
#    this meson.build builds the plugin module against the installed Phosh
#    headers. Verify the dependency names + install dir against how the
#    installed Phosh loads plugins (check `phosh-plugins.pc` and the Phosh
#    plugin dir, e.g. /usr/lib/<triplet>/phosh/plugins/).
#
# 2. IN-TREE / FORKED: copy this directory into Phosh's plugins/ and add
#    'song-finder-quick-setting' to quick_setting_plugins in Phosh's
#    top-level meson.build; Phosh's build system then handles everything
#    (this file becomes irrelevant — use the sample's meson.build shape).

project('song-finder-quick-setting', 'c',
  version: '0.1.0',
  default_options: ['c_std=c11', 'warning_level=2'])

# TODO(on-device): confirm these dependency names against the device.
phosh_plugins_dep = dependency('phosh-plugins', required: false)
gtk_dep = dependency('gtk+-3.0')          # Phosh quick-settings UI is GTK3
gio_dep = dependency('gio-2.0')

if not phosh_plugins_dep.found()
  # Out-of-tree route needs phosh-plugins.pc (provides phosh-plugin.h).
  # If it is missing on the device, use route 2 (in-tree/forked) instead.
  warning('phosh-plugins not found — out-of-tree build will fail; use the in-tree route')
endif

# Compiled GResources (qs.ui).
qs_resources = custom_target('qs-resources',
  input: ['qs.ui', 'phosh-plugin-song-finder-quick-setting.gresources.xml'],
  output: ['phosh-plugin-song-finder-quick-setting.gresources.c'],
  command: ['glib-compile-resources',
            '@INPUT1@',
            '--target', '@OUTPUT@',
            '--generate-source'])

# TODO(on-device): module vs shared library + install dir — match how the
# installed Phosh loads quick-setting plugins (GModule).
shared_library('song-finder-quick-setting',
  'phosh-plugin-song-finder-quick-setting.c',
  'song-finder-quick-setting.c',
  qs_resources,
  dependencies: [phosh_plugins_dep, gtk_dep, gio_dep],
  install: true,
  install_dir: '/usr/lib/phosh/plugins')  # TODO: verify triplet path on-device
