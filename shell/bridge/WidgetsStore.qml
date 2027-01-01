import QtQuick
import "StateDiff.js" as StateDiff

QtObject {
    id: store

    property var sendCommandFn: null
    property var clearErrorFn: null
    property var setResolvedPetAssetFn: null

    property string desktopWidgetsState: "active"
    property bool desktopWidgetsEnabled: true
    property bool widgetsAutoSuspendGaming: true
    readonly property bool desktopWidgetsActive: desktopWidgetsEnabled && desktopWidgetsState === "active"

    property bool clockWidgetEnabled: true
    property string clockWidgetAnchor: "top_right"
    property int clockWidgetScale: 100
    property string clockWidgetFormat: "hour24"
    property string clockWidgetSilhouette: "auto"
    property string resolvedClockSilhouette: "prism"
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
    property bool devHudWidgetEnabled: false
    property var devHudSnapshot: null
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
        dev_hud: { kind: "dev_hud", x_permille: 500, y_permille: 200, scale_percent: 100, visibility: "hidden" },
        theme_pet: { kind: "theme_pet", x_permille: 500, y_permille: 1000, scale_percent: 100, visibility: "visible" }
    })

    property bool visualizerWidgetEnabled: true
    property string visualizerStyle: "theme_default"
    property string resolvedVisualizerStyle: "liquid_wave"
    property var audioSpectrumBands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    property bool audioSpectrumActive: false
    property real audioEnergy: 0.0

    property bool petWidgetEnabled: true
    property string petAssetSourceKind: "theme_default"
    property string petCustomPath: ""
    property string petMotionMode: "patrol_bottom"
    property int petSpeed: 75
    property int petScale: 100
    property string petAnchor: "bottom_center"
    property bool petReactionsEnabled: true
    property string petReaction: "idle"
    property bool petReactionPersistent: false
    property bool petXpEnabled: false
    property int petXpLevel: 1
    property int petXpTotal: 0
    property int petXpIntoLevel: 0
    property int petXpForNextLevel: 100

    property var quickNotes: []
    property string notesMarkdownPath: ""
    property var notesMarkdownTasks: []
    property string notesMarkdownRaw: ""
    property bool notesMarkdownSynced: false
    property string notesMarkdownError: ""
    property var calendarEvents: []
    property var icsCalendarEvents: []
    property int focusDurationMinutes: 25
    property int focusBreakMinutes: 5
    property string focusSessionLabel: "Sesión de enfoque"
    property int focusCompletedCount: 0
    property int focusTimerConfigRevision: 0
    property string focusZenSound: "off"
    property int focusZenVolume: 55
    property bool focusZenActive: false

    property var weatherData: null
    property string weatherStatus: "loading"
    property string weatherErrorReason: ""
    property var externalWidgets: ({})

    function emitCommand(cmd) {
        if (store.sendCommandFn) {
            store.sendCommandFn(cmd)
        }
    }

    function clearError() {
        if (store.clearErrorFn) {
            store.clearErrorFn()
        }
    }

    function requestSetZenFocusAmbient(sound, volumePercent) {
        const mode = String(sound || "off")
        const vol = Math.max(0, Math.min(100, Math.round(Number(volumePercent !== undefined ? volumePercent : store.focusZenVolume))))
        store.focusZenActive = mode !== "off" && vol > 0
        emitCommand({
            type: "set_zen_focus_ambient",
            sound: mode,
            volume_percent: vol
        })
    }

    function requestTriggerPetReaction(reaction) {
        const clean = String(reaction || "poke")
        emitCommand({
            type: "trigger_pet_reaction",
            reaction: clean
        })
    }

    function requestGetPetXpStatus() {
        emitCommand({ type: "get_pet_xp_status" })
    }

    function requestSetPetXpEnabled(enabled) {
        emitCommand({
            type: "set_pet_xp_enabled",
            enabled: Boolean(enabled)
        })
    }

    function requestRecordFocusSessionCompleted(sessionId, completedMinutes, kind) {
        const cleanId = String(sessionId || "").trim()
        const mins = Math.max(0, Math.min(120, Math.round(Number(completedMinutes || 0))))
        if (cleanId.length === 0 || mins <= 0) {
            return
        }
        emitCommand({
            type: "record_focus_session_completed",
            session_id: cleanId,
            completed_minutes: mins,
            kind: String(kind || "pomodoro")
        })
    }

    function placementFor(kind) {
        const key = String(kind || "")
        if (store.widgetPlacements && store.widgetPlacements[key]) {
            return store.widgetPlacements[key]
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
        return store.placementFor(kind).visibility === "visible"
    }

    function requestAddQuickNote(text) {
        const clean = String(text || "").trim()
        if (clean.length === 0) {
            return
        }
        store.clearError()
        store.emitCommand({ type: "add_quick_note", text: clean })
    }

    function requestToggleQuickNote(noteId) {
        store.emitCommand({ type: "toggle_quick_note", id: Number(noteId) })
    }

    function requestRemoveQuickNote(noteId) {
        store.emitCommand({ type: "remove_quick_note", id: Number(noteId) })
    }

    function requestSaveQuickNote(noteId, title, body, kind, dateStr, pinned) {
        const cleanTitle = String(title || "").trim()
        if (cleanTitle.length === 0) {
            return
        }
        store.clearError()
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
        const cmd = { type: "save_quick_note", draft: draft }
        if (noteId !== undefined && noteId !== null && Number(noteId) > 0) {
            cmd.id = Number(noteId)
        }
        store.emitCommand(cmd)
    }

    function requestTogglePinQuickNote(noteId) {
        store.emitCommand({ type: "toggle_pin_quick_note", id: Number(noteId) })
    }

    function requestToggleQuickNoteTask(lineIndex) {
        store.emitCommand({ type: "toggle_quick_note_task", line_index: Number(lineIndex) })
    }

    function requestAddQuickNoteTask(text) {
        const clean = String(text || "").trim()
        if (clean.length === 0) {
            return
        }
        store.emitCommand({ type: "add_quick_note_task", text: clean })
    }

    function requestSetQuickNotesFilePath(pathStr) {
        const clean = String(pathStr || "").trim()
        store.emitCommand({
            type: "set_quick_notes_file_path",
            path: clean.length > 0 ? clean : null
        })
    }

    function requestSaveQuickNotesMarkdownRaw(content) {
        store.emitCommand({ type: "save_quick_notes_markdown_raw", content: String(content || "") })
    }

    function requestSaveCalendarEvent(eventId, dateStr, timeStr, title, accentTag) {
        const cleanTitle = String(title || "").trim()
        const cleanDate = String(dateStr || "").trim()
        if (cleanTitle.length === 0 || cleanDate.length === 0) {
            return
        }
        store.clearError()
        const draft = {
            date: cleanDate,
            title: cleanTitle,
            accent_tag: String(accentTag || "primary")
        }
        const cleanTime = String(timeStr || "").trim()
        if (cleanTime.length > 0) {
            draft.time = cleanTime
        }
        const cmd = { type: "save_calendar_event", draft: draft }
        if (eventId !== undefined && eventId !== null && Number(eventId) > 0) {
            cmd.id = Number(eventId)
        }
        store.emitCommand(cmd)
    }

    function requestToggleCalendarEvent(eventId) {
        store.emitCommand({ type: "toggle_calendar_event", id: Number(eventId) })
    }

    function requestRemoveCalendarEvent(eventId) {
        store.emitCommand({ type: "remove_calendar_event", id: Number(eventId) })
    }

    function requestRefreshLocalCalendars() {
        store.emitCommand({ type: "refresh_local_calendars" })
    }

    function requestSetWeatherLocation(city) {
        const clean = String(city || "").trim()
        StateDiff.setScalar(store, "weatherLocation", clean)
        store.clearError()
        StateDiff.setScalar(store, "weatherWidgetEnabled", true)
        if (clean.length === 0) {
            StateDiff.setDeep(store, "weatherData", null)
            StateDiff.setScalar(store, "weatherStatus", "loading")
            store.emitCommand({ type: "set_weather_location" })
            return
        }
        store.emitCommand({ type: "set_weather_location", location: clean })
    }

    function requestRefreshWeather() {
        store.emitCommand({ type: "refresh_weather" })
    }

    function requestGetDevHudSnapshot() {
        store.emitCommand({ type: "get_dev_hud_snapshot" })
    }

    function requestSetDevHudWatch(active) {
        store.emitCommand({ type: "set_dev_hud_watch", active: Boolean(active) })
    }

    function requestSetAudioPlaybackState(isPlaying) {
        store.emitCommand({
            type: "set_audio_playback_state",
            state: isPlaying ? "playing" : "stopped"
        })
    }

    function requestUseThemeDefaultPet() {
        store.clearError()
        StateDiff.setScalar(store, "petAssetSourceKind", "theme_default")
        StateDiff.setScalar(store, "petCustomPath", "")
        store.emitCommand({
            type: "set_desktop_pet_asset",
            source: { kind: "theme_default" }
        })
    }

    function requestSetDesktopPetAsset(rawPath) {
        const cleaned = String(rawPath || "").trim()
        if (cleaned.length === 0) {
            store.requestUseThemeDefaultPet()
            return
        }
        store.clearError()
        StateDiff.setScalar(store, "petAssetSourceKind", "custom_override")
        StateDiff.setScalar(store, "petCustomPath", cleaned)
        if (store.setResolvedPetAssetFn) {
            store.setResolvedPetAssetFn(cleaned)
        }
        store.emitCommand({
            type: "set_desktop_pet_asset",
            source: { kind: "custom_override", path: cleaned }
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
        const nextMap = Object.assign({}, store.widgetPlacements)
        nextMap[key] = nextPlacement
        StateDiff.setDeep(store, "widgetPlacements", nextMap)
        store.emitCommand({ type: "set_widget_placement", placement: nextPlacement })
    }

    function requestAddDesktopWidget(kind) {
        const key = String(kind || "")
        const cur = store.placementFor(key)
        const nextMap = Object.assign({}, store.widgetPlacements)
        nextMap[key] = Object.assign({}, cur, { visibility: "visible" })
        StateDiff.setDeep(store, "widgetPlacements", nextMap)
        StateDiff.setScalar(store, "desktopWidgetsEnabled", true)
        store.emitCommand({ type: "add_desktop_widget", kind: key })
    }

    function requestRemoveDesktopWidget(kind) {
        const key = String(kind || "")
        const cur = store.placementFor(key)
        const nextMap = Object.assign({}, store.widgetPlacements)
        nextMap[key] = Object.assign({}, cur, { visibility: "hidden" })
        StateDiff.setDeep(store, "widgetPlacements", nextMap)
        store.emitCommand({ type: "remove_desktop_widget", kind: key })
    }

    function requestApplyWidgetLayoutPreset(preset) {
        const key = String(preset || "aether_classic")
        StateDiff.setScalar(store, "activeWidgetPreset", key)
        StateDiff.setScalar(store, "desktopWidgetsEnabled", true)
        store.emitCommand({ type: "apply_widget_layout_preset", preset: key })
    }

    function requestUpdateDesktopWidgets(overrides) {
        const patch = overrides || {}
        const nextEnabled = patch.enabled !== undefined ? Boolean(patch.enabled) : store.desktopWidgetsEnabled
        const nextAutoGaming = patch.auto_suspend_in_gaming !== undefined
            ? Boolean(patch.auto_suspend_in_gaming)
            : store.widgetsAutoSuspendGaming
        const nextClockEnabled = patch.clock_enabled !== undefined ? Boolean(patch.clock_enabled) : store.clockWidgetEnabled
        const nextClockAnchor = patch.clock_anchor !== undefined ? String(patch.clock_anchor) : store.clockWidgetAnchor
        const nextClockScale = patch.clock_scale !== undefined
            ? Math.max(50, Math.min(200, Math.round(Number(patch.clock_scale))))
            : store.clockWidgetScale
        const nextClockFormat = patch.clock_format !== undefined ? String(patch.clock_format) : store.clockWidgetFormat
        const nextClockSilhouette = patch.clock_silhouette !== undefined ? String(patch.clock_silhouette) : store.clockWidgetSilhouette
        let nextStyleKind = patch.style_source_kind !== undefined ? String(patch.style_source_kind) : store.widgetStyleSourceKind
        const nextSurface = patch.surface_style !== undefined ? String(patch.surface_style) : store.resolvedWidgetStyle
        const nextGauge = patch.gauge_style !== undefined ? String(patch.gauge_style) : store.resolvedGaugeStyle
        const nextGlow = patch.accent_glow !== undefined ? String(patch.accent_glow) : store.resolvedGlowLevel
        if (patch.surface_style !== undefined || patch.gauge_style !== undefined || patch.accent_glow !== undefined) {
            nextStyleKind = "custom_override"
        }
        const nextStyleSource = nextStyleKind === "custom_override"
            ? { kind: "custom_override", surface_style: nextSurface, gauge_style: nextGauge, accent_glow: nextGlow }
            : { kind: "theme_default" }

        let nextQuoteKind = patch.clock_quote_source_kind !== undefined ? String(patch.clock_quote_source_kind) : store.clockQuoteSourceKind
        const nextQuoteCustom = patch.clock_quote !== undefined ? String(patch.clock_quote) : store.clockQuoteCustom
        if (patch.clock_quote !== undefined) {
            nextQuoteKind = "custom_override"
        }
        const nextQuoteSource = nextQuoteKind === "custom_override"
            ? { kind: "custom_override", quote: nextQuoteCustom }
            : { kind: "theme_default" }

        const nextHwEnabled = patch.hw_enabled !== undefined ? Boolean(patch.hw_enabled) : store.hwWidgetEnabled
        const nextHwAnchor = patch.hw_anchor !== undefined ? String(patch.hw_anchor) : store.hwWidgetAnchor
        const nextHwScale = patch.hw_scale !== undefined
            ? Math.max(50, Math.min(200, Math.round(Number(patch.hw_scale))))
            : store.hwWidgetScale
        const nextMediaEnabled = patch.media_enabled !== undefined ? Boolean(patch.media_enabled) : store.mediaWidgetEnabled
        const nextNetworkEnabled = patch.network_enabled !== undefined ? Boolean(patch.network_enabled) : store.networkWidgetEnabled
        const nextVisualizerEnabled = patch.visualizer_enabled !== undefined ? Boolean(patch.visualizer_enabled) : store.visualizerWidgetEnabled
        const nextVisualizerStyle = patch.visualizer_style !== undefined ? String(patch.visualizer_style) : store.visualizerStyle
        const nextWeatherEnabled = patch.weather_enabled !== undefined ? Boolean(patch.weather_enabled) : store.weatherWidgetEnabled
        const nextWeatherLocation = patch.weather_location !== undefined ? String(patch.weather_location).trim() : store.weatherLocation
        const nextNotesEnabled = patch.notes_enabled !== undefined ? Boolean(patch.notes_enabled) : store.notesWidgetEnabled
        const nextCalendarEnabled = patch.calendar_enabled !== undefined ? Boolean(patch.calendar_enabled) : store.calendarWidgetEnabled
        const nextFocusTimerEnabled = patch.focus_timer_enabled !== undefined ? Boolean(patch.focus_timer_enabled) : store.focusTimerWidgetEnabled
        const nextDevHudEnabled = patch.dev_hud_enabled !== undefined ? Boolean(patch.dev_hud_enabled) : store.devHudWidgetEnabled
        const nextPetEnabled = patch.pet_enabled !== undefined ? Boolean(patch.pet_enabled) : store.petWidgetEnabled
        const nextPetMode = patch.pet_motion_mode !== undefined ? String(patch.pet_motion_mode) : store.petMotionMode
        const nextPetSpeed = patch.pet_speed !== undefined
            ? Math.max(20, Math.min(240, Math.round(Number(patch.pet_speed))))
            : store.petSpeed
        const nextPetScale = patch.pet_scale !== undefined
            ? Math.max(50, Math.min(250, Math.round(Number(patch.pet_scale))))
            : store.petScale
        const nextPetAnchor = patch.pet_anchor !== undefined ? String(patch.pet_anchor) : store.petAnchor
        const nextPetReactions = patch.pet_reactions_enabled !== undefined ? Boolean(patch.pet_reactions_enabled) : store.petReactionsEnabled
        const nextAssetSource = (store.petAssetSourceKind === "custom_override" && store.petCustomPath.length > 0)
            ? { kind: "custom_override", path: store.petCustomPath }
            : { kind: "theme_default" }

        const placementsList = []
        const keys = Object.keys(store.widgetPlacements || {})
        for (let pi = 0; pi < keys.length; pi++) {
            const p = store.widgetPlacements[keys[pi]]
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
                quote_source: nextQuoteSource,
                silhouette: nextClockSilhouette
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
            dev_hud_widget: nextDevHudEnabled ? "enabled" : "disabled",
            pet_widget: {
                enabled: nextPetEnabled ? "enabled" : "disabled",
                asset_source: nextAssetSource,
                motion_mode: nextPetMode,
                speed: nextPetSpeed,
                scale: nextPetScale,
                anchor: nextPetAnchor,
                reactions_enabled: nextPetReactions
            },
            active_preset: store.activeWidgetPreset,
            placements: placementsList,
            auto_suspend_in_gaming: nextAutoGaming ? "enabled" : "disabled"
        }
        if (nextWeatherLocation.length > 0) {
            cfg.weather_location = nextWeatherLocation
        }

        store.applyDesktopWidgetsConfig(cfg)
        store.clearError()
        store.emitCommand({ type: "update_desktop_widgets_config", config: cfg })
    }

    function applyWeatherStatePayload(weatherObj, weatherStateObj) {
        let changed = 0
        if (weatherStateObj && weatherStateObj.state) {
            const st = String(weatherStateObj.state)
            changed += StateDiff.setScalar(store, "weatherStatus", st)
            if (st === "ready" && weatherStateObj.snapshot) {
                changed += StateDiff.setDeep(store, "weatherData", weatherStateObj.snapshot)
                changed += StateDiff.setScalar(store, "weatherErrorReason", "")
                return changed
            }
            if (st === "unavailable") {
                changed += StateDiff.setDeep(store, "weatherData", null)
                changed += StateDiff.setString(store, "weatherErrorReason", weatherStateObj.reason, "unavailable")
                return changed
            }
            changed += StateDiff.setScalar(store, "weatherErrorReason", "")
            if (weatherObj) {
                changed += StateDiff.setDeep(store, "weatherData", weatherObj)
            }
            return changed
        }
        if (weatherObj) {
            changed += StateDiff.setDeep(store, "weatherData", weatherObj)
            changed += StateDiff.setScalar(store, "weatherStatus", "ready")
            changed += StateDiff.setScalar(store, "weatherErrorReason", "")
        } else {
            changed += StateDiff.setDeep(store, "weatherData", null)
            changed += StateDiff.setScalar(store, "weatherStatus", "loading")
            changed += StateDiff.setScalar(store, "weatherErrorReason", "")
        }
        return changed
    }

    function applyDesktopWidgetsConfig(cfg) {
        if (!cfg) {
            return 0
        }
        let changed = 0
        changed += StateDiff.setBool(store, "desktopWidgetsEnabled", String(cfg.enabled || "enabled") === "enabled")
        changed += StateDiff.setBool(store, "widgetsAutoSuspendGaming", String(cfg.auto_suspend_in_gaming || "enabled") === "enabled")
        if (cfg.style_source && String(cfg.style_source.kind) === "custom_override") {
            changed += StateDiff.setScalar(store, "widgetStyleSourceKind", "custom_override")
            if (cfg.style_source.surface_style) {
                changed += StateDiff.setString(store, "resolvedWidgetStyle", cfg.style_source.surface_style, store.resolvedWidgetStyle)
            }
            if (cfg.style_source.gauge_style) {
                changed += StateDiff.setString(store, "resolvedGaugeStyle", cfg.style_source.gauge_style, store.resolvedGaugeStyle)
            }
            if (cfg.style_source.accent_glow) {
                changed += StateDiff.setString(store, "resolvedGlowLevel", cfg.style_source.accent_glow, store.resolvedGlowLevel)
            }
        } else {
            changed += StateDiff.setScalar(store, "widgetStyleSourceKind", "theme_default")
        }
        if (cfg.clock_widget) {
            changed += StateDiff.setBool(store, "clockWidgetEnabled", String(cfg.clock_widget.enabled || "enabled") === "enabled")
            changed += StateDiff.setString(store, "clockWidgetAnchor", cfg.clock_widget.anchor, "top_right")
            changed += StateDiff.setInt(store, "clockWidgetScale", cfg.clock_widget.scale, 100)
            changed += StateDiff.setString(store, "clockWidgetFormat", cfg.clock_widget.format, "hour24")
            changed += StateDiff.setString(store, "clockWidgetSilhouette", cfg.clock_widget.silhouette, "auto")
            if (cfg.clock_widget.silhouette && String(cfg.clock_widget.silhouette) !== "auto") {
                changed += StateDiff.setString(store, "resolvedClockSilhouette", cfg.clock_widget.silhouette, "prism")
            }
            const qs = cfg.clock_widget.quote_source
            if (qs && String(qs.kind) === "custom_override") {
                const quoteStr = String(qs.quote || "")
                changed += StateDiff.setScalar(store, "clockQuoteSourceKind", "custom_override")
                changed += StateDiff.setScalar(store, "clockQuoteCustom", quoteStr)
                changed += StateDiff.setScalar(store, "clockWidgetQuote", quoteStr)
            } else {
                changed += StateDiff.setScalar(store, "clockQuoteSourceKind", "theme_default")
                changed += StateDiff.setScalar(store, "clockQuoteCustom", "")
            }
        }
        if (cfg.hardware_widget) {
            changed += StateDiff.setBool(store, "hwWidgetEnabled", String(cfg.hardware_widget.enabled || "enabled") === "enabled")
            changed += StateDiff.setString(store, "hwWidgetAnchor", cfg.hardware_widget.anchor, "top_left")
            changed += StateDiff.setInt(store, "hwWidgetScale", cfg.hardware_widget.scale, 100)
        }
        if (cfg.media_widget !== undefined) {
            changed += StateDiff.setBool(store, "mediaWidgetEnabled", String(cfg.media_widget) === "enabled")
        }
        if (cfg.network_widget !== undefined) {
            changed += StateDiff.setBool(store, "networkWidgetEnabled", String(cfg.network_widget) === "enabled")
        }
        if (cfg.visualizer_widget !== undefined) {
            changed += StateDiff.setBool(store, "visualizerWidgetEnabled", String(cfg.visualizer_widget) === "enabled")
        }
        if (cfg.visualizer_style !== undefined) {
            changed += StateDiff.setString(store, "visualizerStyle", cfg.visualizer_style, "theme_default")
        }
        if (cfg.weather_widget !== undefined) {
            changed += StateDiff.setBool(store, "weatherWidgetEnabled", String(cfg.weather_widget) === "enabled")
        }
        changed += StateDiff.setString(store, "weatherLocation", cfg.weather_location, "")
        if (cfg.notes_widget !== undefined) {
            changed += StateDiff.setBool(store, "notesWidgetEnabled", String(cfg.notes_widget) === "enabled")
        }
        if (cfg.calendar_widget !== undefined) {
            changed += StateDiff.setBool(store, "calendarWidgetEnabled", String(cfg.calendar_widget) === "enabled")
        }
        if (cfg.focus_timer_widget !== undefined) {
            changed += StateDiff.setBool(store, "focusTimerWidgetEnabled", String(cfg.focus_timer_widget) === "enabled")
        }
        if (cfg.dev_hud_widget !== undefined) {
            changed += StateDiff.setBool(store, "devHudWidgetEnabled", String(cfg.dev_hud_widget) === "enabled")
        }
        if (cfg.active_preset) {
            changed += StateDiff.setString(store, "activeWidgetPreset", cfg.active_preset, store.activeWidgetPreset)
        }
        if (Array.isArray(cfg.placements) && cfg.placements.length > 0) {
            const nextMap = Object.assign({}, store.widgetPlacements)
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
            changed += StateDiff.setDeep(store, "widgetPlacements", nextMap)
        }
        if (cfg.pet_widget) {
            changed += StateDiff.setBool(store, "petWidgetEnabled", String(cfg.pet_widget.enabled || "enabled") === "enabled")
            const src = cfg.pet_widget.asset_source
            if (src && String(src.kind) === "custom_override" && src.path) {
                changed += StateDiff.setScalar(store, "petAssetSourceKind", "custom_override")
                changed += StateDiff.setString(store, "petCustomPath", src.path, "")
            } else {
                changed += StateDiff.setScalar(store, "petAssetSourceKind", "theme_default")
                changed += StateDiff.setScalar(store, "petCustomPath", "")
            }
            changed += StateDiff.setString(store, "petMotionMode", cfg.pet_widget.motion_mode, "patrol_bottom")
            changed += StateDiff.setInt(store, "petSpeed", cfg.pet_widget.speed, 75)
            changed += StateDiff.setInt(store, "petScale", cfg.pet_widget.scale, 100)
            changed += StateDiff.setString(store, "petAnchor", cfg.pet_widget.anchor, "bottom_center")
            changed += StateDiff.setBool(store, "petReactionsEnabled", cfg.pet_widget.reactions_enabled !== false)
        }
        return changed
    }

    function hydrate(state) {
        let changed = 0
        if (state.desktop_widgets) {
            changed += store.applyDesktopWidgetsConfig(state.desktop_widgets)
        }
        if (state.desktop_widgets_state) {
            changed += StateDiff.setString(store, "desktopWidgetsState", state.desktop_widgets_state, store.desktopWidgetsState)
        }
        if (state.resolved_widget_style) {
            changed += StateDiff.setString(store, "resolvedWidgetStyle", state.resolved_widget_style, store.resolvedWidgetStyle)
        }
        if (state.resolved_gauge_style) {
            changed += StateDiff.setString(store, "resolvedGaugeStyle", state.resolved_gauge_style, store.resolvedGaugeStyle)
        }
        if (state.resolved_visualizer_style) {
            changed += StateDiff.setString(store, "resolvedVisualizerStyle", state.resolved_visualizer_style, store.resolvedVisualizerStyle)
        }
        if (state.resolved_glow_level) {
            changed += StateDiff.setString(store, "resolvedGlowLevel", state.resolved_glow_level, store.resolvedGlowLevel)
        }
        if (state.resolved_clock_quote !== undefined) {
            changed += StateDiff.setString(store, "clockWidgetQuote", state.resolved_clock_quote, "")
        }
        if (state.resolved_clock_silhouette) {
            changed += StateDiff.setString(store, "resolvedClockSilhouette", state.resolved_clock_silhouette, "prism")
        }
        if (Array.isArray(state.quick_notes)) {
            changed += StateDiff.setDeep(store, "quickNotes", state.quick_notes)
        }
        if (state.notes_markdown_path !== undefined) {
            changed += StateDiff.setString(store, "notesMarkdownPath", state.notes_markdown_path, "")
        }
        if (Array.isArray(state.calendar_events)) {
            changed += StateDiff.setDeep(store, "calendarEvents", state.calendar_events)
        }
        if (Array.isArray(state.ics_calendar_events)) {
            changed += StateDiff.setDeep(store, "icsCalendarEvents", state.ics_calendar_events)
        } else {
            changed += StateDiff.setDeep(store, "icsCalendarEvents", [])
        }
        changed += store.applyWeatherStatePayload(state.weather, state.weather_state)
        return changed
    }

    function handleEvent(payload) {
        if (payload.type === "widget_updated" && payload.id) {
            const current = store.externalWidgets[payload.id]
            if (StateDiff.equalValue(current, payload)) {
                return { handled: true, mutations: 0 }
            }
            const nextWidgets = Object.assign({}, store.externalWidgets)
            nextWidgets[payload.id] = payload
            store.externalWidgets = nextWidgets
            return { handled: true, mutations: 1 }
        }
        if (payload.type === "widget_removed" && payload.id) {
            if (!Object.prototype.hasOwnProperty.call(store.externalWidgets, payload.id)) {
                return { handled: true, mutations: 0 }
            }
            const remaining = Object.assign({}, store.externalWidgets)
            delete remaining[payload.id]
            store.externalWidgets = remaining
            return { handled: true, mutations: 1 }
        }
        if (payload.type === "desktop_widgets_config_changed" && payload.config) {
            let changed = store.applyDesktopWidgetsConfig(payload.config)
            if (store.setResolvedPetAssetFn) {
                changed += store.setResolvedPetAssetFn(payload.resolved_pet_asset ? String(payload.resolved_pet_asset) : "")
            }
            if (payload.resolved_appearance) {
                changed += StateDiff.setString(store, "resolvedWidgetStyle", payload.resolved_appearance.surface_style, "luminous_glass")
                changed += StateDiff.setString(store, "resolvedGaugeStyle", payload.resolved_appearance.gauge_style, "radial_arc")
                changed += StateDiff.setString(store, "resolvedGlowLevel", payload.resolved_appearance.glow_level, "subtle")
                changed += StateDiff.setString(store, "clockWidgetQuote", payload.resolved_appearance.clock_quote, "")
                if (payload.resolved_appearance.visualizer_style) {
                    changed += StateDiff.setString(store, "resolvedVisualizerStyle", payload.resolved_appearance.visualizer_style, store.resolvedVisualizerStyle)
                }
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "audio_spectrum_updated") {
            let changed = 0
            if (Array.isArray(payload.bands)) {
                changed += StateDiff.setDeep(store, "audioSpectrumBands", payload.bands)
            }
            const active = typeof payload.audio_reactive_active === "boolean"
                ? payload.audio_reactive_active
                : (String(payload.state || "idle") === "active")
            changed += StateDiff.setBool(store, "audioSpectrumActive", active)
            const rawMilli = Number(payload.audio_energy_milli || 0)
            const nextEnergy = active && isFinite(rawMilli)
                ? Math.max(0.0, Math.min(1.0, rawMilli / 1000.0))
                : 0.0
            changed += StateDiff.setScalar(store, "audioEnergy", nextEnergy)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "desktop_widgets_runtime_state_changed" && payload.state) {
            return {
                handled: true,
                mutations: StateDiff.setString(store, "desktopWidgetsState", payload.state, store.desktopWidgetsState)
            }
        }
        if (payload.type === "quick_notes_changed" && Array.isArray(payload.notes)) {
            return { handled: true, mutations: StateDiff.setDeep(store, "quickNotes", payload.notes) }
        }
        if (payload.type === "quick_notes_markdown_synced") {
            let changed = StateDiff.setString(store, "notesMarkdownPath", payload.path, "")
            changed += StateDiff.setDeep(store, "notesMarkdownTasks", Array.isArray(payload.tasks) ? payload.tasks : [])
            changed += StateDiff.setString(store, "notesMarkdownRaw", payload.raw, "")
            changed += StateDiff.setBool(store, "notesMarkdownSynced", Boolean(payload.synced))
            changed += StateDiff.setString(store, "notesMarkdownError", payload.error, "")
            return { handled: true, mutations: changed }
        }
        if (payload.type === "calendar_events_changed" && Array.isArray(payload.events)) {
            return { handled: true, mutations: StateDiff.setDeep(store, "calendarEvents", payload.events) }
        }
        if (payload.type === "ics_calendar_events_changed" && Array.isArray(payload.events)) {
            return { handled: true, mutations: StateDiff.setDeep(store, "icsCalendarEvents", payload.events) }
        }
        if (payload.type === "weather_updated") {
            return { handled: true, mutations: store.applyWeatherStatePayload(payload.weather, payload.weather_state) }
        }
        if (payload.type === "dev_hud_snapshot_updated" && payload.snapshot) {
            return { handled: true, mutations: StateDiff.setDeep(store, "devHudSnapshot", payload.snapshot) }
        }
        if (payload.type === "pet_reaction_changed" && payload.state) {
            let changed = StateDiff.setString(store, "petReaction", payload.state.reaction, "idle")
            changed += StateDiff.setBool(store, "petReactionPersistent", Boolean(payload.state.persistent))
            return { handled: true, mutations: changed }
        }
        if (payload.type === "pet_xp_status_changed" && payload.status) {
            const st = payload.status
            const act = st.active || {}
            let changed = StateDiff.setBool(store, "petXpEnabled", Boolean(st.pet_xp_enabled))
            changed += StateDiff.setInt(store, "petXpLevel", act.level, 1)
            changed += StateDiff.setInt(store, "petXpTotal", act.xp, 0)
            changed += StateDiff.setInt(store, "petXpIntoLevel", act.xp_into_level, 0)
            changed += StateDiff.setInt(store, "petXpForNextLevel", act.xp_for_next_level, 0)
            return { handled: true, mutations: changed }
        }
        return { handled: false, mutations: 0 }
    }
}
