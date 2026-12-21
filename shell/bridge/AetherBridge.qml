pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root

    readonly property int protocolVersion: 1
    readonly property int minBackoffMs: 250
    readonly property int maxBackoffMs: 8000

    property bool connected: ipcSocket.connected
    property string activeTheme: "evergreen"
    property string themeMode: "dark"
    property color surfaceColor: "#141816"
    property color surfaceContainerColor: "#1d2420"
    property color textColor: "#e6efe9"
    property color accentColor: "#4c9a6e"
    property color secondaryColor: "#63b3ed"
    property color tertiaryColor: "#f6ad55"
    property string paletteHarmony: "analogous"
    property var accentPalette: ["#4c9a6e"]
    property var accentSlots: []
    property var accentTextSlots: []
    property string accentMode: "mono"
    property int geometryRounding: 16
    property int geometryBorderSize: 2
    property int geometryGapsOut: 12
    property int stateRevision: 0

    readonly property color primary: accentColor
    readonly property color secondary: secondaryColor
    readonly property color tertiary: tertiaryColor
    readonly property bool isHybridPalette: accentMode !== "mono"
        || (paletteHarmony !== "monochrome"
            && String(secondaryColor).toLowerCase() !== String(accentColor).toLowerCase())
    readonly property bool isMultihybridPalette: accentMode === "multihybrid"

    function accentAt(index) {
        const slots = root.accentSlots
        if (Array.isArray(slots) && slots.length > 0) {
            const len = slots.length
            const safeIdx = ((Math.floor(Number(index || 0)) % len) + len) % len
            const hex = slots[safeIdx]
            if (hex && String(hex).length > 0) {
                return Qt.color(String(hex))
            }
        }
        return root.accentColor
    }

    function accentTextAt(index) {
        const slots = root.accentTextSlots
        if (Array.isArray(slots) && slots.length > 0) {
            const len = slots.length
            const safeIdx = ((Math.floor(Number(index || 0)) % len) + len) % len
            const hex = slots[safeIdx]
            if (hex && String(hex).length > 0) {
                return Qt.color(String(hex))
            }
        }
        return root.accentAt(index)
    }

    function spectrumStopColor(fraction, alphaScale) {
        const t = Math.max(0.0, Math.min(1.0, Number(fraction || 0.0)))
        const a = alphaScale === undefined ? 1.0 : Math.max(0.0, Math.min(1.0, Number(alphaScale)))
        const slots = root.accentSlots
        let c = root.accentColor
        if (Array.isArray(slots) && slots.length >= 12) {
            const idx = Math.round(t * (slots.length - 1))
            c = root.accentAt(idx)
        } else if (Array.isArray(root.accentPalette) && root.accentPalette.length > 1) {
            const idx = Math.round(t * (root.accentPalette.length - 1))
            c = Qt.color(String(root.accentPalette[idx]))
        } else if (root.isHybridPalette) {
            c = t < 0.5 ? root.accentColor : root.secondaryColor
        }
        return Qt.rgba(c.r, c.g, c.b, c.a * a)
    }
    readonly property color gradientMidAccent: isHybridPalette
        ? secondaryColor
        : Qt.darker(accentColor, 1.32)
    readonly property color gradientEndAccent: isHybridPalette
        ? tertiaryColor
        : Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.24)
    readonly property color borderEndAccent: isHybridPalette
        ? secondaryColor
        : Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.14)
    readonly property string ambientParticleKind: {
        const t = String(activeTheme || "").toLowerCase()
        if (t.indexOf("evergreen") >= 0 || t.indexOf("forest") >= 0) return "spores"
        if (t.indexOf("sparta") >= 0 || t.indexOf("ember") >= 0 || t.indexOf("crimson") >= 0) return "embers"
        if (t.indexOf("glacial") >= 0 || t.indexOf("frost") >= 0 || t.indexOf("nord") >= 0) return "snow"
        return "astral"
    }
    readonly property color surfaceContainer: surfaceContainerColor
    readonly property color onSurface: textColor
    readonly property color onSurfaceMuted: Qt.rgba(textColor.r, textColor.g, textColor.b, 0.72)
    readonly property color outline: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.30)
    readonly property color outlineHover: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.72)
    readonly property color primarySubtle: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.16)
    readonly property color secondarySubtle: Qt.rgba(secondaryColor.r, secondaryColor.g, secondaryColor.b, 0.16)
    readonly property color tertiarySubtle: Qt.rgba(tertiaryColor.r, tertiaryColor.g, tertiaryColor.b, 0.16)
    readonly property color primaryGlow: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.28)
    readonly property color luminousHalo: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.26)
    readonly property color glassSurfaceTop: Qt.rgba(surfaceContainerColor.r, surfaceContainerColor.g, surfaceContainerColor.b, 0.74)
    readonly property color glassSurfaceBottom: Qt.rgba(surfaceColor.r, surfaceColor.g, surfaceColor.b, 0.86)
    readonly property color glassPopoverTop: Qt.rgba(surfaceContainerColor.r, surfaceContainerColor.g, surfaceContainerColor.b, 0.84)
    readonly property color glassPopoverBottom: Qt.rgba(surfaceColor.r, surfaceColor.g, surfaceColor.b, 0.92)
    readonly property color glassBarBg: Qt.rgba(surfaceColor.r, surfaceColor.g, surfaceColor.b, 0.72)
    readonly property color glassPillBg: Qt.rgba(surfaceContainerColor.r, surfaceContainerColor.g, surfaceContainerColor.b, 0.70)
    readonly property color specularHighlight: themeMode === "light"
        ? Qt.rgba(1.0, 1.0, 1.0, 0.35)
        : Qt.rgba(1.0, 1.0, 1.0, 0.15)
    readonly property color dangerColor: "#ef4444"
    readonly property color warningColor: "#f59e0b"

    property var wallpapersByMonitor: ({})
    readonly property alias wallpapers: root.wallpapersByMonitor
    property var pausedByMonitor: ({})
    property var availableWallpapers: []
    property var availableThemes: []
    property bool ecoMode: false
    property var serialPorts: []
    property bool settingsHubVisible: false
    property string requestedHubSection: ""
    property bool launcherVisible: false
    property bool clipboardVisible: false
    property bool wallpaperPickerVisible: false
    property bool sessionOverlayVisible: false
    property int failedAuthAttempts: 0
    property double lastFailedAuthUnix: 0
    property bool screenshotSessionActive: false
    property int screenshotSessionId: 0
    property string screenshotImagePath: ""
    property int screenshotImageWidth: 0
    property int screenshotImageHeight: 0
    property string screenshotMode: "region_editor"
    property var monitorList: []
    property string monitorVrrMode: "off"
    property bool monitorConfirmPending: false
    property string monitorConfirmName: ""
    property int monitorConfirmRemainingSecs: 0
    property bool widgetGalleryVisible: false
    property bool widgetEditModeActive: false
    property var notificationHistory: []
    property int unreadNotifications: 0
    property var activeToasts: []
    property var favoriteApps: []
    property var pinnedDockApps: ["firefox", "com.mitchellh.ghostty", "org.gnome.Nautilus", "code"]
    property string dockMode: "intelli_hide"
    property string motionPreference: "full"
    property int effectiveMotionMs: 180
    property bool soundEffectsEnabled: true
    property bool gameModeActive: false
    property var appIntegrations: []
    property string desktopWidgetsState: "active"
    property bool desktopWidgetsEnabled: true
    property bool widgetsAutoSuspendGaming: true
    property string barStyle: "floating_islands"
    property string barPosition: "top"
    property bool clockWidgetEnabled: true
    property string clockWidgetAnchor: "top_right"
    property int clockWidgetScale: 100
    property string clockWidgetFormat: "hour24"
    property string widgetStyleSourceKind: "theme_default"
    property string resolvedWidgetStyle: "luminous_glass"
    property string resolvedGaugeStyle: "radial_arc"
    property string resolvedGlowLevel: "subtle"
    property string clockQuoteSourceKind: "theme_default"
    property string clockQuoteCustom: ""
    property string clockWidgetQuote: "Sigue avanzando."
    property bool hwWidgetEnabled: true
    property string hwWidgetAnchor: "top_left"
    property int hwWidgetScale: 100
    property bool mediaWidgetEnabled: true
    property bool networkWidgetEnabled: true
    property bool weatherWidgetEnabled: false
    property string weatherLocation: ""
    property bool notesWidgetEnabled: true
    property bool calendarWidgetEnabled: false
    property bool focusTimerWidgetEnabled: false
    property string activeWidgetPreset: "aether_classic"
    property var widgetPlacements: ({
        system_hardware: { kind: "system_hardware", x_permille: 0, y_permille: 0, scale_percent: 100, visibility: "visible" },
        media_player: { kind: "media_player", x_permille: 0, y_permille: 270, scale_percent: 100, visibility: "visible" },
        network_monitor: { kind: "network_monitor", x_permille: 0, y_permille: 520, scale_percent: 100, visibility: "visible" },
        audio_visualizer: { kind: "audio_visualizer", x_permille: 0, y_permille: 740, scale_percent: 100, visibility: "visible" },
        clock: { kind: "clock", x_permille: 1000, y_permille: 0, scale_percent: 100, visibility: "visible" },
        weather: { kind: "weather", x_permille: 1000, y_permille: 230, scale_percent: 100, visibility: "hidden" },
        quick_notes: { kind: "quick_notes", x_permille: 1000, y_permille: 280, scale_percent: 100, visibility: "visible" },
        calendar: { kind: "calendar", x_permille: 1000, y_permille: 590, scale_percent: 100, visibility: "hidden" },
        focus_timer: { kind: "focus_timer", x_permille: 500, y_permille: 0, scale_percent: 100, visibility: "hidden" },
        theme_pet: { kind: "theme_pet", x_permille: 500, y_permille: 1000, scale_percent: 100, visibility: "visible" }
    })
    property bool visualizerWidgetEnabled: true
    property string visualizerStyle: "theme_default"
    property string resolvedVisualizerStyle: "liquid_wave"
    property var audioSpectrumBands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    property bool audioSpectrumActive: false
    property int cursorSize: 24
    property string cursorThemeSourceKind: "theme_default"
    property string cursorCustomThemeName: ""
    property string resolvedCursorTheme: "default"
    property var availableCursorThemes: []
    property string wallpaperTransitionShader: ""
    property string wallpaperTransitionMode: "smooth_dissolve"
    property bool petWidgetEnabled: true
    property string petAssetSourceKind: "theme_default"
    property string petCustomPath: ""
    property string resolvedPetAsset: ""
    property string resolvedFetchAsset: ""
    property string petMotionMode: "patrol_bottom"
    property int petSpeed: 75
    property int petScale: 100
    property string petAnchor: "bottom_center"
    readonly property bool desktopWidgetsActive: desktopWidgetsEnabled && desktopWidgetsState === "active"
    property var quickNotes: []
    property var calendarEvents: []
    property var topProcesses: []
    property var networkDetails: null
    property string activeWidgetPopoverKind: ""
    property var activeWidgetPopoverData: ({})
    property int focusDurationMinutes: 25
    property int focusBreakMinutes: 5
    property string focusSessionLabel: "Sesión de enfoque"
    property int focusCompletedCount: 0
    property int focusTimerConfigRevision: 0
    property var weatherData: null
    property string weatherStatus: "loading"
    property string weatherErrorReason: ""
    property string keyboardLayout: "us"
    property bool nightLightEnabled: false
    property int nightLightKelvin: 3400
    property string performanceProfile: "balanced"
    property string pointerAccel: "adaptive"
    property bool doNotDisturb: false
    property bool caffeineActive: false
    property string uiLanguage: "es-419"
    property int activeWorkspace: 1
    property var occupiedWorkspaces: [1]
    property string activeWindowClass: ""
    property string lastErrorMessage: ""

    property int cpuPercent: 0
    property int ramUsedMib: 0
    property int ramTotalMib: 0
    property int ramPercent: 0
    property int cpuTempC: -1
    property int gpuTempC: -1
    property string gpuState: "suspended_rtd3"
    property int diskPercent: -1
    property int netRxKibS: 0
    property int netTxKibS: 0
    property string netState: "disconnected"
    property var netRxHistory: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    property var netTxHistory: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]

    property bool osdVisible: false
    property string osdKind: "volume"
    property int osdValue: 0
    property bool osdMuted: false
    property int osdRevision: 0

    property var externalWidgets: ({})
    property var activeBuild: null
    property int backoffMs: minBackoffMs

    readonly property string activeWallpaperThumb: {
        const monitors = Object.keys(root.wallpapersByMonitor)
        let activePath = ""
        if (monitors.length > 0 && root.wallpapersByMonitor[monitors[0]]) {
            activePath = String(root.wallpapersByMonitor[monitors[0]].path || "")
        }
        if (activePath.length > 0 && Array.isArray(root.availableWallpapers)) {
            for (let i = 0; i < root.availableWallpapers.length; i++) {
                const variant = root.availableWallpapers[i]
                if (variant && String(variant.path) === activePath && variant.thumbnail_path) {
                    return "file://" + String(variant.thumbnail_path)
                }
            }
        }
        if (Array.isArray(root.availableWallpapers)) {
            for (let j = 0; j < root.availableWallpapers.length; j++) {
                const first = root.availableWallpapers[j]
                if (first && first.thumbnail_path) {
                    return "file://" + String(first.thumbnail_path)
                }
            }
        }
        if (Array.isArray(root.availableThemes)) {
            for (let k = 0; k < root.availableThemes.length; k++) {
                const th = root.availableThemes[k]
                if (th && String(th.id) === root.activeTheme && th.default_wallpaper_thumb) {
                    return "file://" + String(th.default_wallpaper_thumb)
                }
            }
        }
        return ""
    }

    function isMonitorPaused(monitorName) {
        return Boolean(root.pausedByMonitor[monitorName])
    }

    function wallpaperForMonitor(monitorName) {
        const entry = root.wallpapersByMonitor[monitorName]
        if (entry) {
            return entry
        }
        const keys = Object.keys(root.wallpapersByMonitor)
        return keys.length > 0 ? root.wallpapersByMonitor[keys[0]] : null
    }

    function toFileUrl(rawPath) {
        const clean = String(rawPath || "").trim()
        if (clean.length === 0) {
            return ""
        }
        if (
            clean.startsWith("file://")
            || clean.startsWith("http://")
            || clean.startsWith("https://")
            || clean.startsWith("qrc:/")
        ) {
            return clean
        }
        if (clean.startsWith("/")) {
            return "file://" + clean
        }
        return clean
    }

    function resolveWallpaperUrl(entry) {
        if (!entry) {
            return ""
        }
        const resolved = root.toFileUrl(entry.resolved_path || "")
        if (resolved.length > 0) {
            return resolved
        }
        return root.toFileUrl(entry.path || "")
    }

    function isWorkspaceOccupied(wsId) {
        return Array.isArray(root.occupiedWorkspaces) && root.occupiedWorkspaces.indexOf(wsId) !== -1
    }

    function isFavoriteApp(appId) {
        return Array.isArray(root.favoriteApps) && root.favoriteApps.indexOf(String(appId)) !== -1
    }

    function isPinnedDockApp(appId) {
        return Array.isArray(root.pinnedDockApps) && root.pinnedDockApps.indexOf(String(appId)) !== -1
    }

    function triggerOsd(kind, percent) {
        root.osdKind = String(kind || "volume")
        root.osdValue = Math.max(0, Math.min(100, Math.round(Number(percent || 0))))
        root.osdRevision += 1
        root.osdVisible = true
    }

    function dismissOsd() {
        root.osdVisible = false
    }

    function sendCommand(commandObj) {
        if (!ipcSocket.connected) {
            return
        }
        const frame = JSON.stringify({
            protocol_version: root.protocolVersion,
            command: commandObj
        }) + "\n"
        ipcSocket.write(frame)
    }

    function requestFullSnapshot() {
        root.sendCommand({ type: "get_state" })
        root.sendCommand({ type: "get_system_metrics" })
    }

    function requestApplyTheme(themeId) {
        if (!themeId || themeId.length === 0) {
            return
        }
        root.sendCommand({
            type: "apply_theme",
            theme_id: String(themeId)
        })
    }

    function requestNextWallpaper(monitorName) {
        const payload = monitorName && monitorName.length > 0
            ? { type: "next_wallpaper", monitor: monitorName }
            : { type: "next_wallpaper" }
        root.sendCommand(payload)
    }

    function requestSetWallpaper(monitorName, relativePath) {
        if (!monitorName || !relativePath) {
            return
        }
        root.sendCommand({
            type: "set_wallpaper",
            monitor: monitorName,
            path: relativePath
        })
    }

    function requestSetEcoMode(enabled) {
        root.sendCommand({
            type: "set_eco_mode",
            enabled: Boolean(enabled)
        })
    }

    function requestLockSession() {
        root.settingsHubVisible = false
        root.launcherVisible = false
        root.clipboardVisible = false
        root.sessionOverlayVisible = false
        root.widgetGalleryVisible = false
        root.widgetEditModeActive = false
        if (!ipcSocket.connected) {
            return
        }
        root.sendCommand({ type: "lock_session" })
    }

    function requestDismissFailedAuthTelemetry() {
        root.failedAuthAttempts = 0
        root.lastFailedAuthUnix = 0
        if (!ipcSocket.connected) {
            return
        }
        root.sendCommand({ type: "dismiss_auth_failure_telemetry" })
    }

    function requestToggleSettingsHub() {
        if (!ipcSocket.connected) {
            root.settingsHubVisible = !root.settingsHubVisible
            return
        }
        root.sendCommand({ type: "toggle_settings_hub" })
    }

    function requestOpenSettingsSection(sectionId) {
        root.requestedHubSection = String(sectionId || "dashboard")
        if (!root.settingsHubVisible) {
            root.requestToggleSettingsHub()
        }
    }

    function requestCloseSettingsHub() {
        if (!root.settingsHubVisible) {
            return
        }
        if (!ipcSocket.connected) {
            root.settingsHubVisible = false
            return
        }
        root.sendCommand({ type: "toggle_settings_hub" })
    }

    function requestSetKeyboardLayout(layout) {
        const cleaned = String(layout || "").trim().toLowerCase()
        if (cleaned.length === 0) {
            return
        }
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "set_keyboard_layout",
            layout: cleaned
        })
    }

    function requestSetNightLight(enabled, kelvin) {
        root.lastErrorMessage = ""
        const clamped = Math.max(2500, Math.min(6500, Math.round(Number(kelvin || 3400))))
        const statePayload = enabled
            ? { state: "enabled", temperature: clamped }
            : { state: "disabled" }
        root.sendCommand({
            type: "set_night_light",
            state: statePayload
        })
    }

    function requestSetPerformanceProfile(profile) {
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "set_performance_profile",
            profile: String(profile)
        })
    }

    function requestSetPointerAccel(profile) {
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "set_pointer_accel",
            profile: String(profile)
        })
    }

    function requestSetNotificationMode(dndEnabled) {
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "set_notification_mode",
            mode: dndEnabled ? "do_not_disturb" : "normal"
        })
    }

    function requestSetCaffeineMode(active) {
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "set_caffeine_mode",
            mode: active ? "active" : "inactive"
        })
    }

    function requestSwitchWorkspace(workspaceId) {
        const target = Math.max(1, Math.round(Number(workspaceId || 1)))
        root.sendCommand({
            type: "switch_workspace",
            id: target
        })
    }

    function requestMoveWindowToWorkspace(workspaceId) {
        const target = Math.max(1, Math.round(Number(workspaceId || 1)))
        root.sendCommand({
            type: "move_window_to_workspace",
            id: target
        })
    }

    function requestSetUiLanguage(langCode) {
        const raw = String(langCode || "es-419").trim()
        const normalized = raw.toLowerCase() === "es-es" ? "es-ES" : (raw.toLowerCase() === "es" ? "es-419" : raw)
        root.uiLanguage = normalized
        root.sendCommand({
            type: "set_ui_language",
            language: normalized
        })
    }

    function requestSetBarStyle(style) {
        const clean = String(style || "floating_islands")
        root.barStyle = clean
        root.sendCommand({
            type: "set_bar_style",
            style: clean
        })
    }

    function requestSetBarPosition(position) {
        const clean = String(position || "top")
        if (clean !== "top" && clean !== "left" && clean !== "right") {
            return
        }
        root.barPosition = clean
        root.sendCommand({
            type: "set_bar_position",
            position: clean
        })
    }

    function requestAddQuickNote(text) {
        const clean = String(text || "").trim()
        if (clean.length === 0) {
            return
        }
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "add_quick_note",
            text: clean
        })
    }

    function requestToggleQuickNote(noteId) {
        root.sendCommand({
            type: "toggle_quick_note",
            id: Number(noteId)
        })
    }

    function requestRemoveQuickNote(noteId) {
        root.sendCommand({
            type: "remove_quick_note",
            id: Number(noteId)
        })
    }

    function openWidgetPopover(kind, data) {
        root.activeWidgetPopoverData = data || ({})
        root.activeWidgetPopoverKind = String(kind || "")
        if (root.activeWidgetPopoverKind === "system_hardware" || root.activeWidgetPopoverKind === "network_monitor") {
            root.requestSystemDetails()
        }
    }

    function closeWidgetPopover() {
        root.activeWidgetPopoverKind = ""
        root.activeWidgetPopoverData = ({})
    }

    function requestSaveQuickNote(noteId, title, body, kind, dateStr, pinned) {
        const cleanTitle = String(title || "").trim()
        if (cleanTitle.length === 0) {
            return
        }
        root.lastErrorMessage = ""
        const draft = {
            title: cleanTitle,
            body: String(body || ""),
            kind: String(kind || "note"),
            pinned: Boolean(pinned)
        }
        const cleanDate = String(dateStr || "").trim()
        if (cleanDate.length > 0) {
            draft.date = cleanDate
        }
        const cmd = {
            type: "save_quick_note",
            draft: draft
        }
        if (noteId !== undefined && noteId !== null && Number(noteId) > 0) {
            cmd.id = Number(noteId)
        }
        root.sendCommand(cmd)
    }

    function requestTogglePinQuickNote(noteId) {
        root.sendCommand({
            type: "toggle_pin_quick_note",
            id: Number(noteId)
        })
    }

    function requestSaveCalendarEvent(eventId, dateStr, timeStr, title, accentTag) {
        const cleanTitle = String(title || "").trim()
        const cleanDate = String(dateStr || "").trim()
        if (cleanTitle.length === 0 || cleanDate.length === 0) {
            return
        }
        root.lastErrorMessage = ""
        const draft = {
            date: cleanDate,
            title: cleanTitle,
            accent_tag: String(accentTag || "primary")
        }
        const cleanTime = String(timeStr || "").trim()
        if (cleanTime.length > 0) {
            draft.time = cleanTime
        }
        const cmd = {
            type: "save_calendar_event",
            draft: draft
        }
        if (eventId !== undefined && eventId !== null && Number(eventId) > 0) {
            cmd.id = Number(eventId)
        }
        root.sendCommand(cmd)
    }

    function requestToggleCalendarEvent(eventId) {
        root.sendCommand({
            type: "toggle_calendar_event",
            id: Number(eventId)
        })
    }

    function requestRemoveCalendarEvent(eventId) {
        root.sendCommand({
            type: "remove_calendar_event",
            id: Number(eventId)
        })
    }

    function requestSystemDetails() {
        root.sendCommand({
            type: "get_system_details"
        })
    }

    function requestSetWeatherLocation(city) {
        const clean = String(city || "").trim()
        root.weatherLocation = clean
        root.lastErrorMessage = ""
        if (clean.length === 0) {
            root.weatherWidgetEnabled = true
            root.weatherData = null
            root.weatherStatus = "loading"
            root.sendCommand({ type: "set_weather_location" })
            return
        }
        root.weatherWidgetEnabled = true
        root.sendCommand({
            type: "set_weather_location",
            location: clean
        })
    }

    function requestRefreshWeather() {
        root.sendCommand({ type: "refresh_weather" })
    }

    function toggleLauncher() {
        if (!ipcSocket.connected) {
            root.launcherVisible = !root.launcherVisible
            if (root.launcherVisible) {
                root.settingsHubVisible = false
            }
            return
        }
        root.sendCommand({ type: "toggle_launcher" })
    }

    function requestCloseLauncher() {
        if (!root.launcherVisible) {
            return
        }
        if (!ipcSocket.connected) {
            root.launcherVisible = false
            return
        }
        root.sendCommand({ type: "toggle_launcher" })
    }

    function toggleClipboard() {
        if (!ipcSocket.connected) {
            root.clipboardVisible = !root.clipboardVisible
            if (root.clipboardVisible) {
                root.launcherVisible = false
                root.settingsHubVisible = false
            }
            return
        }
        root.sendCommand({ type: "toggle_clipboard" })
    }

    function requestCloseClipboard() {
        if (!root.clipboardVisible) {
            return
        }
        if (!ipcSocket.connected) {
            root.clipboardVisible = false
            return
        }
        root.sendCommand({ type: "toggle_clipboard" })
    }

    function toggleWallpaperPicker() {
        if (!ipcSocket.connected) {
            root.wallpaperPickerVisible = !root.wallpaperPickerVisible
            if (root.wallpaperPickerVisible) {
                root.launcherVisible = false
                root.settingsHubVisible = false
                root.clipboardVisible = false
            }
            return
        }
        root.sendCommand({ type: "toggle_wallpaper_picker" })
    }

    function requestCloseWallpaperPicker() {
        if (!root.wallpaperPickerVisible) {
            return
        }
        if (!ipcSocket.connected) {
            root.wallpaperPickerVisible = false
            return
        }
        root.sendCommand({ type: "toggle_wallpaper_picker" })
    }

    function requestRecordNotification(appName, summary, body, urgency) {
        const cleanApp = String(appName || "System").trim()
        const cleanSummary = String(summary || "").trim()
        const cleanBody = String(body || "").trim()
        const cleanUrgency = String(urgency || "normal").toLowerCase()
        const safeUrgency = (cleanUrgency === "low" || cleanUrgency === "critical") ? cleanUrgency : "normal"
        if (!ipcSocket.connected) {
            const localItem = {
                id: Date.now(),
                app_name: cleanApp.length > 0 ? cleanApp : "System",
                summary: cleanSummary,
                body: cleanBody,
                urgency: safeUrgency,
                timestamp_unix: Math.floor(Date.now() / 1000),
                read: "unread"
            }
            const nextHist = [localItem].concat(root.notificationHistory).slice(0, 30)
            root.notificationHistory = nextHist
            root.unreadNotifications = nextHist.filter(function (n) { return n.read !== "read" }).length
            if (!root.doNotDisturb) {
                root.pushActiveToast(localItem)
            }
            return
        }
        root.sendCommand({
            type: "record_notification",
            app_name: cleanApp,
            summary: cleanSummary,
            body: cleanBody,
            urgency: safeUrgency
        })
    }

    function requestDismissNotificationHistoryItem(id) {
        const numId = Number(id)
        if (!ipcSocket.connected) {
            const filtered = root.notificationHistory.filter(function (item) { return Number(item.id) !== numId })
            root.notificationHistory = filtered
            root.unreadNotifications = filtered.filter(function (n) { return n.read !== "read" }).length
            return
        }
        root.sendCommand({
            type: "dismiss_notification_history_item",
            id: numId
        })
    }

    function requestClearNotificationHistory() {
        if (!ipcSocket.connected) {
            root.notificationHistory = []
            root.unreadNotifications = 0
            return
        }
        root.sendCommand({ type: "clear_notification_history" })
    }

    function requestMarkNotificationsRead() {
        if (!ipcSocket.connected) {
            const updated = root.notificationHistory.map(function (item) {
                return Object.assign({}, item, { read: "read" })
            })
            root.notificationHistory = updated
            root.unreadNotifications = 0
            return
        }
        root.sendCommand({ type: "mark_notifications_read" })
    }

    function pushActiveToast(notificationItem) {
        if (!notificationItem) {
            return
        }
        const next = [notificationItem].concat(root.activeToasts).slice(0, 4)
        root.activeToasts = next
    }

    function dismissActiveToast(id) {
        const numId = Number(id)
        root.activeToasts = root.activeToasts.filter(function (item) {
            return Number(item.id) !== numId
        })
    }

    function requestToggleFavoriteApp(appId) {
        const clean = String(appId || "").trim()
        if (clean.length === 0) {
            return
        }
        if (!ipcSocket.connected) {
            const copy = root.favoriteApps.slice()
            const idx = copy.indexOf(clean)
            if (idx >= 0) {
                copy.splice(idx, 1)
            } else {
                copy.push(clean)
            }
            root.favoriteApps = copy
            return
        }
        root.sendCommand({
            type: "toggle_favorite_app",
            app_id: clean
        })
    }

    function requestSetPinnedDockApps(appsList) {
        if (!Array.isArray(appsList)) {
            return
        }
        const cleaned = []
        for (let i = 0; i < appsList.length; i++) {
            const id = String(appsList[i] || "").trim()
            if (id.length > 0 && cleaned.indexOf(id) === -1) {
                cleaned.push(id)
            }
        }
        root.pinnedDockApps = cleaned
        root.sendCommand({
            type: "set_pinned_dock_apps",
            apps: cleaned
        })
    }

    function requestTogglePinDockApp(appId) {
        const clean = String(appId || "").trim()
        if (clean.length === 0) {
            return
        }
        const copy = Array.isArray(root.pinnedDockApps) ? root.pinnedDockApps.slice() : []
        const idx = copy.indexOf(clean)
        if (idx >= 0) {
            copy.splice(idx, 1)
        } else {
            copy.push(clean)
        }
        root.requestSetPinnedDockApps(copy)
    }

    function requestSetDockMode(mode) {
        const normalized = String(mode || "intelli_hide")
        root.dockMode = normalized
        root.sendCommand({
            type: "set_dock_mode",
            mode: normalized
        })
    }

    function requestSetMotionPreference(preference) {
        const normalized = String(preference || "full")
        root.motionPreference = normalized
        root.sendCommand({
            type: "set_motion_preference",
            preference: normalized
        })
    }

    function requestSetSoundEffectsMode(enabled) {
        root.soundEffectsEnabled = Boolean(enabled)
        root.sendCommand({
            type: "set_sound_effects_mode",
            mode: enabled ? "enabled" : "muted"
        })
    }

    function requestPlaySound(eventName) {
        if (!root.soundEffectsEnabled || root.doNotDisturb || root.gameModeActive) {
            return
        }
        root.sendCommand({
            type: "play_system_sound",
            event: String(eventName || "volume_tick")
        })
    }

    function requestSyncAppIntegrations() {
        root.sendCommand({ type: "sync_app_integrations" })
    }

    function requestRefreshAppIntegrations() {
        root.sendCommand({ type: "get_app_integration_status" })
    }

    function requestUpdateDesktopWidgets(overrides) {
        const patch = overrides || {}
        const nextEnabled = patch.enabled !== undefined ? Boolean(patch.enabled) : root.desktopWidgetsEnabled
        const nextAutoGaming = patch.auto_suspend_in_gaming !== undefined
            ? Boolean(patch.auto_suspend_in_gaming)
            : root.widgetsAutoSuspendGaming
        const nextClockEnabled = patch.clock_enabled !== undefined ? Boolean(patch.clock_enabled) : root.clockWidgetEnabled
        const nextClockAnchor = patch.clock_anchor !== undefined ? String(patch.clock_anchor) : root.clockWidgetAnchor
        const nextClockScale = patch.clock_scale !== undefined
            ? Math.max(50, Math.min(200, Math.round(Number(patch.clock_scale))))
            : root.clockWidgetScale
        const nextClockFormat = patch.clock_format !== undefined ? String(patch.clock_format) : root.clockWidgetFormat
        let nextStyleKind = patch.style_source_kind !== undefined ? String(patch.style_source_kind) : root.widgetStyleSourceKind
        const nextSurface = patch.surface_style !== undefined ? String(patch.surface_style) : root.resolvedWidgetStyle
        const nextGauge = patch.gauge_style !== undefined ? String(patch.gauge_style) : root.resolvedGaugeStyle
        const nextGlow = patch.accent_glow !== undefined ? String(patch.accent_glow) : root.resolvedGlowLevel
        if (patch.surface_style !== undefined || patch.gauge_style !== undefined || patch.accent_glow !== undefined) {
            nextStyleKind = "custom_override"
        }
        const nextStyleSource = nextStyleKind === "custom_override"
            ? {
                kind: "custom_override",
                surface_style: nextSurface,
                gauge_style: nextGauge,
                accent_glow: nextGlow
            }
            : { kind: "theme_default" }

        let nextQuoteKind = patch.clock_quote_source_kind !== undefined ? String(patch.clock_quote_source_kind) : root.clockQuoteSourceKind
        let nextQuoteCustom = patch.clock_quote !== undefined ? String(patch.clock_quote) : root.clockQuoteCustom
        if (patch.clock_quote !== undefined) {
            nextQuoteKind = "custom_override"
        }
        const nextQuoteSource = nextQuoteKind === "custom_override"
            ? { kind: "custom_override", quote: nextQuoteCustom }
            : { kind: "theme_default" }
        const nextHwEnabled = patch.hw_enabled !== undefined ? Boolean(patch.hw_enabled) : root.hwWidgetEnabled
        const nextHwAnchor = patch.hw_anchor !== undefined ? String(patch.hw_anchor) : root.hwWidgetAnchor
        const nextHwScale = patch.hw_scale !== undefined
            ? Math.max(50, Math.min(200, Math.round(Number(patch.hw_scale))))
            : root.hwWidgetScale
        const nextMediaEnabled = patch.media_enabled !== undefined ? Boolean(patch.media_enabled) : root.mediaWidgetEnabled
        const nextNetworkEnabled = patch.network_enabled !== undefined ? Boolean(patch.network_enabled) : root.networkWidgetEnabled
        const nextVisualizerEnabled = patch.visualizer_enabled !== undefined ? Boolean(patch.visualizer_enabled) : root.visualizerWidgetEnabled
        const nextVisualizerStyle = patch.visualizer_style !== undefined ? String(patch.visualizer_style) : root.visualizerStyle
        const nextWeatherEnabled = patch.weather_enabled !== undefined ? Boolean(patch.weather_enabled) : root.weatherWidgetEnabled
        const nextWeatherLocation = patch.weather_location !== undefined ? String(patch.weather_location).trim() : root.weatherLocation
        const nextNotesEnabled = patch.notes_enabled !== undefined ? Boolean(patch.notes_enabled) : root.notesWidgetEnabled
        const nextCalendarEnabled = patch.calendar_enabled !== undefined ? Boolean(patch.calendar_enabled) : root.calendarWidgetEnabled
        const nextFocusTimerEnabled = patch.focus_timer_enabled !== undefined ? Boolean(patch.focus_timer_enabled) : root.focusTimerWidgetEnabled
        const nextPetEnabled = patch.pet_enabled !== undefined ? Boolean(patch.pet_enabled) : root.petWidgetEnabled
        const nextPetMode = patch.pet_motion_mode !== undefined ? String(patch.pet_motion_mode) : root.petMotionMode
        const nextPetSpeed = patch.pet_speed !== undefined
            ? Math.max(20, Math.min(240, Math.round(Number(patch.pet_speed))))
            : root.petSpeed
        const nextPetScale = patch.pet_scale !== undefined
            ? Math.max(50, Math.min(250, Math.round(Number(patch.pet_scale))))
            : root.petScale
        const nextPetAnchor = patch.pet_anchor !== undefined ? String(patch.pet_anchor) : root.petAnchor
        const nextAssetSource = (root.petAssetSourceKind === "custom_override" && root.petCustomPath.length > 0)
            ? { kind: "custom_override", path: root.petCustomPath }
            : { kind: "theme_default" }

        const placementsList = []
        const keys = Object.keys(root.widgetPlacements || {})
        for (let pi = 0; pi < keys.length; pi++) {
            const p = root.widgetPlacements[keys[pi]]
            if (p && p.kind) {
                placementsList.push(p)
            }
        }

        const cfg = {
            enabled: nextEnabled ? "enabled" : "disabled",
            style_source: nextStyleSource,
            clock_widget: {
                enabled: nextClockEnabled ? "enabled" : "disabled",
                anchor: nextClockAnchor,
                scale: nextClockScale,
                format: nextClockFormat,
                quote_source: nextQuoteSource
            },
            hardware_widget: {
                enabled: nextHwEnabled ? "enabled" : "disabled",
                anchor: nextHwAnchor,
                scale: nextHwScale
            },
            media_widget: nextMediaEnabled ? "enabled" : "disabled",
            network_widget: nextNetworkEnabled ? "enabled" : "disabled",
            visualizer_widget: nextVisualizerEnabled ? "enabled" : "disabled",
            visualizer_style: nextVisualizerStyle,
            weather_widget: nextWeatherEnabled ? "enabled" : "disabled",
            notes_widget: nextNotesEnabled ? "enabled" : "disabled",
            calendar_widget: nextCalendarEnabled ? "enabled" : "disabled",
            focus_timer_widget: nextFocusTimerEnabled ? "enabled" : "disabled",
            pet_widget: {
                enabled: nextPetEnabled ? "enabled" : "disabled",
                asset_source: nextAssetSource,
                motion_mode: nextPetMode,
                speed: nextPetSpeed,
                scale: nextPetScale,
                anchor: nextPetAnchor
            },
            active_preset: root.activeWidgetPreset,
            placements: placementsList,
            auto_suspend_in_gaming: nextAutoGaming ? "enabled" : "disabled"
        }
        if (nextWeatherLocation.length > 0) {
            cfg.weather_location = nextWeatherLocation
        }

        root.applyDesktopWidgetsConfig(cfg)
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "update_desktop_widgets_config",
            config: cfg
        })
    }

    function requestUseThemeDefaultPet() {
        root.lastErrorMessage = ""
        root.petAssetSourceKind = "theme_default"
        root.petCustomPath = ""
        root.sendCommand({
            type: "set_desktop_pet_asset",
            source: { kind: "theme_default" }
        })
    }

    function requestSetDesktopPetAsset(rawPath) {
        const cleaned = String(rawPath || "").trim()
        if (cleaned.length === 0) {
            root.requestUseThemeDefaultPet()
            return
        }
        root.lastErrorMessage = ""
        root.petAssetSourceKind = "custom_override"
        root.petCustomPath = cleaned
        root.resolvedPetAsset = cleaned
        root.sendCommand({
            type: "set_desktop_pet_asset",
            source: { kind: "custom_override", path: cleaned }
        })
    }

    function requestRefreshMonitors() {
        root.lastErrorMessage = ""
        root.sendCommand({ type: "refresh_monitors" })
    }

    function requestApplyMonitorConfig(monitorName, width, height, refreshHz, scaleFactor, vrrMode) {
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "apply_monitor_config",
            monitor: String(monitorName),
            width: Math.round(Number(width)),
            height: Math.round(Number(height)),
            refresh_hz: Number(refreshHz),
            scale: Number(scaleFactor),
            vrr: String(vrrMode || "off")
        })
    }

    function requestConfirmMonitorConfig() {
        root.lastErrorMessage = ""
        root.sendCommand({ type: "confirm_monitor_config" })
    }

    function requestRevertMonitorConfig() {
        root.lastErrorMessage = ""
        root.sendCommand({ type: "revert_monitor_config" })
    }

    function requestSetCursorSize(px) {
        const clamped = Math.max(16, Math.min(64, Math.round(Number(px || 24))))
        root.cursorSize = clamped
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "set_cursor_size",
            size: clamped
        })
    }

    function requestSetCursorThemeDefault() {
        root.cursorThemeSourceKind = "theme_default"
        root.cursorCustomThemeName = ""
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "set_cursor_theme",
            source: { kind: "theme_default" }
        })
    }

    function requestSetCursorCustomTheme(themeName) {
        const clean = String(themeName || "").trim()
        if (clean.length === 0) {
            root.requestSetCursorThemeDefault()
            return
        }
        root.cursorThemeSourceKind = "custom_theme"
        root.cursorCustomThemeName = clean
        root.resolvedCursorTheme = clean
        root.lastErrorMessage = ""
        root.sendCommand({
            type: "set_cursor_theme",
            source: { kind: "custom_theme", name: clean }
        })
    }

    function requestSetAudioPlaybackState(isPlaying) {
        root.sendCommand({
            type: "set_audio_playback_state",
            state: isPlaying ? "playing" : "stopped"
        })
    }

    function setWallpaperTransitionMode(mode) {
        root.wallpaperTransitionMode = (String(mode) === "radial_mist")
            ? "radial_mist"
            : "smooth_dissolve"
    }

    function placementFor(kind) {
        const key = String(kind || "")
        if (root.widgetPlacements && root.widgetPlacements[key]) {
            return root.widgetPlacements[key]
        }
        return {
            kind: key,
            x_permille: 0,
            y_permille: 0,
            scale_percent: 100,
            visibility: "hidden"
        }
    }

    function isWidgetVisible(kind) {
        return root.placementFor(kind).visibility === "visible"
    }

    function requestToggleSessionOverlay() {
        if (!ipcSocket.connected) {
            root.sessionOverlayVisible = !root.sessionOverlayVisible
            if (root.sessionOverlayVisible) {
                root.settingsHubVisible = false
                root.launcherVisible = false
                root.clipboardVisible = false
                root.widgetGalleryVisible = false
                root.widgetEditModeActive = false
            }
            return
        }
        root.sendCommand({ type: "toggle_session_overlay" })
    }

    function requestCloseSessionOverlay() {
        if (!root.sessionOverlayVisible) {
            return
        }
        if (!ipcSocket.connected) {
            root.sessionOverlayVisible = false
            return
        }
        root.sendCommand({ type: "toggle_session_overlay" })
    }

    function requestStartScreenshot(mode) {
        const safeMode = String(mode) === "full_screen_preview"
            ? "full_screen_preview"
            : "region_editor"
        root.sendCommand({
            type: "start_screenshot_session",
            mode: safeMode
        })
    }

    function switchScreenshotToRegionEditor() {
        root.screenshotMode = "region_editor"
    }

    function requestCommitScreenshot(sessionId, crop, annotations, action) {
        root.sendCommand({
            type: "commit_screenshot",
            session_id: Number(sessionId || root.screenshotSessionId),
            crop: crop,
            annotations: Array.isArray(annotations) ? annotations : [],
            action: String(action || "save_and_copy")
        })
    }

    function requestCancelScreenshot(sessionId) {
        const sid = Number(sessionId || root.screenshotSessionId)
        root.screenshotSessionActive = false
        root.screenshotImagePath = ""
        root.sendCommand({
            type: "cancel_screenshot",
            session_id: sid
        })
    }

    function applyWeatherStatePayload(weatherObj, weatherStateObj) {
        if (weatherStateObj && weatherStateObj.state) {
            const st = String(weatherStateObj.state)
            root.weatherStatus = st
            if (st === "ready" && weatherStateObj.snapshot) {
                root.weatherData = weatherStateObj.snapshot
                root.weatherErrorReason = ""
                return
            }
            if (st === "unavailable") {
                root.weatherData = null
                root.weatherErrorReason = String(weatherStateObj.reason || "unavailable")
                return
            }
            root.weatherErrorReason = ""
            if (weatherObj) {
                root.weatherData = weatherObj
            }
            return
        }
        if (weatherObj) {
            root.weatherData = weatherObj
            root.weatherStatus = "ready"
            root.weatherErrorReason = ""
        } else {
            root.weatherData = null
            root.weatherStatus = "loading"
            root.weatherErrorReason = ""
        }
    }

    function requestToggleWidgetGallery() {
        if (!ipcSocket.connected) {
            root.widgetGalleryVisible = !root.widgetGalleryVisible
            if (root.widgetGalleryVisible) {
                root.settingsHubVisible = false
                root.launcherVisible = false
                root.clipboardVisible = false
                root.widgetEditModeActive = false
            }
            return
        }
        root.sendCommand({ type: "toggle_widget_gallery" })
    }

    function requestCloseWidgetGallery() {
        if (!root.widgetGalleryVisible) {
            return
        }
        if (!ipcSocket.connected) {
            root.widgetGalleryVisible = false
            return
        }
        root.sendCommand({ type: "toggle_widget_gallery" })
    }

    function requestSetWidgetEditMode(active) {
        const nextActive = Boolean(active)
        if (!ipcSocket.connected) {
            root.widgetEditModeActive = nextActive
            if (nextActive) {
                root.settingsHubVisible = false
                root.launcherVisible = false
                root.clipboardVisible = false
                root.widgetGalleryVisible = false
            }
            return
        }
        root.sendCommand({
            type: "set_widget_edit_mode",
            state: nextActive ? "active" : "inactive"
        })
    }

    function requestSetWidgetPlacement(kind, xPermille, yPermille, scalePercent, visibility) {
        const key = String(kind || "")
        const nextPlacement = {
            kind: key,
            x_permille: Math.max(0, Math.min(1000, Math.round(Number(xPermille || 0)))),
            y_permille: Math.max(0, Math.min(1000, Math.round(Number(yPermille || 0)))),
            scale_percent: Math.max(75, Math.min(175, Math.round(Number(scalePercent || 100)))),
            visibility: String(visibility || "visible") === "hidden" ? "hidden" : "visible"
        }
        const nextMap = Object.assign({}, root.widgetPlacements)
        nextMap[key] = nextPlacement
        root.widgetPlacements = nextMap
        root.sendCommand({
            type: "set_widget_placement",
            placement: nextPlacement
        })
    }

    function requestAddDesktopWidget(kind) {
        const key = String(kind || "")
        const cur = root.placementFor(key)
        const nextMap = Object.assign({}, root.widgetPlacements)
        nextMap[key] = Object.assign({}, cur, { visibility: "visible" })
        root.widgetPlacements = nextMap
        root.desktopWidgetsEnabled = true
        root.sendCommand({
            type: "add_desktop_widget",
            kind: key
        })
    }

    function requestRemoveDesktopWidget(kind) {
        const key = String(kind || "")
        const cur = root.placementFor(key)
        const nextMap = Object.assign({}, root.widgetPlacements)
        nextMap[key] = Object.assign({}, cur, { visibility: "hidden" })
        root.widgetPlacements = nextMap
        root.sendCommand({
            type: "remove_desktop_widget",
            kind: key
        })
    }

    function requestApplyWidgetLayoutPreset(preset) {
        const key = String(preset || "aether_classic")
        root.activeWidgetPreset = key
        root.desktopWidgetsEnabled = true
        root.sendCommand({
            type: "apply_widget_layout_preset",
            preset: key
        })
    }

    function applyDesktopWidgetsConfig(cfg) {
        if (!cfg) {
            return
        }
        root.desktopWidgetsEnabled = (String(cfg.enabled || "enabled") === "enabled")
        root.widgetsAutoSuspendGaming = (String(cfg.auto_suspend_in_gaming || "enabled") === "enabled")
        if (cfg.style_source && String(cfg.style_source.kind) === "custom_override") {
            root.widgetStyleSourceKind = "custom_override"
            if (cfg.style_source.surface_style) root.resolvedWidgetStyle = String(cfg.style_source.surface_style)
            if (cfg.style_source.gauge_style) root.resolvedGaugeStyle = String(cfg.style_source.gauge_style)
            if (cfg.style_source.accent_glow) root.resolvedGlowLevel = String(cfg.style_source.accent_glow)
        } else {
            root.widgetStyleSourceKind = "theme_default"
        }
        if (cfg.clock_widget) {
            root.clockWidgetEnabled = (String(cfg.clock_widget.enabled || "enabled") === "enabled")
            root.clockWidgetAnchor = String(cfg.clock_widget.anchor || "top_right")
            root.clockWidgetScale = Number(cfg.clock_widget.scale || 100)
            root.clockWidgetFormat = String(cfg.clock_widget.format || "hour24")
            const qs = cfg.clock_widget.quote_source
            if (qs && String(qs.kind) === "custom_override") {
                root.clockQuoteSourceKind = "custom_override"
                root.clockQuoteCustom = String(qs.quote || "")
                root.clockWidgetQuote = root.clockQuoteCustom
            } else {
                root.clockQuoteSourceKind = "theme_default"
                root.clockQuoteCustom = ""
            }
        }
        if (cfg.hardware_widget) {
            root.hwWidgetEnabled = (String(cfg.hardware_widget.enabled || "enabled") === "enabled")
            root.hwWidgetAnchor = String(cfg.hardware_widget.anchor || "top_left")
            root.hwWidgetScale = Number(cfg.hardware_widget.scale || 100)
        }
        if (cfg.media_widget !== undefined) {
            root.mediaWidgetEnabled = (String(cfg.media_widget) === "enabled")
        }
        if (cfg.network_widget !== undefined) {
            root.networkWidgetEnabled = (String(cfg.network_widget) === "enabled")
        }
        if (cfg.visualizer_widget !== undefined) {
            root.visualizerWidgetEnabled = (String(cfg.visualizer_widget) === "enabled")
        }
        if (cfg.visualizer_style !== undefined) {
            root.visualizerStyle = String(cfg.visualizer_style || "theme_default")
        }
        if (cfg.weather_widget !== undefined) {
            root.weatherWidgetEnabled = (String(cfg.weather_widget) === "enabled")
        }
        root.weatherLocation = cfg.weather_location ? String(cfg.weather_location) : ""
        if (cfg.notes_widget !== undefined) {
            root.notesWidgetEnabled = (String(cfg.notes_widget) === "enabled")
        }
        if (cfg.calendar_widget !== undefined) {
            root.calendarWidgetEnabled = (String(cfg.calendar_widget) === "enabled")
        }
        if (cfg.focus_timer_widget !== undefined) {
            root.focusTimerWidgetEnabled = (String(cfg.focus_timer_widget) === "enabled")
        }
        if (cfg.active_preset) {
            root.activeWidgetPreset = String(cfg.active_preset)
        }
        if (Array.isArray(cfg.placements) && cfg.placements.length > 0) {
            const nextMap = Object.assign({}, root.widgetPlacements)
            for (let i = 0; i < cfg.placements.length; i++) {
                const p = cfg.placements[i]
                if (p && p.kind) {
                    nextMap[String(p.kind)] = {
                        kind: String(p.kind),
                        x_permille: Number(p.x_permille || 0),
                        y_permille: Number(p.y_permille || 0),
                        scale_percent: Number(p.scale_percent || 100),
                        visibility: String(p.visibility || "visible")
                    }
                }
            }
            root.widgetPlacements = nextMap
        }
        if (cfg.pet_widget) {
            root.petWidgetEnabled = (String(cfg.pet_widget.enabled || "enabled") === "enabled")
            const src = cfg.pet_widget.asset_source
            if (src && String(src.kind) === "custom_override" && src.path) {
                root.petAssetSourceKind = "custom_override"
                root.petCustomPath = String(src.path)
            } else {
                root.petAssetSourceKind = "theme_default"
                root.petCustomPath = ""
            }
            root.petMotionMode = String(cfg.pet_widget.motion_mode || "patrol_bottom")
            root.petSpeed = Number(cfg.pet_widget.speed || 75)
            root.petScale = Number(cfg.pet_widget.scale || 100)
            root.petAnchor = String(cfg.pet_widget.anchor || "bottom_center")
        }
    }

    function handleIncomingFrame(rawLine) {
        const trimmed = rawLine.trim()
        if (trimmed.length === 0) {
            return
        }

        let envelope = null
        try {
            envelope = JSON.parse(trimmed)
        } catch (_err) {
            return
        }

        if (!envelope || !envelope.payload) {
            return
        }

        root.stateRevision = Number(envelope.state_revision || root.stateRevision)
        const payload = envelope.payload

        if (payload.type === "full_state_snapshot" && payload.state) {
            root.hydrateSnapshot(payload.state)
        } else if (payload.type === "theme_applied" && payload.theme_id) {
            root.activeTheme = String(payload.theme_id)
            root.requestFullSnapshot()
        } else if (payload.type === "wallpaper_updated" && payload.monitor && payload.wallpaper) {
            const nextWallpapers = Object.assign({}, root.wallpapersByMonitor)
            nextWallpapers[payload.monitor] = payload.wallpaper
            root.wallpapersByMonitor = nextWallpapers
        } else if (payload.type === "wallpaper_paused" && payload.monitor) {
            const nextPaused = Object.assign({}, root.pausedByMonitor)
            nextPaused[payload.monitor] = Boolean(payload.paused)
            root.pausedByMonitor = nextPaused
        } else if (payload.type === "wallpapers_gallery_updated" && Array.isArray(payload.wallpapers)) {
            root.availableWallpapers = payload.wallpapers
        } else if (payload.type === "eco_mode_changed") {
            root.ecoMode = Boolean(payload.enabled)
        } else if (payload.type === "system_metrics_updated") {
            root.applyMetrics(payload)
        } else if (payload.type === "widget_updated" && payload.id) {
            const nextWidgets = Object.assign({}, root.externalWidgets)
            nextWidgets[payload.id] = payload
            root.externalWidgets = nextWidgets
        } else if (payload.type === "widget_removed" && payload.id) {
            const remainingWidgets = Object.assign({}, root.externalWidgets)
            delete remainingWidgets[payload.id]
            root.externalWidgets = remainingWidgets
        } else if (payload.type === "build_updated") {
            root.activeBuild = payload
        } else if (payload.type === "settings_hub_toggled") {
            root.settingsHubVisible = (payload.state === "visible")
        } else if (payload.type === "keyboard_layout_changed" && payload.layout) {
            root.keyboardLayout = String(payload.layout)
        } else if (payload.type === "night_light_changed" && payload.state) {
            root.applyNightLightState(payload.state)
        } else if (payload.type === "performance_profile_changed" && payload.profile) {
            root.performanceProfile = String(payload.profile)
            root.ecoMode = (root.performanceProfile === "power_saver")
        } else if (payload.type === "pointer_accel_changed" && payload.profile) {
            root.pointerAccel = String(payload.profile)
        } else if (payload.type === "notification_mode_changed" && payload.mode) {
            root.doNotDisturb = (payload.mode === "do_not_disturb")
        } else if (payload.type === "caffeine_mode_changed" && payload.mode) {
            root.caffeineActive = (payload.mode === "active")
        } else if (payload.type === "workspace_state_changed") {
            root.activeWorkspace = Math.max(1, Number(payload.active_workspace || 1))
            if (Array.isArray(payload.occupied_workspaces)) {
                root.occupiedWorkspaces = payload.occupied_workspaces
            }
            root.activeWindowClass = payload.active_window_class
                ? String(payload.active_window_class)
                : ""
        } else if (payload.type === "ui_language_changed" && payload.language) {
            root.uiLanguage = String(payload.language)
        } else if (payload.type === "launcher_toggled") {
            root.launcherVisible = (payload.state === "visible")
        } else if (payload.type === "clipboard_toggled") {
            root.clipboardVisible = (payload.state === "visible")
        } else if (payload.type === "wallpaper_picker_toggled") {
            root.wallpaperPickerVisible = (payload.state === "visible")
            if (root.wallpaperPickerVisible) {
                root.requestFullSnapshot()
            }
        } else if (payload.type === "session_overlay_toggled") {
            root.sessionOverlayVisible = (payload.state === "visible")
        } else if (payload.type === "session_locked") {
            root.settingsHubVisible = false
            root.launcherVisible = false
            root.clipboardVisible = false
            root.wallpaperPickerVisible = false
            root.sessionOverlayVisible = false
            root.widgetGalleryVisible = false
            root.widgetEditModeActive = false
        } else if (payload.type === "session_unlocked" || payload.type === "lock_auth_status") {
            if (payload.auth_failures && typeof payload.auth_failures === "object") {
                root.failedAuthAttempts = Math.max(0, Number(payload.auth_failures.count || 0))
                root.lastFailedAuthUnix = Number(payload.auth_failures.last_failed_unix || 0)
            }
        } else if (payload.type === "auth_failure_telemetry_dismissed") {
            root.failedAuthAttempts = 0
            root.lastFailedAuthUnix = 0
        } else if (payload.type === "screenshot_session_opened") {
            root.screenshotSessionId = Number(payload.session_id || 0)
            root.screenshotImagePath = payload.image_path ? String(payload.image_path) : ""
            root.screenshotImageWidth = Math.max(1, Number(payload.image_width || 1))
            root.screenshotImageHeight = Math.max(1, Number(payload.image_height || 1))
            root.screenshotMode = payload.mode ? String(payload.mode) : "region_editor"
            root.screenshotSessionActive = root.screenshotImagePath.length > 0
        } else if (payload.type === "screenshot_session_closed") {
            root.screenshotSessionActive = false
            root.screenshotImagePath = ""
            root.screenshotSessionId = 0
        } else if (payload.type === "monitors_refreshed") {
            if (Array.isArray(payload.monitors)) {
                root.monitorList = payload.monitors
            }
            if (payload.vrr) {
                root.monitorVrrMode = String(payload.vrr)
            }
        } else if (payload.type === "monitor_config_pending_confirmation") {
            root.monitorConfirmName = payload.monitor ? String(payload.monitor) : ""
            root.monitorConfirmRemainingSecs = Math.max(0, Number(payload.remaining_secs || 0))
            root.monitorConfirmPending = root.monitorConfirmRemainingSecs > 0
        } else if (payload.type === "monitor_config_resolved") {
            root.monitorConfirmPending = false
            root.monitorConfirmRemainingSecs = 0
            root.monitorConfirmName = ""
            if (payload.outcome === "confirmed") {
                root.requestRefreshMonitors()
            }
        } else if (payload.type === "widget_gallery_toggled") {
            root.widgetGalleryVisible = (payload.state === "visible")
        } else if (payload.type === "widget_edit_mode_changed") {
            root.widgetEditModeActive = (payload.state === "active")
        } else if (payload.type === "notification_received" && payload.notification) {
            if (payload.disposition === "display_and_store" && !root.doNotDisturb) {
                root.pushActiveToast(payload.notification)
            }
        } else if (payload.type === "notification_history_updated") {
            if (Array.isArray(payload.notifications)) {
                root.notificationHistory = payload.notifications
            }
            if (payload.unread_count !== undefined) {
                root.unreadNotifications = Math.max(0, Number(payload.unread_count || 0))
            }
        } else if (payload.type === "favorite_apps_changed" && Array.isArray(payload.apps)) {
            root.favoriteApps = payload.apps
        } else if (payload.type === "pinned_dock_apps_changed" && Array.isArray(payload.apps)) {
            root.pinnedDockApps = payload.apps
        } else if (payload.type === "dock_mode_changed" && payload.mode) {
            root.dockMode = String(payload.mode)
        } else if (payload.type === "motion_preference_changed") {
            if (payload.preference) {
                root.motionPreference = String(payload.preference)
            }
            if (payload.effective_motion_ms !== undefined) {
                root.effectiveMotionMs = Number(payload.effective_motion_ms)
            }
            if (payload.game_mode) {
                root.gameModeActive = (payload.game_mode === "active")
            }
        } else if (payload.type === "sound_effects_mode_changed" && payload.mode) {
            root.soundEffectsEnabled = (payload.mode === "enabled")
        } else if (payload.type === "app_integrations_updated" && Array.isArray(payload.entries)) {
            root.appIntegrations = payload.entries
        } else if (payload.type === "desktop_widgets_config_changed" && payload.config) {
            root.applyDesktopWidgetsConfig(payload.config)
            root.resolvedPetAsset = payload.resolved_pet_asset ? String(payload.resolved_pet_asset) : ""
            if (payload.resolved_appearance) {
                root.resolvedWidgetStyle = String(payload.resolved_appearance.surface_style || "luminous_glass")
                root.resolvedGaugeStyle = String(payload.resolved_appearance.gauge_style || "radial_arc")
                root.resolvedGlowLevel = String(payload.resolved_appearance.glow_level || "subtle")
                root.clockWidgetQuote = String(payload.resolved_appearance.clock_quote || "")
                if (payload.resolved_appearance.visualizer_style) {
                    root.resolvedVisualizerStyle = String(payload.resolved_appearance.visualizer_style)
                }
            }
        } else if (payload.type === "cursor_config_changed") {
            if (payload.size !== undefined) {
                root.cursorSize = Math.max(16, Math.min(64, Number(payload.size || 24)))
            }
            if (payload.source && String(payload.source.kind) === "custom_theme" && payload.source.name) {
                root.cursorThemeSourceKind = "custom_theme"
                root.cursorCustomThemeName = String(payload.source.name)
            } else {
                root.cursorThemeSourceKind = "theme_default"
                root.cursorCustomThemeName = ""
            }
            if (payload.resolved_theme) {
                root.resolvedCursorTheme = String(payload.resolved_theme)
            }
            if (Array.isArray(payload.available_themes)) {
                root.availableCursorThemes = payload.available_themes
            }
        } else if (payload.type === "audio_spectrum_updated") {
            if (Array.isArray(payload.bands)) {
                root.audioSpectrumBands = payload.bands
            }
            root.audioSpectrumActive = (String(payload.state || "idle") === "active")
        } else if (payload.type === "desktop_widgets_runtime_state_changed" && payload.state) {
            root.desktopWidgetsState = String(payload.state)
        } else if (payload.type === "bar_layout_changed") {
            if (payload.style) {
                root.barStyle = String(payload.style)
            }
            if (payload.position) {
                root.barPosition = String(payload.position)
            }
        } else if (payload.type === "quick_notes_changed" && Array.isArray(payload.notes)) {
            root.quickNotes = payload.notes
        } else if (payload.type === "calendar_events_changed" && Array.isArray(payload.events)) {
            root.calendarEvents = payload.events
        } else if (payload.type === "system_details") {
            root.topProcesses = Array.isArray(payload.top_processes) ? payload.top_processes : []
            root.networkDetails = payload.network || null
        } else if (payload.type === "osd_triggered") {
            root.osdMuted = Boolean(payload.muted)
            root.triggerOsd(String(payload.kind || "volume"), Number(payload.value || 0))
        } else if (payload.type === "weather_updated") {
            root.applyWeatherStatePayload(payload.weather, payload.weather_state)
        } else if (payload.type === "error") {
            root.lastErrorMessage = String(payload.message || payload.code || "Error IPC")
        }
    }

    function applyMetrics(metrics) {
        root.cpuPercent = Number(metrics.cpu_percent || 0)
        root.ramUsedMib = Number(metrics.ram_used_mib || 0)
        root.ramTotalMib = Number(metrics.ram_total_mib || 0)
        root.ramPercent = Number(metrics.ram_percent || 0)
        root.cpuTempC = metrics.cpu_temp_c !== undefined && metrics.cpu_temp_c !== null
            ? Number(metrics.cpu_temp_c)
            : -1
        root.gpuTempC = metrics.gpu_temp_c !== undefined && metrics.gpu_temp_c !== null
            ? Number(metrics.gpu_temp_c)
            : -1
        root.gpuState = metrics.gpu_state ? String(metrics.gpu_state) : "suspended_rtd3"
        root.diskPercent = metrics.disk_percent !== undefined && metrics.disk_percent !== null
            ? Number(metrics.disk_percent)
            : -1
        const rx = Number(metrics.net_rx_kib_s || 0)
        const tx = Number(metrics.net_tx_kib_s || 0)
        root.netRxKibS = rx
        root.netTxKibS = tx
        root.netState = metrics.net_state ? String(metrics.net_state) : "disconnected"
        const nextRx = root.netRxHistory.slice(1)
        nextRx.push(rx)
        root.netRxHistory = nextRx
        const nextTx = root.netTxHistory.slice(1)
        nextTx.push(tx)
        root.netTxHistory = nextTx
    }

    function applyNightLightState(nlState) {
        if (nlState && nlState.state === "enabled") {
            root.nightLightEnabled = true
            if (nlState.temperature !== undefined && nlState.temperature !== null) {
                root.nightLightKelvin = Number(nlState.temperature)
            }
        } else {
            root.nightLightEnabled = false
        }
    }

    function hydrateSnapshot(state) {
        if (state.active_theme) {
            root.activeTheme = String(state.active_theme)
        }
        if (state.mode) {
            root.themeMode = String(state.mode)
        }
        if (state.accent_color) {
            root.accentColor = String(state.accent_color)
        }
        if (state.secondary_color) {
            root.secondaryColor = String(state.secondary_color)
        }
        if (state.tertiary_color) {
            root.tertiaryColor = String(state.tertiary_color)
        }
        if (state.palette_harmony) {
            root.paletteHarmony = String(state.palette_harmony)
        }
        if (Array.isArray(state.accents) && state.accents.length > 0) {
            root.accentPalette = state.accents
        } else if (state.accent_color) {
            root.accentPalette = [String(state.accent_color)]
        }
        if (Array.isArray(state.accent_slots) && state.accent_slots.length > 0) {
            root.accentSlots = state.accent_slots
        }
        if (Array.isArray(state.accent_text_slots) && state.accent_text_slots.length > 0) {
            root.accentTextSlots = state.accent_text_slots
        }
        if (state.accent_mode) {
            root.accentMode = String(state.accent_mode)
        }
        if (state.geometry) {
            root.geometryRounding = Number(state.geometry.rounding || 16)
            root.geometryBorderSize = Number(state.geometry.border_size || 2)
            root.geometryGapsOut = Number(state.geometry.gaps_out || 12)
        }
        if (Array.isArray(state.available_wallpapers)) {
            root.availableWallpapers = state.available_wallpapers
        }
        if (Array.isArray(state.available_themes)) {
            root.availableThemes = state.available_themes
        }
        root.ecoMode = Boolean(state.eco_mode)
        if (Array.isArray(state.serial_ports)) {
            root.serialPorts = state.serial_ports
        }
        if (state.keyboard_layout) {
            root.keyboardLayout = String(state.keyboard_layout)
        }
        if (state.night_light) {
            root.applyNightLightState(state.night_light)
        }
        if (state.performance_profile) {
            root.performanceProfile = String(state.performance_profile)
        }
        if (state.pointer_accel) {
            root.pointerAccel = String(state.pointer_accel)
        }
        if (state.notification_mode) {
            root.doNotDisturb = (state.notification_mode === "do_not_disturb")
        }
        if (state.caffeine_mode) {
            root.caffeineActive = (state.caffeine_mode === "active")
        }
        if (state.settings_hub) {
            root.settingsHubVisible = (state.settings_hub === "visible")
        }
        if (state.active_workspace !== undefined) {
            root.activeWorkspace = Math.max(1, Number(state.active_workspace || 1))
        }
        if (Array.isArray(state.occupied_workspaces)) {
            root.occupiedWorkspaces = state.occupied_workspaces
        }
        root.activeWindowClass = state.active_window_class
            ? String(state.active_window_class)
            : ""
        if (state.ui_language) {
            root.uiLanguage = String(state.ui_language)
        }
        if (state.launcher) {
            root.launcherVisible = (state.launcher === "visible")
        }
        if (state.clipboard) {
            root.clipboardVisible = (state.clipboard === "visible")
        }
        if (state.wallpaper_picker) {
            root.wallpaperPickerVisible = (state.wallpaper_picker === "visible")
        }
        if (state.session_overlay) {
            root.sessionOverlayVisible = (state.session_overlay === "visible")
        }
        if (state.screenshot_session && state.screenshot_session.image_path) {
            root.screenshotSessionId = Number(state.screenshot_session.session_id || 0)
            root.screenshotImagePath = String(state.screenshot_session.image_path)
            root.screenshotImageWidth = Math.max(1, Number(state.screenshot_session.image_width || 1))
            root.screenshotImageHeight = Math.max(1, Number(state.screenshot_session.image_height || 1))
            root.screenshotMode = String(state.screenshot_session.mode || "region_editor")
            root.screenshotSessionActive = true
        } else {
            root.screenshotSessionActive = false
            root.screenshotImagePath = ""
        }
        if (state.widget_gallery) {
            root.widgetGalleryVisible = (state.widget_gallery === "visible")
        }
        if (state.widget_edit_mode) {
            root.widgetEditModeActive = (state.widget_edit_mode === "active")
        }
        if (Array.isArray(state.notifications)) {
            root.notificationHistory = state.notifications
        }
        if (state.unread_notifications !== undefined) {
            root.unreadNotifications = Math.max(0, Number(state.unread_notifications || 0))
        }
        if (state.auth_failures && typeof state.auth_failures === "object") {
            root.failedAuthAttempts = Math.max(0, Number(state.auth_failures.count || 0))
            root.lastFailedAuthUnix = Number(state.auth_failures.last_failed_unix || 0)
        }
        if (Array.isArray(state.favorite_apps)) {
            root.favoriteApps = state.favorite_apps
        }
        if (Array.isArray(state.pinned_dock_apps)) {
            root.pinnedDockApps = state.pinned_dock_apps
        }
        if (state.dock_mode) {
            root.dockMode = String(state.dock_mode)
        }
        if (state.motion_preference) {
            root.motionPreference = String(state.motion_preference)
        }
        if (state.effective_motion_ms !== undefined) {
            root.effectiveMotionMs = Number(state.effective_motion_ms)
        }
        if (state.sound_effects_mode) {
            root.soundEffectsEnabled = (state.sound_effects_mode === "enabled")
        }
        if (state.game_mode) {
            root.gameModeActive = (state.game_mode === "active")
        }
        if (Array.isArray(state.app_integrations)) {
            root.appIntegrations = state.app_integrations
        }
        if (state.desktop_widgets) {
            root.applyDesktopWidgetsConfig(state.desktop_widgets)
        }
        if (state.desktop_widgets_state) {
            root.desktopWidgetsState = String(state.desktop_widgets_state)
        }
        root.resolvedPetAsset = state.resolved_pet_asset ? String(state.resolved_pet_asset) : ""
        root.resolvedFetchAsset = state.resolved_fetch_asset
            ? String(state.resolved_fetch_asset)
            : root.resolvedPetAsset
        if (state.resolved_widget_style) {
            root.resolvedWidgetStyle = String(state.resolved_widget_style)
        }
        if (state.resolved_gauge_style) {
            root.resolvedGaugeStyle = String(state.resolved_gauge_style)
        }
        if (state.resolved_visualizer_style) {
            root.resolvedVisualizerStyle = String(state.resolved_visualizer_style)
        }
        if (state.cursor_size !== undefined) {
            root.cursorSize = Math.max(16, Math.min(64, Number(state.cursor_size || 24)))
        }
        if (state.cursor_theme_source && String(state.cursor_theme_source.kind) === "custom_theme" && state.cursor_theme_source.name) {
            root.cursorThemeSourceKind = "custom_theme"
            root.cursorCustomThemeName = String(state.cursor_theme_source.name)
        } else {
            root.cursorThemeSourceKind = "theme_default"
            root.cursorCustomThemeName = ""
        }
        if (state.resolved_cursor_theme) {
            root.resolvedCursorTheme = String(state.resolved_cursor_theme)
        }
        if (Array.isArray(state.available_cursor_themes)) {
            root.availableCursorThemes = state.available_cursor_themes
        }
        root.wallpaperTransitionShader = state.wallpaper_transition_shader
            ? String(state.wallpaper_transition_shader)
            : ""
        if (state.resolved_glow_level) {
            root.resolvedGlowLevel = String(state.resolved_glow_level)
        }
        if (state.resolved_clock_quote !== undefined) {
            root.clockWidgetQuote = String(state.resolved_clock_quote)
        }
        if (state.bar_style) {
            root.barStyle = String(state.bar_style)
        }
        if (state.bar_position) {
            root.barPosition = String(state.bar_position)
        }
        if (Array.isArray(state.quick_notes)) {
            root.quickNotes = state.quick_notes
        }
        if (Array.isArray(state.calendar_events)) {
            root.calendarEvents = state.calendar_events
        }
        root.applyWeatherStatePayload(state.weather, state.weather_state)
        if (state.wallpapers) {
            root.wallpapersByMonitor = state.wallpapers
            const pausedMap = {}
            const keys = Object.keys(state.wallpapers)
            for (let i = 0; i < keys.length; i++) {
                const monitor = keys[i]
                pausedMap[monitor] = Boolean(state.wallpapers[monitor].paused)
            }
            root.pausedByMonitor = pausedMap
        }
    }

    Socket {
        id: ipcSocket
        path: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/aether/aether.sock"
        connected: true

        onConnectionStateChanged: {
            if (ipcSocket.connected) {
                reconnectTimer.stop()
                root.backoffMs = root.minBackoffMs
                root.requestFullSnapshot()
            } else {
                reconnectTimer.interval = root.backoffMs
                reconnectTimer.start()
                root.backoffMs = Math.min(root.backoffMs * 2, root.maxBackoffMs)
            }
        }

        parser: SplitParser {
            onRead: function (data) {
                root.handleIncomingFrame(data)
            }
        }
    }

    Timer {
        id: reconnectTimer
        repeat: false
        running: false
        interval: root.minBackoffMs
        onTriggered: {
            if (!ipcSocket.connected) {
                ipcSocket.connected = true
            }
        }
    }
}
