//! Now-playing notification (libnotify via notify-rust).
//!
//! One persistent notification while the toggle is on; each identification
//! CLOSES the previous one and sends a new one with the updated body —
//! portable replacement semantics, because Phosh/gnome-shell do not
//! guarantee same-id replacement (research/phosh-integration.md).
//! Fallback if libnotify misbehaves on FuriOS: AdwApplicationNotification
//! (remove + re-add).

use notify_rust::Notification;

pub struct Notifier {
    // notify-rust's Linux handle type (xdg::NotificationHandle) lives in a
    // private module and cannot be named; close(self) consumes it, so hold
    // it behind an FnOnce closure.
    dismiss_fn: Option<Box<dyn FnOnce()>>,
}

impl Notifier {
    pub fn new() -> Self {
        Notifier { dismiss_fn: None }
    }

    /// Update (or create) the now-playing notification.
    pub fn update_now_playing(&mut self, body: &str) {
        self.dismiss();
        let mut n = Notification::new();
        n.summary("Song Finder")
            .body(body)
            .icon("audio-x-generic");
        match n.show() {
            Ok(h) => self.dismiss_fn = Some(Box::new(move || h.close())),
            Err(e) => log::warn!("notification failed: {e}"),
        }
    }

    /// One-off warning notification (e.g. mic kill switch).
    pub fn warn(&mut self, body: &str) {
        let mut n = Notification::new();
        n.summary("Song Finder")
            .body(body)
            .icon("dialog-warning-symbolic");
        if let Err(e) = n.show() {
            log::warn!("warning notification failed: {e}");
        }
    }

    pub fn dismiss(&mut self) {
        if let Some(f) = self.dismiss_fn.take() {
            f();
        }
    }
}

impl Drop for Notifier {
    fn drop(&mut self) {
        self.dismiss();
    }
}
