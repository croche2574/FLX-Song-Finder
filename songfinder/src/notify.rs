//! Now-playing notification (libnotify via notify-rust).
//!
//! ONE persistent notification while the toggle is on. Each new
//! identification UPDATES it in place: notify_rust's `NotificationHandle::
//! update()` re-posts the (mutated) notification under the same D-Bus id,
//! which the notification server replaces — the same behaviour as the
//! media/audio-control notification.
//!
//! We keep the handle rather than sending a fresh notification each time:
//! a fresh `show()` gets a NEW server-assigned id, so the old banners were
//! never replaced and piled up. Holding the handle lets us `update()` (in
//! place) and `close()` (on dismiss / app exit).

use notify_rust::{Notification, NotificationHandle};

pub struct Notifier {
    // The shown now-playing notification. Held so it can be updated in
    // place (and closed on dismiss) instead of stacking new banners.
    handle: Option<NotificationHandle>,
}

impl Notifier {
    pub fn new() -> Self {
        Notifier { handle: None }
    }

    /// Update (or create) the now-playing notification, in place.
    ///
    /// `text` goes in the SUMMARY (the title position), not the body: with
    /// lock-screen privacy on, Phosh shows the app name + summary and hides
    /// the body, so the summary is the only place the song name can appear
    /// while the phone is locked. The app name is set to "Song Finder" so
    /// the top line reads cleanly too.
    pub fn update_now_playing(&mut self, text: &str) {
        // Already showing: mutate the summary and re-post under the same id
        // (the server replaces the old one — no pile-up). DerefMut gives
        // access to the inner Notification's builder methods.
        if let Some(h) = self.handle.as_mut() {
            h.summary(text);
            if let Err(e) = h.update() {
                log::warn!("notification update failed: {e}");
            }
            return;
        }
        // First time: show it and keep the handle for future updates.
        let mut n = Notification::new();
        n.appname("Song Finder")
            .summary(text)
            .icon("audio-x-generic");
        match n.show() {
            Ok(h) => self.handle = Some(h),
            Err(e) => log::warn!("notification failed: {e}"),
        }
    }

    /// One-off warning notification (e.g. mic kill switch). These are
    /// deliberate one-shots, distinct from the persistent now-playing card.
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
        if let Some(h) = self.handle.take() {
            h.close();
        }
    }
}

impl Drop for Notifier {
    fn drop(&mut self) {
        self.dismiss();
    }
}