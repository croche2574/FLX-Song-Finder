//! UI — GTK4 + libadwaita, Phosh-native.
//!
//! One window: the listening switch (bound to the GSettings key the
//! quick-settings plugin also drives), a status/current-song card, the
//! identified-tracks list (newest first, with time/date per entry), and
//! an in-window settings page (AcoustID keys + detection tuning) reached
//! via the header gear. Settings live in the SAME window (Stack
//! navigation) — a separate PreferencesWindow zombie-state'd on Phosh
//! ("shown after it has been destroyed", uncloseable via the switcher).
//!
//! Threading: the glib channel receiver is attached to the main context;
//! engine threads emit EngineEvent through the sender. All UI mutation and
//! notification handling happen on the main thread.

use crate::engine::{self, EngineCmd, EngineEvent, EngineParams, EventSink, LookupConfig};
use crate::{notify::Notifier, settings, store};
use libadwaita::prelude::*;
use gtk4::gio;
use gtk4::gio::prelude::ApplicationExtManual; // for .hold()
use gtk4::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc, Mutex};

pub fn run(online: Arc<AtomicBool>) {
    let application = libadwaita::Application::builder()
        .application_id("org.songfinder.SongFinder")
        .build();

    // Background service: HOLD the application so it keeps running
    // (recognition engine + now-playing notification) after the window is
    // closed. The guard releases the hold on drop, so it must outlive
    // run() — binding it to a local keeps it alive for the whole session.
    let _hold = application.hold();

    // The window + engine are built ONCE (on the first activate) and then
    // shown/hidden. The window handle is cached here so later activates
    // can re-present it instead of rebuilding (which would restart the
    // engine). Rc<RefCell> because GTK windows are !Send and the activate
    // closure runs on the main thread (connect_activate has no Send bound).
    let window: Rc<RefCell<Option<libadwaita::ApplicationWindow>>> =
        Rc::new(RefCell::new(None));

    // Background mode: the autostart entry sets SONGFINDER_BACKGROUND=1,
    // so at login the app starts headless (engine + notification only, no
    // window). On-demand launches (drawer icon, QS-tile long-press,
    // notification activation) do NOT set it, so they present the window.
    // Only the FIRST activate honours this; later ones always show.
    let bg_pending = Cell::new(std::env::var_os("SONGFINDER_BACKGROUND").is_some());

    // Notifier created up front so the glass-theme restart path can
    // dismiss the now-playing card before exiting; build_ui shares it.
    let notifier = Arc::new(Mutex::new(Notifier::new()));

    // FuriOS glass theme: GTK4 reads ~/.config/gtk-4.0/gtk.css once at
    // startup, so a glass toggle would not reach a running instance. Watch
    // the glass GSettings keys and restart into the new theme. No-op off
    // FuriOS (the io.furios.phosh.shell schema is absent there). Set up
    // BEFORE the activate closure below moves window/notifier — the watcher
    // holds independent Rc/Arc clones of the same objects.
    //
    // The returned GSettings handle MUST be kept alive for the whole
    // session: it is the object emitting the "changed" signals that drive
    // the restart. run() blocks forever below, so this binding keeps it
    // (and its signal connection) alive for the life of the app — letting
    // it drop would silently kill the watcher.
    let _glass_keepalive = spawn_glass_theme_watcher(notifier.clone());

    application.connect_activate(move |app| {
        // Build the engine + UI exactly once. (Bind the check first so the
        // temporary borrow is released before build_ui borrows mutably.)
        let needs_build = window.borrow().is_none();
        if needs_build {
            build_ui(app, online.clone(), window.clone(), notifier.clone());
        }
        // Present the window — unless this is the background autostart or
        // a headless glass-restart successor (both set SONGFINDER_BACKGROUND,
        // so the first activate stays windowless). Cell::get/set take &self
        // (interior mutability), so the closure stays an Fn; Cell::take
        // would need &mut and force FnMut.
        let was_background = bg_pending.get();
        bg_pending.set(false);
        if !was_background {
            // Clone the handle out first so no RefCell borrow is held
            // across present().
            let cached = window.borrow().clone();
            if let Some(win) = cached {
                win.present();
            }
        }
    });

    application.run();
}

