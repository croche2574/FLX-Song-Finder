/* Song Finder — Phosh quick-settings plugin (core).
 *
 * A quick-settings tile that toggles Song Finder's `listening` GSettings
 * key (the same key the in-app switch and the recognition engine use). The
 * tile's active state mirrors the key (polled every 700 ms), so it stays in
 * sync no matter which side changed it (in-app switch, this tile, another
 * process). Long-press (or right-click) on the tile launches the app.
 *
 * Structure modeled on Phosh's plugins/simple-custom-quick-setting sample
 * (droidian/phosh), verified against the libphosh-0.45 headers on FuriOS.
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

#include "song-finder-quick-setting.h"

#include "quick-setting.h"
#include "status-icon.h"

#include <gio/gio.h>
#include <gio/gdesktopappinfo.h>

#define SONG_FINDER_SCHEMA        "org.songfinder.SongFinder"
#define SONG_FINDER_LISTENING_KEY "listening"
#define SONG_FINDER_DESKTOP_ID    "org.songfinder.SongFinder"
#define SONG_FINDER_ICON          "applications-multimedia-symbolic"
#define POLL_INTERVAL_MS          700

struct _PhoshSongFinderQuickSetting {
  PhoshQuickSetting parent_instance;

  PhoshStatusIcon *info;
  GSettings       *settings;
  guint            poll_source;
  gboolean         last_listening;
  gboolean         have_last;
};

G_DEFINE_TYPE (PhoshSongFinderQuickSetting, phosh_song_finder_quick_setting,
               PHOSH_TYPE_QUICK_SETTING)

/* Push the current GSettings value into the tile. Only touch Phosh when the
 * value actually changed, so the periodic poll doesn't redraw needlessly.
 * Guards against a NULL settings (schema missing) so a misconfigured system
 * can never crash the Phosh shell. */
static void
update_tile (PhoshSongFinderQuickSetting *self)
{
  gboolean listening;

  if (self->settings == NULL)
    return;

  listening = g_settings_get_boolean (self->settings, SONG_FINDER_LISTENING_KEY);

  if (self->have_last && self->last_listening == listening)
    return;
  self->last_listening = listening;
  self->have_last = TRUE;

  phosh_quick_setting_set_active (PHOSH_QUICK_SETTING (self), listening);
  phosh_status_icon_set_info (self->info,
      listening ? "Song Finder: listening" : "Song Finder: off");
}

static void
on_clicked (PhoshSongFinderQuickSetting *self)
{
  gboolean listening;

  if (self->settings == NULL)
    return;

  listening = g_settings_get_boolean (self->settings, SONG_FINDER_LISTENING_KEY);
  g_settings_set_boolean (self->settings, SONG_FINDER_LISTENING_KEY, !listening);
  update_tile (self);  /* immediate visual feedback */
}

/* Long-press (or right-click) -> launch the Song Finder app. Connected
 * programmatically (NOT via the UI template) so a binding hiccup here can
 * never stop the tile itself from loading. Needs no tile instance: the app
 * is launched by its desktop id.
 *
 * Lookup: g_desktop_app_info_new() searches ONLY the system XDG_DATA_DIRS
 * (/usr/share/applications), so it returns NULL for a per-user install in
 * ~/.local/share/applications (XDG_DATA_HOME) — exactly where
 * packaging/install.sh puts the entry. That made every long-press bail with
 * "no .desktop" (seen in the Phosh journal). Resolve the .desktop file
 * explicitly instead: user dir first, then the system dir. */
static void
on_long_pressed (gpointer user_data)
{
  GAppInfo *app_info = NULL;
  GError *error = NULL;
  g_autofree char *user_path =
      g_build_filename (g_get_user_data_dir (), "applications",
                        SONG_FINDER_DESKTOP_ID ".desktop", NULL);
  g_autofree char *system_path =
      g_build_filename ("/usr/share/applications",
                        SONG_FINDER_DESKTOP_ID ".desktop", NULL);

  (void)user_data;

  if (g_file_test (user_path, G_FILE_TEST_EXISTS))
    app_info = (GAppInfo *) g_desktop_app_info_new_from_filename (user_path);
  if (app_info == NULL && g_file_test (system_path, G_FILE_TEST_EXISTS))
    app_info = (GAppInfo *) g_desktop_app_info_new_from_filename (system_path);

  if (app_info == NULL) {
    g_warning ("song-finder plugin: no .desktop for %s", SONG_FINDER_DESKTOP_ID);
    return;
  }

  if (!g_app_info_launch (app_info, NULL, NULL, &error)) {
    g_warning ("song-finder plugin: launch failed: %s", error->message);
    g_clear_error (&error);
  }
  g_object_unref (app_info);
}

/* Periodic mirror of the GSettings key (catches changes made elsewhere: the
 * in-app switch, other processes). Polling rather than the "changed" signal
 * keeps this robust across glib versions and avoids signal-marshalling
 * pitfalls. */
static gboolean
poll_settings (gpointer user_data)
{
  update_tile (PHOSH_SONG_FINDER_QUICK_SETTING (user_data));
  return G_SOURCE_CONTINUE;
}

static void
phosh_song_finder_quick_setting_dispose (GObject *object)
{
  PhoshSongFinderQuickSetting *self = PHOSH_SONG_FINDER_QUICK_SETTING (object);

  if (self->poll_source != 0) {
    g_source_remove (self->poll_source);
    self->poll_source = 0;
  }
  g_clear_object (&self->settings);

  G_OBJECT_CLASS (phosh_song_finder_quick_setting_parent_class)->dispose (object);
}

static void
phosh_song_finder_quick_setting_class_init (PhoshSongFinderQuickSettingClass *klass)
{
  GObjectClass   *object_class = G_OBJECT_CLASS (klass);
  GtkWidgetClass *widget_class = GTK_WIDGET_CLASS (klass);

  object_class->dispose = phosh_song_finder_quick_setting_dispose;

  gtk_widget_class_set_template_from_resource (widget_class,
      "/org/songfinder/phosh-plugin/qs.ui");

  gtk_widget_class_bind_template_child (widget_class, PhoshSongFinderQuickSetting, info);
  gtk_widget_class_bind_template_callback (widget_class, on_clicked);
}

static void
phosh_song_finder_quick_setting_init (PhoshSongFinderQuickSetting *self)
{
  gtk_widget_init_template (GTK_WIDGET (self));

  phosh_status_icon_set_icon_name (self->info, SONG_FINDER_ICON);

  g_signal_connect (self, "long-pressed", G_CALLBACK (on_long_pressed), NULL);

  self->settings = g_settings_new (SONG_FINDER_SCHEMA);
  update_tile (self);
  self->poll_source = g_timeout_add (POLL_INTERVAL_MS, poll_settings, self);
}