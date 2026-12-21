import QtQuick
import "StateDiff.js" as StateDiff

QtObject {
    id: store

    property var sendCommandFn: null
    property var isConnectedFn: null
    property var requestSnapshotFn: null
    property var requestSystemDetailsFn: null

    property bool settingsHubVisible: false
    property string requestedHubSection: ""
    property bool launcherVisible: false
    property bool clipboardVisible: false
    property bool wallpaperPickerVisible: false
    property bool sessionOverlayVisible: false
    property bool widgetGalleryVisible: false
    property bool widgetEditModeActive: false
    property bool welcomeOverlayVisible: false
    property bool onboardingCompleted: true

    property bool screenshotSessionActive: false
    property int screenshotSessionId: 0
    property string screenshotImagePath: ""
    property int screenshotImageWidth: 0
    property int screenshotImageHeight: 0
    property string screenshotMode: "region_editor"

    property string activeWidgetPopoverKind: ""
    property var activeWidgetPopoverData: ({})

    property bool osdVisible: false
    property string osdKind: "volume"
    property int osdValue: 0
    property bool osdMuted: false
    property int osdRevision: 0

    function emitCommand(cmd) {
        if (store.sendCommandFn) {
            store.sendCommandFn(cmd)
        }
    }

    function isConnected() {
        return Boolean(store.isConnectedFn && store.isConnectedFn())
    }

    function triggerOsd(kind, percent) {
        StateDiff.setString(store, "osdKind", kind, "volume")
        StateDiff.setInt(store, "osdValue", percent, 0, 0, 100)
        store.osdRevision = store.osdRevision + 1
        StateDiff.setScalar(store, "osdVisible", true)
    }

    function dismissOsd() {
        StateDiff.setScalar(store, "osdVisible", false)
    }

    function openWidgetPopover(kind, data) {
        StateDiff.setDeep(store, "activeWidgetPopoverData", data || ({}))
        StateDiff.setString(store, "activeWidgetPopoverKind", kind, "")
        if (
            (store.activeWidgetPopoverKind === "system_hardware" || store.activeWidgetPopoverKind === "network_monitor")
            && store.requestSystemDetailsFn
        ) {
            store.requestSystemDetailsFn()
        }
    }

    function closeWidgetPopover() {
        StateDiff.setScalar(store, "activeWidgetPopoverKind", "")
        StateDiff.setDeep(store, "activeWidgetPopoverData", ({}))
    }

    function closeAllForLock() {
        let changed = 0
        changed += StateDiff.setScalar(store, "settingsHubVisible", false)
        changed += StateDiff.setScalar(store, "launcherVisible", false)
        changed += StateDiff.setScalar(store, "clipboardVisible", false)
        changed += StateDiff.setScalar(store, "wallpaperPickerVisible", false)
        changed += StateDiff.setScalar(store, "sessionOverlayVisible", false)
        changed += StateDiff.setScalar(store, "widgetGalleryVisible", false)
        changed += StateDiff.setScalar(store, "widgetEditModeActive", false)
        changed += StateDiff.setScalar(store, "welcomeOverlayVisible", false)
        return changed
    }

    function requestOpenWelcome() {
        if (!store.isConnected()) {
            store.welcomeOverlayVisible = true
            return
        }
        store.emitCommand({ type: "set_welcome_overlay", state: "visible" })
    }

    function requestCloseWelcome() {
        if (!store.isConnected()) {
            store.welcomeOverlayVisible = false
            return
        }
        store.emitCommand({ type: "set_welcome_overlay", state: "hidden" })
    }

    function requestCompleteOnboarding() {
        StateDiff.setScalar(store, "onboardingCompleted", true)
        StateDiff.setScalar(store, "welcomeOverlayVisible", false)
        if (store.isConnected()) {
            store.emitCommand({ type: "complete_onboarding" })
        }
    }

    function requestLockSession() {
        store.closeAllForLock()
        if (store.isConnected()) {
            store.emitCommand({ type: "lock_session" })
        }
    }

    function requestToggleSettingsHub() {
        if (!store.isConnected()) {
            store.settingsHubVisible = !store.settingsHubVisible
            return
        }
        store.emitCommand({ type: "toggle_settings_hub" })
    }

    function requestOpenSettingsSection(sectionId) {
        StateDiff.setString(store, "requestedHubSection", sectionId, "dashboard")
        if (!store.settingsHubVisible) {
            store.requestToggleSettingsHub()
        }
    }

    function requestCloseSettingsHub() {
        if (!store.settingsHubVisible) {
            return
        }
        if (!store.isConnected()) {
            store.settingsHubVisible = false
            return
        }
        store.emitCommand({ type: "toggle_settings_hub" })
    }

    function toggleLauncher() {
        if (!store.isConnected()) {
            store.launcherVisible = !store.launcherVisible
            if (store.launcherVisible) {
                store.settingsHubVisible = false
            }
            return
        }
        store.emitCommand({ type: "toggle_launcher" })
    }

    function requestCloseLauncher() {
        if (!store.launcherVisible) {
            return
        }
        if (!store.isConnected()) {
            store.launcherVisible = false
            return
        }
        store.emitCommand({ type: "toggle_launcher" })
    }

    function toggleClipboard() {
        if (!store.isConnected()) {
            store.clipboardVisible = !store.clipboardVisible
            if (store.clipboardVisible) {
                store.launcherVisible = false
                store.settingsHubVisible = false
            }
            return
        }
        store.emitCommand({ type: "toggle_clipboard" })
    }

    function requestCloseClipboard() {
        if (!store.clipboardVisible) {
            return
        }
        if (!store.isConnected()) {
            store.clipboardVisible = false
            return
        }
        store.emitCommand({ type: "toggle_clipboard" })
    }

    function toggleWallpaperPicker() {
        if (!store.isConnected()) {
            store.wallpaperPickerVisible = !store.wallpaperPickerVisible
            if (store.wallpaperPickerVisible) {
                store.launcherVisible = false
                store.settingsHubVisible = false
                store.clipboardVisible = false
            }
            return
        }
        store.emitCommand({ type: "toggle_wallpaper_picker" })
    }

    function requestCloseWallpaperPicker() {
        if (!store.wallpaperPickerVisible) {
            return
        }
        if (!store.isConnected()) {
            store.wallpaperPickerVisible = false
            return
        }
        store.emitCommand({ type: "toggle_wallpaper_picker" })
    }

    function requestToggleSessionOverlay() {
        if (!store.isConnected()) {
            store.sessionOverlayVisible = !store.sessionOverlayVisible
            if (store.sessionOverlayVisible) {
                store.settingsHubVisible = false
                store.launcherVisible = false
                store.clipboardVisible = false
                store.widgetGalleryVisible = false
                store.widgetEditModeActive = false
            }
            return
        }
        store.emitCommand({ type: "toggle_session_overlay" })
    }

    function requestCloseSessionOverlay() {
        if (!store.sessionOverlayVisible) {
            return
        }
        if (!store.isConnected()) {
            store.sessionOverlayVisible = false
            return
        }
        store.emitCommand({ type: "toggle_session_overlay" })
    }

    function requestToggleWidgetGallery() {
        if (!store.isConnected()) {
            store.widgetGalleryVisible = !store.widgetGalleryVisible
            if (store.widgetGalleryVisible) {
                store.settingsHubVisible = false
                store.launcherVisible = false
                store.clipboardVisible = false
                store.widgetEditModeActive = false
            }
            return
        }
        store.emitCommand({ type: "toggle_widget_gallery" })
    }

    function requestCloseWidgetGallery() {
        if (!store.widgetGalleryVisible) {
            return
        }
        if (!store.isConnected()) {
            store.widgetGalleryVisible = false
            return
        }
        store.emitCommand({ type: "toggle_widget_gallery" })
    }

    function requestSetWidgetEditMode(active) {
        const nextActive = Boolean(active)
        if (!store.isConnected()) {
            store.widgetEditModeActive = nextActive
            if (nextActive) {
                store.settingsHubVisible = false
                store.launcherVisible = false
                store.clipboardVisible = false
                store.widgetGalleryVisible = false
            }
            return
        }
        store.emitCommand({
            type: "set_widget_edit_mode",
            state: nextActive ? "active" : "inactive"
        })
    }

    function requestStartScreenshot(mode) {
        const safeMode = String(mode) === "full_screen_preview"
            ? "full_screen_preview"
            : "region_editor"
        store.emitCommand({ type: "start_screenshot_session", mode: safeMode })
    }

    function switchScreenshotToRegionEditor() {
        StateDiff.setScalar(store, "screenshotMode", "region_editor")
    }

    function requestCommitScreenshot(sessionId, crop, annotations, action) {
        store.emitCommand({
            type: "commit_screenshot",
            session_id: Number(sessionId || store.screenshotSessionId),
            crop: crop,
            annotations: Array.isArray(annotations) ? annotations : [],
            action: String(action || "save_and_copy")
        })
    }

    function requestCancelScreenshot(sessionId) {
        const sid = Number(sessionId || store.screenshotSessionId)
        StateDiff.setScalar(store, "screenshotSessionActive", false)
        StateDiff.setScalar(store, "screenshotImagePath", "")
        store.emitCommand({ type: "cancel_screenshot", session_id: sid })
    }

    function hydrate(state) {
        let changed = 0
        if (state.settings_hub) {
            changed += StateDiff.setBool(store, "settingsHubVisible", state.settings_hub === "visible")
        }
        if (state.launcher) {
            changed += StateDiff.setBool(store, "launcherVisible", state.launcher === "visible")
        }
        if (state.clipboard) {
            changed += StateDiff.setBool(store, "clipboardVisible", state.clipboard === "visible")
        }
        if (state.wallpaper_picker) {
            changed += StateDiff.setBool(store, "wallpaperPickerVisible", state.wallpaper_picker === "visible")
        }
        if (state.session_overlay) {
            changed += StateDiff.setBool(store, "sessionOverlayVisible", state.session_overlay === "visible")
        }
        if (state.screenshot_session && state.screenshot_session.image_path) {
            changed += StateDiff.setInt(store, "screenshotSessionId", state.screenshot_session.session_id, 0)
            changed += StateDiff.setString(store, "screenshotImagePath", state.screenshot_session.image_path, "")
            changed += StateDiff.setInt(store, "screenshotImageWidth", state.screenshot_session.image_width, 1, 1)
            changed += StateDiff.setInt(store, "screenshotImageHeight", state.screenshot_session.image_height, 1, 1)
            changed += StateDiff.setString(store, "screenshotMode", state.screenshot_session.mode, "region_editor")
            changed += StateDiff.setScalar(store, "screenshotSessionActive", true)
        } else {
            changed += StateDiff.setScalar(store, "screenshotSessionActive", false)
            changed += StateDiff.setScalar(store, "screenshotImagePath", "")
        }
        if (state.widget_gallery) {
            changed += StateDiff.setBool(store, "widgetGalleryVisible", state.widget_gallery === "visible")
        }
        if (state.widget_edit_mode) {
            changed += StateDiff.setBool(store, "widgetEditModeActive", state.widget_edit_mode === "active")
        }
        if (state.welcome_overlay) {
            changed += StateDiff.setBool(store, "welcomeOverlayVisible", state.welcome_overlay === "visible")
        }
        if (state.onboarding_completed !== undefined) {
            changed += StateDiff.setBool(store, "onboardingCompleted", Boolean(state.onboarding_completed))
        }
        return changed
    }

    function handleEvent(payload) {
        if (payload.type === "settings_hub_toggled") {
            return { handled: true, mutations: StateDiff.setBool(store, "settingsHubVisible", payload.state === "visible") }
        }
        if (payload.type === "launcher_toggled") {
            return { handled: true, mutations: StateDiff.setBool(store, "launcherVisible", payload.state === "visible") }
        }
        if (payload.type === "clipboard_toggled") {
            return { handled: true, mutations: StateDiff.setBool(store, "clipboardVisible", payload.state === "visible") }
        }
        if (payload.type === "wallpaper_picker_toggled") {
            const changed = StateDiff.setBool(store, "wallpaperPickerVisible", payload.state === "visible")
            if (store.wallpaperPickerVisible && store.requestSnapshotFn) {
                store.requestSnapshotFn()
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "session_overlay_toggled") {
            return { handled: true, mutations: StateDiff.setBool(store, "sessionOverlayVisible", payload.state === "visible") }
        }
        if (payload.type === "session_locked") {
            return { handled: true, mutations: store.closeAllForLock() }
        }
        if (payload.type === "screenshot_session_opened") {
            let changed = StateDiff.setInt(store, "screenshotSessionId", payload.session_id, 0)
            changed += StateDiff.setString(store, "screenshotImagePath", payload.image_path, "")
            changed += StateDiff.setInt(store, "screenshotImageWidth", payload.image_width, 1, 1)
            changed += StateDiff.setInt(store, "screenshotImageHeight", payload.image_height, 1, 1)
            changed += StateDiff.setString(store, "screenshotMode", payload.mode, "region_editor")
            changed += StateDiff.setBool(store, "screenshotSessionActive", store.screenshotImagePath.length > 0)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "screenshot_session_closed") {
            let changed = StateDiff.setScalar(store, "screenshotSessionActive", false)
            changed += StateDiff.setScalar(store, "screenshotImagePath", "")
            changed += StateDiff.setScalar(store, "screenshotSessionId", 0)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "widget_gallery_toggled") {
            return { handled: true, mutations: StateDiff.setBool(store, "widgetGalleryVisible", payload.state === "visible") }
        }
        if (payload.type === "widget_edit_mode_changed") {
            return { handled: true, mutations: StateDiff.setBool(store, "widgetEditModeActive", payload.state === "active") }
        }
        if (payload.type === "welcome_overlay_changed") {
            let changed = StateDiff.setBool(store, "welcomeOverlayVisible", payload.state === "visible")
            if (payload.onboarding_completed !== undefined) {
                changed += StateDiff.setBool(store, "onboardingCompleted", Boolean(payload.onboarding_completed))
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "osd_triggered") {
            const changed = StateDiff.setBool(store, "osdMuted", payload.muted)
            store.triggerOsd(String(payload.kind || "volume"), Number(payload.value || 0))
            return { handled: true, mutations: changed + 1 }
        }
        return { handled: false, mutations: 0 }
    }
}
