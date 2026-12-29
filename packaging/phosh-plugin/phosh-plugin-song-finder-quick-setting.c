/* Song Finder — Phosh quick-settings plugin: module entry.
 *
 * GModule entry points Phosh's plugin loader calls. Mirrors the verified
 * FuriOS plugin pattern (libphosh-plugin-microphone-privacy-quick-setting):
 *   - g_io_module_load  -> implement the quick-setting-widget extension
 *                          point with our PhoshQuickSetting subclass.
 *   - g_io_phosh_plugin_<name>_query -> the extension points we provide
 *                          (the loader looks this symbol up by plugin id).
 *
 * PLUGIN_NAME is provided by the build (-DPLUGIN_NAME=\"...\").
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

#include "song-finder-quick-setting.h"
#include "phosh-plugin.h"

#include <gio/gio.h>
#include <gtk/gtk.h>

char **g_io_phosh_plugin_song_finder_quick_setting_query (void);

void
g_io_module_load (GIOModule *module)
{
  g_type_module_use (G_TYPE_MODULE (module));

  g_io_extension_point_implement (PHOSH_PLUGIN_EXTENSION_POINT_QUICK_SETTING_WIDGET,
                                  PHOSH_TYPE_SONG_FINDER_QUICK_SETTING,
                                  PLUGIN_NAME,
                                  10);
}

void
g_io_module_unload (GIOModule *module)
{
}

char **
g_io_phosh_plugin_song_finder_quick_setting_query (void)
{
  char *extension_points[] = { PHOSH_PLUGIN_EXTENSION_POINT_QUICK_SETTING_WIDGET,
                                NULL };

  return g_strdupv (extension_points);
}