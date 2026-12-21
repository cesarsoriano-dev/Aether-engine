pragma ComponentBehavior: Bound

import QtQuick
import Quickshell.Widgets
import "../bridge"
import "BarMaterialDefs.js" as MaterialDefs

Item {
    id: surfaceRoot

    property string material: AetherBridge.resolvedBarMaterial
    property real intensity: AetherBridge.barMaterialIntensity / 100.0
    property int surfaceRadius: 14
    property string orientation: "horizontal"
    property bool fullBleed: false
    property string fullEdge: "bottom"
    property bool compact: false

    readonly property bool isVertical: surfaceRoot.orientation === "vertical"
    readonly property bool isLight: AetherBridge.themeMode === "light"
    readonly property bool isPixelMat: surfaceRoot.material === "pixel_dither"
    readonly property bool isPrismMat: surfaceRoot.material === "prism_spectrum"
    readonly property bool isPaperMat: surfaceRoot.material === "paper_grain"
    readonly property bool needsCanvas: MaterialDefs.needsCanvasTexture(surfaceRoot.material)
    readonly property int effectiveRadius: surfaceRoot.fullBleed
        ? 0
        : (surfaceRoot.isPixelMat
            ? Math.min(4, surfaceRoot.surfaceRadius)
            : surfaceRoot.surfaceRadius)
    readonly property int borderThickness: surfaceRoot.fullBleed
        ? 0
        : ((surfaceRoot.isPixelMat || surfaceRoot.isPrismMat) ? 2 : 1)

    readonly property real baseScrimAlpha: {
        if (surfaceRoot.isPaperMat) {
            return surfaceRoot.isLight ? 0.92 : 0.88
        }
        if (surfaceRoot.material === "scanline_crt" || surfaceRoot.material === "kintsugi_veins") {
            return surfaceRoot.isLight ? 0.88 : 0.84
        }
        if (surfaceRoot.material === "aero_gloss") {
            return surfaceRoot.isLight ? 0.80 : 0.76
        }
        return surfaceRoot.isLight ? 0.84 : 0.78
    }

    readonly property color scrimTopColor: Qt.rgba(
        AetherBridge.surfaceContainerColor.r,
        AetherBridge.surfaceContainerColor.g,
        AetherBridge.surfaceContainerColor.b,
        Math.min(0.95, surfaceRoot.baseScrimAlpha + (surfaceRoot.material === "aero_gloss" ? 0.04 : 0.0))
    )
    readonly property color scrimBottomColor: Qt.rgba(
        AetherBridge.surfaceColor.r,
        AetherBridge.surfaceColor.g,
        AetherBridge.surfaceColor.b,
        Math.min(0.96, surfaceRoot.baseScrimAlpha + 0.06)
    )

    readonly property color signatureBorderStart: {
        const m = surfaceRoot.material
        if (m === "frost_crystal") return surfaceRoot.isLight ? "#7dd3fc" : "#bae6fd"
        if (m === "aero_gloss") return surfaceRoot.isLight ? "#38bdf8" : "#e0f7ff"
        if (m === "kintsugi_veins") return "#eab308"
        if (m === "brass_rivets") return "#d6a34a"
        if (m === "paper_grain") return surfaceRoot.isLight ? Qt.rgba(0.18, 0.16, 0.14, 0.30) : Qt.rgba(0.90, 0.86, 0.78, 0.26)
        if (m === "halftone_ink") return surfaceRoot.isLight ? Qt.rgba(0.08, 0.10, 0.14, 0.65) : AetherBridge.primary
        if (m === "stained_lead") return Qt.rgba(0.10, 0.12, 0.16, 0.82)
        if (m === "cad_grid") return Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.78)
        if (m === "scanline_crt") return Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.72)
        return AetherBridge.primary
    }

    readonly property color signatureBorderEnd: {
        const m = surfaceRoot.material
        if (m === "frost_crystal") return AetherBridge.primary
        if (m === "aero_gloss") return AetherBridge.primary
        if (m === "kintsugi_veins") return "#a16207"
        if (m === "brass_rivets") return "#7c5318"
        if (m === "paper_grain") return surfaceRoot.signatureBorderStart
        if (m === "stained_lead") return Qt.rgba(AetherBridge.secondary.r, AetherBridge.secondary.g, AetherBridge.secondary.b, 0.65)
        return AetherBridge.secondary
    }

    readonly property real borderOpacity: {
        const m = surfaceRoot.material
        if (m === "prism_spectrum") return 0.92
        if (m === "kintsugi_veins" || m === "frost_crystal" || m === "aero_gloss") return 0.78
        if (m === "pixel_dither" || m === "halftone_ink" || m === "cad_grid") return 0.74
        if (m === "paper_grain") return 0.65
        return surfaceRoot.isLight ? 0.48 : 0.60
    }

    readonly property color topSpecularColor: {
        const m = surfaceRoot.material
        if (m === "paper_grain") return "transparent"
        if (m === "frost_crystal") return Qt.rgba(0.88, 0.97, 1.0, surfaceRoot.isLight ? 0.72 : 0.42)
        if (m === "aero_gloss") return Qt.rgba(1.0, 1.0, 1.0, surfaceRoot.isLight ? 0.78 : 0.50)
        if (m === "kintsugi_veins") return Qt.rgba(0.98, 0.84, 0.36, 0.34)
        if (m === "brass_rivets") return Qt.rgba(0.96, 0.84, 0.58, 0.30)
        return surfaceRoot.isLight
            ? Qt.rgba(1.0, 1.0, 1.0, 0.54)
            : Qt.rgba(1.0, 1.0, 1.0, 0.16)
    }

    readonly property string paintKey: AetherBridge.activeTheme
        + "|" + surfaceRoot.material
        + "|" + surfaceRoot.orientation
        + "|" + AetherBridge.themeMode
        + "|" + Math.round(surfaceRoot.intensity * 100)

    Rectangle {
        visible: !surfaceRoot.fullBleed && surfaceRoot.isPrismMat
        anchors.fill: parent
        radius: surfaceRoot.effectiveRadius
        opacity: surfaceRoot.borderOpacity
        gradient: AetherSpectrumGradient {
            orientation: surfaceRoot.isVertical ? Gradient.Vertical : Gradient.Horizontal
        }
    }

    Rectangle {
        visible: !surfaceRoot.fullBleed && !surfaceRoot.isPrismMat
        anchors.fill: parent
        radius: surfaceRoot.effectiveRadius
        antialiasing: !surfaceRoot.isPixelMat
        opacity: surfaceRoot.borderOpacity
        gradient: Gradient {
            orientation: surfaceRoot.isVertical ? Gradient.Vertical : Gradient.Horizontal
            GradientStop { position: 0.0; color: surfaceRoot.signatureBorderStart }
            GradientStop { position: 1.0; color: surfaceRoot.signatureBorderEnd }
        }
    }

    ClippingRectangle {
        id: clippedBody
        anchors.fill: parent
        anchors.margins: surfaceRoot.borderThickness
        radius: Math.max(0, surfaceRoot.effectiveRadius - surfaceRoot.borderThickness)
        color: "transparent"
        contentUnderBorder: true

        Rectangle {
            anchors.fill: parent
            antialiasing: !surfaceRoot.isPixelMat
            gradient: Gradient {
                orientation: surfaceRoot.isVertical ? Gradient.Horizontal : Gradient.Vertical
                GradientStop { position: 0.0; color: surfaceRoot.scrimTopColor }
                GradientStop { position: 1.0; color: surfaceRoot.scrimBottomColor }
            }
        }

        Rectangle {
            visible: surfaceRoot.isPrismMat
            anchors.fill: parent
            opacity: 0.16 * Math.max(0.0, Math.min(1.0, surfaceRoot.intensity))
            gradient: AetherSpectrumGradient {
                orientation: surfaceRoot.isVertical ? Gradient.Vertical : Gradient.Horizontal
            }
        }

        Loader {
            id: textureCanvasLoader
            anchors.fill: parent
            active: surfaceRoot.needsCanvas && width > 2 && height > 2
            sourceComponent: Canvas {
                id: procCanvas
                anchors.fill: parent
                smooth: !surfaceRoot.isPixelMat
                antialiasing: !surfaceRoot.isPixelMat
                renderStrategy: Canvas.Cooperative
                layer.enabled: true
                layer.smooth: !surfaceRoot.isPixelMat

                readonly property string keyTrigger: surfaceRoot.paintKey
                onKeyTriggerChanged: requestPaint()
                onWidthChanged: requestPaint()
                onHeightChanged: requestPaint()
                Component.onCompleted: requestPaint()

                onPaint: {
                    const ctx = getContext("2d")
                    if (!ctx) {
                        return
                    }
                    MaterialDefs.paintTexture(
                        ctx,
                        width,
                        height,
                        surfaceRoot.material,
                        surfaceRoot.orientation,
                        AetherBridge.themeMode,
                        AetherBridge.targetPrimary,
                        AetherBridge.targetSecondary,
                        AetherBridge.targetTertiary,
                        surfaceRoot.intensity
                    )
                }
            }
        }

        Rectangle {
            visible: !surfaceRoot.fullBleed && surfaceRoot.topSpecularColor.a > 0.01
            anchors.left: surfaceRoot.isVertical ? parent.left : parent.left
            anchors.right: surfaceRoot.isVertical ? undefined : parent.right
            anchors.top: parent.top
            anchors.bottom: surfaceRoot.isVertical ? parent.bottom : undefined
            anchors.leftMargin: surfaceRoot.isVertical ? 1 : (surfaceRoot.compact ? 14 : 10)
            anchors.rightMargin: surfaceRoot.isVertical ? 0 : (surfaceRoot.compact ? 14 : 10)
            anchors.topMargin: surfaceRoot.isVertical ? 10 : 1
            anchors.bottomMargin: surfaceRoot.isVertical ? 10 : 0
            width: surfaceRoot.isVertical ? 1 : undefined
            height: surfaceRoot.isVertical ? undefined : 1
            color: surfaceRoot.topSpecularColor
        }

        Rectangle {
            visible: surfaceRoot.fullBleed && surfaceRoot.isPrismMat
            anchors.left: surfaceRoot.fullEdge === "right" ? undefined : parent.left
            anchors.right: surfaceRoot.fullEdge === "left" ? undefined : parent.right
            anchors.top: surfaceRoot.fullEdge === "bottom" ? undefined : parent.top
            anchors.bottom: surfaceRoot.fullEdge === "top" ? undefined : parent.bottom
            width: (surfaceRoot.fullEdge === "left" || surfaceRoot.fullEdge === "right") ? 2 : undefined
            height: (surfaceRoot.fullEdge === "bottom" || surfaceRoot.fullEdge === "top") ? 2 : undefined
            opacity: surfaceRoot.borderOpacity
            gradient: AetherSpectrumGradient {
                orientation: (surfaceRoot.fullEdge === "left" || surfaceRoot.fullEdge === "right")
                    ? Gradient.Vertical
                    : Gradient.Horizontal
            }
        }

        Rectangle {
            visible: surfaceRoot.fullBleed && !surfaceRoot.isPrismMat
            anchors.left: surfaceRoot.fullEdge === "right" ? undefined : parent.left
            anchors.right: surfaceRoot.fullEdge === "left" ? undefined : parent.right
            anchors.top: surfaceRoot.fullEdge === "bottom" ? undefined : parent.top
            anchors.bottom: surfaceRoot.fullEdge === "top" ? undefined : parent.bottom
            width: (surfaceRoot.fullEdge === "left" || surfaceRoot.fullEdge === "right")
                ? (surfaceRoot.isPixelMat ? 2 : 1)
                : undefined
            height: (surfaceRoot.fullEdge === "bottom" || surfaceRoot.fullEdge === "top")
                ? (surfaceRoot.isPixelMat ? 2 : 1)
                : undefined
            opacity: surfaceRoot.borderOpacity
            gradient: Gradient {
                orientation: (surfaceRoot.fullEdge === "left" || surfaceRoot.fullEdge === "right")
                    ? Gradient.Vertical
                    : Gradient.Horizontal
                GradientStop { position: 0.0; color: surfaceRoot.signatureBorderStart }
                GradientStop { position: 1.0; color: surfaceRoot.signatureBorderEnd }
            }
        }
    }
}
