import QtQuick
import "StateDiff.js" as StateDiff

QtObject {
    id: store

    property var sendCommandFn: null
    property var requestSnapshotFn: null
    property var clearErrorFn: null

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

    readonly property color primary: accentColor
    readonly property color secondary: secondaryColor
    readonly property color tertiary: tertiaryColor
    readonly property bool isHybridPalette: accentMode !== "mono"
        || (paletteHarmony !== "monochrome"
            && String(secondaryColor).toLowerCase() !== String(accentColor).toLowerCase())
    readonly property bool isMultihybridPalette: accentMode === "multihybrid"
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
    readonly property color onSurfaceMuted: Qt.rgba(textColor.r, textColor.g, textColor.b, themeMode === "light" ? 0.78 : 0.80)
    readonly property color accentLabel: themeMode === "light"
        ? Qt.darker(accentColor, 1.38)
        : Qt.lighter(accentColor, 1.18)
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
    readonly property alias wallpapers: store.wallpapersByMonitor
    property var pausedByMonitor: ({})
    property var availableWallpapers: []
    property var availableThemes: []

    property int cursorSize: 24
    property string cursorThemeSourceKind: "theme_default"
    property string cursorCustomThemeName: ""
    property string resolvedCursorTheme: "default"
    property var availableCursorThemes: []

    property string wallpaperTransitionShader: ""
    property string wallpaperTransitionMode: "smooth_dissolve"
    property string resolvedPetAsset: ""
    property string resolvedFetchAsset: ""

    readonly property string activeWallpaperThumb: {
        const monitors = Object.keys(store.wallpapersByMonitor)
        let activePath = ""
        if (monitors.length > 0 && store.wallpapersByMonitor[monitors[0]]) {
            activePath = String(store.wallpapersByMonitor[monitors[0]].path || "")
        }
        if (activePath.length > 0 && Array.isArray(store.availableWallpapers)) {
            for (let i = 0; i < store.availableWallpapers.length; i++) {
                const variant = store.availableWallpapers[i]
                if (variant && String(variant.path) === activePath && variant.thumbnail_path) {
                    return "file://" + String(variant.thumbnail_path)
                }
            }
        }
        if (Array.isArray(store.availableWallpapers)) {
            for (let j = 0; j < store.availableWallpapers.length; j++) {
                const first = store.availableWallpapers[j]
                if (first && first.thumbnail_path) {
                    return "file://" + String(first.thumbnail_path)
                }
            }
        }
        if (Array.isArray(store.availableThemes)) {
            for (let k = 0; k < store.availableThemes.length; k++) {
                const th = store.availableThemes[k]
                if (th && String(th.id) === store.activeTheme && th.default_wallpaper_thumb) {
                    return "file://" + String(th.default_wallpaper_thumb)
                }
            }
        }
        return ""
    }

    function accentAt(index) {
        const slots = store.accentSlots
        if (Array.isArray(slots) && slots.length > 0) {
            const len = slots.length
            const safeIdx = ((Math.floor(Number(index || 0)) % len) + len) % len
            const hex = slots[safeIdx]
            if (hex && String(hex).length > 0) {
                return Qt.color(String(hex))
            }
        }
        return store.accentColor
    }

    function accentTextAt(index) {
        const slots = store.accentTextSlots
        if (Array.isArray(slots) && slots.length > 0) {
            const len = slots.length
            const safeIdx = ((Math.floor(Number(index || 0)) % len) + len) % len
            const hex = slots[safeIdx]
            if (hex && String(hex).length > 0) {
                return Qt.color(String(hex))
            }
        }
        return store.accentAt(index)
    }

    function spectrumStopColor(fraction, alphaScale) {
        const t = Math.max(0.0, Math.min(1.0, Number(fraction || 0.0)))
        const a = alphaScale === undefined ? 1.0 : Math.max(0.0, Math.min(1.0, Number(alphaScale)))
        const slots = store.accentSlots
        let c = store.accentColor
        if (Array.isArray(slots) && slots.length >= 12) {
            const idx = Math.round(t * (slots.length - 1))
            c = store.accentAt(idx)
        } else if (Array.isArray(store.accentPalette) && store.accentPalette.length > 1) {
            const idx = Math.round(t * (store.accentPalette.length - 1))
            c = Qt.color(String(store.accentPalette[idx]))
        } else if (store.isHybridPalette) {
            c = t < 0.5 ? store.accentColor : store.secondaryColor
        }
        return Qt.rgba(c.r, c.g, c.b, c.a * a)
    }

    function isMonitorPaused(monitorName) {
        return Boolean(store.pausedByMonitor[monitorName])
    }

    function wallpaperForMonitor(monitorName) {
        const entry = store.wallpapersByMonitor[monitorName]
        if (entry) {
            return entry
        }
        const keys = Object.keys(store.wallpapersByMonitor)
        return keys.length > 0 ? store.wallpapersByMonitor[keys[0]] : null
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
        const resolved = store.toFileUrl(entry.resolved_path || "")
        if (resolved.length > 0) {
            return resolved
        }
        return store.toFileUrl(entry.path || "")
    }

    function setWallpaperTransitionMode(mode) {
        const nextMode = (String(mode) === "radial_mist") ? "radial_mist" : "smooth_dissolve"
        StateDiff.setScalar(store, "wallpaperTransitionMode", nextMode)
    }

    function setResolvedPetAsset(rawPath) {
        return StateDiff.setString(store, "resolvedPetAsset", rawPath, "")
    }

    function requestApplyTheme(themeId) {
        if (!themeId || themeId.length === 0 || !store.sendCommandFn) {
            return
        }
        store.sendCommandFn({
            type: "apply_theme",
            theme_id: String(themeId)
        })
    }

    function requestNextWallpaper(monitorName) {
        if (!store.sendCommandFn) {
            return
        }
        const payload = monitorName && monitorName.length > 0
            ? { type: "next_wallpaper", monitor: monitorName }
            : { type: "next_wallpaper" }
        store.sendCommandFn(payload)
    }

    function requestSetWallpaper(monitorName, relativePath) {
        if (!monitorName || !relativePath || !store.sendCommandFn) {
            return
        }
        store.sendCommandFn({
            type: "set_wallpaper",
            monitor: monitorName,
            path: relativePath
        })
    }

    function requestSetCursorSize(px) {
        const clamped = Math.max(16, Math.min(64, Math.round(Number(px || 24))))
        StateDiff.setScalar(store, "cursorSize", clamped)
        if (store.clearErrorFn) {
            store.clearErrorFn()
        }
        if (store.sendCommandFn) {
            store.sendCommandFn({
                type: "set_cursor_size",
                size: clamped
            })
        }
    }

    function requestSetCursorThemeDefault() {
        StateDiff.setScalar(store, "cursorThemeSourceKind", "theme_default")
        StateDiff.setScalar(store, "cursorCustomThemeName", "")
        if (store.clearErrorFn) {
            store.clearErrorFn()
        }
        if (store.sendCommandFn) {
            store.sendCommandFn({
                type: "set_cursor_theme",
                source: { kind: "theme_default" }
            })
        }
    }

    function requestSetCursorCustomTheme(themeName) {
        const clean = String(themeName || "").trim()
        if (clean.length === 0) {
            store.requestSetCursorThemeDefault()
            return
        }
        StateDiff.setScalar(store, "cursorThemeSourceKind", "custom_theme")
        StateDiff.setScalar(store, "cursorCustomThemeName", clean)
        StateDiff.setScalar(store, "resolvedCursorTheme", clean)
        if (store.clearErrorFn) {
            store.clearErrorFn()
        }
        if (store.sendCommandFn) {
            store.sendCommandFn({
                type: "set_cursor_theme",
                source: { kind: "custom_theme", name: clean }
            })
        }
    }

    function applyCursorSource(sourceObj) {
        let changed = 0
        if (sourceObj && String(sourceObj.kind) === "custom_theme" && sourceObj.name) {
            changed += StateDiff.setScalar(store, "cursorThemeSourceKind", "custom_theme")
            changed += StateDiff.setString(store, "cursorCustomThemeName", sourceObj.name, "")
        } else {
            changed += StateDiff.setScalar(store, "cursorThemeSourceKind", "theme_default")
            changed += StateDiff.setScalar(store, "cursorCustomThemeName", "")
        }
        return changed
    }

    function hydrate(state) {
        let changed = 0
        if (state.active_theme) {
            changed += StateDiff.setString(store, "activeTheme", state.active_theme, store.activeTheme)
        }
        if (state.mode) {
            changed += StateDiff.setString(store, "themeMode", state.mode, store.themeMode)
        }
        if (state.accent_color) {
            changed += StateDiff.setColor(store, "accentColor", state.accent_color)
        }
        if (state.secondary_color) {
            changed += StateDiff.setColor(store, "secondaryColor", state.secondary_color)
        }
        if (state.tertiary_color) {
            changed += StateDiff.setColor(store, "tertiaryColor", state.tertiary_color)
        }
        if (state.palette_harmony) {
            changed += StateDiff.setString(store, "paletteHarmony", state.palette_harmony, store.paletteHarmony)
        }
        if (Array.isArray(state.accents) && state.accents.length > 0) {
            changed += StateDiff.setDeep(store, "accentPalette", state.accents)
        } else if (state.accent_color) {
            changed += StateDiff.setDeep(store, "accentPalette", [String(state.accent_color)])
        }
        if (Array.isArray(state.accent_slots) && state.accent_slots.length > 0) {
            changed += StateDiff.setDeep(store, "accentSlots", state.accent_slots)
        }
        if (Array.isArray(state.accent_text_slots) && state.accent_text_slots.length > 0) {
            changed += StateDiff.setDeep(store, "accentTextSlots", state.accent_text_slots)
        }
        if (state.accent_mode) {
            changed += StateDiff.setString(store, "accentMode", state.accent_mode, store.accentMode)
        }
        if (state.geometry) {
            changed += StateDiff.setInt(store, "geometryRounding", state.geometry.rounding, 16)
            changed += StateDiff.setInt(store, "geometryBorderSize", state.geometry.border_size, 2)
            changed += StateDiff.setInt(store, "geometryGapsOut", state.geometry.gaps_out, 12)
        }
        if (Array.isArray(state.available_wallpapers)) {
            changed += StateDiff.setDeep(store, "availableWallpapers", state.available_wallpapers)
        }
        if (Array.isArray(state.available_themes)) {
            changed += StateDiff.setDeep(store, "availableThemes", state.available_themes)
        }
        const nextPet = state.resolved_pet_asset ? String(state.resolved_pet_asset) : ""
        changed += StateDiff.setScalar(store, "resolvedPetAsset", nextPet)
        const nextFetch = state.resolved_fetch_asset ? String(state.resolved_fetch_asset) : nextPet
        changed += StateDiff.setScalar(store, "resolvedFetchAsset", nextFetch)
        if (state.cursor_size !== undefined) {
            changed += StateDiff.setInt(store, "cursorSize", state.cursor_size, 24, 16, 64)
        }
        changed += store.applyCursorSource(state.cursor_theme_source)
        if (state.resolved_cursor_theme) {
            changed += StateDiff.setString(store, "resolvedCursorTheme", state.resolved_cursor_theme, store.resolvedCursorTheme)
        }
        if (Array.isArray(state.available_cursor_themes)) {
            changed += StateDiff.setDeep(store, "availableCursorThemes", state.available_cursor_themes)
        }
        const nextShader = state.wallpaper_transition_shader ? String(state.wallpaper_transition_shader) : ""
        changed += StateDiff.setScalar(store, "wallpaperTransitionShader", nextShader)
        if (state.wallpapers) {
            changed += StateDiff.setDeep(store, "wallpapersByMonitor", state.wallpapers)
            const pausedMap = {}
            const keys = Object.keys(state.wallpapers)
            for (let i = 0; i < keys.length; i++) {
                const monitor = keys[i]
                pausedMap[monitor] = Boolean(state.wallpapers[monitor].paused)
            }
            changed += StateDiff.setDeep(store, "pausedByMonitor", pausedMap)
        }
        return changed
    }

    function handleEvent(payload) {
        if (payload.type === "theme_applied" && payload.theme_id) {
            const changed = StateDiff.setString(store, "activeTheme", payload.theme_id, store.activeTheme)
            if (store.requestSnapshotFn) {
                store.requestSnapshotFn()
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "wallpaper_updated" && payload.monitor && payload.wallpaper) {
            const current = store.wallpapersByMonitor[payload.monitor]
            if (StateDiff.equalValue(current, payload.wallpaper)) {
                return { handled: true, mutations: 0 }
            }
            const nextWallpapers = Object.assign({}, store.wallpapersByMonitor)
            nextWallpapers[payload.monitor] = payload.wallpaper
            store.wallpapersByMonitor = nextWallpapers
            return { handled: true, mutations: 1 }
        }
        if (payload.type === "wallpaper_paused" && payload.monitor) {
            const nextVal = Boolean(payload.paused)
            if (Boolean(store.pausedByMonitor[payload.monitor]) === nextVal) {
                return { handled: true, mutations: 0 }
            }
            const nextPaused = Object.assign({}, store.pausedByMonitor)
            nextPaused[payload.monitor] = nextVal
            store.pausedByMonitor = nextPaused
            return { handled: true, mutations: 1 }
        }
        if (payload.type === "wallpapers_gallery_updated" && Array.isArray(payload.wallpapers)) {
            return {
                handled: true,
                mutations: StateDiff.setDeep(store, "availableWallpapers", payload.wallpapers)
            }
        }
        if (payload.type === "cursor_config_changed") {
            let changed = 0
            if (payload.size !== undefined) {
                changed += StateDiff.setInt(store, "cursorSize", payload.size, 24, 16, 64)
            }
            changed += store.applyCursorSource(payload.source)
            if (payload.resolved_theme) {
                changed += StateDiff.setString(store, "resolvedCursorTheme", payload.resolved_theme, store.resolvedCursorTheme)
            }
            if (Array.isArray(payload.available_themes)) {
                changed += StateDiff.setDeep(store, "availableCursorThemes", payload.available_themes)
            }
            return { handled: true, mutations: changed }
        }
        return { handled: false, mutations: 0 }
    }
}
