import QtQuick
import "StateDiff.js" as StateDiff

QtObject {
    id: store

    property bool ecoMode: false
    property string userBarStyle: "edition_default"
    property string userDockMode: "edition_default"
    property int effectiveMotionMs: 180

    property string _editionId: "hyprland"
    property string _editionSlug: "aether-hy"
    property string _editionTier: "tier1_full_wayland"
    property string _workspacePhilosophy: "numeric_pills"
    property string _barPhilosophy: "floating_islands"
    property string _dockPhilosophy: "intellihide_floating"
    property string _motionLanguage: "cinematic_spring"
    property string _surfacePhilosophy: "glass_blur"
    property bool _layerShell: true
    property bool _blurCapability: true
    property bool _hyprcursorCapability: true
    property bool _nativeIpcTheme: true
    property bool _externalBarPreserved: false

    readonly property string editionId: store._editionId
    readonly property string editionSlug: store._editionSlug
    readonly property string editionTier: store._editionTier
    readonly property string workspacePhilosophy: store._workspacePhilosophy
    readonly property string barPhilosophy: store._barPhilosophy
    readonly property string dockPhilosophy: store._dockPhilosophy
    readonly property string motionLanguage: store._motionLanguage
    readonly property string surfacePhilosophy: store._surfacePhilosophy

    readonly property bool layerShell: store._layerShell
    readonly property bool blurCapability: store._blurCapability
    readonly property bool hyprcursorCapability: store._hyprcursorCapability
    readonly property bool nativeIpcTheme: store._nativeIpcTheme
    readonly property bool externalBarPreserved: store._externalBarPreserved

    readonly property bool supportsBlur: store._blurCapability && !store.ecoMode
    readonly property bool prefersFlatSurface: store._surfacePhilosophy === "crisp_flat"
    readonly property bool isCrispInstantMotion: store._motionLanguage === "crisp_instant"
        || store._motionLanguage === "none"
    readonly property bool isCompactKeyboardBar: {
        const raw = String(store.userBarStyle || "").trim().toLowerCase()
        const usingDefault = raw.length === 0 || raw === "auto" || raw === "edition_default"
        return usingDefault && store._barPhilosophy === "compact_keyboard_first"
    }
    readonly property bool isStackingPanelBar: {
        const raw = String(store.userBarStyle || "").trim().toLowerCase()
        const usingDefault = raw.length === 0 || raw === "auto" || raw === "edition_default"
        return usingDefault && store._barPhilosophy === "stacking_panel"
    }
    readonly property bool isUltraMinimalTagsBar: {
        const raw = String(store.userBarStyle || "").trim().toLowerCase()
        const usingDefault = raw.length === 0 || raw === "auto" || raw === "edition_default"
        return usingDefault && store._barPhilosophy === "ultra_minimal_tags"
    }
    readonly property bool prefersDockEnabled: store._dockPhilosophy !== "disabled_by_default"
        && store._dockPhilosophy !== "external_native"
    readonly property bool prefersHorizontalMotion: store._motionLanguage === "horizontal_glide"
    readonly property int defaultTransitionDurationMs: (store.ecoMode
        || store._motionLanguage === "crisp_instant"
        || store._motionLanguage === "none")
        ? 0
        : (store._motionLanguage === "subtle_fade"
            ? 160
            : (store._motionLanguage === "horizontal_glide" ? 150 : 260))
    readonly property string resolvedBarStyle: {
        const raw = String(store.userBarStyle || "").trim().toLowerCase()
        if (raw.length > 0 && raw !== "auto" && raw !== "edition_default") {
            return raw
        }
        if (store._barPhilosophy === "floating_islands") return "floating_islands"
        if (store._barPhilosophy === "stacking_panel" || store._barPhilosophy === "edge_ribbon") return "full_glass"
        return "minimal_pill"
    }
    readonly property string resolvedDockMode: {
        const raw = String(store.userDockMode || "").trim().toLowerCase()
        if (raw.length > 0 && raw !== "auto" && raw !== "edition_default") {
            return raw
        }
        if (store._dockPhilosophy === "intellihide_floating") return "intelli_hide"
        if (store._dockPhilosophy === "minimal_taskbar") return "always_visible"
        return "disabled"
    }
    readonly property int resolvedMotionDurationMs: (store.ecoMode || store.effectiveMotionMs <= 0)
        ? 0
        : (store._motionLanguage === "cinematic_spring"
            ? store.defaultTransitionDurationMs
            : Math.min(store.effectiveMotionMs, store.defaultTransitionDurationMs))

    function hydrate(state) {
        if (!state) {
            return 0
        }
        const profile = state.edition_profile
        let changed = 0
        changed += StateDiff.setString(
            store,
            "_editionId",
            profile && profile.id ? profile.id : state.active_edition,
            "hyprland"
        )
        changed += StateDiff.setString(
            store,
            "_editionSlug",
            profile ? profile.slug : undefined,
            "aether-hy"
        )
        changed += StateDiff.setString(
            store,
            "_editionTier",
            profile ? profile.tier : undefined,
            "tier1_full_wayland"
        )
        changed += StateDiff.setString(
            store,
            "_workspacePhilosophy",
            profile ? profile.workspace : undefined,
            "numeric_pills"
        )
        changed += StateDiff.setString(
            store,
            "_barPhilosophy",
            profile ? profile.bar : undefined,
            "floating_islands"
        )
        changed += StateDiff.setString(
            store,
            "_dockPhilosophy",
            profile ? profile.dock : undefined,
            "intellihide_floating"
        )
        changed += StateDiff.setString(
            store,
            "_motionLanguage",
            profile ? profile.motion : undefined,
            "cinematic_spring"
        )
        changed += StateDiff.setString(
            store,
            "_surfacePhilosophy",
            profile ? profile.surface : undefined,
            "glass_blur"
        )
        const caps = profile ? profile.capabilities : undefined
        changed += StateDiff.setBool(store, "_layerShell", caps ? caps.layer_shell : true)
        changed += StateDiff.setBool(store, "_blurCapability", caps ? caps.blur : true)
        changed += StateDiff.setBool(store, "_hyprcursorCapability", caps ? caps.hyprcursor : true)
        changed += StateDiff.setBool(store, "_nativeIpcTheme", caps ? caps.native_ipc_theme : true)
        changed += StateDiff.setBool(
            store,
            "_externalBarPreserved",
            caps ? caps.external_bar_preserved : false
        )
        return changed
    }
}
