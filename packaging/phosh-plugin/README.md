# Song Finder — Phosh quick-settings plugin (TEMPLATE)

A Phosh **quick-settings plugin** that puts a "Song Finder" toggle tile in
the phone's quick-settings panel (the Wi-Fi/Bluetooth box). The tile flips
the app's GSettings key `org.songfinder.SongFinder.listening`; the app
watches that key and starts/stops its engine. The tile's active state
mirrors the key, so it reflects reality no matter which side changed it
(in-app switch, this tile, or another process).

**STATUS: TEMPLATE, not build-verified.** It is modeled on Phosh's
documented sample plugin structure
(https://phosh.mobi/posts/custom-plugins-dev/, accessed 2026-12-28), but
the exact `phosh-plugin.h` macros and meson wiring depend on the Phosh
version shipped by FuriOS. Finalize on-device (see "Integration" below)
against `plugins/simple-custom-quick-setting` in the Phosh source you
build against.

## The integration contract (this part IS settled)

- GSettings schema: `org.songfinder.SongFinder`
  (source: `../../songfinder/data/org.songfinder.SongFinder.gschema.xml`)
- Key: `listening` (boolean). Toggle = set it to the opposite of the
  tile's current active state.
- The app installs/compiles this schema (packaging/install.sh); the plugin
  only reads/writes it.

## Files

| File | Role |
|---|---|
| `song-finder-quick-setting.h` / `.c` | The tile: `PhoshQuickSetting` implementation; click toggles the GSettings key; state mirrored by a 2 s poll (robust across glib versions; swap for the `changed` signal once verified on-device) |
| `phosh-plugin-song-finder-quick-setting.c` | Module entry / plugin registration — TODO markers where phosh-version-specific macros go |
| `qs.ui` | The tile UI (GTK3 builder; keep to Phosh's quick-setting structure) |
| `phosh-plugin-song-finder-quick-setting.gresources.xml` | Resources (qs.ui, icon) |
| `song-finder-quick-setting.desktop.in.in` | Plugin metadata; `Types=quick-setting;` |
| `meson.build` | Build wiring — assumptions marked; finalize against the device's Phosh build |

## Integration (on-device, two options)

Phosh documents both (phosh.mobi post above):

1. **Out-of-tree** (preferred if it works on FuriOS): build against
   `pkg-config --cflags --libs phosh-plugins` without cloning Phosh.
   Verify on-device: `pkg-config --exists phosh-plugins`.
2. **In-tree / forked**: copy this directory into Phosh's `plugins/`,
   rename per the sample, and add `'song-finder-quick-setting'` to the
   `quick_setting_plugins` list in Phosh's top-level `meson.build`;
   rebuild Phosh.

Enable the plugin (both options):

```
gsettings set sm.puri.phosh.plugins quick-settings "['song-finder-quick-setting']"
```

Standalone test harness (no full Phosh session needed):

```
G_MESSAGES_DEBUG=phosh-plugin-song-finder-quick-setting \
  _build/tools/run_tool _build/tools/custom-quick-settings song-finder-quick-setting
```

## Open on-device questions (tracked in research/README.md)

- Phosh version on FuriOS; does `pkg-config phosh-plugins` exist there?
- Exact plugin registration macros in that Phosh version's `phosh-plugin.h`.
- Whether the quick-settings tile wants a `PhoshStatusIcon` info text
  (the sample does) or only the switch structure.
