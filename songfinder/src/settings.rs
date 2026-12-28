//! GSettings wrapper — the single source of truth for app configuration
//! and the toggle contract with the Phosh quick-settings plugin.
//!
//! Schema: data/org.songfinder.SongFinder.gschema.xml (install + compile
//! with glib-compile-schemas; for dev runs set GSETTINGS_SCHEMA_DIR).

use gtk4::gio;
use gtk4::gio::prelude::*; // SettingsExt accessors (boolean/string/...) + SettingsExtManual (bind)

pub const SCHEMA_ID: &str = "org.songfinder.SongFinder";

/// Open the app's settings. Panics if the schema is not installed/compiled —
/// that is a packaging error that must be loud (see packaging/install.sh).
pub fn load() -> gio::Settings {
    gio::Settings::new(SCHEMA_ID)
}

pub fn listening(s: &gio::Settings) -> bool {
    s.boolean("listening")
}

pub fn set_listening(s: &gio::Settings, on: bool) {
    s.set_boolean("listening", on).expect("write listening");
}

pub fn app_key(s: &gio::Settings) -> String {
    s.string("app-key").to_string()
}

pub fn user_key(s: &gio::Settings) -> String {
    s.string("user-key").to_string()
}

pub fn gate_sensitivity(s: &gio::Settings) -> f64 {
    s.double("gate-sensitivity")
}

pub fn min_score(s: &gio::Settings) -> f64 {
    s.double("min-score")
}

pub fn dedup_cooldown_secs(s: &gio::Settings) -> i64 {
    s.int("dedup-cooldown-secs") as i64
}

pub fn ring_secs(s: &gio::Settings) -> u32 {
    s.int("ring-secs") as u32
}