/// Watch the FuriOS "glass" theme settings and restart the app when they
/// change, so the freshly written ~/.config/gtk-4.0/gtk.css is picked up.
///
/// Phosh rewrites that user CSS on every glass change, but GTK4 loads it
/// exactly once at startup (the file's own header says "changes appear the
/// next time an application is launched"). Without this, a running
/// instance would keep the old theme until a manual restart / reboot.
///
/// No-op off FuriOS (where the io.furios.phosh.shell schema is absent),
/// so the app simply does not auto-restart there.
fn spawn_glass_theme_watcher(notifier: Arc<Mutex<Notifier>>) -> Option<gio::Settings> {
    // Guard: only FuriOS ships this schema. Constructing Settings without
    // it would yield an invalid object, so check availability first.
    let Some(source) = gio::SettingsSchemaSource::default() else {
        return None;
    };
    if source.lookup("io.furios.phosh.shell", true).is_none() {
        return None;
    }

    let glass = gio::Settings::new("io.furios.phosh.shell");

    // Debounce: the glass appearance keys can change in quick succession
    // (and Phosh rewrites gtk.css asynchronously after each). Record the
    // deadline of the last relevant change; a 400 ms poll fires the
    // restart once things settle AND Phosh has had time to write the CSS.
    let restart_at = Rc::new(Cell::new(0u128));
    glass.connect_changed(None, {
        let restart_at = restart_at.clone();
        move |_s: &gio::Settings, key: &str| {
            // Only keys that feed the generated app stylesheet matter;
            // ignore wallpaper / app-list / lock-screen keys so unrelated
            // shell tweaks do not bounce the app.
            let relevant = key.starts_with("glass-") || key == "accent-color-custom";
            if relevant {
                log::debug!("glass theme watcher: '{key}' changed — restart scheduled");
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                restart_at.set(now + 1200);
            }
        }
    });

    glib::timeout_add_local(std::time::Duration::from_millis(400), move || {
        let at = restart_at.get();
        if at > 0 {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            if now >= at {
                restart_for_theme(&notifier);
            }
        }
        glib::ControlFlow::Continue
    });

    log::info!("glass theme watcher: active (watching io.furios.phosh.shell)");
    // Hand the Settings handle back so the caller keeps it alive for the
    // whole session (see run()). Dropping it here would tear down the
    // "changed" connection above before it ever fired.
    Some(glass)
}

/// Restart into the (newly written) glass theme: dismiss the now-playing
/// card, spawn a detached successor that waits for this process to release
/// the single-instance bus name, then exit. The successor inherits the
/// environment and re-reads ~/.config/gtk-4.0/gtk.css at its own startup.
fn restart_for_theme(notifier: &Arc<Mutex<Notifier>>) {
    // Dismiss the persistent notification so the successor does not leave a
    // duplicate banner behind. dismiss() blocks until the D-Bus removal is
    // sent, so it completes before we exit.
    notifier.lock().expect("notifier").dismiss();

    let Ok(exe) = std::env::current_exe() else {
        log::error!("glass-theme restart: cannot resolve own executable");
        return;
    };

    // Successor: new session (setsid) so it survives this process's exit,
    // waits for this process to release the single-instance bus name, then
    // execs in place of the shell (headless — see below). The wait is
    // CAPPED: `kill -0` keeps succeeding
    // while a zombie of this pid lingers (unreaped by its parent), so we
    // give up after ~3 s and proceed anyway — by then this process is
    // certainly dead (a zombie holds no bus name), so the successor can
    // safely claim it. The trailing `sleep 0.5` gives the D-Bus daemon a
    // moment to release the bus name after this process exits; without it
    // the successor could briefly register as a "remote" instance and exit,
    // leaving no app running.
    let script = format!(
        "for i in $(seq 1 30); do kill -0 {} 2>/dev/null || break; sleep 0.1; done; sleep 0.5; exec {}",
        std::process::id(),
        shell_escape(&exe.to_string_lossy()),
    );
    let mut cmd = std::process::Command::new("sh");
    cmd.arg("-c").arg(&script);
    // Always restart headless. The Phosh shell foregrounds the app whenever
    // its window gets mapped, so re-showing the window here would yank the
    // foreground away from whatever the user is doing. The window is simply
    // recreated (freshly themed) and appears when the user next opens the
    // app. SONGFINDER_BACKGROUND gates the successor's first activate.
    cmd.env("SONGFINDER_BACKGROUND", "1");
    // Detach into a new session so the successor is not killed if this
    // process is a session/group leader or its terminal goes away.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: pre_exec runs the closure in the forked child between
        // fork() and exec(); setsid(2) is async-signal-safe and exactly
        // what we want there (new session => survives this process exit).
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    match cmd.spawn() {
        Ok(_) => {
            log::info!("glass theme changed — restarting into the new theme");
            // Exit now; the successor takes over a moment later.
            std::process::exit(0);
        }
        Err(e) => {
            log::error!("glass-theme restart: failed to spawn successor: {e}");
        }
    }
}

