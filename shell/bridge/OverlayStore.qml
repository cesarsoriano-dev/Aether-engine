import QtQuick
import Quickshell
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
    property string launcherStyle: "classic"
    property string launcherPreviewStyle: ""
    readonly property string effectiveLauncherStyle: store.launcherPreviewStyle.length > 0
        ? store.launcherPreviewStyle
        : store.launcherStyle
    property var launcherModularConfig: ({
        blocks: [
            { id: "favorites", visible: true, size: "grid_2_col" },
            { id: "recents", visible: true, size: "list" },
            { id: "categories", visible: true, size: "grid_2_col" },
            { id: "recommended", visible: true, size: "list" },
            { id: "system", visible: true, size: "compact" }
        ]
    })
    property var launcherUsageRanking: ({ recents: [], frequent: [] })
    property string launcherShortcutLabel: "Super + Space"
    property bool commandPaletteVisible: false
    property bool clipboardVisible: false
    property var clipboardPins: []
    property string clipboardOcrBusyId: ""
    property string clipboardOcrMessage: ""
    property string clipboardOcrError: ""
    property int clipboardOcrRevision: 0
    property int clipboardSecretExpirySecs: 0
    property int clipboardSecretExpiryRevision: 0
    property bool filesVisible: false
    property var filesWindows: []
    property int nextFilesWindowId: 1
    property var filesWindowWatches: ({})
    property var filesAppendByWindow: ({})
    property var filesSnapshot: null
    signal filesWindowSnapshotReady(int windowId, var snapshot, bool appendPage)
    property var filesTrashEntries: []
    property var filesQuickLook: null
    property string filesActionError: ""
    property int filesActionRevision: 0
    property string filesClipboardMode: "copy"
    property var filesClipboardPaths: []
    property string filesOpenWithPath: ""
    property string filesOpenWithMime: ""
    property var filesOpenWithApps: []
    property var filesActionReport: null
    property var filesBatchReport: null
    property bool filesAppendNextPage: false
    property var filesUserDirs: null
    property var filesJobs: []
    property bool filesCanUndo: false
    property bool filesCanRedo: false
    property string filesUndoLabel: ""
    property string filesRedoLabel: ""
    property var filesArchiveCaps: ({ zip: false, unzip: false, tar: false, gzip: false, xz: false, zstd: false, seven_z: false })
    property var filesProperties: null
    property var filesMounts: []
    property bool filesUdisksAvailable: false
    property var filesSearchResults: null
    property bool filesSearchBusy: false
    property int filesSearchActiveId: 0
    property var filesBatchRenamePreview: null
    property var filesTransferSimulation: null
    property var filesGitStatus: null
    property var filesHashResult: null
    property var filesDuplicates: null
    property bool filesDuplicatesBusy: false
    property int filesDuplicatesActiveId: 0
    property var filesTerminalHistory: []
    property bool wallpaperPickerVisible: false
    property bool sessionOverlayVisible: false
    property bool widgetGalleryVisible: false
    property bool widgetEditModeActive: false
    property bool welcomeOverlayVisible: false
    property bool onboardingCompleted: true
    property int welcomeVersion: 0
    property string welcomeLaunchMode: "hidden"
    property string welcomeProfilePreset: "daily"
    property var preferredFileManager: ({ kind: "aether_files" })
    property var preferredTerminal: ({ kind: "auto" })
    property string devHudRepoPath: ""
    property var welcomeCapabilities: null
    property bool welcomeCapabilitiesLoading: false
    property string preferredFileManagerNotice: ""
    property var gamingProfiles: []
    property var gameSession: ({ active: false, steam_app_id: null, keyboard_lock_active: false, keyboard_lock_supported: false, keyboard_lock_escape_chord: "SUPER + SHIFT + Escape", last_restore_ms: null })
    property var monitorProfiles: []
    property string presentationMode: "extend"
    property string monitorTopologyKey: ""
    property var connectedMonitorFingerprints: []
    property bool monitorMirrorSupported: false
    property string activeMonitorProfileKey: ""
    property bool streamerMode: false
    property bool recorderActive: false
    property string recorderOutput: ""
    property var streamerPrivacy: ({ mask_ips: true, silence_notifications: true, hide_clipboard: true, guard_ssh_docker: true })
    property bool storeVisible: false
    property var storeCatalog: []
    property bool storeBusy: false
    property string storeMessage: ""
    property bool storeMessageIsError: false
    property int storeTotalMatching: 0
    property int storeTotalCatalog: 0
    property int storeInstalledCount: 0
    property int storePage: 0

    property bool screenshotBarOpen: false
    property bool screenshotCapturePending: false
    property string screenshotBarMode: "region_editor"
    property bool screenshotSessionActive: false
    property int screenshotSessionId: 0
    property string screenshotImagePath: ""
    property int screenshotImageWidth: 0
    property int screenshotImageHeight: 0
    property string screenshotMode: "region_editor"
    property var screenshotInitialCrop: null
    property bool screenshotOcrAvailable: false
    property string screenshotExternalEditor: ""
    property int screenshotDelaySecs: 0
    property int screenshotCountdownRemaining: 0
    property string screenshotCountdownMode: "region_editor"
    property var pinnedScreenshots: []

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
        changed += StateDiff.setScalar(store, "commandPaletteVisible", false)
        changed += StateDiff.setScalar(store, "clipboardVisible", false)
        changed += StateDiff.setScalar(store, "wallpaperPickerVisible", false)
        changed += StateDiff.setScalar(store, "sessionOverlayVisible", false)
        changed += StateDiff.setScalar(store, "widgetGalleryVisible", false)
        changed += StateDiff.setScalar(store, "widgetEditModeActive", false)
        changed += StateDiff.setScalar(store, "welcomeOverlayVisible", false)
        return changed
    }

    function requestOpenWelcome() {
        store.requestOpenWelcomeMode("full")
    }

    function requestOpenWelcomeMode(modeStr) {
        if (!store.isConnected()) {
            store.welcomeLaunchMode = modeStr || "full"
            store.welcomeOverlayVisible = true
            return
        }
        store.emitCommand({ type: "open_welcome", mode_override: modeStr || "full" })
    }

    function requestCloseWelcome() {
        if (!store.isConnected()) {
            store.welcomeOverlayVisible = false
            store.welcomeLaunchMode = "hidden"
            return
        }
        store.emitCommand({ type: "set_welcome_overlay", state: "hidden" })
    }

    function requestDismissWelcome(targetVersion) {
        const ver = Math.max(2, Math.round(Number(targetVersion || 2)))
        StateDiff.setInt(store, "welcomeVersion", ver, 2, 0, 99)
        StateDiff.setBool(store, "onboardingCompleted", true)
        StateDiff.setString(store, "welcomeLaunchMode", "hidden", "hidden")
        StateDiff.setBool(store, "welcomeOverlayVisible", false)
        if (store.isConnected()) {
            store.emitCommand({ type: "dismiss_welcome", target_version: ver })
        }
    }

    function requestCompleteOnboarding() {
        StateDiff.setInt(store, "welcomeVersion", 2, 2, 0, 99)
        StateDiff.setBool(store, "onboardingCompleted", true)
        StateDiff.setString(store, "welcomeLaunchMode", "hidden", "hidden")
        StateDiff.setBool(store, "welcomeOverlayVisible", false)
        if (store.isConnected()) {
            store.emitCommand({ type: "complete_onboarding" })
        }
    }

    function requestGetWelcomeCapabilities() {
        if (!store.isConnected()) {
            return
        }
        store.welcomeCapabilitiesLoading = true
        store.emitCommand({ type: "get_welcome_capabilities" })
    }

    function requestGetGamingStatus() {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({ type: "get_gaming_status" })
    }

    function requestUpsertGamingProfile(ruleObj) {
        if (!store.isConnected() || !ruleObj) {
            return
        }
        store.emitCommand({ type: "upsert_gaming_profile", rule: ruleObj })
    }

    function requestDeleteGamingProfile(appId) {
        if (!store.isConnected() || !appId) {
            return
        }
        store.emitCommand({ type: "delete_gaming_profile", steam_app_id: String(appId) })
    }

    function requestSetGameKeyboardLock(enabled) {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({ type: "set_game_keyboard_lock", enabled: Boolean(enabled) })
    }

    function requestGetMonitorProfiles() {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({ type: "get_monitor_profiles" })
    }

    function requestUpsertMonitorProfile(label, mode) {
        if (!store.isConnected()) {
            return
        }
        const cmd = { type: "upsert_monitor_profile", label: String(label || "") }
        if (mode) {
            cmd.presentation_mode = String(mode)
        }
        store.emitCommand(cmd)
    }

    function requestDeleteMonitorProfile(topologyKey) {
        if (!store.isConnected() || !topologyKey) {
            return
        }
        store.emitCommand({ type: "delete_monitor_profile", topology_key: String(topologyKey) })
    }

    function requestApplyMonitorProfile(topologyKey) {
        if (!store.isConnected() || !topologyKey) {
            return
        }
        store.emitCommand({ type: "apply_monitor_profile", topology_key: String(topologyKey) })
    }

    function requestSetPresentationMode(mode) {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({ type: "set_presentation_mode", mode: String(mode || "extend") })
    }

    function requestSetStreamerMode(active) {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({ type: "set_streamer_mode", active: Boolean(active) })
    }

    function requestToggleStreamerMode() {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({ type: "toggle_streamer_mode" })
    }

    function requestStopRecording() {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({ type: "stop_recording" })
    }

    function requestUpdateStreamerPrivacy(configObj) {
        if (!store.isConnected() || !configObj) {
            return
        }
        store.emitCommand({ type: "update_streamer_privacy_config", config: configObj })
    }

    function requestToggleStore() {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({ type: "toggle_store" })
    }

    function requestCloseStore() {
        if (!store.isConnected()) {
            store.storeVisible = false
            return
        }
        store.emitCommand({ type: "set_store_overlay", state: "hidden" })
    }

    function requestGetStoreCatalog(page, pageSize, filterMode, filterInstalled, filterSource, query) {
        if (!store.isConnected()) {
            return
        }
        store.storeBusy = true
        store.emitCommand({
            type: "get_store_catalog",
            page: Math.max(0, Number(page || 0)),
            page_size: Math.max(1, Number(pageSize || 24)),
            filter_mode: filterMode || "all",
            filter_installed: filterInstalled || "all",
            filter_source: filterSource || "all",
            query: query || ""
        })
    }

    function requestInstallStoreTheme(themeId) {
        if (!store.isConnected() || !themeId) {
            return
        }
        store.storeBusy = true
        store.storeMessage = ""
        store.emitCommand({ type: "install_store_theme", theme_id: String(themeId) })
    }

    function requestRemoveStoreTheme(themeId) {
        if (!store.isConnected() || !themeId) {
            return
        }
        store.storeBusy = true
        store.storeMessage = ""
        store.emitCommand({ type: "remove_installed_theme", theme_id: String(themeId) })
    }

    function clearStoreCatalog() {
        store.storeCatalog = []
        store.storeBusy = false
        store.storeMessage = ""
        store.storeMessageIsError = false
    }

    function clearStoreMessage() {
        store.storeMessage = ""
        store.storeMessageIsError = false
    }

    function clearWelcomeCapabilities() {
        store.welcomeCapabilities = null
        store.welcomeCapabilitiesLoading = false
    }

    function requestApplyWelcomeSetup(setupObj) {
        if (!store.isConnected() || !setupObj) {
            return
        }
        store.emitCommand({ type: "apply_welcome_setup", setup: setupObj })
    }

    function requestSetDefaultApps(fmObj, termObj, registerMime) {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({
            type: "set_default_apps",
            preferred_file_manager: fmObj || ({ kind: "aether_files" }),
            preferred_terminal: termObj || ({ kind: "auto" }),
            register_xdg_mime: Boolean(registerMime)
        })
    }

    function requestOpenPreferredFileManager() {
        if (store.isConnected()) {
            store.emitCommand({ type: "open_preferred_file_manager" })
        }
    }

    function requestLockSession() {
        store.closeAllForLock()
        if (store.isConnected()) {
            store.emitCommand({ type: "lock_session" })
        }
    }

    function requestLogoutSession() {
        store.closeAllForLock()
        if (store.isConnected()) {
            store.emitCommand({ type: "logout_session" })
        }
    }

    function requestSystemPowerAction(action) {
        const raw = String(action || "").trim().toLowerCase()
        const normalized = raw === "poweroff" ? "power_off" : raw
        if (normalized !== "suspend" && normalized !== "reboot" && normalized !== "power_off") {
            return
        }
        store.closeAllForLock()
        if (store.isConnected()) {
            store.emitCommand({ type: "system_power_action", action: normalized })
            return
        }
        const verb = normalized === "power_off" ? "poweroff" : normalized
        Quickshell.execDetached(["systemctl", verb])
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

    function normalizeLauncherStyleToken(raw) {
        const s = String(raw || "").trim().toLowerCase()
        if (s === "smartlist") {
            return "smart-list"
        }
        if (s === "classic" || s === "spotlight" || s === "categories" || s === "dock"
            || s === "smart-list" || s === "carousel" || s === "compact" || s === "modular") {
            return s
        }
        return "classic"
    }

    function getLauncherConfig() {
        if (!store.isConnected()) {
            return
        }
        store.emitCommand({ type: "get_launcher_config" })
    }

    function setLauncherStyle(style) {
        const normalized = store.normalizeLauncherStyleToken(style)
        StateDiff.setString(store, "launcherStyle", normalized, "classic")
        if (store.isConnected()) {
            store.emitCommand({ type: "set_launcher_style", style: normalized })
        }
    }

    function setLauncherPreviewStyle(styleOrEmpty) {
        const raw = String(styleOrEmpty || "").trim()
        const normalized = raw.length > 0 ? store.normalizeLauncherStyleToken(raw) : ""
        StateDiff.setString(store, "launcherPreviewStyle", normalized, "")
        if (store.isConnected()) {
            store.emitCommand({
                type: "set_launcher_preview_style",
                style: normalized.length > 0 ? normalized : null
            })
        }
    }

    function setLauncherModularConfig(config) {
        if (!config || !Array.isArray(config.blocks)) {
            return
        }
        StateDiff.setDeep(store, "launcherModularConfig", config)
        if (store.isConnected()) {
            store.emitCommand({ type: "set_launcher_modular_config", config: config })
        }
    }

    function resetLauncherModularConfig() {
        const fallback = {
            blocks: [
                { id: "favorites", visible: true, size: "grid_2_col" },
                { id: "recents", visible: true, size: "list" },
                { id: "categories", visible: true, size: "grid_2_col" },
                { id: "recommended", visible: true, size: "list" },
                { id: "system", visible: true, size: "compact" }
            ]
        }
        StateDiff.setDeep(store, "launcherModularConfig", fallback)
        if (store.isConnected()) {
            store.emitCommand({ type: "reset_launcher_modular_config" })
        }
    }

    function recordLauncherAppLaunch(desktopId) {
        const cleanId = String(desktopId || "").trim()
        if (cleanId.length === 0 || !store.isConnected()) {
            return
        }
        store.emitCommand({ type: "record_launcher_app_launch", desktop_id: cleanId })
    }

    function toggleCommandPalette() {
        if (!store.isConnected()) {
            store.commandPaletteVisible = !store.commandPaletteVisible
            if (store.commandPaletteVisible) {
                store.settingsHubVisible = false
                store.launcherVisible = false
                store.clipboardVisible = false
            }
            return
        }
        store.emitCommand({ type: "toggle_command_palette" })
    }

    function requestCloseCommandPalette() {
        if (!store.commandPaletteVisible) {
            return
        }
        if (!store.isConnected()) {
            store.commandPaletteVisible = false
            return
        }
        store.emitCommand({ type: "toggle_command_palette" })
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

    function openFilesWindow(initialPath) {
        const wid = store.nextFilesWindowId
        store.nextFilesWindowId = wid + 1
        const next = store.filesWindows.slice()
        next.push({ id: wid, initialPath: String(initialPath || "") })
        store.filesWindows = next
        store.filesVisible = true
        return wid
    }

    function requestNewFilesWindow(initialPath) {
        const clean = String(initialPath || "").trim()
        if (!store.isConnected()) {
            store.openFilesWindow(clean)
            return
        }
        const cmd = { type: "open_files_window" }
        if (clean.length > 0) {
            cmd.path = clean
        }
        store.emitCommand(cmd)
    }

    function syncAggregatedFilesWatches() {
        if (!store.isConnected()) {
            return
        }
        const seen = {}
        const merged = []
        const keys = Object.keys(store.filesWindowWatches || {})
        for (let i = 0; i < keys.length; i++) {
            const list = store.filesWindowWatches[keys[i]]
            if (!Array.isArray(list)) continue
            for (let j = 0; j < list.length; j++) {
                const p = String(list[j] || "").trim()
                if (p.length > 0 && !seen[p]) {
                    seen[p] = true
                    merged.push(p)
                }
            }
        }
        store.emitCommand({ type: "set_files_watches", paths: merged })
    }

    function setWindowFilesWatches(windowId, pathsList) {
        const key = String(windowId || 0)
        const nextMap = Object.assign({}, store.filesWindowWatches || {})
        if (Array.isArray(pathsList) && pathsList.length > 0) {
            nextMap[key] = pathsList.map(function(p) { return String(p || "") })
        } else {
            delete nextMap[key]
        }
        store.filesWindowWatches = nextMap
        store.syncAggregatedFilesWatches()
    }

    function closeFilesWindow(windowId) {
        const targetId = Number(windowId || 0)
        const next = []
        for (let i = 0; i < store.filesWindows.length; i++) {
            if (Number(store.filesWindows[i].id) !== targetId) {
                next.push(store.filesWindows[i])
            }
        }
        store.filesWindows = next
        const nextWatches = Object.assign({}, store.filesWindowWatches || {})
        delete nextWatches[String(targetId)]
        store.filesWindowWatches = nextWatches
        const nextAppend = Object.assign({}, store.filesAppendByWindow || {})
        delete nextAppend[String(targetId)]
        store.filesAppendByWindow = nextAppend
        if (next.length === 0) {
            store.filesVisible = false
            store.filesQuickLook = null
            store.filesSearchResults = null
            store.filesSearchBusy = false
            store.filesBatchRenamePreview = null
            if (store.isConnected()) {
                if (store.filesSearchActiveId > 0) {
                    store.emitCommand({ type: "files_search_cancel", request_id: store.filesSearchActiveId })
                }
                store.emitCommand({ type: "set_files_watches", paths: [] })
            }
        } else {
            store.syncAggregatedFilesWatches()
        }
    }

    function toggleFiles() {
        if (!store.isConnected()) {
            store.openFilesWindow("")
            return
        }
        store.emitCommand({ type: "open_files_window" })
    }

    function requestCloseFiles() {
        store.filesWindows = []
        store.filesWindowWatches = ({})
        store.filesAppendByWindow = ({})
        store.filesVisible = false
        store.filesQuickLook = null
        store.filesSearchResults = null
        store.filesSearchBusy = false
        store.filesBatchRenamePreview = null
        if (!store.isConnected()) {
            return
        }
        if (store.filesSearchActiveId > 0) {
            store.emitCommand({ type: "files_search_cancel", request_id: store.filesSearchActiveId })
        }
        store.emitCommand({ type: "set_files_watches", paths: [] })
    }

    function requestListFilesDir(pathStr, showHidden, sortBy, descending, filterQuery, offset, limit, windowId, dirsFirst) {
        if (!store.isConnected()) {
            return
        }
        const safeOffset = Math.max(0, Math.round(Number(offset || 0)))
        const safeLimit = Math.max(0, Math.round(Number(limit || 120)))
        const wid = Number(windowId || 0)
        if (wid > 0) {
            const nextMap = Object.assign({}, store.filesAppendByWindow || {})
            nextMap[String(wid)] = safeOffset > 0
            store.filesAppendByWindow = nextMap
        } else {
            store.filesAppendNextPage = safeOffset > 0
        }
        const cmd = {
            type: "list_files_dir",
            show_hidden: Boolean(showHidden),
            sort_by: String(sortBy || "name"),
            descending: Boolean(descending),
            dirs_first: dirsFirst === undefined ? true : Boolean(dirsFirst),
            offset: safeOffset,
            limit: safeLimit
        }
        if (wid > 0) {
            cmd.window_id = wid
        }
        const clean = String(pathStr || "").trim()
        if (clean.length > 0) {
            cmd.path = clean
        }
        const cleanFilter = String(filterQuery || "").trim()
        if (cleanFilter.length > 0) {
            cmd.filter_query = cleanFilter
        }
        store.emitCommand(cmd)
    }

    function requestFilesClipboardSet(pathsList, cut) {
        if (!store.isConnected() || !Array.isArray(pathsList) || pathsList.length === 0) {
            return
        }
        store.emitCommand({
            type: "files_clipboard_set",
            paths: pathsList.map(function(p) { return String(p) }),
            cut: Boolean(cut)
        })
    }

    function requestFilesClipboardPaste(destDir) {
        const clean = String(destDir || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({ type: "files_clipboard_paste", dest_dir: clean })
        }
    }

    function requestFilesDuplicate(pathsList) {
        if (!store.isConnected() || !Array.isArray(pathsList) || pathsList.length === 0) {
            return
        }
        store.emitCommand({
            type: "files_duplicate",
            paths: pathsList.map(function(p) { return String(p) })
        })
    }

    function requestFilesDeletePermanent(pathsList) {
        if (!store.isConnected() || !Array.isArray(pathsList) || pathsList.length === 0) {
            return
        }
        store.emitCommand({
            type: "files_delete_permanent",
            paths: pathsList.map(function(p) { return String(p) })
        })
    }

    function requestFilesCopyPath(pathStr, asUri) {
        const clean = String(pathStr || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({
                type: "files_copy_path_to_clipboard",
                path: clean,
                as_uri: Boolean(asUri)
            })
        }
    }

    function requestFilesCopyPaths(pathsList, mode, baseDir) {
        if (!store.isConnected() || !Array.isArray(pathsList) || pathsList.length === 0) {
            return
        }
        const cmd = {
            type: "files_copy_paths",
            paths: pathsList.map(function(p) { return String(p) }),
            mode: String(mode || "absolute")
        }
        const cleanBase = String(baseDir || "").trim()
        if (cleanBase.length > 0) {
            cmd.base_dir = cleanBase
        }
        store.emitCommand(cmd)
    }

    function requestFilesBatchOperate(operation, sourcesList, destDir, policy, applyToAll) {
        if (!store.isConnected() || !Array.isArray(sourcesList) || sourcesList.length === 0) {
            return
        }
        const cmd = {
            type: "files_batch_operate",
            operation: String(operation || "move"),
            sources: sourcesList.map(function(p) { return String(p) }),
            policy: String(policy || "rename"),
            apply_to_all: Boolean(applyToAll)
        }
        const cleanDest = String(destDir || "").trim()
        if (cleanDest.length > 0) {
            cmd.dest_dir = cleanDest
        }
        store.emitCommand(cmd)
    }

    function requestFilesOpenWithList(pathStr) {
        const clean = String(pathStr || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.filesOpenWithPath = clean
            store.filesOpenWithMime = ""
            store.filesOpenWithApps = []
            store.emitCommand({ type: "files_open_with_list", path: clean })
        }
    }

    function requestFilesOpenWithApp(pathStr, desktopId) {
        const cleanPath = String(pathStr || "").trim()
        const cleanId = String(desktopId || "").trim()
        if (cleanPath.length > 0 && cleanId.length > 0 && store.isConnected()) {
            store.emitCommand({
                type: "files_open_with_app",
                path: cleanPath,
                desktop_id: cleanId
            })
        }
    }

    function clearFilesOpenWith() {
        store.filesOpenWithPath = ""
        store.filesOpenWithMime = ""
        store.filesOpenWithApps = []
    }

    function requestFilesGetUserDirs() {
        if (store.isConnected()) {
            store.emitCommand({ type: "files_get_user_dirs" })
        }
    }

    function requestFilesEnqueueTransfer(sourcesList, destDir, cut) {
        if (store.isConnected() && Array.isArray(sourcesList) && sourcesList.length > 0) {
            store.emitCommand({
                type: "files_enqueue_transfer",
                sources: sourcesList.map(function(p) { return String(p) }),
                dest_dir: String(destDir || ""),
                cut: Boolean(cut)
            })
        }
    }

    function requestFilesJobPause(id) {
        if (store.isConnected()) {
            store.emitCommand({ type: "files_job_pause", id: Math.round(Number(id || 0)) })
        }
    }

    function requestFilesJobResume(id) {
        if (store.isConnected()) {
            store.emitCommand({ type: "files_job_resume", id: Math.round(Number(id || 0)) })
        }
    }

    function requestFilesJobCancel(id) {
        if (store.isConnected()) {
            store.emitCommand({ type: "files_job_cancel", id: Math.round(Number(id || 0)) })
        }
    }

    function requestFilesJobResolveConflict(id, resolution, applyAll) {
        if (store.isConnected()) {
            store.emitCommand({
                type: "files_job_resolve_conflict",
                id: Math.round(Number(id || 0)),
                resolution: String(resolution || "skip"),
                apply_to_all: Boolean(applyAll)
            })
        }
    }

    function requestFilesJobsDismiss(id) {
        if (!store.isConnected()) {
            return
        }
        if (id !== undefined && id !== null && Number(id) > 0) {
            store.emitCommand({ type: "files_jobs_dismiss", id: Math.round(Number(id)) })
        } else {
            store.emitCommand({ type: "files_jobs_dismiss" })
        }
    }

    function requestFilesUndo() {
        if (store.isConnected()) {
            store.emitCommand({ type: "files_undo" })
        }
    }

    function requestFilesRedo() {
        if (store.isConnected()) {
            store.emitCommand({ type: "files_redo" })
        }
    }

    function requestFilesArchiveCapabilities() {
        if (store.isConnected()) {
            store.emitCommand({ type: "files_archive_capabilities" })
        }
    }

    function requestFilesCreateArchive(sourcesList, destDir, archiveName, format) {
        if (store.isConnected() && Array.isArray(sourcesList) && sourcesList.length > 0) {
            store.emitCommand({
                type: "files_create_archive",
                sources: sourcesList.map(function(p) { return String(p) }),
                dest_dir: String(destDir || ""),
                archive_name: String(archiveName || "archive"),
                format: String(format || "tar_zst")
            })
        }
    }

    function requestFilesExtractArchive(pathStr, destDir) {
        const clean = String(pathStr || "").trim()
        if (clean.length === 0 || !store.isConnected()) {
            return
        }
        const cmd = { type: "files_extract_archive", path: clean }
        const cleanDest = String(destDir || "").trim()
        if (cleanDest.length > 0) {
            cmd.dest_dir = cleanDest
        }
        store.emitCommand(cmd)
    }

    function requestFilesGetProperties(pathStr) {
        const clean = String(pathStr || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({ type: "files_get_properties", path: clean })
        }
    }

    function clearFilesProperties() {
        store.filesProperties = null
    }

    function requestFilesSetPermissions(pathStr, modeOctal, recursive) {
        const clean = String(pathStr || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({
                type: "files_set_permissions",
                path: clean,
                mode_octal: String(modeOctal || "0644"),
                recursive: Boolean(recursive)
            })
        }
    }

    function requestFilesListMounts() {
        if (store.isConnected()) {
            store.emitCommand({ type: "files_list_mounts" })
        }
    }

    function requestFilesMountDevice(devOrUuid) {
        const clean = String(devOrUuid || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({ type: "files_mount_device", device_or_uuid: clean })
        }
    }

    function requestFilesUnmountDevice(target, eject) {
        const clean = String(target || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({
                type: "files_unmount_device",
                target: clean,
                eject: Boolean(eject)
            })
        }
    }

    function requestSetFilesWatch(pathStr) {
        if (!store.isConnected()) {
            return
        }
        const clean = String(pathStr || "").trim()
        if (clean.length > 0) {
            store.emitCommand({ type: "set_files_watch", path: clean })
        } else {
            store.emitCommand({ type: "set_files_watch" })
        }
    }

    function requestSetFilesWatches(pathsList) {
        if (!store.isConnected()) {
            return
        }
        const cleanList = []
        if (Array.isArray(pathsList)) {
            for (let i = 0; i < pathsList.length; i++) {
                const p = String(pathsList[i] || "").trim()
                if (p.length > 0 && cleanList.indexOf(p) === -1) {
                    cleanList.push(p)
                }
            }
        }
        store.emitCommand({ type: "set_files_watches", paths: cleanList })
    }

    function requestFilesSearchStart(params) {
        if (!store.isConnected() || !params) {
            return 0
        }
        const nextId = store.filesSearchActiveId + 1
        store.filesSearchActiveId = nextId
        store.filesSearchBusy = true
        store.filesSearchResults = null
        const cmd = {
            type: "files_search_start",
            request_id: nextId,
            root_dir: String(params.root_dir || ""),
            query: String(params.query || ""),
            content_mode: Boolean(params.content_mode),
            extensions: Array.isArray(params.extensions) ? params.extensions : [],
            include_hidden: Boolean(params.include_hidden),
            offset: Math.max(0, Math.round(Number(params.offset || 0))),
            limit: Math.max(0, Math.round(Number(params.limit || 200)))
        }
        if (params.min_bytes !== undefined && params.min_bytes !== null && params.min_bytes >= 0) {
            cmd.min_bytes = Math.round(Number(params.min_bytes))
        }
        if (params.max_bytes !== undefined && params.max_bytes !== null && params.max_bytes >= 0) {
            cmd.max_bytes = Math.round(Number(params.max_bytes))
        }
        store.emitCommand(cmd)
        return nextId
    }

    function requestFilesSearchCancel(requestId) {
        const rid = Math.round(Number(requestId || store.filesSearchActiveId || 0))
        store.filesSearchBusy = false
        if (store.isConnected() && rid > 0) {
            store.emitCommand({ type: "files_search_cancel", request_id: rid })
        }
    }

    function clearFilesSearchResults() {
        store.filesSearchResults = null
        store.filesSearchBusy = false
    }

    function requestFilesBatchRenamePreview(spec) {
        if (!store.isConnected() || !spec) {
            return
        }
        store.emitCommand({
            type: "files_batch_rename_preview",
            dir: String(spec.dir || ""),
            paths: Array.isArray(spec.paths) ? spec.paths.map(function(p) { return String(p) }) : [],
            find: String(spec.find || ""),
            replace: String(spec.replace || ""),
            prefix: String(spec.prefix || ""),
            suffix: String(spec.suffix || ""),
            start_index: Math.max(0, Math.round(Number(spec.start_index || 1))),
            pad_width: Math.max(0, Math.min(8, Math.round(Number(spec.pad_width || 0)))),
            case_sensitive: Boolean(spec.case_sensitive)
        })
    }

    function requestFilesBatchRenameApply(spec) {
        if (!store.isConnected() || !spec) {
            return
        }
        store.emitCommand({
            type: "files_batch_rename_apply",
            dir: String(spec.dir || ""),
            paths: Array.isArray(spec.paths) ? spec.paths.map(function(p) { return String(p) }) : [],
            find: String(spec.find || ""),
            replace: String(spec.replace || ""),
            prefix: String(spec.prefix || ""),
            suffix: String(spec.suffix || ""),
            start_index: Math.max(0, Math.round(Number(spec.start_index || 1))),
            pad_width: Math.max(0, Math.min(8, Math.round(Number(spec.pad_width || 0)))),
            case_sensitive: Boolean(spec.case_sensitive)
        })
    }

    function clearFilesBatchRenamePreview() {
        store.filesBatchRenamePreview = null
    }

    function requestFilesOpenTerminal(dirStr) {
        const clean = String(dirStr || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({ type: "files_open_terminal", dir: clean })
        }
    }

    function requestFilesSimulateTransfer(pathsList, destDir, isMove) {
        const cleanDest = String(destDir || "").trim()
        if (!store.isConnected() || cleanDest.length === 0 || !Array.isArray(pathsList) || pathsList.length === 0) {
            return
        }
        store.emitCommand({
            type: "files_simulate_transfer",
            paths: pathsList.map(function(p) { return String(p) }),
            dest_dir: cleanDest,
            is_move: Boolean(isMove)
        })
    }

    function clearFilesTransferSimulation() {
        store.filesTransferSimulation = null
    }

    function requestFilesGetGitStatus(dirStr) {
        const clean = String(dirStr || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({ type: "files_get_git_status", dir: clean })
        }
    }

    function clearFilesGitStatus() {
        store.filesGitStatus = null
    }

    function requestFilesComputeHash(pathStr) {
        const clean = String(pathStr || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.filesHashResult = null
            store.emitCommand({ type: "files_compute_hash", path: clean })
        }
    }

    function clearFilesHashResult() {
        store.filesHashResult = null
    }

    function requestFilesFindDuplicatesStart(rootDir, includeHidden, minBytes) {
        const clean = String(rootDir || "").trim()
        if (clean.length === 0 || !store.isConnected()) {
            return 0
        }
        const nextId = store.filesDuplicatesActiveId + 1
        store.filesDuplicatesActiveId = nextId
        store.filesDuplicatesBusy = true
        store.filesDuplicates = null
        const cmd = {
            type: "files_find_duplicates_start",
            request_id: nextId,
            root_dir: clean,
            include_hidden: Boolean(includeHidden)
        }
        if (minBytes !== undefined && minBytes !== null && minBytes > 0) {
            cmd.min_bytes = Math.round(Number(minBytes))
        }
        store.emitCommand(cmd)
        return nextId
    }

    function requestFilesFindDuplicatesCancel(requestId) {
        const rid = Math.round(Number(requestId || store.filesDuplicatesActiveId || 0))
        store.filesDuplicatesBusy = false
        if (store.isConnected() && rid > 0) {
            store.emitCommand({ type: "files_find_duplicates_cancel", request_id: rid })
        }
    }

    function clearFilesDuplicates() {
        store.filesDuplicates = null
        store.filesDuplicatesBusy = false
    }

    function requestFilesGetTerminalHistory() {
        if (store.isConnected()) {
            store.emitCommand({ type: "files_get_terminal_history" })
        }
    }

    function requestCreateFilesDir(parentPath, name) {
        const clean = String(name || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({ type: "create_files_dir", parent: String(parentPath || ""), name: clean })
        }
    }

    function requestFilesCreateFile(dirPath, name) {
        const clean = String(name || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({ type: "files_create_file", dir: String(dirPath || ""), name: clean })
        }
    }

    function requestRenameFileEntry(pathStr, newName) {
        const clean = String(newName || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({ type: "rename_file_entry", path: String(pathStr || ""), new_name: clean })
        }
    }

    function requestTrashFileEntry(pathStr) {
        if (store.isConnected()) {
            store.emitCommand({ type: "trash_file_entry", path: String(pathStr || "") })
        }
    }

    function requestFilesTrashBatch(pathsList) {
        if (!store.isConnected() || !Array.isArray(pathsList) || pathsList.length === 0) {
            return
        }
        store.emitCommand({
            type: "files_trash_batch",
            paths: pathsList.map(function(p) { return String(p) })
        })
    }

    function requestListTrash() {
        if (store.isConnected()) {
            store.emitCommand({ type: "list_trash" })
        }
    }

    function requestRestoreTrashEntry(trashId) {
        if (store.isConnected()) {
            store.emitCommand({ type: "restore_trash_entry", trash_id: String(trashId || "") })
        }
    }

    function requestDeleteTrashEntry(trashId) {
        if (store.isConnected()) {
            store.emitCommand({ type: "delete_trash_entry", trash_id: String(trashId || "") })
        }
    }

    function requestEmptyTrash() {
        if (store.isConnected()) {
            store.emitCommand({ type: "empty_trash" })
        }
    }

    function requestOpenFileEntry(pathStr) {
        if (store.isConnected()) {
            store.emitCommand({ type: "open_file_entry", path: String(pathStr || "") })
        }
    }

    function requestQuickLook(pathStr) {
        if (store.isConnected()) {
            store.emitCommand({ type: "request_quick_look", path: String(pathStr || "") })
        }
    }

    function clearFilesQuickLook() {
        store.filesQuickLook = null
    }

    function requestGetClipboardPins() {
        if (store.isConnected()) {
            store.emitCommand({ type: "get_clipboard_pins" })
        }
    }

    function requestPinClipboardEntry(cliphistId) {
        const clean = String(cliphistId || "").trim()
        if (clean.length > 0 && store.isConnected()) {
            store.emitCommand({ type: "pin_clipboard_entry", cliphist_id: clean })
        }
    }

    function requestUnpinClipboardItem(id) {
        const num = Number(id || 0)
        if (num > 0 && store.isConnected()) {
            store.emitCommand({ type: "unpin_clipboard_item", id: num })
        }
    }

    function requestCopyClipboardPin(id) {
        const num = Number(id || 0)
        if (num > 0 && store.isConnected()) {
            store.emitCommand({ type: "copy_clipboard_pin", id: num })
        }
    }

    function requestRunClipboardImageOcr(cliphistId) {
        const clean = String(cliphistId || "").trim()
        if (clean.length === 0 || !store.isConnected()) {
            return
        }
        StateDiff.setScalar(store, "clipboardOcrBusyId", clean)
        StateDiff.setScalar(store, "clipboardOcrMessage", "")
        StateDiff.setScalar(store, "clipboardOcrError", "")
        store.emitCommand({ type: "run_clipboard_image_ocr", cliphist_id: clean })
    }

    function requestScheduleClipboardSecretExpiry(seconds) {
        const secs = Math.max(5, Math.min(300, Math.round(Number(seconds || 30))))
        if (store.isConnected()) {
            store.emitCommand({ type: "schedule_clipboard_secret_expiry", seconds: secs })
        }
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

    function normalizeScreenshotMode(mode) {
        const rawMode = String(mode || "region_editor")
        if (rawMode === "full_screen_preview" || rawMode === "active_window" || rawMode === "last_region") {
            return rawMode
        }
        return "region_editor"
    }

    function requestOpenScreenshotBar(mode, delaySecs) {
        const safeMode = store.normalizeScreenshotMode(mode)
        const safeDelay = delaySecs === undefined
            ? store.screenshotDelaySecs
            : Math.max(0, Math.min(60, Math.round(Number(delaySecs || 0))))
        StateDiff.setScalar(store, "screenshotCapturePending", false)
        StateDiff.setScalar(store, "screenshotCountdownRemaining", 0)
        StateDiff.setScalar(store, "screenshotBarMode", safeMode)
        StateDiff.setScalar(store, "screenshotDelaySecs", safeDelay)
        StateDiff.setScalar(store, "screenshotBarOpen", true)
        StateDiff.setScalar(store, "screenshotSessionActive", false)
        store.emitCommand({
            type: "open_screenshot_bar",
            mode: safeMode,
            delay_secs: safeDelay
        })
    }

    function requestCloseScreenshotBar() {
        StateDiff.setScalar(store, "screenshotCapturePending", false)
        StateDiff.setScalar(store, "screenshotBarOpen", false)
        StateDiff.setScalar(store, "screenshotCountdownRemaining", 0)
        store.emitCommand({ type: "close_screenshot_bar" })
    }

    function setScreenshotBarMode(mode) {
        StateDiff.setScalar(store, "screenshotBarMode", store.normalizeScreenshotMode(mode))
    }

    function requestStartScreenshot(mode, delaySecs) {
        if (store.screenshotCapturePending) {
            return
        }
        const safeMode = store.normalizeScreenshotMode(mode)
        const safeDelay = Math.max(0, Math.min(60, Math.round(Number(delaySecs || 0))))
        StateDiff.setScalar(store, "screenshotBarMode", safeMode)
        StateDiff.setScalar(store, "screenshotDelaySecs", safeDelay)
        if (safeDelay === 0) {
            StateDiff.setScalar(store, "screenshotCapturePending", true)
            StateDiff.setScalar(store, "screenshotCountdownRemaining", 0)
            StateDiff.setScalar(store, "screenshotBarOpen", false)
        }
        store.emitCommand({
            type: "start_screenshot_session",
            mode: safeMode,
            delay_secs: safeDelay
        })
    }

    function setScreenshotDelaySecs(secs) {
        const clamped = Math.max(0, Math.min(60, Math.round(Number(secs || 0))))
        StateDiff.setScalar(store, "screenshotDelaySecs", clamped)
    }

    function switchScreenshotToRegionEditor() {
        StateDiff.setScalar(store, "screenshotMode", "region_editor")
    }

    function switchScreenshotToPreview() {
        StateDiff.setScalar(store, "screenshotMode", "full_screen_preview")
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
        StateDiff.setScalar(store, "screenshotCapturePending", false)
        StateDiff.setScalar(store, "screenshotBarOpen", false)
        StateDiff.setScalar(store, "screenshotSessionActive", false)
        StateDiff.setScalar(store, "screenshotImagePath", "")
        StateDiff.setScalar(store, "screenshotInitialCrop", null)
        StateDiff.setScalar(store, "screenshotCountdownRemaining", 0)
        store.emitCommand({ type: "cancel_screenshot", session_id: sid })
    }

    function requestUnpinScreenshot(pinId) {
        const pid = Number(pinId || 0)
        const next = []
        for (let i = 0; i < store.pinnedScreenshots.length; i++) {
            const item = store.pinnedScreenshots[i]
            if (item && Number(item.pin_id) !== pid) {
                next.push(item)
            }
        }
        store.pinnedScreenshots = next
        if (pid > 0) {
            store.emitCommand({ type: "unpin_screenshot", pin_id: pid })
        }
    }

    function requestCopyPinnedScreenshot(pinId) {
        const pid = Number(pinId || 0)
        if (pid > 0) {
            store.emitCommand({ type: "copy_pinned_screenshot", pin_id: pid })
        }
    }

    function hydrate(state) {
        let changed = 0
        if (Array.isArray(state.gaming_profiles)) {
            changed += StateDiff.setDeep(store, "gamingProfiles", state.gaming_profiles)
        }
        if (state.game_session) {
            changed += StateDiff.setDeep(store, "gameSession", state.game_session)
        }
        if (Array.isArray(state.monitor_profiles)) {
            changed += StateDiff.setDeep(store, "monitorProfiles", state.monitor_profiles)
        }
        if (state.presentation_mode) {
            changed += StateDiff.setString(store, "presentationMode", state.presentation_mode, "extend")
        }
        changed += StateDiff.setString(store, "activeMonitorProfileKey", state.active_monitor_profile_key || "", "")
        changed += StateDiff.setBool(store, "streamerMode", Boolean(state.streamer_mode))
        if (state.streamer_privacy) {
            changed += StateDiff.setDeep(store, "streamerPrivacy", state.streamer_privacy)
        }
        if (state.store_overlay) {
            changed += StateDiff.setBool(store, "storeVisible", state.store_overlay === "visible")
        }
        if (state.settings_hub) {
            changed += StateDiff.setBool(store, "settingsHubVisible", state.settings_hub === "visible")
        }
        if (state.launcher) {
            changed += StateDiff.setBool(store, "launcherVisible", state.launcher === "visible")
        }
        if (state.launcher_style) {
            changed += StateDiff.setString(
                store,
                "launcherStyle",
                store.normalizeLauncherStyleToken(state.launcher_style),
                "classic"
            )
        }
        if (state.launcher_modular_config && Array.isArray(state.launcher_modular_config.blocks)) {
            changed += StateDiff.setDeep(store, "launcherModularConfig", state.launcher_modular_config)
        }
        if (state.command_palette) {
            changed += StateDiff.setBool(store, "commandPaletteVisible", state.command_palette === "visible")
        }
        if (state.files_overlay) {
            const wantOpen = state.files_overlay === "visible"
            if (wantOpen && store.filesWindows.length === 0) {
                store.openFilesWindow("")
                changed += 1
            } else if (!wantOpen && store.filesWindows.length > 0) {
                store.filesWindows = []
                store.filesWindowWatches = ({})
                changed += StateDiff.setBool(store, "filesVisible", false)
            }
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
            changed += StateDiff.setDeep(store, "screenshotInitialCrop", state.screenshot_session.initial_crop || null)
            changed += StateDiff.setBool(store, "screenshotOcrAvailable", Boolean(state.screenshot_session.ocr_available))
            changed += StateDiff.setString(store, "screenshotExternalEditor", state.screenshot_session.external_editor || "", "")
            changed += StateDiff.setScalar(store, "screenshotSessionActive", true)
        } else {
            changed += StateDiff.setScalar(store, "screenshotSessionActive", false)
            changed += StateDiff.setScalar(store, "screenshotImagePath", "")
            changed += StateDiff.setDeep(store, "screenshotInitialCrop", null)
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
        if (state.welcome_version !== undefined) {
            changed += StateDiff.setInt(store, "welcomeVersion", state.welcome_version, 0, 0, 99)
        }
        if (state.welcome_launch_mode) {
            changed += StateDiff.setString(store, "welcomeLaunchMode", state.welcome_launch_mode, "hidden")
        }
        if (state.welcome_profile_preset) {
            changed += StateDiff.setString(store, "welcomeProfilePreset", state.welcome_profile_preset, "daily")
        }
        if (state.preferred_file_manager) {
            changed += StateDiff.setDeep(store, "preferredFileManager", state.preferred_file_manager)
        }
        if (state.preferred_terminal) {
            changed += StateDiff.setDeep(store, "preferredTerminal", state.preferred_terminal)
        }
        if (state.dev_hud_repo_path !== undefined) {
            changed += StateDiff.setString(store, "devHudRepoPath", state.dev_hud_repo_path || "", "")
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
        if ((payload.type === "launcher_config_ready" || payload.type === "launcher_config_changed") && payload.config) {
            const cfg = payload.config
            let changed = 0
            if (cfg.style) {
                changed += StateDiff.setString(
                    store,
                    "launcherStyle",
                    store.normalizeLauncherStyleToken(cfg.style),
                    "classic"
                )
            }
            const previewRaw = cfg.preview_style ? String(cfg.preview_style).trim() : ""
            const previewVal = previewRaw.length > 0 ? store.normalizeLauncherStyleToken(previewRaw) : ""
            changed += StateDiff.setString(store, "launcherPreviewStyle", previewVal, "")
            if (cfg.modular && Array.isArray(cfg.modular.blocks)) {
                changed += StateDiff.setDeep(store, "launcherModularConfig", cfg.modular)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "launcher_usage_updated") {
            const ranking = {
                recents: Array.isArray(payload.recents) ? payload.recents : [],
                frequent: Array.isArray(payload.frequent) ? payload.frequent : []
            }
            return { handled: true, mutations: StateDiff.setDeep(store, "launcherUsageRanking", ranking) }
        }
        if (payload.type === "command_palette_toggled") {
            return { handled: true, mutations: StateDiff.setBool(store, "commandPaletteVisible", payload.state === "visible") }
        }
        if (payload.type === "clipboard_toggled") {
            return { handled: true, mutations: StateDiff.setBool(store, "clipboardVisible", payload.state === "visible") }
        }
        if (payload.type === "files_window_requested") {
            store.openFilesWindow(payload.path ? String(payload.path) : "")
            return { handled: true, mutations: 1 }
        }
        if (payload.type === "files_overlay_toggled") {
            const visible = payload.state === "visible"
            if (visible) {
                if (store.filesWindows.length === 0) {
                    store.openFilesWindow("")
                }
                return { handled: true, mutations: StateDiff.setBool(store, "filesVisible", true) }
            }
            store.filesWindows = []
            store.filesWindowWatches = ({})
            store.filesAppendByWindow = ({})
            store.filesQuickLook = null
            return { handled: true, mutations: StateDiff.setBool(store, "filesVisible", false) }
        }
        if (payload.type === "files_directory_updated" && payload.snapshot) {
            const incoming = payload.snapshot
            const wid = Number(payload.window_id || 0)
            let appendPage = false
            if (wid > 0) {
                appendPage = Boolean(store.filesAppendByWindow && store.filesAppendByWindow[String(wid)])
                const nextMap = Object.assign({}, store.filesAppendByWindow || {})
                nextMap[String(wid)] = false
                store.filesAppendByWindow = nextMap
            } else {
                appendPage = Boolean(store.filesAppendNextPage)
                store.filesAppendNextPage = false
            }
            let mutations = 0
            if (appendPage
                && wid === 0
                && store.filesSnapshot
                && store.filesSnapshot.current_path === incoming.current_path
                && Number(incoming.offset || 0) > 0
                && Array.isArray(store.filesSnapshot.entries)
                && Array.isArray(incoming.entries)) {
                const merged = Object.assign({}, incoming, {
                    entries: store.filesSnapshot.entries.concat(incoming.entries)
                })
                mutations = StateDiff.setDeep(store, "filesSnapshot", merged)
            } else {
                mutations = StateDiff.setDeep(store, "filesSnapshot", incoming)
            }
            store.filesWindowSnapshotReady(wid, incoming, appendPage)
            return { handled: true, mutations: Math.max(1, mutations) }
        }
        if (payload.type === "files_clipboard_changed" && payload.state) {
            let changed = StateDiff.setString(store, "filesClipboardMode", payload.state.mode, "copy")
            const cpaths = Array.isArray(payload.state.paths) ? payload.state.paths : []
            changed += StateDiff.setDeep(store, "filesClipboardPaths", cpaths)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "files_open_with_apps_ready") {
            let changed = StateDiff.setString(store, "filesOpenWithPath", payload.path, "")
            changed += StateDiff.setString(store, "filesOpenWithMime", payload.mime_type, "")
            const apps = Array.isArray(payload.apps) ? payload.apps : []
            changed += StateDiff.setDeep(store, "filesOpenWithApps", apps)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "files_action_report_ready" && payload.report) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesActionReport", payload.report) }
        }
        if (payload.type === "files_batch_report_ready" && payload.report) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesBatchReport", payload.report) }
        }
        if (payload.type === "files_user_dirs_updated" && payload.dirs) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesUserDirs", payload.dirs) }
        }
        if (payload.type === "files_jobs_updated") {
            const list = Array.isArray(payload.jobs) ? payload.jobs : []
            return { handled: true, mutations: StateDiff.setDeep(store, "filesJobs", list) }
        }
        if (payload.type === "files_undo_state_changed" && payload.state) {
            let changed = StateDiff.setBool(store, "filesCanUndo", Boolean(payload.state.can_undo))
            changed += StateDiff.setBool(store, "filesCanRedo", Boolean(payload.state.can_redo))
            changed += StateDiff.setString(store, "filesUndoLabel", payload.state.undo_label, "")
            changed += StateDiff.setString(store, "filesRedoLabel", payload.state.redo_label, "")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "files_archive_capabilities_ready" && payload.capabilities) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesArchiveCaps", payload.capabilities) }
        }
        if (payload.type === "files_properties_ready" && payload.properties) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesProperties", payload.properties) }
        }
        if (payload.type === "files_mounts_updated") {
            let changed = StateDiff.setDeep(store, "filesMounts", Array.isArray(payload.mounts) ? payload.mounts : [])
            changed += StateDiff.setBool(store, "filesUdisksAvailable", Boolean(payload.udisks_available))
            return { handled: true, mutations: changed }
        }
        if (payload.type === "files_trash_updated") {
            const items = Array.isArray(payload.entries) ? payload.entries : []
            return { handled: true, mutations: StateDiff.setDeep(store, "filesTrashEntries", items) }
        }
        if (payload.type === "files_search_results" && payload.results) {
            let changed = 0
            if (Number(payload.results.request_id || 0) >= store.filesSearchActiveId) {
                changed += StateDiff.setScalar(store, "filesSearchBusy", false)
                changed += StateDiff.setDeep(store, "filesSearchResults", payload.results)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "files_batch_rename_preview_ready" && payload.preview) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesBatchRenamePreview", payload.preview) }
        }
        if (payload.type === "files_transfer_simulation_ready" && payload.simulation) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesTransferSimulation", payload.simulation) }
        }
        if (payload.type === "files_git_status_ready" && payload.status) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesGitStatus", payload.status) }
        }
        if (payload.type === "files_hash_ready" && payload.hash) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesHashResult", payload.hash) }
        }
        if (payload.type === "files_duplicates_found" && payload.duplicates) {
            let changed = 0
            if (Number(payload.duplicates.request_id || 0) >= store.filesDuplicatesActiveId) {
                changed += StateDiff.setScalar(store, "filesDuplicatesBusy", false)
                changed += StateDiff.setDeep(store, "filesDuplicates", payload.duplicates)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "files_terminal_history_updated") {
            const items = Array.isArray(payload.entries) ? payload.entries : []
            return { handled: true, mutations: StateDiff.setDeep(store, "filesTerminalHistory", items) }
        }
        if (payload.type === "files_quick_look_ready" && payload.preview) {
            return { handled: true, mutations: StateDiff.setDeep(store, "filesQuickLook", payload.preview) }
        }
        if (payload.type === "files_action_result") {
            const errMsg = payload.ok ? "" : String(payload.error || "File action failed")
            StateDiff.setScalar(store, "filesActionError", errMsg)
            store.filesActionRevision = store.filesActionRevision + 1
            return { handled: true, mutations: 2 }
        }
        if (payload.type === "clipboard_pins_updated") {
            const list = Array.isArray(payload.pins) ? payload.pins : []
            return { handled: true, mutations: StateDiff.setDeep(store, "clipboardPins", list) }
        }
        if (payload.type === "clipboard_ocr_result") {
            let changed = StateDiff.setScalar(store, "clipboardOcrBusyId", "")
            if (payload.ok) {
                changed += StateDiff.setString(store, "clipboardOcrMessage", payload.text, "")
                changed += StateDiff.setScalar(store, "clipboardOcrError", "")
            } else {
                changed += StateDiff.setScalar(store, "clipboardOcrMessage", "")
                changed += StateDiff.setString(store, "clipboardOcrError", payload.error || "OCR failed", "")
            }
            store.clipboardOcrRevision = store.clipboardOcrRevision + 1
            return { handled: true, mutations: changed + 1 }
        }
        if (payload.type === "clipboard_secret_expiry_scheduled") {
            const secs = Math.max(0, Math.round(Number(payload.seconds || 30)))
            StateDiff.setInt(store, "clipboardSecretExpirySecs", secs, 0, 0, 300)
            store.clipboardSecretExpiryRevision = store.clipboardSecretExpiryRevision + 1
            return { handled: true, mutations: 2 }
        }
        if (payload.type === "clipboard_secret_expired") {
            StateDiff.setScalar(store, "clipboardSecretExpirySecs", 0)
            store.clipboardSecretExpiryRevision = store.clipboardSecretExpiryRevision + 1
            return { handled: true, mutations: 2 }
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
        if (payload.type === "screenshot_bar_opened") {
            let changed = StateDiff.setString(store, "screenshotBarMode", payload.mode, "region_editor")
            if (payload.delay_secs !== undefined) {
                changed += StateDiff.setInt(store, "screenshotDelaySecs", payload.delay_secs, 0, 0, 60)
            }
            changed += StateDiff.setScalar(store, "screenshotCapturePending", false)
            changed += StateDiff.setScalar(store, "screenshotCountdownRemaining", 0)
            changed += StateDiff.setScalar(store, "screenshotBarOpen", true)
            changed += StateDiff.setScalar(store, "screenshotSessionActive", false)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "screenshot_bar_closed") {
            let changed = StateDiff.setScalar(store, "screenshotBarOpen", false)
            changed += StateDiff.setScalar(store, "screenshotCountdownRemaining", 0)
            changed += StateDiff.setScalar(store, "screenshotCapturePending", false)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "screenshot_session_opened") {
            let changed = StateDiff.setInt(store, "screenshotSessionId", payload.session_id, 0)
            changed += StateDiff.setString(store, "screenshotImagePath", payload.image_path, "")
            changed += StateDiff.setInt(store, "screenshotImageWidth", payload.image_width, 1, 1)
            changed += StateDiff.setInt(store, "screenshotImageHeight", payload.image_height, 1, 1)
            changed += StateDiff.setString(store, "screenshotMode", payload.mode, "region_editor")
            changed += StateDiff.setDeep(store, "screenshotInitialCrop", payload.initial_crop || null)
            changed += StateDiff.setBool(store, "screenshotOcrAvailable", Boolean(payload.ocr_available))
            changed += StateDiff.setString(store, "screenshotExternalEditor", payload.external_editor || "", "")
            changed += StateDiff.setScalar(store, "screenshotCapturePending", false)
            changed += StateDiff.setScalar(store, "screenshotCountdownRemaining", 0)
            changed += StateDiff.setScalar(store, "screenshotBarOpen", false)
            changed += StateDiff.setBool(store, "screenshotSessionActive", store.screenshotImagePath.length > 0)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "screenshot_session_closed") {
            let changed = StateDiff.setScalar(store, "screenshotCapturePending", false)
            changed += StateDiff.setScalar(store, "screenshotSessionActive", false)
            changed += StateDiff.setScalar(store, "screenshotImagePath", "")
            changed += StateDiff.setScalar(store, "screenshotSessionId", 0)
            changed += StateDiff.setDeep(store, "screenshotInitialCrop", null)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "screenshot_countdown_updated") {
            let changed = StateDiff.setInt(store, "screenshotCountdownRemaining", payload.remaining_secs, 0, 0, 60)
            changed += StateDiff.setString(store, "screenshotCountdownMode", payload.mode, "region_editor")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "screenshot_pinned") {
            const next = []
            const pid = Number(payload.pin_id || 0)
            for (let i = 0; i < store.pinnedScreenshots.length; i++) {
                const item = store.pinnedScreenshots[i]
                if (item && Number(item.pin_id) !== pid) {
                    next.push(item)
                }
            }
            next.push({
                pin_id: pid,
                image_path: String(payload.image_path || ""),
                width: Number(payload.width || 320),
                height: Number(payload.height || 200)
            })
            store.pinnedScreenshots = next
            return { handled: true, mutations: 1 }
        }
        if (payload.type === "screenshot_unpinned") {
            const pid = Number(payload.pin_id || 0)
            const next = []
            for (let i = 0; i < store.pinnedScreenshots.length; i++) {
                const item = store.pinnedScreenshots[i]
                if (item && Number(item.pin_id) !== pid) {
                    next.push(item)
                }
            }
            store.pinnedScreenshots = next
            return { handled: true, mutations: 1 }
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
        if (payload.type === "welcome_state_changed") {
            let changed = StateDiff.setBool(store, "welcomeOverlayVisible", payload.state === "visible")
            changed += StateDiff.setString(store, "welcomeLaunchMode", payload.mode, "hidden")
            changed += StateDiff.setInt(store, "welcomeVersion", payload.welcome_version, 0, 0, 99)
            changed += StateDiff.setBool(store, "onboardingCompleted", Boolean(payload.onboarding_completed))
            changed += StateDiff.setString(store, "welcomeProfilePreset", payload.profile_preset, "daily")
            if (payload.preferred_file_manager) {
                changed += StateDiff.setDeep(store, "preferredFileManager", payload.preferred_file_manager)
            }
            if (payload.preferred_terminal) {
                changed += StateDiff.setDeep(store, "preferredTerminal", payload.preferred_terminal)
            }
            changed += StateDiff.setString(store, "devHudRepoPath", payload.dev_hud_repo_path || "", "")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "welcome_capabilities_ready" && payload.capabilities) {
            let changed = StateDiff.setBool(store, "welcomeCapabilitiesLoading", false)
            changed += StateDiff.setDeep(store, "welcomeCapabilities", payload.capabilities)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "gaming_status_ready" && payload.status) {
            let changed = 0
            if (Array.isArray(payload.status.profiles)) {
                changed += StateDiff.setDeep(store, "gamingProfiles", payload.status.profiles)
            }
            if (payload.status.session) {
                changed += StateDiff.setDeep(store, "gameSession", payload.status.session)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "gaming_profiles_updated" && Array.isArray(payload.profiles)) {
            return { handled: true, mutations: StateDiff.setDeep(store, "gamingProfiles", payload.profiles) }
        }
        if (payload.type === "game_session_changed" && payload.session) {
            return { handled: true, mutations: StateDiff.setDeep(store, "gameSession", payload.session) }
        }
        if (payload.type === "monitor_profiles_status_ready" && payload.status) {
            let changed = 0
            const st = payload.status
            changed += StateDiff.setString(store, "monitorTopologyKey", st.topology_key || "", "")
            if (Array.isArray(st.connected)) {
                changed += StateDiff.setDeep(store, "connectedMonitorFingerprints", st.connected)
            }
            changed += StateDiff.setString(store, "presentationMode", st.presentation_mode || "extend", "extend")
            changed += StateDiff.setBool(store, "monitorMirrorSupported", Boolean(st.mirror_supported))
            changed += StateDiff.setString(store, "activeMonitorProfileKey", st.active_profile_key || "", "")
            if (Array.isArray(st.profiles)) {
                changed += StateDiff.setDeep(store, "monitorProfiles", st.profiles)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "monitor_profiles_updated" && Array.isArray(payload.profiles)) {
            return { handled: true, mutations: StateDiff.setDeep(store, "monitorProfiles", payload.profiles) }
        }
        if (payload.type === "presentation_mode_changed") {
            let changed = StateDiff.setString(store, "presentationMode", payload.mode || "extend", "extend")
            if (payload.mirror_supported !== undefined) {
                changed += StateDiff.setBool(store, "monitorMirrorSupported", Boolean(payload.mirror_supported))
            }
            if (payload.active_profile_key !== undefined) {
                changed += StateDiff.setString(store, "activeMonitorProfileKey", payload.active_profile_key || "", "")
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "streamer_status_ready" || payload.type === "streamer_mode_changed") {
            let changed = StateDiff.setBool(store, "streamerMode", Boolean(payload.active))
            if (payload.privacy) {
                changed += StateDiff.setDeep(store, "streamerPrivacy", payload.privacy)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "recorder_status_changed") {
            const st = payload.status || {}
            let changed = StateDiff.setBool(store, "recorderActive", Boolean(st.active))
            changed += StateDiff.setString(store, "recorderOutput", st.output_path || "", "")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "store_toggled") {
            const changed = StateDiff.setBool(store, "storeVisible", payload.state === "visible")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "store_catalog_ready") {
            store.storeBusy = false
            store.storeCatalog = Array.isArray(payload.items) ? payload.items : []
            store.storeTotalMatching = Number(payload.total_matching || 0)
            store.storeTotalCatalog = Number(payload.total_catalog || 0)
            store.storeInstalledCount = Number(payload.installed_count || 0)
            store.storePage = Number(payload.page || 0)
            return { handled: true, mutations: 1 }
        }
        if (payload.type === "store_action_completed") {
            store.storeBusy = false
            const outcome = payload.outcome || {}
            store.storeMessage = String(outcome.message || "")
            store.storeMessageIsError = !Boolean(outcome.ok)
            if (Boolean(outcome.ok)) {
                store.requestGetStoreCatalog(store.storePage, 24, "all", "all", "all", "")
            }
            return { handled: true, mutations: 1 }
        }
        if (payload.type === "preferred_file_manager_launched") {
            const msg = payload.notice ? String(payload.notice) : ""
            return { handled: true, mutations: StateDiff.setString(store, "preferredFileManagerNotice", msg, "") }
        }
        if (payload.type === "osd_triggered") {
            const changed = StateDiff.setBool(store, "osdMuted", payload.muted)
            store.triggerOsd(String(payload.kind || "volume"), Number(payload.value || 0))
            return { handled: true, mutations: changed + 1 }
        }
        return { handled: false, mutations: 0 }
    }
}
