//! Windowed Game Mode idle/screensaver inhibitor via `org.freedesktop.ScreenSaver` (`zbus`).

use tracing::{debug, info};
use zbus::Connection;

const SCREENSAVER_SERVICE: &str = "org.freedesktop.ScreenSaver";
const SCREENSAVER_PATH: &str = "/org/freedesktop/ScreenSaver";
const SCREENSAVER_IFACE: &str = "org.freedesktop.ScreenSaver";
const INHIBITOR_APP_NAME: &str = "aetherd";

/// Active D-Bus inhibitor cookie held while a windowed game is alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InhibitorCookie(u32);

impl InhibitorCookie {
    /// Returns the underlying D-Bus inhibitor cookie identifier.
    #[must_use]
    pub const fn raw(self) -> u32 {
        self.0
    }
}

/// Acquires a screensaver/suspend inhibitor via session D-Bus (`org.freedesktop.ScreenSaver`).
/// Returns `None` gracefully when running headless without a session bus.
pub async fn acquire_screensaver_inhibitor(reason: &str) -> Option<InhibitorCookie> {
    let connection = Connection::session().await.ok()?;
    let reply = connection
        .call_method(
            Some(SCREENSAVER_SERVICE),
            SCREENSAVER_PATH,
            Some(SCREENSAVER_IFACE),
            "Inhibit",
            &(INHIBITOR_APP_NAME, reason),
        )
        .await
        .ok()?;

    let cookie: u32 = reply.body().deserialize().ok()?;
    info!(
        cookie,
        reason, "acquired windowed-game screensaver inhibitor"
    );
    Some(InhibitorCookie(cookie))
}

/// Releases a previously acquired screensaver inhibitor cookie.
pub async fn release_screensaver_inhibitor(cookie: InhibitorCookie) {
    let Ok(connection) = Connection::session().await else {
        return;
    };

    if let Err(err) = connection
        .call_method(
            Some(SCREENSAVER_SERVICE),
            SCREENSAVER_PATH,
            Some(SCREENSAVER_IFACE),
            "UnInhibit",
            &(cookie.raw(),),
        )
        .await
    {
        debug!(error = %err, cookie = cookie.raw(), "failed to release screensaver inhibitor");
    }
}