/// Minimal POSIX shell single-quote escaping (for the exe path).
fn shell_escape(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Unix seconds -> RFC 3339 UTC timestamp (for the JSON export). Falls
/// back to the raw number if the timestamp is out of range.
fn iso_ts(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| d.to_rfc3339())
        .unwrap_or_else(|| ts.to_string())
}

/// Where the JSON export is written: ~/Downloads (created if missing),
/// falling back to $HOME. XDG_DOWNLOAD_DIR is usually resolved via the
/// user-dirs database rather than the environment, so it is only a hint.
fn export_dir() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("XDG_DOWNLOAD_DIR") {
        let dir = std::path::PathBuf::from(dir);
        if dir.is_dir() {
            return dir;
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let downloads = std::path::PathBuf::from(&home).join("Downloads");
        if downloads.is_dir() || std::fs::create_dir_all(&downloads).is_ok() {
            return downloads;
        }
        return std::path::PathBuf::from(home);
    }
    std::path::PathBuf::from(".")
}

fn build_ui(
    app: &libadwaita::Application,
    online: Arc<AtomicBool>,
    window_cell: Rc<RefCell<Option<libadwaita::ApplicationWindow>>>,
    notifier: Arc<Mutex<Notifier>>,
) {
    let settings = settings::load();
    let store = store::Store::open(store::default_path()).expect("open store");

    // ---- engine plumbing -------------------------------------------------
    // glib 0.22 has no channel type; engine threads post to a std channel
    // and the main loop drains it on a 150 ms timeout (see below).
    let (event_tx, event_rx) = mpsc::channel::<EngineEvent>();
    let (cmd_tx, cmd_rx) = mpsc::channel::<EngineCmd>();

    let sink = EventSink::new(Arc::new(move |ev: EngineEvent| {
        let _ = event_tx.send(ev);
    }));

    let params = Arc::new(Mutex::new(EngineParams {
        gate_sensitivity: settings::gate_sensitivity(&settings),
        ring_secs: settings::ring_secs(&settings),
    }));
    let lookup_cfg = Arc::new(Mutex::new(LookupConfig::from_settings(&settings)));

    // The now-playing notifier is passed in (created in run() so the
    // glass-theme restart path can dismiss it before exiting). Shared
    // behind Arc<Mutex> so the closures below stay Fn.

    // RAM channel carrying WAV clips from the analysis loop to the lookup
    // worker. Audio travels in memory only — it is never written to disk.
    let (audd_tx, audd_rx) = mpsc::channel::<Vec<u8>>();

    // Adaptive change-query back-off, shared between the analysis loop
    // (throttles change-triggered captures) and the lookup worker (adjusts
    // it from recognition results: new song → reset, repeat → back off).
    let backoff = Arc::new(engine::ChangeBackoff::new());
    {
        // Supervisor: owns the capture/analysis pipeline lifetime.
        let sink = sink.clone();
        let params = params.clone();
        let backoff = backoff.clone();
        std::thread::spawn(move || {
            engine::spawn_supervisor(cmd_rx, sink, params, audd_tx, backoff)
        });
    }
    // Lookup worker: lives for the app's whole lifetime, identifies clips
    // via AudD when online.
    engine::spawn_lookup_worker(online, sink.clone(), lookup_cfg.clone(), audd_rx, backoff);

    // React to ANY change of the settings (in-app switch, quick-settings
    // plugin tile, or another process): restart/stop the engine and refresh
    // the worker config. gio 0.22: connect_changed(detail, |settings, key|).
    settings.connect_changed(None, {
        let cmd_tx = cmd_tx.clone();
        let params = params.clone();
        let lookup_cfg = lookup_cfg.clone();
        let notifier = notifier.clone();
        move |s: &gio::Settings, key: &str| {
            let listening = s.boolean("listening");
            // Refresh the shared snapshots on every change. (The lookup
            // worker re-reads its config per attempt, so token/cooldown edits
            // apply live; gate params are snapshotted at pipeline start — see
            // the restart below.)
            {
                let mut p = params.lock().expect("params lock");
                p.gate_sensitivity = s.double("gate-sensitivity");
                p.ring_secs = s.int("ring-secs") as u32;
            }
            {
                let mut c = lookup_cfg.lock().expect("lookup cfg lock");
                c.audd_token = s.string("audd-token").to_string();
                c.dedup_cooldown_secs = s.int("dedup-cooldown-secs") as i64;
            }
            match key {
                // Master toggle: start/stop the engine and show (or dismiss)
                // the now-playing notification. GSettings 'changed' only fires
                // on an actual value change, so this key means it flipped.
                "listening" => {
                    let _ = cmd_tx.send(EngineCmd::Listen(listening));
                    let mut n = notifier.lock().expect("notifier");
                    if listening {
                        n.update_now_playing("Listening for music…", "");
                    } else {
                        n.dismiss();
                    }
                }
                // gate-sensitivity / ring-secs are only read when the pipeline
                // starts, so restart it to apply an edit immediately while
                // listening (a brief capture blip; these are rare tuning
                // actions). Without this the sliders do nothing until the
                // next listening toggle.
                "gate-sensitivity" | "ring-secs" => {
                    if listening {
                        let _ = cmd_tx.send(EngineCmd::Listen(false));
                        let _ = cmd_tx.send(EngineCmd::Listen(true));
                    }
                }
                // audd-token / dedup-cooldown-secs: the config refresh above
                // is sufficient (the worker reads them per attempt).
                _ => {}
            }
        }
    });

    // ---- window ----------------------------------------------------------
    let window = libadwaita::ApplicationWindow::builder()
        .application(app)
        .title("Song Finder")
        .default_width(420)
        .default_height(720)
        .build();

    let toolbar = libadwaita::ToolbarView::new();
    let header = libadwaita::HeaderBar::new();
    let settings_btn = gtk4::Button::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Settings")
        .build();
    header.pack_end(&settings_btn);
    toolbar.add_top_bar(&header);

    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    root.set_margin_top(18);
    root.set_margin_bottom(12);
    root.set_margin_start(18);
    root.set_margin_end(18);

    // Listening toggle row — bound to the same GSettings key the
    // quick-settings plugin flips (two-way bind).
    let toggle_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    let toggle_label = gtk4::Label::new(Some("Listen for music"));
    toggle_label.set_halign(gtk4::Align::Start);
    toggle_label.set_hexpand(true);
    let switch = gtk4::Switch::new();
    // gio 0.22: bind(key, object, property) -> BindingBuilder -> build().
    settings.bind("listening", &switch, "active").build();
    toggle_row.append(&toggle_label);
    toggle_row.append(&switch);

    // Status / current-song card.
    let status_label = gtk4::Label::new(Some("Starting…"));
    status_label.set_wrap(true);
    status_label.set_justify(gtk4::Justification::Center);
    status_label.add_css_class("title-2");

    // Identified-tracks list (newest first).
    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_vexpand(true);
    let list = gtk4::ListBox::new();
    list.add_css_class("boxed-list");
    scroller.set_child(Some(&list));

    root.append(&toggle_row);
    root.append(&status_label);
    root.append(&scroller);

    // ---- export / clear actions for the identified list ----------------
    // Clones of the status label, list, notifier and window are taken
    // HERE, before the event-drain closure (further down) moves the
    // originals into itself and before `window` is cached into window_cell.
    let actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    actions.set_halign(gtk4::Align::Center);
    actions.set_margin_top(6);
    let export_btn = gtk4::Button::with_label("Export");
    let clear_btn = gtk4::Button::with_label("Clear");
    actions.append(&export_btn);
    actions.append(&clear_btn);
    root.append(&actions);

    // Export: write every identified track to a JSON file in the user's
    // Downloads folder (created if missing, $HOME fallback). The store is
    // the source of truth — open a fresh connection (WAL allows it; clicks
    // are rare). Reports the outcome in the status card + a notification.
    {
        let status = status_label.clone();
        let notifier = notifier.clone();
        export_btn.connect_clicked(move |_| {
            let store = match store::Store::open(store::default_path()) {
                Ok(s) => s,
                Err(e) => {
                    status.set_text(&format!("Export failed: {e}"));
                    return;
                }
            };
            let tracks = store.list_identified(i64::MAX);
            if tracks.is_empty() {
                status.set_text("Nothing to export — the list is empty.");
                return;
            }
            let count = tracks.len();
            let track_json: Vec<serde_json::Value> = tracks
                .into_iter()
                .map(|t| {
                    serde_json::json!({
                        "title": t.title,
                        "artist": t.artist,
                        "album": t.album,
                        "score": t.score,
                        "identified_at": iso_ts(t.ts),
                        "timestamp": t.ts,
                    })
                })
                .collect();
            let export = serde_json::json!({
                "app": "Song Finder",
                "exported_at": chrono::Utc::now().to_rfc3339(),
                "count": count,
                "tracks": track_json,
            });
            let dir = export_dir();
            // .to_string() makes the stamp owned: DelayedFormat borrows the
            // datetime, and binding it off a temporary would dangle.
            let stamp = chrono::Utc::now().format("%Y-%m-%d-%H%M%S").to_string();
            let path = dir.join(format!("song-finder-{stamp}.json"));
            let body = serde_json::to_string_pretty(&export).unwrap_or_default();
            match std::fs::write(&path, body) {
                Ok(_) => {
                    let msg = format!("Exported {count} track(s) to {}", path.display());
                    status.set_text(&msg);
                    notifier.lock().expect("notifier").notice(&msg);
                }
                Err(e) => status.set_text(&format!("Export failed: {e}")),
            }
        });
    }

    // Clear: ask first (AlertDialog), then wipe the identified table and
    // the on-screen list. Only the `identified` table is touched, so a
    // cleared song can be re-identified afterwards.
    {
        let list = list.clone();
        let status = status_label.clone();
        let window = window.clone();
        clear_btn.connect_clicked(move |_| {
            let dialog = libadwaita::AlertDialog::new(
                Some("Clear the list?"),
                Some("This permanently deletes every identified track from Song Finder. This cannot be undone."),
            );
            dialog.add_responses(&[("cancel", "Cancel"), ("clear", "Clear")]);
            // The cancellable param is Option<&impl IsA<gio::Cancellable>>;
            // a bare None is un-inferable, so pin the concrete type.
            dialog.choose(Some(&window), None::<&gio::Cancellable>, {
                let list = list.clone();
                let status = status.clone();
                move |response: glib::GString| {
                    if response.as_str() != "clear" {
                        return;
                    }
                    match store::Store::open(store::default_path()) {
                        Ok(s) => match s.clear_identified() {
                            Ok(()) => {
                                list.remove_all();
                                status.set_text("List cleared.");
                            }
                            Err(e) => status.set_text(&format!("Clear failed: {e}")),
                        },
                        Err(e) => status.set_text(&format!("Clear failed: {e}")),
                    }
                }
            });
        });
    }
    // NB: do NOT set_content(&root) here — root is parented into the Stack
    // below (add_named). Parenting it to the toolbar first breaks the
    // widget tree (gtk_widget_set_parent assertion on the phone).
    window.set_content(Some(&toolbar));

    // ---- in-window navigation (main <-> settings) -----------------------
    // A separate PreferencesWindow misbehaved on Phosh (zombie window:
    // "shown after it has been destroyed", uncloseable via the switcher).
    // In-window Stack navigation is the mobile pattern and removes the
    // second window entirely.
    let stack = gtk4::Stack::new();
    stack.add_named(&root, Some("main"));
    let settings_page = build_settings_page(&settings, &lookup_cfg, &params);
    stack.add_named(&settings_page, Some("settings"));
    toolbar.set_content(Some(&stack));

    let back_btn = gtk4::Button::builder()
        .icon_name("go-previous-symbolic")
        .tooltip_text("Back")
        .build();
    back_btn.set_visible(false);
    header.pack_start(&back_btn);

    // Gear -> settings page. (Receiver and closure-captured handles must be
    // separate clones: connect_clicked borrows its receiver while the
    // closure moves its captures.)
    {
        let stack = stack.clone();
        let back_btn = back_btn.clone();
        let gear = settings_btn.clone();
        let gear_receiver = settings_btn.clone();
        gear_receiver.connect_clicked(move |_| {
            stack.set_visible_child_name("settings");
            back_btn.set_visible(true);
            gear.set_visible(false);
        });
    }
    // Back -> main page.
    {
        let stack = stack.clone();
        let gear = settings_btn.clone();
        let back = back_btn.clone();
        let back_receiver = back_btn.clone();
        back_receiver.connect_clicked(move |_| {
            stack.set_visible_child_name("main");
            back.set_visible(false);
            gear.set_visible(true);
        });
    }

    // ---- initial state (must run BEFORE the drain closure below takes
    // ownership of the widgets) --------------------------------------------
    // list_identified returns newest-first; prepend each (oldest first) so
    // the list ends up newest-on-top.
    for t in store.list_identified(200).into_iter().rev() {
        add_track_row(&list, &t);
    }
    if settings::listening(&settings) {
        let _ = cmd_tx.send(EngineCmd::Listen(true));
        notifier
            .lock()
            .expect("notifier")
            .update_now_playing("Listening for music…", "");
    } else {
        status_label.set_text("Song Finder is off — flip the switch or the quick-settings tile.");
    }

    // ---- event handling (main thread) -----------------------------------
    // Drained on the main loop by the 150 ms timeout (glib 0.22 has no
    // channel type). The notifier sits behind Arc<Mutex> so the closure
    // stays an Fn. The `move` closure owns event_rx and mutates its own
    // copy (FnMut), so no outer `mut` binding is needed.
    // Clone for the keepalive timer below — the drain closure (next) moves
    // the original `notifier` into itself.
    let notifier_keepalive = notifier.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(150), move || {
        while let Ok(ev) = event_rx.try_recv() {
            match ev {
                EngineEvent::Status(s) => status_label.set_text(&s),
                EngineEvent::Note(s) => status_label.set_text(&s),
                EngineEvent::TrackIdentified(t) => {
                    let album = t
                        .album
                        .as_deref()
                        .map(|a| format!(" — {a}"))
                        .unwrap_or_default();
                    status_label.set_text(&format!("♪ {} — {}{}", t.title, t.artist, album));
                    // Summary = song title (the lock-screen-visible part
                    // with privacy on); body = artist/album detail (shown
                    // once the phone is unlocked).
                    notifier.lock().expect("notifier").update_now_playing(
                        &format!("Now playing: {}", t.title),
                        &format!("{}{}", t.artist, album),
                    );
                    add_track_row(&list, &t);
                }
                EngineEvent::MicSilence => {
                    status_label
                        .set_text("Microphone seems muted — check the hardware mic switch");
                    notifier
                        .lock()
                        .expect("notifier")
                        .warn("Song Finder: microphone switch appears to be OFF");
                }
            }
        }
        glib::ControlFlow::Continue
    });

    // Keepalive: while the now-playing notification is showing (listening
    // on), re-post it every 10 s so a swipe-away comes straight back —
    // effectively undismissible. keepalive() is a no-op when nothing is
    // showing (listening off), so this runs unconditionally and safely.
    // Re-posting an active notification is an in-place replace (same id);
    // a dismissed one is revived under a new id, which update() captures.
    glib::timeout_add_local(std::time::Duration::from_secs(10), move || {
        notifier_keepalive.lock().expect("notifier").keepalive();
        glib::ControlFlow::Continue
    });

    // Hide instead of destroy when the user closes the window: this is a
    // background service, so the window must survive to be re-presented on
    // the next activate (drawer icon / QS-tile long-press / notification).
    // Propagation::Stop keeps GTK from destroying it.
    window.connect_close_request(|win| {
        win.set_visible(false);
        glib::Propagation::Stop
    });

    // Cache the window for later activates. Do NOT present here — the
    // activate handler decides whether to show it (a background autostart
    // stays headless).
    *window_cell.borrow_mut() = Some(window);
}

