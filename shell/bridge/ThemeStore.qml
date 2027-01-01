import QtQuick
import "StateDiff.js" as StateDiff
import "OklchTransition.js" as Oklch

QtObject {
    id: store

    property var sendCommandFn: null
    property var requestSnapshotFn: null
    property var clearErrorFn: null
    property int motionDurationMs: 180
    property bool ecoMode: false
    property bool gameModeActive: false
    property bool mprisDynamicPalette: false
    property bool mprisOverrideActive: false
    property color savedThemeAccentColor: Qt.rgba(0, 0, 0, 0)
    property color savedThemeSecondaryColor: Qt.rgba(0, 0, 0, 0)
    property color savedThemeTertiaryColor: Qt.rgba(0, 0, 0, 0)

    onMprisDynamicPaletteChanged: {
        if (!store.mprisDynamicPalette) {
            store.restoreThemePaletteFromMpris()
        }
    }
    onEcoModeChanged: {
        if (store.ecoMode) {
            store.restoreThemePaletteFromMpris()
        }
    }
    onGameModeActiveChanged: {
        if (store.gameModeActive) {
            store.restoreThemePaletteFromMpris()
        }
    }

    function restoreThemePaletteFromMpris() {
        if (!store.mprisOverrideActive) {
            return
        }
        store.mprisOverrideActive = false
        store.targetAccentColor = store.savedThemeAccentColor
        store.targetSecondaryColor = store.savedThemeSecondaryColor
        store.targetTertiaryColor = store.savedThemeTertiaryColor
        store.fromAccentColor = store.savedThemeAccentColor
        store.fromSecondaryColor = store.savedThemeSecondaryColor
        store.fromTertiaryColor = store.savedThemeTertiaryColor
        store.colorMixProgress = 1.0
    }

    function applyMprisAlbumArtSeed(seedColor, isPlaying) {
        const allow = store.mprisDynamicPalette
            && Boolean(isPlaying)
            && !store.ecoMode
            && !store.gameModeActive
            && Boolean(seedColor)
        if (!allow) {
            store.restoreThemePaletteFromMpris()
            return
        }
        const parsed = Qt.color(seedColor)
        if (!parsed || parsed.a <= 0.01) {
            store.restoreThemePaletteFromMpris()
            return
        }
        if (!store.mprisOverrideActive) {
            store.savedThemeAccentColor = store.targetAccentColor
            store.savedThemeSecondaryColor = store.targetSecondaryColor
            store.savedThemeTertiaryColor = store.targetTertiaryColor
            store.mprisOverrideActive = true
        }
        const ok = Oklch.rgbToOklch(parsed.r, parsed.g, parsed.b)
        const baseL = store.themeMode === "light" ? 0.44 : 0.72
        const baseC = Math.max(0.09, Math.min(0.18, ok.c))
        const pRgb = Oklch.oklchToRgb(baseL, baseC, ok.h)
        const sRgb = Oklch.oklchToRgb(baseL, baseC, (ok.h + 32.0) % 360.0)
        const tRgb = Oklch.oklchToRgb(baseL, baseC, (ok.h + 328.0) % 360.0)
        store.fromAccentColor = store.accentColor
        store.fromSecondaryColor = store.secondaryColor
        store.fromTertiaryColor = store.tertiaryColor
        store.targetAccentColor = Qt.rgba(pRgb.r, pRgb.g, pRgb.b, 1.0)
        store.targetSecondaryColor = Qt.rgba(sRgb.r, sRgb.g, sRgb.b, 1.0)
        store.targetTertiaryColor = Qt.rgba(tRgb.r, tRgb.g, tRgb.b, 1.0)
        if (store.effectiveColorTransitionMs > 0) {
            store.colorTransitionAnim.restart()
        } else {
            store.colorMixProgress = 1.0
        }
    }

    property string activeTheme: "evergreen"
    property string themeMode: "dark"
    property string renderingStyle: "standard"
    property string panelTransitionPreset: "origami_fold"
    property string surfaceGrainPreset: "film_subtle"
    property real surfaceGrainOpacity: 0.03
    property string surfaceGrainOverride: "auto"
    property int surfaceGrainOpacityOverrideMilli: -1
    readonly property string resolvedPanelTransition: store.panelTransitionPreset
    readonly property string resolvedSurfaceGrain: store.surfaceGrainPreset
    readonly property real resolvedSurfaceGrainOpacity: store.surfaceGrainOpacity

    property color fromSurfaceColor: "#141816"
    property color targetSurfaceColor: "#141816"
    property color fromSurfaceContainerColor: "#1d2420"
    property color targetSurfaceContainerColor: "#1d2420"
    property color fromTextColor: "#e6efe9"
    property color targetTextColor: "#e6efe9"
    property color fromAccentColor: "#4c9a6e"
    property color targetAccentColor: "#4c9a6e"
    property color fromSecondaryColor: "#63b3ed"
    property color targetSecondaryColor: "#63b3ed"
    property color fromTertiaryColor: "#f6ad55"
    property color targetTertiaryColor: "#f6ad55"

    property real colorMixProgress: 1.0
    property bool initialHydrationDone: false
    property int transitionPreviewNonce: 0

    property NumberAnimation colorTransitionAnim: NumberAnimation {
        target: store
        property: "colorMixProgress"
        from: 0.0
        to: 1.0
        duration: store.effectiveColorTransitionMs
        easing.type: Easing.OutCubic
    }

    readonly property int effectiveColorTransitionMs: (store.ecoMode || store.motionDurationMs <= 0)
        ? 0
        : (store.motionDurationMs <= 100 ? 180 : 320)

    readonly property color surfaceColor: store.blendOklch(
        store.fromSurfaceColor,
        store.targetSurfaceColor,
        store.colorMixProgress
    )
    readonly property color surfaceContainerColor: store.blendOklch(
        store.fromSurfaceContainerColor,
        store.targetSurfaceContainerColor,
        store.colorMixProgress
    )
    readonly property color textColor: store.blendOklch(
        store.fromTextColor,
        store.targetTextColor,
        store.colorMixProgress
    )
    readonly property color accentColor: store.blendOklch(
        store.fromAccentColor,
        store.targetAccentColor,
        store.colorMixProgress
    )
    readonly property color secondaryColor: store.blendOklch(
        store.fromSecondaryColor,
        store.targetSecondaryColor,
        store.colorMixProgress
    )
    readonly property color tertiaryColor: store.blendOklch(
        store.fromTertiaryColor,
        store.targetTertiaryColor,
        store.colorMixProgress
    )

    property string paletteHarmony: "analogous"
    property var accentPalette: ["#4c9a6e"]
    property var accentSlots: []
    property var accentTextSlots: []
    property string accentMode: "mono"
    property int geometryRounding: 16
    property var studioMotion: ({
        mode: "bezier",
        x1_milli: 220,
        y1_milli: 1000,
        x2_milli: 360,
        y2_milli: 1000,
        stiffness_tenths: 2800,
        damping_tenths: 240,
        mass_tenths: 10,
        duration_ms: 420
    })
    property string studioExtractedMode: "dark"
    property var studioCandidates: []
    property var studioApcaStatus: ({
        foreground_hex: "",
        surface_hex: "",
        apca_lc_tenths: 0,
        passes: true,
        fixed: false
    })
    property var studioQuotaReport: ({
        total_bytes: 2048,
        max_bytes: 52428800,
        file_count: 2,
        max_files: 50,
        symlink_count: 0,
        within_budget: false,
        error: ""
    })
    property var studioLivePreviewState: ({
        active: false,
        preview_theme_id: "",
        previous_theme_id: "",
        remaining_secs: 0,
        reverted: false
    })
    property var studioLastActionReport: ({
        ok: false,
        theme_id: "",
        output_path: "",
        sha256_path: "",
        sha256_hex: "",
        file_count: 0,
        unpacked_bytes: 0,
        error: ""
    })
    property int geometryBorderSize: 2
    property int geometryGapsOut: 12

    readonly property bool isPixelArtTheme: store.renderingStyle === "pixel_art"
        || Oklch.isPixelArtThemeId(store.activeTheme)
    readonly property int effectiveRounding: store.isPixelArtTheme
        ? Math.min(4, store.geometryRounding)
        : store.geometryRounding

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
    readonly property color safeAccent: Math.abs(store.relLuminance(accentColor) - store.relLuminance(surfaceColor)) < 0.24
        ? onSurface
        : accentColor
    readonly property color safeAccentText: store.pickContrastColor(safeAccent, surfaceColor, textColor)

    function relLuminance(c) {
        return 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
    }

    function pickContrastColor(bg, c1, c2) {
        const lb = store.relLuminance(bg)
        return Math.abs(lb - store.relLuminance(c1)) >= Math.abs(lb - store.relLuminance(c2)) ? c1 : c2
    }
    readonly property color outline: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.30)
    readonly property color outlineHover: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.72)
    readonly property color primarySubtle: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.16)
    readonly property color secondarySubtle: Qt.rgba(secondaryColor.r, secondaryColor.g, secondaryColor.b, 0.16)
    readonly property color tertiarySubtle: Qt.rgba(tertiaryColor.r, tertiaryColor.g, tertiaryColor.b, 0.16)
    readonly property color primaryGlow: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.28)
    readonly property color luminousHalo: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.26)
    property string glassModeOverride: "auto"
    property string effectiveGlassMode: "real_blur"
    readonly property real glassSurfaceTopAlpha: effectiveGlassMode === "solid_apca_fallback"
        ? 0.98
        : (effectiveGlassMode === "translucent_tinted" ? 0.88 : 0.74)
    readonly property real glassSurfaceBottomAlpha: effectiveGlassMode === "solid_apca_fallback"
        ? 1.00
        : (effectiveGlassMode === "translucent_tinted" ? 0.94 : 0.86)
    readonly property real glassPopoverTopAlpha: effectiveGlassMode === "solid_apca_fallback"
        ? 0.98
        : (effectiveGlassMode === "translucent_tinted" ? 0.92 : 0.84)
    readonly property real glassPopoverBottomAlpha: effectiveGlassMode === "solid_apca_fallback"
        ? 1.00
        : (effectiveGlassMode === "translucent_tinted" ? 0.96 : 0.92)
    readonly property real glassBarBgAlpha: effectiveGlassMode === "solid_apca_fallback"
        ? 0.98
        : (effectiveGlassMode === "translucent_tinted" ? 0.86 : 0.72)
    readonly property real glassPillBgAlpha: effectiveGlassMode === "solid_apca_fallback"
        ? 0.96
        : (effectiveGlassMode === "translucent_tinted" ? 0.84 : 0.70)
    readonly property color glassSurfaceTop: Qt.rgba(surfaceContainerColor.r, surfaceContainerColor.g, surfaceContainerColor.b, glassSurfaceTopAlpha)
    readonly property color glassSurfaceBottom: Qt.rgba(surfaceColor.r, surfaceColor.g, surfaceColor.b, glassSurfaceBottomAlpha)
    readonly property color glassPopoverTop: Qt.rgba(surfaceContainerColor.r, surfaceContainerColor.g, surfaceContainerColor.b, glassPopoverTopAlpha)
    readonly property color glassPopoverBottom: Qt.rgba(surfaceColor.r, surfaceColor.g, surfaceColor.b, glassPopoverBottomAlpha)
    readonly property color glassBarBg: Qt.rgba(surfaceColor.r, surfaceColor.g, surfaceColor.b, glassBarBgAlpha)
    readonly property color glassPillBg: Qt.rgba(surfaceContainerColor.r, surfaceContainerColor.g, surfaceContainerColor.b, glassPillBgAlpha)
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
    property string wallpaperTransitionMode: "auto"
    property string barMaterialMode: "theme"
    property string resolvedBarMaterial: "glass_clean"
    property int barMaterialIntensity: 100
    property string barSurfaceMode: "theme"
    property var customBarSurface: ({
        effect: "glass_clean",
        intensity: 55,
        scrim_opacity: 82,
        border_glow: 60,
        color_source: "theme_palette",
        motion: "static",
        seed: 42
    })
    property var resolvedBarSurface: ({
        effect: "glass_clean",
        intensity: 55,
        scrim_opacity: 82,
        border_glow: 60,
        color_source: "theme_palette",
        motion: "static",
        seed: 42
    })
    property string resolvedCustomBarShaderPath: ""
    property var availableCustomBarShaders: []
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

    function blendOklch(fromCol, toCol, progress) {
        if (progress >= 0.9999) {
            return toCol
        }
        if (progress <= 0.0001) {
            return fromCol
        }
        const rgba = Oklch.interpolateRgbaOklch(fromCol, toCol, progress)
        return Qt.rgba(rgba.r, rgba.g, rgba.b, rgba.a)
    }

    function normalizeTransitionMode(rawMode) {
        const clean = String(rawMode || "auto").trim().toLowerCase()
        if (clean === "smooth_dissolve") {
            return "crossfade_organic"
        }
        const allowed = [
            "auto",
            "crossfade_organic",
            "radial_mist",
            "prismatic_wipe",
            "glacial_fracture",
            "pixel_dissolve",
            "eclipse_iris"
        ]
        return allowed.indexOf(clean) >= 0 ? clean : "auto"
    }

    function applyColorTargets(nextAccent, nextSecondary, nextTertiary, nextMode) {
        const accentObj = Qt.color(String(nextAccent || store.targetAccentColor))
        const secondaryObj = Qt.color(String(nextSecondary || store.targetSecondaryColor))
        const tertiaryObj = Qt.color(String(nextTertiary || store.targetTertiaryColor))
        const modeStr = String(nextMode || store.themeMode)

        const surfRgba = Oklch.deriveSurfaceRgba(accentObj, modeStr, false)
        const contRgba = Oklch.deriveSurfaceRgba(accentObj, modeStr, true)
        const nextSurface = Qt.rgba(surfRgba.r, surfRgba.g, surfRgba.b, 1.0)
        const nextContainer = Qt.rgba(contRgba.r, contRgba.g, contRgba.b, 1.0)
        const nextText = Qt.color(modeStr === "light" ? "#141a17" : "#e6efe9")

        const changed = (
            String(store.targetAccentColor) !== String(accentObj)
            || String(store.targetSecondaryColor) !== String(secondaryObj)
            || String(store.targetTertiaryColor) !== String(tertiaryObj)
            || String(store.targetSurfaceColor) !== String(nextSurface)
            || String(store.targetSurfaceContainerColor) !== String(nextContainer)
            || String(store.targetTextColor) !== String(nextText)
        )
        if (!changed) {
            return 0
        }

        if (!store.initialHydrationDone || store.effectiveColorTransitionMs <= 0) {
            store.colorTransitionAnim.stop()
            store.fromAccentColor = accentObj
            store.targetAccentColor = accentObj
            store.fromSecondaryColor = secondaryObj
            store.targetSecondaryColor = secondaryObj
            store.fromTertiaryColor = tertiaryObj
            store.targetTertiaryColor = tertiaryObj
            store.fromSurfaceColor = nextSurface
            store.targetSurfaceColor = nextSurface
            store.fromSurfaceContainerColor = nextContainer
            store.targetSurfaceContainerColor = nextContainer
            store.fromTextColor = nextText
            store.targetTextColor = nextText
            store.colorMixProgress = 1.0
            return 1
        }

        store.fromAccentColor = store.accentColor
        store.fromSecondaryColor = store.secondaryColor
        store.fromTertiaryColor = store.tertiaryColor
        store.fromSurfaceColor = store.surfaceColor
        store.fromSurfaceContainerColor = store.surfaceContainerColor
        store.fromTextColor = store.textColor

        store.targetAccentColor = accentObj
        store.targetSecondaryColor = secondaryObj
        store.targetTertiaryColor = tertiaryObj
        store.targetSurfaceColor = nextSurface
        store.targetSurfaceContainerColor = nextContainer
        store.targetTextColor = nextText

        store.colorMixProgress = 0.0
        store.colorTransitionAnim.restart()
        return 1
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
        const nextMode = store.normalizeTransitionMode(mode)
        StateDiff.setScalar(store, "wallpaperTransitionMode", nextMode)
        if (store.clearErrorFn) {
            store.clearErrorFn()
        }
        if (store.sendCommandFn) {
            store.sendCommandFn({
                type: "set_wallpaper_transition",
                transition: nextMode
            })
        }
    }

    function requestPreviewWallpaperTransition() {
        if (Array.isArray(store.availableWallpapers) && store.availableWallpapers.length > 1) {
            store.requestNextWallpaper("")
            return
        }
        store.transitionPreviewNonce = store.transitionPreviewNonce + 1
    }

    function requestSetSurfaceGrain(presetOrAuto, opacityMilliOrNull) {
        const rawPreset = String(presetOrAuto || "auto").trim().toLowerCase()
        const valid = (rawPreset === "none" || rawPreset === "bayer_dither" || rawPreset === "paper_fiber" || rawPreset === "film_subtle")
            ? rawPreset
            : "auto"
        StateDiff.setScalar(store, "surfaceGrainOverride", valid)
        const hasOpacity = opacityMilliOrNull !== null && opacityMilliOrNull !== undefined && Number(opacityMilliOrNull) >= 0
        const clampedMilli = hasOpacity ? Math.max(0, Math.min(60, Math.round(Number(opacityMilliOrNull)))) : -1
        StateDiff.setScalar(store, "surfaceGrainOpacityOverrideMilli", clampedMilli)
        if (valid !== "auto") {
            StateDiff.setScalar(store, "surfaceGrainPreset", valid)
            if (valid === "none") {
                StateDiff.setScalar(store, "surfaceGrainOpacity", 0.0)
            } else if (clampedMilli >= 0) {
                StateDiff.setScalar(store, "surfaceGrainOpacity", clampedMilli / 1000.0)
            }
        } else if (clampedMilli >= 0) {
            StateDiff.setScalar(store, "surfaceGrainOpacity", clampedMilli / 1000.0)
        }
        if (store.clearErrorFn) {
            store.clearErrorFn()
        }
        if (store.sendCommandFn) {
            const payload = { type: "set_surface_grain" }
            if (valid !== "auto") {
                payload.preset = valid
            }
            if (clampedMilli >= 0) {
                payload.opacity_milli = clampedMilli
            }
            store.sendCommandFn(payload)
        }
    }

    function requestSetBarMaterialMode(mode) {
        const cleanMode = String(mode || "theme").trim().toLowerCase() === "clean" ? "clean" : "theme"
        StateDiff.setScalar(store, "barMaterialMode", cleanMode)
        StateDiff.setScalar(store, "barSurfaceMode", cleanMode)
        if (cleanMode === "clean") {
            StateDiff.setScalar(store, "resolvedBarMaterial", "glass_clean")
        }
        if (store.clearErrorFn) {
            store.clearErrorFn()
        }
        if (store.sendCommandFn) {
            store.sendCommandFn({
                type: "set_bar_material_mode",
                mode: cleanMode
            })
        }
    }

    function requestSetBarSurfaceConfig(mode, customSpec) {
        const raw = String(mode || "theme").trim().toLowerCase()
        const cleanMode = (raw === "clean" || raw === "custom") ? raw : "theme"
        StateDiff.setScalar(store, "barSurfaceMode", cleanMode)
        if (customSpec) {
            StateDiff.setDeep(store, "customBarSurface", customSpec)
        }
        if (store.clearErrorFn) {
            store.clearErrorFn()
        }
        if (store.sendCommandFn) {
            const payload = {
                type: "set_bar_surface_config",
                mode: cleanMode
            }
            if (customSpec) {
                payload.custom = customSpec
            }
            store.sendCommandFn(payload)
        }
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
        if (state.rendering_style) {
            changed += StateDiff.setString(store, "renderingStyle", state.rendering_style, "standard")
        } else {
            changed += StateDiff.setString(
                store,
                "renderingStyle",
                Oklch.isPixelArtThemeId(store.activeTheme) ? "pixel_art" : "standard",
                "standard"
            )
        }
        changed += store.applyColorTargets(
            state.accent_color || store.targetAccentColor,
            state.secondary_color || store.targetSecondaryColor,
            state.tertiary_color || store.targetTertiaryColor,
            state.mode || store.themeMode
        )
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
        if (state.mpris_dynamic_palette !== undefined) {
            changed += StateDiff.setBool(store, "mprisDynamicPalette", state.mpris_dynamic_palette)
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
        if (state.wallpaper_transition) {
            changed += StateDiff.setScalar(
                store,
                "wallpaperTransitionMode",
                store.normalizeTransitionMode(state.wallpaper_transition)
            )
        }
        if (state.panel_transition) {
            changed += StateDiff.setString(store, "panelTransitionPreset", state.panel_transition, "origami_fold")
        }
        if (state.surface_grain) {
            changed += StateDiff.setString(store, "surfaceGrainPreset", state.surface_grain, "film_subtle")
        }
        if (state.surface_grain_opacity_milli !== undefined) {
            const rawMilli = Number(state.surface_grain_opacity_milli)
            const clamped = isFinite(rawMilli) ? Math.max(0.0, Math.min(0.06, rawMilli / 1000.0)) : 0.03
            changed += StateDiff.setScalar(store, "surfaceGrainOpacity", clamped)
        }
        changed += StateDiff.setString(
            store,
            "surfaceGrainOverride",
            state.surface_grain_override ? String(state.surface_grain_override) : "auto",
            "auto"
        )
        const snapOvMilli = state.surface_grain_opacity_override_milli !== undefined && state.surface_grain_opacity_override_milli !== null
            ? Math.max(0, Math.min(60, Math.round(Number(state.surface_grain_opacity_override_milli))))
            : -1
        changed += StateDiff.setScalar(store, "surfaceGrainOpacityOverrideMilli", snapOvMilli)
        if (state.bar_material_mode) {
            changed += StateDiff.setString(store, "barMaterialMode", state.bar_material_mode, "theme")
        }
        if (state.resolved_bar_material) {
            changed += StateDiff.setString(store, "resolvedBarMaterial", state.resolved_bar_material, "glass_clean")
        }
        if (state.bar_material_intensity !== undefined) {
            changed += StateDiff.setInt(store, "barMaterialIntensity", state.bar_material_intensity, 100, 0, 100)
        }
        if (state.bar_surface_mode) {
            changed += StateDiff.setString(store, "barSurfaceMode", state.bar_surface_mode, "theme")
        }
        if (state.glass && state.glass.override_mode) {
            changed += StateDiff.setString(store, "glassModeOverride", state.glass.override_mode, "auto")
        }
        if (state.glass && state.glass.effective_mode) {
            changed += StateDiff.setString(store, "effectiveGlassMode", state.glass.effective_mode, "real_blur")
        }
        if (state.custom_bar_surface) {
            changed += StateDiff.setDeep(store, "customBarSurface", state.custom_bar_surface)
        }
        if (state.resolved_bar_surface) {
            changed += StateDiff.setDeep(store, "resolvedBarSurface", state.resolved_bar_surface)
        }
        const nextCustomPath = state.resolved_custom_bar_shader_path
            ? String(state.resolved_custom_bar_shader_path)
            : ""
        changed += StateDiff.setScalar(store, "resolvedCustomBarShaderPath", nextCustomPath)
        if (Array.isArray(state.available_custom_bar_shaders)) {
            changed += StateDiff.setDeep(store, "availableCustomBarShaders", state.available_custom_bar_shaders)
        }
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
        store.initialHydrationDone = true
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
        if (payload.type === "wallpaper_transition_changed" && payload.transition) {
            return {
                handled: true,
                mutations: StateDiff.setScalar(
                    store,
                    "wallpaperTransitionMode",
                    store.normalizeTransitionMode(payload.transition)
                )
            }
        }
        if (payload.type === "surface_grain_changed") {
            let changed = 0
            if (payload.surface_grain) {
                changed += StateDiff.setString(store, "surfaceGrainPreset", payload.surface_grain, "film_subtle")
            }
            if (payload.surface_grain_opacity_milli !== undefined) {
                const rawMilli = Number(payload.surface_grain_opacity_milli)
                const clamped = isFinite(rawMilli) ? Math.max(0.0, Math.min(0.06, rawMilli / 1000.0)) : 0.03
                changed += StateDiff.setScalar(store, "surfaceGrainOpacity", clamped)
            }
            changed += StateDiff.setString(
                store,
                "surfaceGrainOverride",
                payload.override_preset ? String(payload.override_preset) : "auto",
                "auto"
            )
            const ovMilli = payload.override_opacity_milli !== undefined && payload.override_opacity_milli !== null
                ? Math.max(0, Math.min(60, Math.round(Number(payload.override_opacity_milli))))
                : -1
            changed += StateDiff.setScalar(store, "surfaceGrainOpacityOverrideMilli", ovMilli)
            return { handled: true, mutations: changed }
        }
        if (payload.type === "bar_material_changed") {
            let changed = 0
            if (payload.mode) {
                changed += StateDiff.setString(store, "barMaterialMode", payload.mode, "theme")
            }
            if (payload.resolved_material) {
                changed += StateDiff.setString(store, "resolvedBarMaterial", payload.resolved_material, "glass_clean")
            }
            if (payload.intensity !== undefined) {
                changed += StateDiff.setInt(store, "barMaterialIntensity", payload.intensity, 100, 0, 100)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "bar_surface_changed") {
            let changed = 0
            if (payload.mode) {
                changed += StateDiff.setString(store, "barSurfaceMode", payload.mode, "theme")
            }
            if (payload.custom) {
                changed += StateDiff.setDeep(store, "customBarSurface", payload.custom)
            }
            if (payload.resolved) {
                changed += StateDiff.setDeep(store, "resolvedBarSurface", payload.resolved)
            }
            const nextPath = payload.resolved_custom_shader_path
                ? String(payload.resolved_custom_shader_path)
                : ""
            changed += StateDiff.setScalar(store, "resolvedCustomBarShaderPath", nextPath)
            if (Array.isArray(payload.available_custom_shaders)) {
                changed += StateDiff.setDeep(store, "availableCustomBarShaders", payload.available_custom_shaders)
            }
            return { handled: true, mutations: changed }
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
        if ((payload.type === "glass_status_ready" || payload.type === "glass_mode_changed") && payload.status) {
            let changed = 0
            if (payload.status.override_mode) {
                changed += StateDiff.setString(store, "glassModeOverride", payload.status.override_mode, "auto")
            }
            if (payload.status.effective_mode) {
                changed += StateDiff.setString(store, "effectiveGlassMode", payload.status.effective_mode, "real_blur")
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "studio_motion_changed" && payload.motion) {
            return { handled: true, mutations: StateDiff.setDeep(store, "studioMotion", payload.motion) }
        }
        if (payload.type === "studio_palette_extracted") {
            let changed = 0
            if (payload.mode) {
                changed += StateDiff.setString(store, "studioExtractedMode", payload.mode, "dark")
            }
            if (payload.candidates) {
                changed += StateDiff.setDeep(store, "studioCandidates", payload.candidates)
            }
            return { handled: true, mutations: changed }
        }
        if (payload.type === "studio_apca_evaluated" && payload.status) {
            return { handled: true, mutations: StateDiff.setDeep(store, "studioApcaStatus", payload.status) }
        }
        if (payload.type === "studio_quota_audited" && payload.report) {
            return { handled: true, mutations: StateDiff.setDeep(store, "studioQuotaReport", payload.report) }
        }
        if (payload.type === "studio_live_preview_updated" && payload.state) {
            return { handled: true, mutations: StateDiff.setDeep(store, "studioLivePreviewState", payload.state) }
        }
        if ((payload.type === "studio_saved" || payload.type === "studio_exported") && payload.report) {
            return { handled: true, mutations: StateDiff.setDeep(store, "studioLastActionReport", payload.report) }
        }
        return { handled: false, mutations: 0 }
    }

    function requestGetStudioMotion() {
        if (store.sendCommandFn) {
            store.sendCommandFn({ type: "get_studio_motion" })
        }
    }

    function requestApplyStudioMotion(motionPayload) {
        if (store.sendCommandFn && motionPayload) {
            store.sendCommandFn({ type: "apply_studio_motion", motion: motionPayload })
        }
    }

    function requestStudioExtractFromWallpaper(imagePath, modeStr) {
        if (!store.sendCommandFn) return
        const cmd = { type: "studio_extract_from_wallpaper", image_path: String(imagePath || "") }
        if (modeStr === "dark" || modeStr === "light") {
            cmd.mode = modeStr
        }
        store.sendCommandFn(cmd)
    }

    function requestStudioAutoFixApca(fgHex, surfaceHex, modeStr) {
        if (!store.sendCommandFn) return
        store.sendCommandFn({
            type: "studio_auto_fix_apca",
            foreground_hex: String(fgHex || ""),
            surface_hex: String(surfaceHex || ""),
            mode: modeStr === "light" ? "light" : "dark"
        })
    }

    function requestStudioAuditQuota(draftPayload) {
        if (store.sendCommandFn && draftPayload) {
            store.sendCommandFn({ type: "studio_audit_quota", draft: draftPayload })
        }
    }

    function requestStudioLivePreviewStart(draftPayload, durationSecs) {
        if (!store.sendCommandFn || !draftPayload) return
        const cmd = { type: "studio_live_preview_start", draft: draftPayload }
        if (durationSecs !== undefined && durationSecs !== null) {
            cmd.duration_secs = Number(durationSecs)
        }
        store.sendCommandFn(cmd)
    }

    function requestStudioLivePreviewKeep() {
        if (store.sendCommandFn) {
            store.sendCommandFn({ type: "studio_live_preview_keep" })
        }
    }

    function requestStudioLivePreviewRevert(keepPreview) {
        if (store.sendCommandFn) {
            store.sendCommandFn({ type: "studio_live_preview_revert", keep_preview: !!keepPreview })
        }
    }

    function requestStudioSaveLocal(draftPayload) {
        if (store.sendCommandFn && draftPayload) {
            store.sendCommandFn({ type: "studio_save_local", draft: draftPayload })
        }
    }

    function requestStudioExportPackage(draftPayload, outDir) {
        if (!store.sendCommandFn || !draftPayload) return
        const cmd = { type: "studio_export_package", draft: draftPayload }
        if (outDir && String(outDir).length > 0) {
            cmd.out_dir = String(outDir)
        }
        store.sendCommandFn(cmd)
    }
}
