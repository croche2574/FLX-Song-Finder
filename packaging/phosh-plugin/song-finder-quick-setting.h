/* Song Finder quick-settings plugin — TEMPLATE (see .c for status). */

#pragma once

#include <phosh/phosh-status-icon.h>
#include <phosh/phosh-quick-setting.h>

G_BEGIN_DECLS

#define SONG_FINDER_TYPE_QUICK_SETTING (song_finder_quick_setting_get_type ())

G_DECLARE_FINAL_TYPE (PhoshSongFinderQuickSetting,
                      song_finder_quick_setting,
                      PHOSH, SONG_FINDER_QUICK_SETTING,
                      PhoshStatusIcon)

G_END_DECLS