fn add_track_row(list: &gtk4::ListBox, t: &store::IdentifiedTrack) {
    let row = gtk4::ListBoxRow::new();
    let box_ = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    box_.set_margin_top(8);
    box_.set_margin_bottom(8);
    box_.set_margin_start(12);
    box_.set_margin_end(12);

    let title = gtk4::Label::new(Some(&format!("{} — {}", t.title, t.artist)));
    title.set_halign(gtk4::Align::Start);
    title.set_wrap(true);
    title.add_css_class("heading");

    let meta = gtk4::Label::new(Some(&format_meta(t)));
    meta.set_halign(gtk4::Align::Start);
    meta.add_css_class("dim-label");
    meta.add_css_class("caption");

    box_.append(&title);
    box_.append(&meta);
    row.set_child(Some(&box_));
    list.prepend(&row); // newest on top
}

fn format_meta(t: &store::IdentifiedTrack) -> String {
    // chrono 0.4.46: DateTime::from_timestamp(secs, nsecs) -> Option<DateTime<Utc>>.
    let when = chrono::DateTime::from_timestamp(t.ts, 0)
        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| t.ts.to_string());
    // AudD returns a definitive match (no 0..1 confidence score), so there's
    // no meaningful "match %" to show — just the album (when known) + time.
    match &t.album {
        Some(a) => format!("{a} • {when}"),
        None => when,
    }
}

