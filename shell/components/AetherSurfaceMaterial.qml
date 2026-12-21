pragma ComponentBehavior: Bound

import QtQuick
import "../bridge"
import "BarSurfaceCatalog.js" as Catalog

Item {
    id: surfaceRoot

    property var surfaceSpec: null
    property int surfaceRadius: 14
    property string orientation: "horizontal"
    property bool fullBleed: false
    property string fullEdge: "bottom"
    property bool compact: false
    property bool forceClean: false
    property bool previewOnly: false
    property bool pauseAmbient: false
    property string customShaderUrlOverride: ""

    property real ambientTime: 0.0
    property bool shaderLoadFailed: false

    readonly property var activeSpec: surfaceRoot.surfaceSpec !== null
        ? surfaceRoot.surfaceSpec
        : AetherBridge.resolvedBarSurface
    readonly property string rawEffect: surfaceRoot.activeSpec && surfaceRoot.activeSpec.effect
        ? String(surfaceRoot.activeSpec.effect)
        : "glass_clean"
    readonly property bool runtimeDegraded: !surfaceRoot.previewOnly
        && (AetherBridge.ecoMode || AetherBridge.gameModeActive)
    readonly property string effectiveEffect: (surfaceRoot.forceClean || surfaceRoot.runtimeDegraded)
        ? "glass_clean"
        : surfaceRoot.rawEffect
    readonly property var effectMeta: Catalog.effectMeta(surfaceRoot.effectiveEffect)
    readonly property bool isVertical: surfaceRoot.orientation === "vertical"
    readonly property bool isLight: AetherBridge.themeMode === "light"
    readonly property int effectiveRadius: surfaceRoot.fullBleed
        ? 0
        : (surfaceRoot.effectMeta.sharp
            ? Math.min(4, surfaceRoot.surfaceRadius)
            : surfaceRoot.surfaceRadius)

    readonly property real specIntensity: surfaceRoot.activeSpec && surfaceRoot.activeSpec.intensity !== undefined
        ? Math.max(0.0, Math.min(1.0, Number(surfaceRoot.activeSpec.intensity) / 100.0))
        : 0.55
    readonly property real specScrim: surfaceRoot.activeSpec && surfaceRoot.activeSpec.scrim_opacity !== undefined
        ? Math.max(0.50, Math.min(0.95, Number(surfaceRoot.activeSpec.scrim_opacity) / 100.0))
        : 0.82
    readonly property real specGlow: surfaceRoot.activeSpec && surfaceRoot.activeSpec.border_glow !== undefined
        ? Math.max(0.0, Math.min(1.0, Number(surfaceRoot.activeSpec.border_glow) / 100.0))
        : 0.60
    readonly property real specSeed: surfaceRoot.activeSpec && surfaceRoot.activeSpec.seed !== undefined
        ? Number(surfaceRoot.activeSpec.seed)
        : 42.0
    readonly property bool wantsAmbient: surfaceRoot.activeSpec
        && String(surfaceRoot.activeSpec.motion || "static") === "ambient"
    readonly property bool ambientMotionRunning: surfaceRoot.shaderActive
        && surfaceRoot.wantsAmbient
        && !surfaceRoot.previewOnly
        && !surfaceRoot.pauseAmbient
        && surfaceRoot.visible
        && !surfaceRoot.runtimeDegraded

    readonly property url resolvedShaderUrl: {
        if (surfaceRoot.effectiveEffect === "glass_clean") {
            return ""
        }
        if (surfaceRoot.effectiveEffect === "custom_shader") {
            const rawPath = surfaceRoot.customShaderUrlOverride.length > 0
                ? surfaceRoot.customShaderUrlOverride
                : AetherBridge.resolvedCustomBarShaderPath
            return rawPath.length > 0 ? AetherBridge.toFileUrl(rawPath) : ""
        }
        const fileName = String(surfaceRoot.effectMeta.shader || "")
        return fileName.length > 0 ? Qt.resolvedUrl("../shaders/surface/" + fileName) : ""
    }

    readonly property bool shaderActive: surfaceRoot.visible
        && surfaceRoot.effectiveEffect !== "glass_clean"
        && String(surfaceRoot.resolvedShaderUrl).length > 0
        && !surfaceRoot.shaderLoadFailed
        && width > 2
        && height > 2

    readonly property var resolvedPalette: Catalog.resolveColors(
        surfaceRoot.activeSpec,
        AetherBridge.primary,
        AetherBridge.secondary,
        AetherBridge.tertiary
    )

    onResolvedShaderUrlChanged: {
        surfaceRoot.shaderLoadFailed = false
        if (!surfaceRoot.ambientMotionRunning) {
            surfaceRoot.ambientTime = 0.0
        }
    }

    onAmbientMotionRunningChanged: {
        if (!surfaceRoot.ambientMotionRunning) {
            surfaceRoot.ambientTime = 0.0
        }
    }

    Timer {
        id: ambientClock
        interval: 45
        repeat: true
        running: surfaceRoot.ambientMotionRunning
        onTriggered: {
            surfaceRoot.ambientTime = (surfaceRoot.ambientTime + 0.045) % 3600.0
        }
    }

    Item {
        id: cleanGlassFallback
        visible: !surfaceRoot.shaderActive
        anchors.fill: parent

        Rectangle {
            visible: !surfaceRoot.fullBleed
            anchors.fill: parent
            radius: surfaceRoot.effectiveRadius
            opacity: surfaceRoot.isLight ? 0.48 : 0.58
            gradient: Gradient {
                orientation: surfaceRoot.isVertical ? Gradient.Vertical : Gradient.Horizontal
                GradientStop { position: 0.0; color: AetherBridge.primary }
                GradientStop { position: 1.0; color: AetherBridge.secondary }
            }
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: surfaceRoot.fullBleed ? 0 : 1
            radius: Math.max(0, surfaceRoot.effectiveRadius - (surfaceRoot.fullBleed ? 0 : 1))
            gradient: Gradient {
                orientation: surfaceRoot.isVertical ? Gradient.Horizontal : Gradient.Vertical
                GradientStop {
                    position: 0.0
                    color: Qt.rgba(
                        AetherBridge.surfaceContainerColor.r,
                        AetherBridge.surfaceContainerColor.g,
                        AetherBridge.surfaceContainerColor.b,
                        Math.min(0.95, surfaceRoot.specScrim)
                    )
                }
                GradientStop {
                    position: 1.0
                    color: Qt.rgba(
                        AetherBridge.surfaceColor.r,
                        AetherBridge.surfaceColor.g,
                        AetherBridge.surfaceColor.b,
                        Math.min(0.96, surfaceRoot.specScrim + 0.05)
                    )
                }
            }
        }

        Rectangle {
            visible: !surfaceRoot.fullBleed
            anchors.left: parent.left
            anchors.right: surfaceRoot.isVertical ? undefined : parent.right
            anchors.top: parent.top
            anchors.bottom: surfaceRoot.isVertical ? parent.bottom : undefined
            anchors.leftMargin: surfaceRoot.isVertical ? 1 : (surfaceRoot.compact ? 14 : 10)
            anchors.rightMargin: surfaceRoot.isVertical ? 0 : (surfaceRoot.compact ? 14 : 10)
            anchors.topMargin: surfaceRoot.isVertical ? 10 : 1
            anchors.bottomMargin: surfaceRoot.isVertical ? 10 : 0
            width: surfaceRoot.isVertical ? 1 : undefined
            height: surfaceRoot.isVertical ? undefined : 1
            color: surfaceRoot.isLight
                ? Qt.rgba(1.0, 1.0, 1.0, 0.54)
                : Qt.rgba(1.0, 1.0, 1.0, 0.16)
        }
    }

    Loader {
        id: shaderEffectLoader
        anchors.fill: parent
        active: surfaceRoot.shaderActive
        sourceComponent: ShaderEffect {
            id: gpuSurface
            anchors.fill: parent
            fragmentShader: surfaceRoot.resolvedShaderUrl
            layer.enabled: !surfaceRoot.ambientMotionRunning
            layer.smooth: !surfaceRoot.effectMeta.sharp

            property vector2d u_resolution: Qt.vector2d(Math.max(4.0, width), Math.max(4.0, height))
            property real u_radius: surfaceRoot.effectiveRadius
            property real u_orientation: surfaceRoot.isVertical ? 1.0 : 0.0
            property real u_variant: Number(surfaceRoot.effectMeta.variant || 0)
            property real u_intensity: surfaceRoot.specIntensity
            property real u_scrim: surfaceRoot.specScrim
            property real u_glow: surfaceRoot.specGlow
            property real u_time: surfaceRoot.ambientTime
            property real u_seed: surfaceRoot.specSeed
            property real u_dark_mode: surfaceRoot.isLight ? 0.0 : 1.0
            property color u_color_a: Qt.color(String(surfaceRoot.resolvedPalette.a))
            property color u_color_b: Qt.color(String(surfaceRoot.resolvedPalette.b))
            property color u_color_c: Qt.color(String(surfaceRoot.resolvedPalette.c))
            property color u_surface_color: AetherBridge.surfaceColor
            property color u_surface_top: AetherBridge.surfaceContainerColor

            onStatusChanged: {
                if (status === ShaderEffect.Error) {
                    surfaceRoot.shaderLoadFailed = true
                }
            }
        }
    }

    Rectangle {
        visible: surfaceRoot.fullBleed
        anchors.left: surfaceRoot.fullEdge === "right" ? undefined : parent.left
        anchors.right: surfaceRoot.fullEdge === "left" ? undefined : parent.right
        anchors.top: surfaceRoot.fullEdge === "bottom" ? undefined : parent.top
        anchors.bottom: surfaceRoot.fullEdge === "top" ? undefined : parent.bottom
        width: (surfaceRoot.fullEdge === "left" || surfaceRoot.fullEdge === "right")
            ? (surfaceRoot.effectMeta.sharp ? 2 : 1)
            : undefined
        height: (surfaceRoot.fullEdge === "bottom" || surfaceRoot.fullEdge === "top")
            ? (surfaceRoot.effectMeta.sharp ? 2 : 1)
            : undefined
        opacity: Math.max(0.35, surfaceRoot.specGlow * 0.92)
        gradient: Gradient {
            orientation: (surfaceRoot.fullEdge === "left" || surfaceRoot.fullEdge === "right")
                ? Gradient.Vertical
                : Gradient.Horizontal
            GradientStop { position: 0.0; color: Qt.color(String(surfaceRoot.resolvedPalette.a)) }
            GradientStop { position: 1.0; color: Qt.color(String(surfaceRoot.resolvedPalette.b)) }
        }
    }
}
