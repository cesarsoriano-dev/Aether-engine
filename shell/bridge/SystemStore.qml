import QtQuick
import "StateDiff.js" as StateDiff

QtObject {
    id: store

    property var sendCommandFn: null
    property var isConnectedFn: null

    property bool ecoMode: false
    property var serialPorts: []
    property int failedAuthAttempts: 0
    property double lastFailedAuthUnix: 0

    property var monitorList: []
    property string monitorVrrMode: "off"
    property bool monitorConfirmPending: false
    property string monitorConfirmName: ""
    property int monitorConfirmRemainingSecs: 0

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
    property bool audioReactiveActive: false
    property real audioEnergy: 0.0
    property var appIntegrations: []
    property string barStyle: "floating_islands"
    property string barPosition: "top"

    property var topProcesses: []
    property var topCpuProcesses: []
    property var topMemProcesses: []
    property string lastProcessSignalStatus: ""
    property var networkDetails: null
    property string keyboardLayout: "us"
    property bool nightLightEnabled: false
    property int nightLightKelvin: 3400
    property string performanceProfile: "balanced"
    property string pointerAccel: "adaptive"
    property bool doNotDisturb: false
    property bool caffeineActive: false
    property string uiLanguage: "es-419"
    readonly property bool isRtl: {
        const lower = String(store.uiLanguage || "").trim().toLowerCase()
        return lower === "ar" || lower.indexOf("ar-") === 0 || lower.indexOf("ar_") === 0
    }
    readonly property int textDirection: store.isRtl ? Qt.RightToLeft : Qt.LeftToRight
    property int activeWorkspace: 1
    property var occupiedWorkspaces: [1]
    property bool specialWorkspaceActive: false
    property string specialWorkspaceName: ""
    property int specialWorkspaceWindowCount: 0
    property var niriStrip: ({
        workspaces: [],
        activeColumns: [],
        focusedColumnIndex: -1,
        floatingWindowCount: 0,
        overviewOpen: false
    })
    property var swayState: ({
        bindingMode: "default",
        focusedLayout: "unknown",
        focusedMarks: [],
        workspaces: [],
        scratchpadCount: 0,
        isSwayfx: false
    })
    property var swayScratchpadEntries: []
    property var labwcTaskbar: ({
        windows: [],
        desktopCount: 1,
        activeDesktop: 1,
        desktopNames: []
    })
    property var tagBitmaskState: ({
        focusedMask: 1,
        occupiedMask: 1,
        urgentMask: 0,
        tagCount: 9,
        layoutSymbol: "[]=",
        layoutNamespace: "",
        focusedTitle: ""
    })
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
    property var activeBuild: null

    property bool btAvailable: true
    property bool btPowered: false
    property bool btScanning: false
    property string btAdapterName: ""
    property var btDevices: []
    property string btError: ""
    property bool btLoading: false
    property string btBusyMac: ""
    property string btDeviceErrorMac: ""
    property string btDeviceErrorMessage: ""
    readonly property int btConnectedCount: {
        if (!Array.isArray(store.btDevices)) {
            return 0
        }
        let n = 0
        for (let i = 0; i < store.btDevices.length; i++) {
            if (store.btDevices[i] && store.btDevices[i].connected) {
                n += 1
            }
        }
        return n
    }

    property var btPeripherals: []
    property bool ddcAvailable: false
    property var ddcDisplays: []
    property string ddcError: ""
    property var powerControlState: ({
        available: false,
        writable: false,
        battery_name: "",
        current_percent: -1,
        threshold_percent: 100,
        tdp_profile: "balanced",
        platform_profile_available: false,
        platform_profile_writable: false
    })
    property string powerControlError: ""
    property var userProfile: ({
        display_name: "",
        avatar_path: "",
        avatar_static_path: "",
        avatar_thumb_path: "",
        avatar_is_animated: false,
        avatar_ring_style: "accent_ring",
        show_avatar_on_lockscreen: true,
        sync_dot_face: true,
        last_password_changed_unix: 0
    })
    property int userProfileRevision: 0
    property var accountSecurity: ({
        username: "",
        display_name: "",
        avatar_path: "",
        avatar_static_path: "",
        avatar_thumb_path: "",
        avatar_is_animated: false,
        avatar_ring_style: "accent_ring",
        show_avatar_on_lockscreen: true,
        sync_dot_face: true,
        compositor_name: "",
        display_server: "",
        keyboard_layout: "",
        pam_available: true,
        fingerprint_available: false,
        fido2_available: false,
        last_password_changed_display: "",
        last_password_changed_unix: 0,
        failed_unlock_count: 0,
        last_failed_unlock_unix: 0,
        backoff_remaining_secs: 0
    })
    property bool accountLoading: false
    property bool accountAvatarBusy: false
    property string accountAvatarError: ""
    property string passwordReauthToken: ""
    property bool passwordVerifyBusy: false
    property string passwordVerifyError: ""
    property int passwordBackoffSecs: 0
    property bool passwordChangeBusy: false
    property string passwordChangeStatusKind: ""
    property string passwordChangeStatusReason: ""
    property int passwordStatusRevision: 0
    property var terminalFetchHookStatus: ({ active_shell: "", active_installed: false, shells: [] })
    property bool terminalFetchHookBusy: false
    property string terminalFetchHookError: ""
    property bool netAvailable: true
    property bool wifiEnabled: true
    property string wifiActiveSsid: ""
    property string netActiveIface: ""
    property bool ethernetConnected: false
    property string netIpv4: ""
    property var wifiNetworks: []
    property var vpnProfiles: []
    property var tailscaleState: ({ available: false, active: false })
    property string vpnBusyId: ""
    property var localDevPorts: []
    property var devPowerSnapshot: ({ power_profile: "balanced", vpn_connections: [], active_dev_ports: [] })
    property var devPowerVpnConnections: []
    property var devPowerActivePorts: []
    property bool devPowerVpnBusy: false
    property string wifiQrSsid: ""
    property string wifiQrSvgUri: ""
    property string wifiQrError: ""
    property bool wifiQrLoading: false
    property string netError: ""
    property bool audioAvailable: true
    property var audioSinks: []
    property var audioSources: []
    property var audioStreams: []
    property var rnnoiseState: ({ available: false, active: false })
    property string audioError: ""
    property int audioMasterVolume: 50
    property bool audioMasterMuted: false
    property string audioMasterSinkName: ""
    property bool audioMasterHydrated: false
    property var notificationRules: []
    property real notificationSnoozeUntilUnix: 0
    property string regionalTimeFormat: "auto"
    property string regionalTempUnit: "auto"
    property string regionalWeekStart: "auto"
    property string colorVisionProfile: "normal"
    property bool highContrastMode: false
    property int fontScalePercent: 100
    readonly property real fontScaleFactor: Math.max(90, Math.min(140, store.fontScalePercent)) / 100.0
    function scaledFontPx(basePx) {
        const n = Number(basePx)
        if (!isFinite(n) || n <= 0) return 12
        return Math.max(8, Math.round(n * store.fontScaleFactor))
    }
    readonly property string effectiveTimeFormat: {
        if (store.regionalTimeFormat === "hour12" || store.regionalTimeFormat === "hour24") {
            return store.regionalTimeFormat
        }
        return String(store.uiLanguage || "").toLowerCase() === "en" ? "hour12" : "hour24"
    }
    readonly property string effectiveTempUnit: {
        if (store.regionalTempUnit === "celsius" || store.regionalTempUnit === "fahrenheit") {
            return store.regionalTempUnit
        }
        return String(store.uiLanguage || "").toLowerCase() === "en" ? "fahrenheit" : "celsius"
    }
    readonly property string effectiveWeekStart: {
        if (store.regionalWeekStart === "monday" || store.regionalWeekStart === "sunday") {
            return store.regionalWeekStart
        }
        return String(store.uiLanguage || "").toLowerCase() === "en" ? "sunday" : "monday"
    }

    function formatTemp(tempC, includeLetter) {
        const n = Number(tempC)
        if (!isFinite(n)) return "--"
        const isF = store.effectiveTempUnit === "fahrenheit"
        const val = isF ? Math.round((n * 9.0 / 5.0) + 32.0) : Math.round(n)
        if (includeLetter === false) return val + "°"
        return val + (isF ? "°F" : "°C")
    }

    function formatClockShort(dateObj) {
        if (!dateObj) return "--:--"
        const h = dateObj.getHours()
        const mm = String(dateObj.getMinutes()).padStart(2, "0")
        if (store.effectiveTimeFormat === "hour12") {
            const ap = h >= 12 ? "PM" : "AM"
            const h12 = h % 12 === 0 ? 12 : (h % 12)
            return String(h12).padStart(2, "0") + ":" + mm + " " + ap
        }
        return String(h).padStart(2, "0") + ":" + mm
    }
    property bool wifiLoading: false
    property bool wifiScanning: false
    property bool wifiPowerBusy: false
    property string powerActionError: ""
    property string wifiConnectingSsid: ""
    property string wifiAuthErrorSsid: ""
    property string wifiAuthErrorMessage: ""
    property int wifiActionRevision: 0
    property bool wifiLastActionOk: false
    readonly property int wifiActiveSignal: {
        if (!Array.isArray(store.wifiNetworks)) {
            return -1
        }
        for (let i = 0; i < store.wifiNetworks.length; i++) {
            const net = store.wifiNetworks[i]
            if (net && net.in_use) {
                return Number(net.signal || 0)
            }
        }
        return -1
    }

    function emitCommand(cmd) {
        if (store.sendCommandFn) {
            store.sendCommandFn(cmd)
        }
    }

    function isConnected() {
        return Boolean(store.isConnectedFn && store.isConnectedFn())
    }

    function applyAudioSpectrum(payload) {
        const active = typeof payload.audio_reactive_active === "boolean"
            ? payload.audio_reactive_active
            : (String(payload.state || "idle") === "active")
        const rawMilli = Number(payload.audio_energy_milli || 0)
        const nextEnergy = active && isFinite(rawMilli)
            ? Math.max(0.0, Math.min(1.0, rawMilli / 1000.0))
            : 0.0
        StateDiff.setBool(store, "audioReactiveActive", active)
        StateDiff.setScalar(store, "audioEnergy", nextEnergy)
    }

    function clearError() {
        StateDiff.setScalar(store, "lastErrorMessage", "")
    }

    function isWorkspaceOccupied(wsId) {
        return Array.isArray(store.occupiedWorkspaces) && store.occupiedWorkspaces.indexOf(wsId) !== -1
    }

    function isFavoriteApp(appId) {
        return Array.isArray(store.favoriteApps) && store.favoriteApps.indexOf(String(appId)) !== -1
    }

    function isPinnedDockApp(appId) {
        return Array.isArray(store.pinnedDockApps) && store.pinnedDockApps.indexOf(String(appId)) !== -1
    }

    function requestSetEcoMode(enabled) {
        store.emitCommand({ type: "set_eco_mode", enabled: Boolean(enabled) })
    }

    function requestDismissFailedAuthTelemetry() {
        StateDiff.setScalar(store, "failedAuthAttempts", 0)
        StateDiff.setScalar(store, "lastFailedAuthUnix", 0)
        if (store.isConnected()) {
            store.emitCommand({ type: "dismiss_auth_failure_telemetry" })
        }
    }

    function requestSetKeyboardLayout(layout) {
        const cleaned = String(layout || "").trim().toLowerCase()
        if (cleaned.length === 0) {
            return
        }
        store.clearError()
        store.emitCommand({ type: "set_keyboard_layout", layout: cleaned })
    }

    function requestSetNightLight(enabled, kelvin) {
        store.clearError()
        const clamped = Math.max(2500, Math.min(6500, Math.round(Number(kelvin || 3400))))
        const statePayload = enabled
            ? { state: "enabled", temperature: clamped }
            : { state: "disabled" }
        store.emitCommand({ type: "set_night_light", state: statePayload })
    }

    function requestSetPerformanceProfile(profile) {
        store.clearError()
        store.emitCommand({ type: "set_performance_profile", profile: String(profile) })
    }

    function requestSetPointerAccel(profile) {
        store.clearError()
        store.emitCommand({ type: "set_pointer_accel", profile: String(profile) })
    }

    function requestSetNotificationMode(dndEnabled) {
        store.clearError()
        store.emitCommand({
            type: "set_notification_mode",
            mode: dndEnabled ? "do_not_disturb" : "normal"
        })
    }

    function requestSetCaffeineMode(active) {
        store.clearError()
        store.emitCommand({
            type: "set_caffeine_mode",
            mode: active ? "active" : "inactive"
        })
    }

    function dispatchNiriAction(actionKind, extra) {
        if (!store.sendCommandFn || typeof actionKind !== "string" || actionKind.length === 0) {
            return
        }
        const actionObj = { kind: actionKind }
        if (extra && typeof extra === "object") {
            const keys = Object.keys(extra)
            for (let i = 0; i < keys.length; i++) {
                actionObj[keys[i]] = extra[keys[i]]
            }
        }
        store.sendCommandFn({
            type: "niri_action",
            action: actionObj
        })
    }

    function dispatchSwayAction(actionKind, extra) {
        if (!store.sendCommandFn || typeof actionKind !== "string" || actionKind.length === 0) {
            return
        }
        const actionObj = { kind: actionKind }
        if (extra && typeof extra === "object") {
            const keys = Object.keys(extra)
            for (let i = 0; i < keys.length; i++) {
                actionObj[keys[i]] = extra[keys[i]]
            }
        }
        store.sendCommandFn({
            type: "sway_action",
            action: actionObj
        })
    }

    function requestSwayScratchpadList() {
        if (store.sendCommandFn) {
            store.sendCommandFn({ type: "get_sway_scratchpad_list" })
        }
    }

    function focusSwayScratchpadCon(conId) {
        const numericId = Math.floor(Number(conId))
        if (!Number.isFinite(numericId) || numericId <= 0) {
            return
        }
        store.dispatchSwayAction("focus_scratchpad_con", { con_id: numericId })
    }

    function dispatchLabwcAction(actionKind, extra) {
        if (!store.sendCommandFn || typeof actionKind !== "string" || actionKind.length === 0) {
            return
        }
        const actionObj = { kind: actionKind }
        if (extra && typeof extra === "object") {
            const keys = Object.keys(extra)
            for (let i = 0; i < keys.length; i++) {
                actionObj[keys[i]] = extra[keys[i]]
            }
        }
        store.sendCommandFn({
            type: "labwc_action",
            action: actionObj
        })
    }

    function dispatchMangoAction(actionKind, extra) {
        if (!store.sendCommandFn || typeof actionKind !== "string" || actionKind.length === 0) {
            return
        }
        const actionObj = { kind: actionKind }
        if (extra && typeof extra === "object") {
            const keys = Object.keys(extra)
            for (let i = 0; i < keys.length; i++) {
                actionObj[keys[i]] = extra[keys[i]]
            }
        }
        store.sendCommandFn({
            type: "mango_action",
            action: actionObj
        })
    }

    function dispatchRiverAction(actionKind, extra) {
        if (!store.sendCommandFn || typeof actionKind !== "string" || actionKind.length === 0) {
            return
        }
        const actionObj = { kind: actionKind }
        if (extra && typeof extra === "object") {
            const keys = Object.keys(extra)
            for (let i = 0; i < keys.length; i++) {
                actionObj[keys[i]] = extra[keys[i]]
            }
        }
        store.sendCommandFn({
            type: "river_action",
            action: actionObj
        })
    }

    function requestToggleSpecialWorkspace(name) {
        if (store.sendCommandFn) {
            store.sendCommandFn({
                type: "toggle_special_workspace",
                name: (typeof name === "string" && name.trim().length > 0) ? name.trim() : "magic"
            })
        }
    }

    function requestSwitchWorkspace(workspaceId) {
        const target = Math.max(1, Math.round(Number(workspaceId || 1)))
        store.emitCommand({ type: "switch_workspace", id: target })
    }

    function requestMoveWindowToWorkspace(workspaceId) {
        const target = Math.max(1, Math.round(Number(workspaceId || 1)))
        store.emitCommand({ type: "move_window_to_workspace", id: target })
    }

    function requestSetUiLanguage(langCode) {
        const raw = String(langCode || "es-419").trim()
        const lower = raw.toLowerCase()
        let normalized = raw
        if (lower === "es-es" || lower === "es_es") {
            normalized = "es-ES"
        } else if (lower === "es" || lower === "es-419") {
            normalized = "es-419"
        } else if (lower === "zh" || lower === "zh-cn" || lower === "zh_cn" || lower === "zh-hans") {
            normalized = "zh-CN"
        }
        StateDiff.setScalar(store, "uiLanguage", normalized)
        store.emitCommand({ type: "set_ui_language", language: normalized })
    }

    function requestSetBarStyle(style) {
        const clean = String(style || "floating_islands")
        StateDiff.setScalar(store, "barStyle", clean)
        store.emitCommand({ type: "set_bar_style", style: clean })
    }

    function requestSetBarPosition(position) {
        const clean = String(position || "top")
        if (clean !== "top" && clean !== "left" && clean !== "right") {
            return
        }
        StateDiff.setScalar(store, "barPosition", clean)
        store.emitCommand({ type: "set_bar_position", position: clean })
    }

    function requestSystemDetails() {
        store.emitCommand({ type: "get_system_details" })
    }

    function requestGetDdcDisplays() {
        store.emitCommand({ type: "get_ddc_displays" })
    }

    function requestSetDdcBrightness(displayIndex, percent) {
        const idx = Math.max(1, Math.round(Number(displayIndex || 1)))
        const pct = Math.max(0, Math.min(100, Math.round(Number(percent || 0))))
        store.emitCommand({ type: "set_ddc_brightness", display_index: idx, percent: pct })
    }

    function requestGetPowerControlState() {
        store.emitCommand({ type: "get_power_control_state" })
    }

    function requestSetBatteryChargeThreshold(percent) {
        const pct = Math.max(20, Math.min(100, Math.round(Number(percent || 80))))
        store.emitCommand({ type: "set_battery_charge_threshold", percent: pct })
    }

    function requestSetTdpProfile(profile) {
        store.emitCommand({ type: "set_tdp_profile", profile: String(profile || "balanced") })
    }

    function pushActiveToast(notificationItem) {
        if (!notificationItem) {
            return
        }
        const next = [notificationItem].concat(store.activeToasts).slice(0, 4)
        store.activeToasts = next
    }

    function dismissActiveToast(id) {
        const numId = Number(id)
        const next = store.activeToasts.filter(function (item) {
            return Number(item.id) !== numId
        })
        StateDiff.setDeep(store, "activeToasts", next)
    }

    function requestRecordNotification(appName, summary, body, urgency) {
        const cleanApp = String(appName || "System").trim()
        const cleanSummary = String(summary || "").trim()
        const cleanBody = String(body || "").trim()
        const cleanUrgency = String(urgency || "normal").toLowerCase()
        const safeUrgency = (cleanUrgency === "low" || cleanUrgency === "critical") ? cleanUrgency : "normal"
        if (!store.isConnected()) {
            const localItem = {
                id: Date.now(),
                app_name: cleanApp.length > 0 ? cleanApp : "System",
                summary: cleanSummary,
                body: cleanBody,
                urgency: safeUrgency,
                timestamp_unix: Math.floor(Date.now() / 1000),
                read: "unread"
            }
            const nextHist = [localItem].concat(store.notificationHistory).slice(0, 30)
            store.notificationHistory = nextHist
            StateDiff.setScalar(store, "unreadNotifications", nextHist.filter(function (n) { return n.read !== "read" }).length)
            if (!store.doNotDisturb) {
                store.pushActiveToast(localItem)
            }
            return
        }
        store.emitCommand({
            type: "record_notification",
            app_name: cleanApp,
            summary: cleanSummary,
            body: cleanBody,
            urgency: safeUrgency
        })
    }

    function requestDismissNotificationHistoryItem(id) {
        const numId = Number(id)
        if (!store.isConnected()) {
            const filtered = store.notificationHistory.filter(function (item) { return Number(item.id) !== numId })
            StateDiff.setDeep(store, "notificationHistory", filtered)
            StateDiff.setScalar(store, "unreadNotifications", filtered.filter(function (n) { return n.read !== "read" }).length)
            return
        }
        store.emitCommand({ type: "dismiss_notification_history_item", id: numId })
    }

    function requestClearNotificationHistory() {
        if (!store.isConnected()) {
            StateDiff.setDeep(store, "notificationHistory", [])
            StateDiff.setScalar(store, "unreadNotifications", 0)
            return
        }
        store.emitCommand({ type: "clear_notification_history" })
    }

    function requestMarkNotificationsRead() {
        if (!store.isConnected()) {
            const updated = store.notificationHistory.map(function (item) {
                return Object.assign({}, item, { read: "read" })
            })
            StateDiff.setDeep(store, "notificationHistory", updated)
            StateDiff.setScalar(store, "unreadNotifications", 0)
            return
        }
        store.emitCommand({ type: "mark_notifications_read" })
    }

    function requestGetNotificationRules() {
        store.emitCommand({ type: "get_notification_rules" })
    }

    function requestUpsertNotificationRule(appFilter, keyword, action) {
        const cleanKw = String(keyword || "").trim()
        if (cleanKw.length === 0) return
        const cleanApp = String(appFilter || "").trim()
        const cmd = {
            type: "upsert_notification_rule",
            keyword: cleanKw,
            action: String(action || "store_silently") === "drop" ? "drop" : "store_silently"
        }
        if (cleanApp.length > 0) {
            cmd.app_filter = cleanApp
        }
        store.emitCommand(cmd)
    }

    function requestRemoveNotificationRule(id) {
        store.emitCommand({ type: "remove_notification_rule", id: Number(id) })
    }

    function requestSetNotificationRuleEnabled(id, enabled) {
        store.emitCommand({ type: "set_notification_rule_enabled", id: Number(id), enabled: Boolean(enabled) })
    }

    function requestDismissNotificationGroup(appName) {
        const clean = String(appName || "").trim()
        if (clean.length === 0) return
        store.emitCommand({ type: "dismiss_notification_group", app_name: clean })
    }

    function requestSetNotificationSnooze(minutes) {
        const clamped = Math.max(0, Math.min(240, Math.round(Number(minutes || 0))))
        store.emitCommand({ type: "set_notification_snooze", minutes: clamped })
    }

    function requestSetRegionalFormat(timeFmt, tempUnit, weekStart) {
        const tf = (timeFmt === "hour12" || timeFmt === "hour24") ? timeFmt : "auto"
        const tu = (tempUnit === "celsius" || tempUnit === "fahrenheit") ? tempUnit : "auto"
        const ws = (weekStart === "monday" || weekStart === "sunday") ? weekStart : "auto"
        StateDiff.setScalar(store, "regionalTimeFormat", tf)
        StateDiff.setScalar(store, "regionalTempUnit", tu)
        StateDiff.setScalar(store, "regionalWeekStart", ws)
        const settings = {}
        if (tf !== "auto") settings.time_format = tf
        if (tu !== "auto") settings.temp_unit = tu
        if (ws !== "auto") settings.week_start = ws
        store.emitCommand({ type: "set_regional_format", settings: settings })
    }

    function requestToggleFavoriteApp(appId) {
        const clean = String(appId || "").trim()
        if (clean.length === 0) {
            return
        }
        if (!store.isConnected()) {
            const copy = store.favoriteApps.slice()
            const idx = copy.indexOf(clean)
            if (idx >= 0) {
                copy.splice(idx, 1)
            } else {
                copy.push(clean)
            }
            store.favoriteApps = copy
            return
        }
        store.emitCommand({ type: "toggle_favorite_app", app_id: clean })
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
        StateDiff.setDeep(store, "pinnedDockApps", cleaned)
        store.emitCommand({ type: "set_pinned_dock_apps", apps: cleaned })
    }

    function requestTogglePinDockApp(appId) {
        const clean = String(appId || "").trim()
        if (clean.length === 0) {
            return
        }
        const copy = Array.isArray(store.pinnedDockApps) ? store.pinnedDockApps.slice() : []
        const idx = copy.indexOf(clean)
        if (idx >= 0) {
            copy.splice(idx, 1)
        } else {
            copy.push(clean)
        }
        store.requestSetPinnedDockApps(copy)
    }

    function requestSetDockMode(mode) {
        const normalized = String(mode || "intelli_hide")
        StateDiff.setScalar(store, "dockMode", normalized)
        store.emitCommand({ type: "set_dock_mode", mode: normalized })
    }

    function requestSetMotionPreference(preference) {
        const normalized = String(preference || "full")
        StateDiff.setScalar(store, "motionPreference", normalized)
        store.emitCommand({ type: "set_motion_preference", preference: normalized })
    }

    function requestSetSoundEffectsMode(enabled) {
        StateDiff.setBool(store, "soundEffectsEnabled", enabled)
        store.emitCommand({
            type: "set_sound_effects_mode",
            mode: enabled ? "enabled" : "muted"
        })
    }

    function requestPlaySound(eventName) {
        if (!store.soundEffectsEnabled || store.doNotDisturb || store.gameModeActive) {
            return
        }
        store.emitCommand({
            type: "play_system_sound",
            event: String(eventName || "volume_tick")
        })
    }

    function requestSyncAppIntegrations() {
        store.emitCommand({ type: "sync_app_integrations" })
    }

    function requestRefreshAppIntegrations() {
        store.emitCommand({ type: "get_app_integration_status" })
    }

    function requestRefreshMonitors() {
        store.clearError()
        store.emitCommand({ type: "refresh_monitors" })
    }

    function requestApplyMonitorConfig(monitorName, width, height, refreshHz, scaleFactor, vrrMode) {
        store.clearError()
        store.emitCommand({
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
        store.clearError()
        store.emitCommand({ type: "confirm_monitor_config" })
    }

    function requestRevertMonitorConfig() {
        store.clearError()
        store.emitCommand({ type: "revert_monitor_config" })
    }

    function requestBluetoothState() {
        StateDiff.setScalar(store, "btLoading", true)
        store.emitCommand({ type: "get_bluetooth_state" })
    }

    function requestToggleBluetoothPower(powered) {
        const nextVal = Boolean(powered)
        StateDiff.setScalar(store, "btLoading", true)
        StateDiff.setScalar(store, "btError", "")
        if (!nextVal) {
            StateDiff.setScalar(store, "btScanning", false)
        }
        store.emitCommand({ type: "toggle_bluetooth_power", powered: nextVal })
    }

    function requestBluetoothScan(enable) {
        const nextVal = Boolean(enable)
        StateDiff.setScalar(store, "btScanning", nextVal)
        store.emitCommand({ type: "bluetooth_scan", enable: nextVal })
    }

    function requestBluetoothConnect(mac) {
        const clean = String(mac || "").trim()
        if (clean.length === 0) return
        StateDiff.setScalar(store, "btBusyMac", clean)
        StateDiff.setScalar(store, "btDeviceErrorMac", "")
        StateDiff.setScalar(store, "btDeviceErrorMessage", "")
        store.emitCommand({ type: "bluetooth_connect", mac: clean })
    }

    function requestBluetoothDisconnect(mac) {
        const clean = String(mac || "").trim()
        if (clean.length === 0) return
        StateDiff.setScalar(store, "btBusyMac", clean)
        StateDiff.setScalar(store, "btDeviceErrorMac", "")
        StateDiff.setScalar(store, "btDeviceErrorMessage", "")
        store.emitCommand({ type: "bluetooth_disconnect", mac: clean })
    }

    function requestBluetoothPair(mac) {
        const clean = String(mac || "").trim()
        if (clean.length === 0) return
        StateDiff.setScalar(store, "btBusyMac", clean)
        StateDiff.setScalar(store, "btDeviceErrorMac", "")
        StateDiff.setScalar(store, "btDeviceErrorMessage", "")
        store.emitCommand({ type: "bluetooth_pair", mac: clean })
    }

    function requestBluetoothRemove(mac) {
        const clean = String(mac || "").trim()
        if (clean.length === 0) return
        StateDiff.setScalar(store, "btBusyMac", clean)
        StateDiff.setScalar(store, "btDeviceErrorMac", "")
        StateDiff.setScalar(store, "btDeviceErrorMessage", "")
        store.emitCommand({ type: "bluetooth_remove", mac: clean })
    }

    function clearPowerActionError() {
        StateDiff.setScalar(store, "powerActionError", "")
    }

    function requestNetworkState(rescan) {
        const wantRescan = Boolean(rescan)
        if (wantRescan) {
            StateDiff.setScalar(store, "wifiScanning", true)
        } else if (!Array.isArray(store.wifiNetworks) || store.wifiNetworks.length === 0) {
            StateDiff.setScalar(store, "wifiLoading", true)
        }
        store.emitCommand({ type: "get_network_state", rescan: wantRescan })
    }

    function requestCancelNetworkScan() {
        StateDiff.setScalar(store, "wifiScanning", false)
        StateDiff.setScalar(store, "wifiLoading", false)
        store.emitCommand({ type: "cancel_network_scan" })
    }

    function requestToggleWifiPower(enabled) {
        StateDiff.setScalar(store, "wifiPowerBusy", true)
        StateDiff.setScalar(store, "wifiScanning", false)
        StateDiff.setScalar(store, "netError", "")
        store.emitCommand({ type: "toggle_wifi_power", enabled: Boolean(enabled) })
    }

    function requestWifiConnect(ssid, password) {
        const clean = String(ssid || "")
        if (clean.length === 0) return
        StateDiff.setScalar(store, "wifiConnectingSsid", clean)
        StateDiff.setScalar(store, "wifiAuthErrorSsid", "")
        StateDiff.setScalar(store, "wifiAuthErrorMessage", "")
        const cmd = { type: "wifi_connect", ssid: clean }
        if (password !== undefined && password !== null && String(password).length > 0) {
            cmd.password = String(password)
        }
        store.emitCommand(cmd)
    }

    function requestWifiDisconnect(target) {
        const clean = String(target || "").trim()
        if (clean.length === 0) return
        StateDiff.setScalar(store, "wifiConnectingSsid", clean)
        store.emitCommand({ type: "wifi_disconnect", iface_or_ssid: clean })
    }

    function clearWifiAuthError() {
        StateDiff.setScalar(store, "wifiAuthErrorSsid", "")
        StateDiff.setScalar(store, "wifiAuthErrorMessage", "")
    }

    function requestWifiQr(ssid) {
        const clean = String(ssid || "")
        if (clean.length === 0) return
        StateDiff.setScalar(store, "wifiQrSsid", clean)
        StateDiff.setScalar(store, "wifiQrSvgUri", "")
        StateDiff.setScalar(store, "wifiQrError", "")
        StateDiff.setScalar(store, "wifiQrLoading", true)
        store.emitCommand({ type: "get_wifi_qr", ssid: clean })
    }

    function clearWifiQr() {
        StateDiff.setScalar(store, "wifiQrSsid", "")
        StateDiff.setScalar(store, "wifiQrSvgUri", "")
        StateDiff.setScalar(store, "wifiQrError", "")
        StateDiff.setScalar(store, "wifiQrLoading", false)
    }

    function requestToggleVpnProfile(id, enable) {
        const clean = String(id || "").trim()
        if (clean.length === 0) return
        StateDiff.setScalar(store, "vpnBusyId", clean)
        store.emitCommand({ type: "toggle_vpn_profile", id: clean, enable: Boolean(enable) })
    }

    function requestSetTailscaleActive(enable) {
        StateDiff.setScalar(store, "vpnBusyId", "tailscale")
        store.emitCommand({ type: "set_tailscale_active", enable: Boolean(enable) })
    }

    function requestToggleVpn(target) {
        const clean = String(target || "").trim()
        if (clean.length === 0) return
        StateDiff.setScalar(store, "vpnBusyId", clean)
        store.emitCommand({ type: "toggle_vpn", target: clean })
    }

    function requestGetLocalDevPorts(ports) {
        const list = Array.isArray(ports) ? ports : []
        store.emitCommand({ type: "get_local_dev_ports", ports: list })
    }

    function requestDevPowerSnapshot() {
        store.emitCommand({ type: "get_dev_power_snapshot" })
    }

    function requestToggleVpnWithBackend(backend, target, enable) {
        const cleanTarget = String(target || "").trim()
        const cleanBackend = String(backend || "none").trim()
        if (cleanBackend === "none" || cleanTarget.length === 0) return
        StateDiff.setBool(store, "devPowerVpnBusy", true)
        store.emitCommand({
            type: "toggle_vpn_with_backend",
            backend: cleanBackend,
            target: cleanTarget,
            enable: Boolean(enable)
        })
    }

    function requestPeripheralBatteries() {
        store.emitCommand({ type: "get_peripheral_batteries" })
    }

    function requestAudioMixerState() {
        store.emitCommand({ type: "get_audio_mixer_state" })
    }

    function requestAudioMixerWatch(active) {
        store.emitCommand({ type: "set_audio_mixer_watch", active: Boolean(active) })
    }

    function requestTopProcesses(limit) {
        const clamped = Math.max(1, Math.min(5, Math.round(Number(limit || 3))))
        store.emitCommand({ type: "get_top_processes", limit: clamped })
    }

    function requestSignalProcess(pid, forceKill) {
        store.lastProcessSignalStatus = ""
        store.emitCommand({
            type: "signal_process",
            pid: Math.round(Number(pid || 0)),
            force_kill: Boolean(forceKill)
        })
    }

    function requestSetAudioDeviceVolume(kind, id, percent) {
        store.emitCommand({
            type: "set_audio_device_volume",
            kind: String(kind),
            id: Number(id),
            percent: Math.max(0, Math.min(150, Math.round(Number(percent))))
        })
    }

    function requestSetAudioDeviceMute(kind, id, muted) {
        store.emitCommand({
            type: "set_audio_device_mute",
            kind: String(kind),
            id: Number(id),
            muted: Boolean(muted)
        })
    }

    function requestSetDefaultAudioDevice(kind, name) {
        const clean = String(name || "").trim()
        if (clean.length === 0) return
        store.emitCommand({ type: "set_default_audio_device", kind: String(kind), name: clean })
    }

    function requestSetStreamVolume(id, percent) {
        store.emitCommand({
            type: "set_stream_volume",
            id: Number(id),
            percent: Math.max(0, Math.min(150, Math.round(Number(percent))))
        })
    }

    function requestSetStreamMute(id, muted) {
        store.emitCommand({ type: "set_stream_mute", id: Number(id), muted: Boolean(muted) })
    }

    function requestMoveStreamToSink(streamId, sinkName) {
        const clean = String(sinkName || "").trim()
        if (clean.length === 0) return
        store.emitCommand({ type: "move_stream_to_sink", stream_id: Number(streamId), sink_name: clean })
    }

    function requestSetRnnoiseEnabled(enabled) {
        store.emitCommand({ type: "set_rnnoise_enabled", enabled: Boolean(enabled) })
    }

    function requestSetDefaultAudioVolume(percent) {
        const clamped = Math.max(0, Math.min(100, Math.round(Number(percent || 0))))
        StateDiff.setScalar(store, "audioMasterVolume", clamped)
        StateDiff.setScalar(store, "audioMasterHydrated", true)
        store.emitCommand({ type: "set_default_audio_volume", percent: clamped })
    }

    function requestStepDefaultAudioVolume(deltaPercent) {
        const delta = Math.max(-100, Math.min(100, Math.round(Number(deltaPercent || 0))))
        if (delta === 0) {
            return
        }
        const nextVol = Math.max(0, Math.min(100, store.audioMasterVolume + delta))
        StateDiff.setScalar(store, "audioMasterVolume", nextVol)
        StateDiff.setScalar(store, "audioMasterHydrated", true)
        store.emitCommand({ type: "step_default_audio_volume", delta_percent: delta })
    }

    function requestToggleDefaultAudioMute() {
        StateDiff.setScalar(store, "audioMasterMuted", !store.audioMasterMuted)
        StateDiff.setScalar(store, "audioMasterHydrated", true)
        store.emitCommand({ type: "toggle_default_audio_mute" })
    }

    function applyVolumeOsd(percent, muted) {
        const clamped = Math.max(0, Math.min(150, Math.round(Number(percent || 0))))
        let changed = StateDiff.setScalar(store, "audioMasterVolume", clamped)
        changed += StateDiff.setBool(store, "audioMasterMuted", Boolean(muted))
        changed += StateDiff.setScalar(store, "audioMasterHydrated", true)
        return changed
    }

    function syncMasterFromSinks(sinks) {
        if (!Array.isArray(sinks) || sinks.length === 0) {
            return 0
        }
        let chosen = sinks[0]
        for (let i = 0; i < sinks.length; i++) {
            if (sinks[i] && sinks[i].is_default) {
                chosen = sinks[i]
                break
            }
        }
        if (!chosen) {
            return 0
        }
        let changed = StateDiff.setInt(store, "audioMasterVolume", chosen.volume_percent, 0, 0, 150)
        changed += StateDiff.setBool(store, "audioMasterMuted", Boolean(chosen.muted))
        changed += StateDiff.setString(store, "audioMasterSinkName", chosen.description || chosen.name, "")
        changed += StateDiff.setScalar(store, "audioMasterHydrated", true)
        return changed
    }

    function requestOpenExternalManager(kind) {
        const safe = String(kind || "") === "bluetooth" ? "bluetooth" : "network"
        store.emitCommand({ type: "open_external_manager", manager: safe })
    }

    function requestGetAccountProfileSecurity() {
        StateDiff.setScalar(store, "accountLoading", true)
        store.emitCommand({ type: "get_account_profile_security" })
    }

    function requestUpdateUserProfile(displayName, ringStyle, showOnLockscreen, syncDotFace) {
        store.emitCommand({
            type: "update_user_profile",
            display_name: String(displayName || ""),
            avatar_ring_style: String(ringStyle || "accent_ring"),
            show_avatar_on_lockscreen: Boolean(showOnLockscreen),
            sync_dot_face: Boolean(syncDotFace)
        })
    }

    function requestSetUserAvatar(sourcePath, cropX, cropY, cropZoom, pixelArtMode) {
        StateDiff.setScalar(store, "accountAvatarBusy", true)
        StateDiff.setScalar(store, "accountAvatarError", "")
        store.emitCommand({
            type: "set_user_avatar",
            source_path: String(sourcePath || ""),
            crop_x: Number(cropX || 0.0),
            crop_y: Number(cropY || 0.0),
            crop_zoom: Number(cropZoom || 1.0),
            pixel_art_mode: Boolean(pixelArtMode)
        })
    }

    function requestClearUserAvatar() {
        StateDiff.setScalar(store, "accountAvatarBusy", true)
        StateDiff.setScalar(store, "accountAvatarError", "")
        store.emitCommand({ type: "clear_user_avatar" })
    }

    function requestVerifyCurrentPassword(currentPassword) {
        StateDiff.setScalar(store, "passwordVerifyBusy", true)
        StateDiff.setScalar(store, "passwordVerifyError", "")
        StateDiff.setScalar(store, "passwordChangeStatusKind", "")
        StateDiff.setScalar(store, "passwordChangeStatusReason", "")
        store.emitCommand({
            type: "verify_current_password",
            current_password: String(currentPassword || "")
        })
    }

    function requestChangeUserPassword(reauthToken, currentPassword, newPassword, confirmPassword) {
        StateDiff.setScalar(store, "passwordChangeBusy", true)
        StateDiff.setScalar(store, "passwordChangeStatusKind", "")
        StateDiff.setScalar(store, "passwordChangeStatusReason", "")
        store.emitCommand({
            type: "change_user_password",
            reauth_token: String(reauthToken || ""),
            current_password: String(currentPassword || ""),
            new_password: String(newPassword || ""),
            confirm_password: String(confirmPassword || "")
        })
    }

    function clearAccountPasswordState() {
        StateDiff.setScalar(store, "passwordReauthToken", "")
        StateDiff.setScalar(store, "passwordVerifyBusy", false)
        StateDiff.setScalar(store, "passwordVerifyError", "")
        StateDiff.setScalar(store, "passwordChangeBusy", false)
        StateDiff.setScalar(store, "passwordChangeStatusKind", "")
        StateDiff.setScalar(store, "passwordChangeStatusReason", "")
    }

    function requestGetTerminalFetchHookStatus() {
        StateDiff.setScalar(store, "terminalFetchHookError", "")
        store.emitCommand({ type: "get_terminal_fetch_hook_status" })
    }

    function requestSetTerminalFetchHook(enabled, shell) {
        StateDiff.setScalar(store, "terminalFetchHookBusy", true)
        StateDiff.setScalar(store, "terminalFetchHookError", "")
        store.emitCommand({
            type: "set_terminal_fetch_hook",
            enabled: Boolean(enabled),
            shell: String(shell || "auto")
        })
    }

    function applyMetrics(metrics) {
        let changed = 0
        changed += StateDiff.setInt(store, "cpuPercent", metrics.cpu_percent, 0)
        changed += StateDiff.setInt(store, "ramUsedMib", metrics.ram_used_mib, 0)
        changed += StateDiff.setInt(store, "ramTotalMib", metrics.ram_total_mib, 0)
        changed += StateDiff.setInt(store, "ramPercent", metrics.ram_percent, 0)
        const nextCpuTemp = metrics.cpu_temp_c !== undefined && metrics.cpu_temp_c !== null ? Number(metrics.cpu_temp_c) : -1
        const nextGpuTemp = metrics.gpu_temp_c !== undefined && metrics.gpu_temp_c !== null ? Number(metrics.gpu_temp_c) : -1
        const nextDisk = metrics.disk_percent !== undefined && metrics.disk_percent !== null ? Number(metrics.disk_percent) : -1
        changed += StateDiff.setScalar(store, "cpuTempC", Math.round(nextCpuTemp))
        changed += StateDiff.setScalar(store, "gpuTempC", Math.round(nextGpuTemp))
        changed += StateDiff.setString(store, "gpuState", metrics.gpu_state, "suspended_rtd3")
        changed += StateDiff.setScalar(store, "diskPercent", Math.round(nextDisk))
        const rx = Math.round(Number(metrics.net_rx_kib_s || 0))
        const tx = Math.round(Number(metrics.net_tx_kib_s || 0))
        changed += StateDiff.setScalar(store, "netRxKibS", rx)
        changed += StateDiff.setScalar(store, "netTxKibS", tx)
        changed += StateDiff.setString(store, "netState", metrics.net_state, "disconnected")
        const nextRx = store.netRxHistory.slice(1)
        nextRx.push(rx)
        changed += StateDiff.setDeep(store, "netRxHistory", nextRx)
        const nextTx = store.netTxHistory.slice(1)
        nextTx.push(tx)
        changed += StateDiff.setDeep(store, "netTxHistory", nextTx)
        return changed
    }

    function applyNightLightState(nlState) {
        let changed = 0
        if (nlState && nlState.state === "enabled") {
            changed += StateDiff.setScalar(store, "nightLightEnabled", true)
            if (nlState.temperature !== undefined && nlState.temperature !== null) {
                changed += StateDiff.setInt(store, "nightLightKelvin", nlState.temperature, 3400)
            }
        } else {
            changed += StateDiff.setScalar(store, "nightLightEnabled", false)
        }
        return changed
    }

    function hydrate(state) {
        let changed = 0
        changed += StateDiff.setBool(store, "ecoMode", state.eco_mode)
        if (Array.isArray(state.serial_ports)) {
            changed += StateDiff.setDeep(store, "serialPorts", state.serial_ports)
        }
        if (state.keyboard_layout) {
            changed += StateDiff.setString(store, "keyboardLayout", state.keyboard_layout, store.keyboardLayout)
        }
        if (state.night_light) {
            changed += store.applyNightLightState(state.night_light)
        }
        if (state.performance_profile) {
            changed += StateDiff.setString(store, "performanceProfile", state.performance_profile, store.performanceProfile)
        }
        if (state.pointer_accel) {
            changed += StateDiff.setString(store, "pointerAccel", state.pointer_accel, store.pointerAccel)
        }
        if (state.notification_mode) {
            changed += StateDiff.setBool(store, "doNotDisturb", state.notification_mode === "do_not_disturb")
        }
        if (state.caffeine_mode) {
            changed += StateDiff.setBool(store, "caffeineActive", state.caffeine_mode === "active")
        }
        if (state.active_workspace !== undefined) {
            changed += StateDiff.setInt(store, "activeWorkspace", state.active_workspace, 1, 1)
        }
        if (Array.isArray(state.occupied_workspaces)) {
            changed += StateDiff.setDeep(store, "occupiedWorkspaces", state.occupied_workspaces)
        }
        changed += StateDiff.setBool(store, "specialWorkspaceActive", Boolean(state.special_workspace_active))
        changed += StateDiff.setString(store, "specialWorkspaceName", state.special_workspace_name, "")
        changed += StateDiff.setInt(store, "specialWorkspaceWindowCount", state.special_workspace_window_count, 0, 0, 65535)
        if (state.niri_strip && typeof state.niri_strip === "object") {
            const ns = state.niri_strip
            changed += StateDiff.setDeep(store, "niriStrip", {
                workspaces: Array.isArray(ns.workspaces) ? ns.workspaces : [],
                activeColumns: Array.isArray(ns.active_columns) ? ns.active_columns : [],
                focusedColumnIndex: (ns.focused_column_index !== undefined && ns.focused_column_index !== null) ? ns.focused_column_index : -1,
                floatingWindowCount: Number(ns.floating_window_count || 0),
                overviewOpen: Boolean(ns.overview_open)
            })
        }
        if (state.sway_state && typeof state.sway_state === "object") {
            const ss = state.sway_state
            changed += StateDiff.setDeep(store, "swayState", {
                bindingMode: (typeof ss.binding_mode === "string" && ss.binding_mode.length > 0) ? ss.binding_mode : "default",
                focusedLayout: (typeof ss.focused_layout === "string" && ss.focused_layout.length > 0) ? ss.focused_layout : "unknown",
                focusedMarks: Array.isArray(ss.focused_marks) ? ss.focused_marks : [],
                workspaces: Array.isArray(ss.workspaces) ? ss.workspaces : [],
                scratchpadCount: Number(ss.scratchpad_count || 0),
                isSwayfx: Boolean(ss.is_swayfx)
            })
        }
        if (state.labwc_taskbar && typeof state.labwc_taskbar === "object") {
            const lt = state.labwc_taskbar
            changed += StateDiff.setDeep(store, "labwcTaskbar", {
                windows: Array.isArray(lt.windows) ? lt.windows : [],
                desktopCount: Math.max(1, Number(lt.desktop_count || 1)),
                activeDesktop: Math.max(1, Number(lt.active_desktop || 1)),
                desktopNames: Array.isArray(lt.desktop_names) ? lt.desktop_names : []
            })
        }
        if (state.tag_bitmask_state && typeof state.tag_bitmask_state === "object") {
            const tb = state.tag_bitmask_state
            changed += StateDiff.setDeep(store, "tagBitmaskState", {
                focusedMask: Number(tb.focused_mask || 0),
                occupiedMask: Number(tb.occupied_mask || 0),
                urgentMask: Number(tb.urgent_mask || 0),
                tagCount: Math.min(32, Math.max(1, Number(tb.tag_count || 9))),
                layoutSymbol: (typeof tb.layout_symbol === "string" && tb.layout_symbol.length > 0) ? tb.layout_symbol : "[]=",
                layoutNamespace: (typeof tb.layout_namespace === "string") ? tb.layout_namespace : "",
                focusedTitle: (typeof tb.focused_title === "string") ? tb.focused_title : ""
            })
        }

        changed += StateDiff.setString(store, "activeWindowClass", state.active_window_class, "")
        if (state.ui_language) {
            changed += StateDiff.setString(store, "uiLanguage", state.ui_language, store.uiLanguage)
        }
        if (state.regional_format && typeof state.regional_format === "object") {
            const rf = state.regional_format
            changed += StateDiff.setString(store, "regionalTimeFormat", rf.time_format || "auto", "auto")
            changed += StateDiff.setString(store, "regionalTempUnit", rf.temp_unit || "auto", "auto")
            changed += StateDiff.setString(store, "regionalWeekStart", rf.week_start || "auto", "auto")
        }
        if (Array.isArray(state.notifications)) {
            changed += StateDiff.setDeep(store, "notificationHistory", state.notifications)
        }
        if (state.unread_notifications !== undefined) {
            changed += StateDiff.setInt(store, "unreadNotifications", state.unread_notifications, 0, 0)
        }
        if (state.auth_failures && typeof state.auth_failures === "object") {
            changed += StateDiff.setInt(store, "failedAuthAttempts", state.auth_failures.count, 0, 0)
            changed += StateDiff.setScalar(store, "lastFailedAuthUnix", Number(state.auth_failures.last_failed_unix || 0))
        }
        if (Array.isArray(state.favorite_apps)) {
            changed += StateDiff.setDeep(store, "favoriteApps", state.favorite_apps)
        }
        if (Array.isArray(state.pinned_dock_apps)) {
            changed += StateDiff.setDeep(store, "pinnedDockApps", state.pinned_dock_apps)
        }
        if (state.dock_mode) {
            changed += StateDiff.setString(store, "dockMode", state.dock_mode, store.dockMode)
        }
        if (state.motion_preference) {
            changed += StateDiff.setString(store, "motionPreference", state.motion_preference, store.motionPreference)
        }
        if (state.effective_motion_ms !== undefined) {
            changed += StateDiff.setInt(store, "effectiveMotionMs", state.effective_motion_ms, 180, 0)
        }
        if (state.sound_effects_mode) {
            changed += StateDiff.setBool(store, "soundEffectsEnabled", state.sound_effects_mode === "enabled")
        }
        if (state.game_mode) {
            changed += StateDiff.setBool(store, "gameModeActive", state.game_mode === "active")
        }
        if (Array.isArray(state.app_integrations)) {
            changed += StateDiff.setDeep(store, "appIntegrations", state.app_integrations)
        }
        if (state.bar_style) {
            changed += StateDiff.setString(store, "barStyle", state.bar_style, store.barStyle)
        }
        if (state.bar_position) {
            changed += StateDiff.setString(store, "barPosition", state.bar_position, store.barPosition)
        }
        if (state.user_profile && typeof state.user_profile === "object") {
            const profChanged = StateDiff.setDeep(store, "userProfile", state.user_profile)
            if (profChanged > 0) {
                store.userProfileRevision = store.userProfileRevision + 1
                changed += profChanged + 1
            }
        }
        return changed
    }

    function handleEvent(payload) {
        if (payload.type === "eco_mode_changed") {
            let changed = StateDiff.setBool(store, "ecoMode", payload.enabled)
            changed += StateDiff.setString(
                store,
                "performanceProfile",
                payload.enabled ? "power_saver" : "balanced",
                store.performanceProfile
            )
            return { handled: true, mutations: changed }
        }
        if (payload.type === "system_metrics_updated") {
            return { handled: true, mutations: store.applyMetrics(payload) }
        }
        if (payload.type === "build_updated") {
            return { handled: true, mutations: StateDiff.setDeep(store, "activeBuild", payload) }
        }
        if (payload.type === "keyboard_layout_changed" && payload.layout) {
            return { handled: true, mutations: StateDiff.setString(store, "keyboardLayout", payload.layout, store.keyboardLayout) }
        }
        if (payload.type === "night_light_changed" && payload.state) {
            return { handled: true, mutations: store.applyNightLightState(payload.state) }
        }
        if (payload.type === "performance_profile_changed" && payload.profile) {
            let changed = StateDiff.setString(store, "performanceProfile", payload.profile, store.performanceProfile)
            changed += StateDiff.setBool(store, "ecoMode", store.performanceProfile === "power_saver")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "pointer_accel_changed" && payload.profile) {
            return { handled: true, mutations: StateDiff.setString(store, "pointerAccel", payload.profile, store.pointerAccel) }
        }
        if (payload.type === "notification_mode_changed" && payload.mode) {
            return { handled: true, mutations: StateDiff.setBool(store, "doNotDisturb", payload.mode === "do_not_disturb") }
        }
        if (payload.type === "caffeine_mode_changed" && payload.mode) {
            return { handled: true, mutations: StateDiff.setBool(store, "caffeineActive", payload.mode === "active") }
        }
        if (payload.type === "sway_state_changed" && payload.state && typeof payload.state === "object") {
            const ss = payload.state
            const mut = StateDiff.setDeep(store, "swayState", {
                bindingMode: (typeof ss.binding_mode === "string" && ss.binding_mode.length > 0) ? ss.binding_mode : "default",
                focusedLayout: (typeof ss.focused_layout === "string" && ss.focused_layout.length > 0) ? ss.focused_layout : "unknown",
                focusedMarks: Array.isArray(ss.focused_marks) ? ss.focused_marks : [],
                workspaces: Array.isArray(ss.workspaces) ? ss.workspaces : [],
                scratchpadCount: Number(ss.scratchpad_count || 0),
                isSwayfx: Boolean(ss.is_swayfx)
            })
            return { handled: true, mutations: mut }
        }
        if (payload.type === "sway_scratchpad_list") {
            const entries = Array.isArray(payload.entries) ? payload.entries : []
            return { handled: true, mutations: StateDiff.setDeep(store, "swayScratchpadEntries", entries) }
        }
        if (payload.type === "labwc_taskbar_changed" && payload.state && typeof payload.state === "object") {
            const lt = payload.state
            const mut = StateDiff.setDeep(store, "labwcTaskbar", {
                windows: Array.isArray(lt.windows) ? lt.windows : [],
                desktopCount: Math.max(1, Number(lt.desktop_count || 1)),
                activeDesktop: Math.max(1, Number(lt.active_desktop || 1)),
                desktopNames: Array.isArray(lt.desktop_names) ? lt.desktop_names : []
            })
            return { handled: true, mutations: mut }
        }
        if (payload.type === "tag_bitmask_state_changed" && payload.state && typeof payload.state === "object") {
            const tb = payload.state
            const mut = StateDiff.setDeep(store, "tagBitmaskState", {
                focusedMask: Number(tb.focused_mask || 0),
                occupiedMask: Number(tb.occupied_mask || 0),
                urgentMask: Number(tb.urgent_mask || 0),
                tagCount: Math.min(32, Math.max(1, Number(tb.tag_count || 9))),
                layoutSymbol: (typeof tb.layout_symbol === "string" && tb.layout_symbol.length > 0) ? tb.layout_symbol : "[]=",
                layoutNamespace: (typeof tb.layout_namespace === "string") ? tb.layout_namespace : "",
                focusedTitle: (typeof tb.focused_title === "string") ? tb.focused_title : ""
            })
            return { handled: true, mutations: mut }
        }
        if (payload.type === "workspace_state_changed") {
            let changed = StateDiff.setInt(store, "activeWorkspace", payload.active_workspace, 1, 1)
            if (Array.isArray(payload.occupied_workspaces)) {
                changed += StateDiff.setDeep(store, "occupiedWorkspaces", payload.occupied_workspaces)
            }
            changed += StateDiff.setString(store, "activeWindowClass", payload.active_window_class, "")
            changed += StateDiff.setBool(store, "specialWorkspaceActive", Boolean(payload.special_workspace_active))
            changed += StateDiff.setString(store, "specialWorkspaceName", payload.special_workspace_name, "")
            changed += StateDiff.setInt(store, "specialWorkspaceWindowCount", payload.special_workspace_window_count, 0, 0, 65535)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "ui_language_changed" && payload.language) {
            return { handled: true, mutations: StateDiff.setString(store, "uiLanguage", payload.language, store.uiLanguage) }
        }
        if (payload.type === "regional_format_changed" && payload.settings) {
            const rf = payload.settings
            let changed = StateDiff.setString(store, "regionalTimeFormat", rf.time_format || "auto", "auto")
            changed += StateDiff.setString(store, "regionalTempUnit", rf.temp_unit || "auto", "auto")
            changed += StateDiff.setString(store, "regionalWeekStart", rf.week_start || "auto", "auto")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "session_unlocked" || payload.type === "lock_auth_status") {
            let changed = 0
            if (payload.auth_failures && typeof payload.auth_failures === "object") {
                changed += StateDiff.setInt(store, "failedAuthAttempts", payload.auth_failures.count, 0, 0)
                changed += StateDiff.setScalar(store, "lastFailedAuthUnix", Number(payload.auth_failures.last_failed_unix || 0))
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "auth_failure_telemetry_dismissed") {
            let changed = StateDiff.setScalar(store, "failedAuthAttempts", 0)
            changed += StateDiff.setScalar(store, "lastFailedAuthUnix", 0)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "monitors_refreshed") {
            let changed = 0
            if (Array.isArray(payload.monitors)) {
                changed += StateDiff.setDeep(store, "monitorList", payload.monitors)
            }
            if (payload.vrr) {
                changed += StateDiff.setString(store, "monitorVrrMode", payload.vrr, store.monitorVrrMode)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "monitor_config_pending_confirmation") {
            let changed = StateDiff.setString(store, "monitorConfirmName", payload.monitor, "")
            changed += StateDiff.setInt(store, "monitorConfirmRemainingSecs", payload.remaining_secs, 0, 0)
            changed += StateDiff.setBool(store, "monitorConfirmPending", store.monitorConfirmRemainingSecs > 0)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "monitor_config_resolved") {
            let changed = StateDiff.setScalar(store, "monitorConfirmPending", false)
            changed += StateDiff.setScalar(store, "monitorConfirmRemainingSecs", 0)
            changed += StateDiff.setScalar(store, "monitorConfirmName", "")
            if (payload.outcome === "confirmed") {
                store.requestRefreshMonitors()
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "notification_received" && payload.notification) {
            if (payload.disposition === "display_and_store" && !store.doNotDisturb) {
                store.pushActiveToast(payload.notification)
                return { handled: true, mutations: 1 }
            }
            return { handled: true, mutations: 0 }
        }
        if (payload.type === "notification_history_updated") {
            let changed = 0
            if (Array.isArray(payload.notifications)) {
                changed += StateDiff.setDeep(store, "notificationHistory", payload.notifications)
            }
            if (payload.unread_count !== undefined) {
                changed += StateDiff.setInt(store, "unreadNotifications", payload.unread_count, 0, 0)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "favorite_apps_changed" && Array.isArray(payload.apps)) {
            return { handled: true, mutations: StateDiff.setDeep(store, "favoriteApps", payload.apps) }
        }
        if (payload.type === "pinned_dock_apps_changed" && Array.isArray(payload.apps)) {
            return { handled: true, mutations: StateDiff.setDeep(store, "pinnedDockApps", payload.apps) }
        }
        if (payload.type === "dock_mode_changed" && payload.mode) {
            return { handled: true, mutations: StateDiff.setString(store, "dockMode", payload.mode, store.dockMode) }
        }
        if (payload.type === "motion_preference_changed") {
            let changed = 0
            if (payload.preference) {
                changed += StateDiff.setString(store, "motionPreference", payload.preference, store.motionPreference)
            }
            if (payload.effective_motion_ms !== undefined) {
                changed += StateDiff.setInt(store, "effectiveMotionMs", payload.effective_motion_ms, 180, 0)
            }
            if (payload.game_mode) {
                changed += StateDiff.setBool(store, "gameModeActive", payload.game_mode === "active")
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "sound_effects_mode_changed" && payload.mode) {
            return { handled: true, mutations: StateDiff.setBool(store, "soundEffectsEnabled", payload.mode === "enabled") }
        }
        if (payload.type === "app_integrations_updated" && Array.isArray(payload.entries)) {
            return { handled: true, mutations: StateDiff.setDeep(store, "appIntegrations", payload.entries) }
        }
        if (payload.type === "bar_layout_changed") {
            let changed = 0
            if (payload.style) {
                changed += StateDiff.setString(store, "barStyle", payload.style, store.barStyle)
            }
            if (payload.position) {
                changed += StateDiff.setString(store, "barPosition", payload.position, store.barPosition)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "system_details") {
            let changed = StateDiff.setDeep(store, "topProcesses", Array.isArray(payload.top_processes) ? payload.top_processes : [])
            changed += StateDiff.setDeep(store, "networkDetails", payload.network || null)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "top_processes_snapshot") {
            let changed = StateDiff.setDeep(store, "topCpuProcesses", Array.isArray(payload.top_cpu) ? payload.top_cpu : [])
            changed += StateDiff.setDeep(store, "topMemProcesses", Array.isArray(payload.top_mem) ? payload.top_mem : [])
            return { handled: true, mutations: changed }
        }
        if (payload.type === "process_signal_result") {
            let statusKey = "signaled"
            if (!payload.ok) {
                const msg = String(payload.error || "").toLowerCase()
                if (msg.indexOf("protected") !== -1) {
                    statusKey = "protected"
                } else if (msg.indexOf("exit") !== -1) {
                    statusKey = "exited"
                } else {
                    statusKey = "protected"
                }
            }
            const changed = StateDiff.setString(store, "lastProcessSignalStatus", statusKey, "")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "bluetooth_state_updated" && payload.state) {
            const st = payload.state
            let changed = StateDiff.setBool(store, "btAvailable", st.available)
            changed += StateDiff.setBool(store, "btPowered", st.powered)
            changed += StateDiff.setBool(store, "btScanning", st.scanning)
            changed += StateDiff.setString(store, "btAdapterName", st.adapter_name, "")
            changed += StateDiff.setDeep(store, "btDevices", Array.isArray(st.devices) ? st.devices : [])
            changed += StateDiff.setDeep(store, "btPeripherals", Array.isArray(st.peripherals) ? st.peripherals : [])
            changed += StateDiff.setString(store, "btError", st.error, "")
            changed += StateDiff.setScalar(store, "btLoading", false)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "bluetooth_action_result") {
            let changed = StateDiff.setScalar(store, "btBusyMac", "")
            if (payload.ok) {
                changed += StateDiff.setScalar(store, "btDeviceErrorMac", "")
                changed += StateDiff.setScalar(store, "btDeviceErrorMessage", "")
            } else {
                changed += StateDiff.setString(store, "btDeviceErrorMac", payload.mac, "")
                changed += StateDiff.setString(store, "btDeviceErrorMessage", payload.error, "Bluetooth error")
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "network_state_updated" && payload.state) {
            const st = payload.state
            let changed = StateDiff.setBool(store, "netAvailable", st.available)
            changed += StateDiff.setBool(store, "wifiEnabled", st.wifi_enabled)
            changed += StateDiff.setBool(store, "wifiScanning", st.scanning)
            changed += StateDiff.setString(store, "wifiActiveSsid", st.active_ssid, "")
            changed += StateDiff.setString(store, "netActiveIface", st.active_iface, "")
            changed += StateDiff.setBool(store, "ethernetConnected", st.ethernet_connected)
            changed += StateDiff.setString(store, "netIpv4", st.ipv4, "")
            changed += StateDiff.setDeep(store, "wifiNetworks", Array.isArray(st.networks) ? st.networks : [])
            changed += StateDiff.setDeep(store, "vpnProfiles", Array.isArray(st.vpn_profiles) ? st.vpn_profiles : [])
            changed += StateDiff.setDeep(store, "tailscaleState", st.tailscale || ({ available: false, active: false }))
            changed += StateDiff.setString(store, "netError", st.error, "")
            changed += StateDiff.setScalar(store, "wifiLoading", false)
            changed += StateDiff.setScalar(store, "wifiPowerBusy", false)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "wifi_action_result") {
            let changed = StateDiff.setScalar(store, "wifiConnectingSsid", "")
            changed += StateDiff.setBool(store, "wifiLastActionOk", Boolean(payload.ok))
            if (payload.ok) {
                changed += StateDiff.setScalar(store, "wifiAuthErrorSsid", "")
                changed += StateDiff.setScalar(store, "wifiAuthErrorMessage", "")
            } else {
                changed += StateDiff.setString(store, "wifiAuthErrorSsid", payload.ssid, "")
                changed += StateDiff.setString(store, "wifiAuthErrorMessage", payload.error, "Connection failed")
            }
            store.wifiActionRevision = store.wifiActionRevision + 1
            return { handled: true, mutations: changed + 1 }
        }
        if (payload.type === "wifi_qr_generated") {
            let changed = StateDiff.setScalar(store, "wifiQrLoading", false)
            if (payload.ok && payload.svg_data_uri) {
                changed += StateDiff.setString(store, "wifiQrSsid", payload.ssid, "")
                changed += StateDiff.setString(store, "wifiQrSvgUri", payload.svg_data_uri, "")
                changed += StateDiff.setScalar(store, "wifiQrError", "")
            } else {
                changed += StateDiff.setScalar(store, "wifiQrSvgUri", "")
                changed += StateDiff.setString(store, "wifiQrError", payload.error, "QR unavailable")
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "vpn_action_result") {
            let changed = StateDiff.setScalar(store, "vpnBusyId", "")
            if (!payload.ok && payload.error) {
                changed += StateDiff.setString(store, "netError", payload.error, "")
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "local_dev_ports_snapshot") {
            const list = Array.isArray(payload.ports) ? payload.ports : []
            return { handled: true, mutations: StateDiff.setDeep(store, "localDevPorts", list) }
        }
        if (payload.type === "dev_power_snapshot_updated" && payload.snapshot) {
            const snap = payload.snapshot
            const vpns = Array.isArray(snap.vpn_connections) ? snap.vpn_connections : []
            const ports = Array.isArray(snap.active_dev_ports) ? snap.active_dev_ports : []
            let changed = StateDiff.setDeep(store, "devPowerSnapshot", snap)
            changed += StateDiff.setDeep(store, "devPowerVpnConnections", vpns)
            changed += StateDiff.setDeep(store, "devPowerActivePorts", ports)
            changed += StateDiff.setBool(store, "devPowerVpnBusy", false)
            if (snap.power_profile) {
                changed += StateDiff.setString(store, "performanceProfile", String(snap.power_profile), store.performanceProfile)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "peripheral_batteries_updated") {
            const list = Array.isArray(payload.peripherals) ? payload.peripherals : []
            return { handled: true, mutations: StateDiff.setDeep(store, "btPeripherals", list) }
        }
        if (payload.type === "audio_mixer_state_updated" && payload.state) {
            const st = payload.state
            const nextSinks = Array.isArray(st.sinks) ? st.sinks : []
            let changed = StateDiff.setBool(store, "audioAvailable", st.available)
            changed += StateDiff.setDeep(store, "audioSinks", nextSinks)
            changed += StateDiff.setDeep(store, "audioSources", Array.isArray(st.sources) ? st.sources : [])
            changed += StateDiff.setDeep(store, "audioStreams", Array.isArray(st.streams) ? st.streams : [])
            changed += StateDiff.setDeep(store, "rnnoiseState", st.rnnoise || ({ available: false, active: false }))
            changed += StateDiff.setString(store, "audioError", st.error, "")
            changed += store.syncMasterFromSinks(nextSinks)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "audio_mixer_action_result") {
            if (!payload.ok && payload.error) {
                return { handled: true, mutations: StateDiff.setString(store, "audioError", payload.error, "") }
            }
            return { handled: true, mutations: StateDiff.setScalar(store, "audioError", "") }
        }
        if (payload.type === "notification_rules_updated") {
            const list = Array.isArray(payload.rules) ? payload.rules : []
            return { handled: true, mutations: StateDiff.setDeep(store, "notificationRules", list) }
        }
        if (payload.type === "notification_snooze_updated") {
            const untilVal = Number(payload.until_unix || 0)
            return { handled: true, mutations: StateDiff.setScalar(store, "notificationSnoozeUntilUnix", untilVal > 0 ? untilVal : 0) }
        }
        if (payload.type === "ddc_displays_state" && payload.state) {
            const st = payload.state
            let changed = StateDiff.setBool(store, "ddcAvailable", st.available)
            changed += StateDiff.setDeep(store, "ddcDisplays", Array.isArray(st.displays) ? st.displays : [])
            changed += StateDiff.setString(store, "ddcError", st.error, "")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "power_control_state_updated" && payload.state) {
            let changed = StateDiff.setDeep(store, "powerControlState", payload.state)
            changed += StateDiff.setString(store, "powerControlError", payload.ok ? "" : (payload.error || ""), "")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "account_profile_security" && payload.snapshot) {
            const snap = payload.snapshot
            let changed = StateDiff.setDeep(store, "accountSecurity", snap)
            changed += StateDiff.setScalar(store, "accountLoading", false)
            changed += StateDiff.setDeep(store, "userProfile", {
                display_name: snap.display_name || "",
                avatar_path: snap.avatar_path || "",
                avatar_static_path: snap.avatar_static_path || "",
                avatar_thumb_path: snap.avatar_thumb_path || "",
                avatar_is_animated: Boolean(snap.avatar_is_animated),
                avatar_ring_style: snap.avatar_ring_style || "accent_ring",
                show_avatar_on_lockscreen: snap.show_avatar_on_lockscreen !== false,
                sync_dot_face: snap.sync_dot_face !== false,
                last_password_changed_unix: Number(snap.last_password_changed_unix || 0)
            })
            return { handled: true, mutations: changed }
        }
        if (payload.type === "user_profile_updated" && payload.profile) {
            const prof = payload.profile
            let changed = StateDiff.setDeep(store, "userProfile", prof)
            changed += StateDiff.setScalar(store, "accountAvatarBusy", false)
            changed += StateDiff.setScalar(store, "accountAvatarError", "")
            const nextSec = Object.assign({}, store.accountSecurity || {}, {
                display_name: prof.display_name || (store.accountSecurity && store.accountSecurity.username) || "",
                avatar_path: prof.avatar_path || "",
                avatar_static_path: prof.avatar_static_path || "",
                avatar_thumb_path: prof.avatar_thumb_path || "",
                avatar_is_animated: Boolean(prof.avatar_is_animated),
                avatar_ring_style: prof.avatar_ring_style || "accent_ring",
                show_avatar_on_lockscreen: prof.show_avatar_on_lockscreen !== false,
                sync_dot_face: prof.sync_dot_face !== false,
                last_password_changed_unix: Number(prof.last_password_changed_unix || 0)
            })
            changed += StateDiff.setDeep(store, "accountSecurity", nextSec)
            store.userProfileRevision = store.userProfileRevision + 1
            return { handled: true, mutations: changed + 1 }
        }
        if (payload.type === "password_reauth_verified") {
            let changed = StateDiff.setScalar(store, "passwordVerifyBusy", false)
            if (payload.ok && payload.reauth_token) {
                changed += StateDiff.setString(store, "passwordReauthToken", payload.reauth_token, "")
                changed += StateDiff.setScalar(store, "passwordVerifyError", "")
                changed += StateDiff.setScalar(store, "passwordBackoffSecs", 0)
            } else {
                changed += StateDiff.setScalar(store, "passwordReauthToken", "")
                changed += StateDiff.setString(store, "passwordVerifyError", payload.error_code, "invalid_current_password")
                changed += StateDiff.setInt(store, "passwordBackoffSecs", payload.retry_after_secs, 0, 0)
            }
            store.passwordStatusRevision = store.passwordStatusRevision + 1
            return { handled: true, mutations: changed + 1 }
        }
        if (payload.type === "password_change_result" && payload.status) {
            const st = payload.status
            let changed = StateDiff.setScalar(store, "passwordChangeBusy", false)
            changed += StateDiff.setScalar(store, "passwordReauthToken", "")
            changed += StateDiff.setString(store, "passwordChangeStatusKind", st.kind, "backend_error")
            changed += StateDiff.setString(store, "passwordChangeStatusReason", st.reason || st.message || "", "")
            changed += StateDiff.setInt(store, "passwordBackoffSecs", st.retry_after_secs, 0, 0)
            store.passwordStatusRevision = store.passwordStatusRevision + 1
            return { handled: true, mutations: changed + 1 }
        }
        if (payload.type === "terminal_fetch_hook_status" && payload.status) {
            let changed = StateDiff.setDeep(store, "terminalFetchHookStatus", payload.status)
            changed += StateDiff.setScalar(store, "terminalFetchHookBusy", false)
            changed += StateDiff.setScalar(store, "terminalFetchHookError", "")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "error") {
            const code = String(payload.code || "")
            let changed = StateDiff.setString(store, "lastErrorMessage", payload.message || code, "Error IPC")
            if (code === "set_user_avatar_failed" || code === "clear_user_avatar_failed" || code === "avatar_profile_dir_failed") {
                changed += StateDiff.setScalar(store, "accountAvatarBusy", false)
                changed += StateDiff.setString(store, "accountAvatarError", payload.message || code, "")
            }
            if (code === "terminal_hook_status_failed" || code === "terminal_hook_update_failed") {
                changed += StateDiff.setScalar(store, "terminalFetchHookBusy", false)
                changed += StateDiff.setString(store, "terminalFetchHookError", payload.message || code, "")
            }
            if (code === "vpn_toggle_failed") {
                changed += StateDiff.setBool(store, "devPowerVpnBusy", false)
            }
            if (code === "power_action_unavailable"
                || code === "power_action_failed"
                || code === "power_action_timeout"
                || code === "logout_failed"
                || code === "logout_spawn_failed"
                || code === "logout_timeout") {
                changed += StateDiff.setString(store, "powerActionError", payload.message || code, "")
            }
            return {
                handled: true,
                mutations: changed
            }
        }
        return { handled: false, mutations: 0 }
    }
}
