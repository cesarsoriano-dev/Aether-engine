use tracing::{debug, info};
use zbus::Connection;

const SCREENSAVER_SERVICE: &str = "org.freedesktop.ScreenSaver";
const SCREENSAVER_PATH: &str = "/org/freedesktop/ScreenSaver";
const SCREENSAVER_IFACE: &str = "org.freedesktop.ScreenSaver";
const INHIBITOR_APP_NAME: &str = "aetherd";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InhibitorCookie(u32);

impl InhibitorCookie {
    #[must_use]
    pub const fn raw(self) -> u32 {
        self.0
    }
}

pub async fn acquire_screensaver_inhibitor(reason: &str) -> Option<InhibitorCookie> {
    if crate::display_backend::detect_display_backend_from_env()
        == Some(crate::display_backend::DisplayBackendKind::X11)
    {
        let backend = crate::display_backend::build_display_backend(
            crate::display_backend::DisplayBackendKind::X11,
        );
        let plan = backend
            .plan_idle_inhibitor(&crate::display_backend::InhibitorAction::Acquire {
                reason: reason.to_owned(),
            })
            .ok()?;
        crate::display_backend::execute_command_plan(
            &plan,
            crate::display_backend::DISPLAY_COMMAND_TIMEOUT,
        )
        .await
        .ok()?;
        info!(reason, "acquired X11 xset idle inhibitor");
        return Some(InhibitorCookie(0));
    }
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

pub async fn release_screensaver_inhibitor(cookie: InhibitorCookie) {
    if cookie.raw() == 0
        && crate::display_backend::detect_display_backend_from_env()
            == Some(crate::display_backend::DisplayBackendKind::X11)
    {
        let backend = crate::display_backend::build_display_backend(
            crate::display_backend::DisplayBackendKind::X11,
        );
        if let Ok(plan) =
            backend.plan_idle_inhibitor(&crate::display_backend::InhibitorAction::Release)
            && let Err(err) = crate::display_backend::execute_command_plan(
                &plan,
                crate::display_backend::DISPLAY_COMMAND_TIMEOUT,
            )
            .await
        {
            debug!(error = %err, "failed to release X11 xset idle inhibitor");
        }
        return;
    }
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
