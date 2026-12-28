/* Song Finder quick-settings plugin — TEMPLATE.
 *
 * MODELED ON: Phosh's documented sample plugin structure
 * (plugins/simple-custom-quick-setting, phosh.mobi/posts/custom-plugins-dev/,
 * accessed 2026-12-28). NOT build-verified: the phosh-plugin.h macros and
 * interface details must be finalized against the Phosh version shipped by
 * FuriOS (see README.md in this directory).
 *
 * Behavior: a quick-settings tile that toggles the GSettings key
 * org.songfinder.SongFinder "listening". The tile's active state mirrors
 * the key (polled every 2 s — robust across glib versions; swap for the
 * GSettings "changed" signal once its signature is verified on-device).
 */

#include "song-finder-quick-setting.h"

#include <gio/gio.h>

struct _PhoshSongFinderQuickSetting {
  PhoshStatusIcon parent_instance;
  GSettings *settings;
};

G_DEFINE_TYPE_WITH_CODE (PhoshSongFinderQuickSetting,
                         song_finder_quick_setting,
                         PHOSH_TYPE_STATUS_ICON,
                         G_IMPLEMENT_INTERFACE (PHOSH_TYPE_QUICK_SETTING,
                                                song_finder_quick_setting_quick_setting_iface_init))

#define SONG_FINDER_SCHEMA "org.songfinder.SongFinder"
#define SONG_FINDER_KEY "listening"

/* Mirror the GSettings key into the tile's active state + icon. */
static gboolean
refresh_state (gpointer user_data)
{
  PhoshSongFinderQuickSetting *self = PHOSH_SONG_FINDER_QUICK_SETTING (user_data);
  gboolean listening =
      g_settings_get_boolean (self->settings, SONG_FINDER_KEY);

  phosh_quick_setting_set_active (PHOSH_QUICK_SETTING (self), listening);
  phosh_status_icon_set_icon_name (PHOSH_STATUS_ICON (self),
                                   listening ? "audio-x-generic-symbolic"
                                             : "audio-x-generic-symbolic");
  phosh_status_icon_set_info (PHOSH_STATUS_ICON (self),
                              listening ? "Song Finder: listening"
                                        : "Song Finder: off");
  return G_SOURCE_CONTINUE;
}

static void
song_finder_quick_setting_clicked (PhoshQuickSetting *quick_setting)
{
  PhoshSongFinderQuickSetting *self =
      PHOSH_SONG_FINDER_QUICK_SETTING (quick_setting);
  gboolean active =
      phosh_quick_setting_get_active (PHOSH_QUICK_SETTING (self));

  /* Flip the key — the app watches it and starts/stops its engine.
   * set_active below keeps the tile in sync immediately; the 2 s poll
   * reconciles anything else (in-app switch, other processes). */
  g_settings_set_boolean (self->settings, SONG_FINDER_KEY, !active);
  phosh_quick_setting_set_active (PHOSH_QUICK_SETTING (self), !active);
}

static void
song_finder_quick_setting_quick_setting_iface_init (PhoshQuickSettingIface *iface)
{
  iface->clicked = song_finder_quick_setting_clicked;
}

static void
song_finder_quick_setting_constructed (GObject *object)
{
  PhoshSongFinderQuickSetting *self = PHOSH_SONG_FINDER_QUICK_SETTING (object);

  G_OBJECT_CLASS (song_finder_quick_setting_parent_class)->constructed (object);

  self->settings = g_settings_new (SONG_FINDER_SCHEMA);
  g_timeout_add_seconds (2, refresh_state, self);
  refresh_state (self);
}

static void
song_finder_quick_setting_dispose (GObject *object)
{
  PhoshSongFinderQuickSetting *self = PHOSH_SONG_FINDER_QUICK_SETTING (object);

  g_clear_object (&self->settings);

  G_OBJECT_CLASS (song_finder_quick_setting_parent_class)->dispose (object);
}

static void
song_finder_quick_setting_class_init (PhoshSongFinderQuickSettingClass *klass)
{
  GObjectClass *object_class = G_OBJECT_CLASS (klass);
  object_class->constructed = song_finder_quick_setting_constructed;
  object_class->dispose = song_finder_quick_setting_dispose;

  phosh_status_icon_set_icon_name (PHOSH_STATUS_ICON (klass),
                                   "audio-x-generic-symbolic");
}

static void
song_finder_quick_setting_init (PhoshSongFinderQuickSetting *self)
{
}
