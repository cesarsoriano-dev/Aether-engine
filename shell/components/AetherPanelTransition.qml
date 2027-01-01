pragma ComponentBehavior: Bound

import QtQuick
import "../bridge"

Item {
    id: panelFx

    property Item targetItem: null
    property bool active: false
    property string preset: AetherBridge.theme.resolvedPanelTransition
    property int durationMs: 210
    property bool transitionActive: false
    property real progress: 1.0

    readonly property string normalizedPreset: String(panelFx.preset || "").trim().toLowerCase()
    readonly property string normalizedMotionLanguage: String(AetherBridge.edition.motionLanguage || "").trim().toLowerCase()
    readonly property bool bypassTransition: AetherBridge.ecoMode
        || String(AetherBridge.motionPreference || "") === "reduce"
        || AetherBridge.effectiveMotionMs <= 0
        || panelFx.normalizedPreset === "none"
        || panelFx.normalizedPreset === ""
        || panelFx.normalizedMotionLanguage === "crisp_instant"
        || panelFx.normalizedMotionLanguage === "none"
        || panelFx.targetItem === null

    readonly property url resolvedShaderUrl: {
        const key = panelFx.normalizedPreset
        if (key === "pixel_dissolve") {
            return Qt.resolvedUrl("../shaders/panel_pixel_dissolve.frag.qsb")
        }
        if (key === "ink_wipe") {
            return Qt.resolvedUrl("../shaders/panel_ink_wipe.frag.qsb")
        }
        if (key === "holo_scan") {
            return Qt.resolvedUrl("../shaders/panel_holo_scan.frag.qsb")
        }
        return Qt.resolvedUrl("../shaders/panel_origami_fold.frag.qsb")
    }

    function stop() {
        revealAnim.stop()
        panelFx.progress = 1.0
        panelFx.transitionActive = false
    }

    function play() {
        revealAnim.stop()
        if (panelFx.bypassTransition) {
            panelFx.progress = 1.0
            panelFx.transitionActive = false
            return
        }
        panelFx.progress = 0.0
        panelFx.transitionActive = true
        panelSource.scheduleUpdate()
        revealAnim.restart()
    }

    onActiveChanged: {
        if (panelFx.active) {
            panelFx.play()
        } else {
            panelFx.stop()
        }
    }

    onBypassTransitionChanged: {
        if (panelFx.bypassTransition) {
            panelFx.stop()
        }
    }

    Component.onDestruction: panelFx.stop()

    visible: panelFx.transitionActive
    enabled: false

    NumberAnimation {
        id: revealAnim
        target: panelFx
        property: "progress"
        from: 0.0
        to: 1.0
        duration: Math.max(180, Math.min(240, panelFx.durationMs))
        loops: 1
        easing.type: Easing.OutCubic
        onStopped: {
            panelFx.progress = 1.0
            panelFx.transitionActive = false
        }
    }

    ShaderEffectSource {
        id: panelSource
        sourceItem: panelFx.transitionActive ? panelFx.targetItem : null
        live: false
        hideSource: panelFx.transitionActive
        visible: false
    }

    ShaderEffect {
        id: panelShader
        anchors.fill: parent
        visible: panelFx.transitionActive
        enabled: panelFx.transitionActive
        property variant source: panelSource
        property real progress: panelFx.progress
        property real aspect: panelShader.width > 0 && panelShader.height > 0
            ? panelShader.width / panelShader.height
            : 1.0
        property color accentColor: AetherBridge.theme.safeAccent
        fragmentShader: panelFx.resolvedShaderUrl
    }
}
