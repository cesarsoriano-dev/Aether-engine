pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import Quickshell.Widgets
import "../bridge"

Item {
    id: card

    default property alias contentData: innerContainer.data
    property bool interactive: false
    property bool active: false
    property bool showGlow: false
    property bool popoverSurface: false
    property bool blockPointer: false
    property string surfaceVariant: "luminous_glass"
    property string glowIntensity: "subtle"
    property bool hovered: hoverArea.containsMouse
    property bool pressed: hoverArea.pressed
    property string ambientImageSource: ""
    property real ambientOpacity: 0.42
    property int cardRadius: Math.max(8, AetherBridge.geometryRounding - 2)
    property int padding: 14
    property color customBorderColor: "transparent"
    property bool focusHighlightActive: false
    property real focusSweepProgress: -0.35
    property bool focusSweepRunning: false

    readonly property bool editionSupportsBlur: AetherBridge.edition.supportsBlur
    readonly property bool isCrispFlat: AetherBridge.edition.prefersFlatSurface
    readonly property int cardMotionMs: AetherBridge.edition.resolvedMotionDurationMs
    readonly property Gradient flatFreeGlassGradient: Gradient {
        GradientStop {
            position: 0.0
            color: card.active
                ? AetherBridge.primaryGlow
                : (card.popoverSurface ? AetherBridge.glassPopoverTop : AetherBridge.glassSurfaceTop)
        }
        GradientStop {
            position: 1.0
            color: card.popoverSurface ? AetherBridge.glassPopoverBottom : AetherBridge.glassSurfaceBottom
        }
    }
    readonly property bool bypassFocusSweep: AetherBridge.ecoMode
        || String(AetherBridge.motionPreference || "") === "reduce"
        || card.cardMotionMs <= 0

    readonly property string resolvedGrainKey: String(AetherBridge.theme.resolvedSurfaceGrain || "none").trim().toLowerCase()
    readonly property url grainTextureSource: {
        const key = card.resolvedGrainKey
        if (key === "none" || key === "") {
            return ""
        }
        if (key === "bayer_dither") {
            return Qt.resolvedUrl("../assets/textures/grain_bayer_dither.png")
        }
        if (key === "paper_fiber") {
            return Qt.resolvedUrl("../assets/textures/grain_paper_fiber.png")
        }
        return Qt.resolvedUrl("../assets/textures/grain_film_subtle.png")
    }
    readonly property real effectiveGrainOpacity: {
        if (card.grainTextureSource.toString().length === 0) {
            return 0.0
        }
        const v = Number(AetherBridge.theme.resolvedSurfaceGrainOpacity || 0.0)
        return isFinite(v) ? Math.max(0.0, Math.min(0.06, v)) : 0.0
    }
    readonly property bool grainActive: !AetherBridge.ecoMode
        && !card.isCrispFlat
        && card.resolvedGrainKey !== "none"
        && card.effectiveGrainOpacity > 0.001
        && card.grainTextureSource.toString().length > 0

    onFocusHighlightActiveChanged: {
        focusSweepAnim.stop()
        if (!card.focusHighlightActive || card.bypassFocusSweep) {
            card.focusSweepRunning = false
            card.focusSweepProgress = -0.35
            return
        }
        card.focusSweepProgress = -0.35
        card.focusSweepRunning = true
        focusSweepAnim.restart()
    }

    NumberAnimation {
        id: focusSweepAnim
        target: card
        property: "focusSweepProgress"
        from: -0.35
        to: 1.35
        duration: 450
        loops: 1
        easing.type: Easing.InOutCubic
        onStopped: {
            card.focusSweepRunning = false
            card.focusSweepProgress = -0.35
        }
    }

    signal clicked()

    readonly property color resolvedBorderColor: {
        if (card.customBorderColor.a > 0.01) {
            return card.customBorderColor
        }
        if (card.active) {
            return AetherBridge.primary
        }
        if (card.interactive && card.hovered) {
            return AetherBridge.outlineHover
        }
        return AetherBridge.outline
    }

    readonly property int effectiveRadius: {
        if (AetherBridge.isPixelArtTheme) {
            return Math.min(4, card.cardRadius)
        }
        if (card.isCrispFlat) {
            return Math.min(6, card.cardRadius)
        }
        return card.surfaceVariant === "technical_frame"
            ? Math.min(6, card.cardRadius)
            : card.cardRadius
    }
    readonly property int effectiveBorderWidth: card.isCrispFlat
        ? 1
        : ((card.active || card.surfaceVariant === "technical_frame") ? 2 : 1)
    readonly property real borderGradientOpacity: {
        if (card.isCrispFlat) {
            return 0.0
        }
        if (card.customBorderColor.a > 0.01) {
            return 0.0
        }
        const base = card.glowIntensity === "vivid"
            ? 0.72
            : (card.glowIntensity === "none" ? 0.22 : 0.44)
        if (card.active) {
            return Math.min(0.95, base + 0.25)
        }
        if (card.interactive && card.hovered) {
            return Math.min(0.85, base + 0.16)
        }
        return base
    }
    readonly property color crystalTopHighlight: AetherBridge.themeMode === "light"
        ? Qt.rgba(1.0, 1.0, 1.0, 0.56)
        : Qt.rgba(1.0, 1.0, 1.0, card.glowIntensity === "vivid" ? 0.24 : 0.17)
    readonly property color innerRimColor: AetherBridge.themeMode === "light"
        ? Qt.rgba(0.08, 0.12, 0.20, 0.08)
        : Qt.rgba(1.0, 1.0, 1.0, 0.07)

    RectangularShadow {
        visible: !card.isCrispFlat && card.glowIntensity !== "none" && (card.showGlow || card.active || card.glowIntensity === "vivid")
        anchors.fill: glassFrame
        radius: card.effectiveRadius
        blur: card.glowIntensity === "vivid" ? 22 : 16
        spread: card.glowIntensity === "vivid" ? 2 : 1
        opacity: card.glowIntensity === "vivid" ? 1.0 : 0.72
        color: AetherBridge.luminousHalo
    }

    Rectangle {
        id: multicolorBorderOuter
        visible: card.borderGradientOpacity > 0.01
        anchors.fill: parent
        radius: card.effectiveRadius
        opacity: card.borderGradientOpacity
        gradient: AetherSpectrumGradient {}

        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            opacity: 0.55
            gradient: Gradient {
                orientation: Gradient.Vertical
                GradientStop { position: 0.0; color: AetherBridge.primary }
                GradientStop { position: 0.55; color: AetherBridge.borderEndAccent }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }

        Behavior on opacity {
            enabled: card.cardMotionMs > 0
            NumberAnimation { duration: card.cardMotionMs }
        }
    }

    ClippingRectangle {
        id: glassFrame
        anchors.fill: parent
        anchors.margins: card.borderGradientOpacity > 0.01 ? card.effectiveBorderWidth : 0
        radius: Math.max(0, card.effectiveRadius - (card.borderGradientOpacity > 0.01 ? card.effectiveBorderWidth : 0))
        color: "transparent"
        contentUnderBorder: true
        border.width: card.borderGradientOpacity > 0.01 ? 0 : card.effectiveBorderWidth
        border.color: card.surfaceVariant === "technical_frame" && card.customBorderColor.a <= 0.01
            ? Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.52)
            : card.resolvedBorderColor

        Behavior on border.color {
            enabled: card.cardMotionMs > 0
            ColorAnimation { duration: card.cardMotionMs }
        }

        Rectangle {
            anchors.fill: parent
            opacity: card.isCrispFlat ? 0.98 : (card.surfaceVariant === "frosted_minimal" ? 0.78 : 1.0)
            color: card.isCrispFlat
                ? (card.popoverSurface ? AetherBridge.surfaceContainer : AetherBridge.surfaceColor)
                : "transparent"
            gradient: card.isCrispFlat ? null : card.flatFreeGlassGradient
        }

        Image {
            visible: card.ambientImageSource.length > 0
            anchors.fill: parent
            source: card.ambientImageSource
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            smooth: !AetherBridge.isPixelArtTheme
            mipmap: !AetherBridge.isPixelArtTheme
            opacity: card.ambientOpacity
        }

        Rectangle {
            visible: card.ambientImageSource.length > 0
            anchors.fill: parent
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: AetherBridge.glassSurfaceBottom }
                GradientStop { position: 0.48; color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.76) }
                GradientStop { position: 1.0; color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.24) }
            }
        }

        Image {
            visible: card.grainActive
            anchors.fill: parent
            source: card.grainActive ? card.grainTextureSource : ""
            fillMode: Image.Tile
            smooth: card.resolvedGrainKey !== "bayer_dither"
            cache: true
            asynchronous: true
            opacity: card.effectiveGrainOpacity
        }

        Rectangle {
            visible: !card.isCrispFlat
            anchors.fill: parent
            radius: glassFrame.radius
            color: "transparent"
            border.width: 1
            border.color: card.innerRimColor
        }

        Rectangle {
            visible: !card.isCrispFlat
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: Math.max(8, card.effectiveRadius * 0.42)
            anchors.rightMargin: Math.max(8, card.effectiveRadius * 0.42)
            height: 1
            opacity: card.focusHighlightActive ? 0.92 : 0.62
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.15) }
                GradientStop { position: 0.35; color: AetherBridge.primary }
                GradientStop { position: 0.65; color: AetherBridge.secondary }
                GradientStop { position: 1.0; color: Qt.rgba(AetherBridge.tertiary.r, AetherBridge.tertiary.g, AetherBridge.tertiary.b, 0.25) }
            }
        }

        Rectangle {
            visible: card.focusSweepRunning
            y: 0
            x: (glassFrame.width + width) * card.focusSweepProgress - width
            width: Math.max(48, Math.round(glassFrame.width * 0.32))
            height: 2
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: "transparent" }
                GradientStop { position: 0.5; color: AetherBridge.primary }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }

        Rectangle {
            anchors.fill: parent
            color: AetherBridge.primary
            opacity: card.interactive
                ? (card.pressed ? 0.15 : (card.hovered ? 0.09 : 0.0))
                : 0.0

            Behavior on opacity {
                enabled: card.cardMotionMs > 0
                NumberAnimation { duration: card.cardMotionMs }
            }
        }

        MouseArea {
            anchors.fill: parent
            enabled: card.blockPointer && !card.interactive
            acceptedButtons: Qt.AllButtons
            onPressed: function (mouse) { mouse.accepted = true }
        }

        Item {
            id: innerContainer
            anchors.fill: parent
            anchors.margins: card.padding
        }

        MouseArea {
            id: hoverArea
            anchors.fill: parent
            enabled: card.interactive
            hoverEnabled: card.interactive
            cursorShape: card.interactive ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: card.clicked()
        }
    }
}
