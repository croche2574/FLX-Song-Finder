/* Song Finder — Phosh quick-settings plugin.
 *
 * Puts a "Song Finder" toggle tile in the quick-settings panel. The tile
 * flips the app's GSettings key org.songfinder.SongFinder "listening";
 * the app watches that key and starts/stops its recognition engine. The
 * tile's active state mirrors the key, so it reflects reality no matter
 * which side changed it (in-app switch, this tile, or another process).
 *
 * Long-press (or right-click) on the tile launches the Song Finder app
 * (via the long-pressed signal + GAppInfo), per the PhoshQuickSetting
 * convention.
 *
 * Structure modeled on Phosh's plugins/simple-custom-quick-setting sample
 * (droidian/phosh), verified against the libphosh-0.45 headers on FuriOS.
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

#pragma once

#include <gtk/gtk.h>

#include "quick-setting.h"

G_BEGIN_DECLS

#define PHOSH_TYPE_SONG_FINDER_QUICK_SETTING (phosh_song_finder_quick_setting_get_type ())
G_DECLARE_FINAL_TYPE (PhoshSongFinderQuickSetting,
                      phosh_song_finder_quick_setting,
                      PHOSH, SONG_FINDER_QUICK_SETTING, PhoshQuickSetting)

G_END_DECLS