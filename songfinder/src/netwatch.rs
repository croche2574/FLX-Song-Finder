//! Connectivity watching via gio::NetworkMonitor (already in the GTK dep
//! tree — no extra D-Bus scaffolding).
//!
//! Must be called on the main thread (gio objects attach to the calling
//! thread's main context). The lookup worker reads the shared flag; only
//! `Full` connectivity counts as online (captive portals / limited
//! connectivity would just burn rate-limit budget on doomed lookups).

use gtk4::gio;
use gtk4::gio::prelude::*; // NetworkMonitorExt (connectivity)
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub fn watch(online: Arc<AtomicBool>) {
    // gio 0.22: NetworkMonitor::default() (never NULL at the C level).
    let monitor = gio::NetworkMonitor::default();
    // The Arc moves INTO the closure so the notify handler is 'static.
    let update = move |m: &gio::NetworkMonitor| {
        online.store(
            m.connectivity() == gio::NetworkConnectivity::Full,
            Ordering::Relaxed,
        );
    };
    update(&monitor);
    monitor.connect_notify_local(Some("connectivity"), move |m, _| update(m));
}