fn build_settings_page(
    settings: &gio::Settings,
    lookup_cfg: &Arc<Mutex<LookupConfig>>,
    params: &Arc<Mutex<EngineParams>>,
) -> gtk4::ScrolledWindow {
    let scroller = gtk4::ScrolledWindow::new();
    let box_ = gtk4::Box::new(gtk4::Orientation::Vertical, 18);
    box_.set_margin_top(18);
    box_.set_margin_bottom(18);
    box_.set_margin_start(12);
    box_.set_margin_end(12);

    // --- AudD group ---
    let audd_group = libadwaita::PreferencesGroup::new();
    audd_group.set_title("AudD");
    audd_group.set_description(Some(
        "API token from dashboard.audd.io — the first 300 requests are free \
         (no credit card); the 'test' token works for limited validation. \
         AudD identifies songs from any point in a track (mid-song works).",
    ));

    // EntryRow: no builder chain in this binding generation — set the
    // "title"/"text" properties via the generic glib property API. Use
    // connect_notify_LOCAL (no Send/Sync bound — UI-thread only), so the
    // closure may capture the settings object.
    let audd_token_row = libadwaita::EntryRow::new();
    audd_token_row.set_property("title", "API token");
    audd_token_row.set_property("text", settings::audd_token(settings).as_str());
    audd_token_row.connect_notify_local(Some("text"), {
        let settings = settings.clone();
        let lookup_cfg = lookup_cfg.clone();
        move |row: &libadwaita::EntryRow, _| {
            let t: glib::GString = row.property("text");
            let _ = settings.set_string("audd-token", t.as_str());
            lookup_cfg.lock().expect("cfg lock").audd_token = t.to_string();
        }
    });

    audd_group.add(&audd_token_row);
    box_.append(&audd_group);

    // --- Detection group ---
    let detection_group = libadwaita::PreferencesGroup::new();
    detection_group.set_title("Detection");

    // SpinRow::new(adjustment, climb_rate, digits) — 3 args (C API shape).
    let sens_adj = gtk4::Adjustment::new(
        settings::gate_sensitivity(settings),
        0.0,
        1.0,
        0.05,
        0.1,
        1.0,
    );
    let sensitivity_row = libadwaita::SpinRow::new(Some(&sens_adj), 0.1, 2);
    sensitivity_row.set_title("Gate sensitivity");
    sensitivity_row.connect_notify_local(Some("value"), {
        let settings = settings.clone();
        let params = params.clone();
        move |row: &libadwaita::SpinRow, _| {
            let v = row.value();
            let _ = settings.set_double("gate-sensitivity", v);
            params.lock().expect("params lock").gate_sensitivity = v;
        }
    });

    detection_group.add(&sensitivity_row);
    box_.append(&detection_group);

    scroller.set_child(Some(&box_));
    scroller
}
