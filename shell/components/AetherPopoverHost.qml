pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import "../bridge"

PanelWindow {
    id: popoverHost

    default property alias contentData: cardBody.contentData
    signal closeRequested()

    property var parentBar: null
    property var targetScreen: null
    property string horizontalAlign: "end"
    property string verticalAlign: "start"
    property int cardWidth: 360
    property int cardHeight: 340
    property int cardPadding: 16
    property int barClearance: 10
    property int cardRadius: Math.max(16, Math.min(22, AetherBridge.geometryRounding))
    property string layerNamespace: "aether:popover"
    property bool panelShaderEnabled: false
    property bool entered: false

    readonly property int edgeGap: Math.max(10, AetherBridge.geometryGapsOut)
    readonly property int barThickness: {
        if (!popoverHost.parentBar) {
            return AetherBridge.barPosition === "top" ? 52 : 62
        }
        if (AetherBridge.barPosition === "top") {
            return Math.max(
                40,
                Math.round(popoverHost.parentBar.height || 0),
                Math.round(popoverHost.parentBar.implicitHeight || 0)
            )
        }
        return Math.max(
            50,
            Math.round(popoverHost.parentBar.width || 0),
            Math.round(popoverHost.parentBar.implicitWidth || 0)
        )
    }
    readonly property int effectiveWidth: viewport.width > 0
        ? Math.min(popoverHost.cardWidth, Math.max(220, viewport.width - popoverHost.edgeGap * 2))
        : popoverHost.cardWidth
    readonly property int effectiveHeight: viewport.height > 0
        ? Math.min(popoverHost.cardHeight, Math.max(160, viewport.height - popoverHost.edgeGap * 2))
        : popoverHost.cardHeight
    readonly property int resolvedX: {
        const gap = popoverHost.edgeGap
        const clearance = popoverHost.barClearance
        const vw = viewport.width > 0
            ? Math.max(popoverHost.effectiveWidth + gap * 2, viewport.width)
            : (popoverHost.effectiveWidth + gap * 2)
        const barW = popoverHost.barThickness
        let raw = gap
        if (AetherBridge.barPosition === "left") {
            raw = barW + clearance
            if (viewport.width <= 0) {
                return raw
            }
            return Math.max(barW + clearance, Math.min(vw - popoverHost.effectiveWidth - gap, raw))
        }
        if (AetherBridge.barPosition === "right") {
            raw = vw - barW - popoverHost.effectiveWidth - clearance
            return Math.max(gap, Math.min(vw - barW - popoverHost.effectiveWidth - clearance, raw))
        }
        const alignRight = AetherBridge.isRtl
            ? (popoverHost.horizontalAlign !== "end")
            : (popoverHost.horizontalAlign === "end")
        if (alignRight) {
            raw = vw - popoverHost.effectiveWidth - gap
        }
        return Math.max(gap, Math.min(vw - popoverHost.effectiveWidth - gap, raw))
    }
    readonly property int resolvedY: {
        const gap = popoverHost.edgeGap
        const clearance = popoverHost.barClearance
        const barH = popoverHost.barThickness
        if (AetherBridge.barPosition === "top") {
            const minTop = barH + clearance
            if (viewport.height <= 0) {
                return minTop
            }
            const maxTop = Math.max(minTop, viewport.height - popoverHost.effectiveHeight - gap)
            return Math.max(minTop, Math.min(maxTop, minTop))
        }
        const vh = viewport.height > 0
            ? Math.max(popoverHost.effectiveHeight + gap * 2, viewport.height)
            : (popoverHost.effectiveHeight + gap * 2)
        let raw = gap
        if (popoverHost.verticalAlign === "end") {
            raw = vh - popoverHost.effectiveHeight - gap
        }
        return Math.max(gap, Math.min(vh - popoverHost.effectiveHeight - gap, raw))
    }

    screen: popoverHost.targetScreen || (popoverHost.parentBar ? popoverHost.parentBar.targetScreen : null)
    visible: popoverHost.parentBar !== null || popoverHost.targetScreen !== null
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: popoverHost.layerNamespace
    BackgroundEffect.blurRegion: Region {
        item: cardFrame
        radius: popoverHost.cardRadius
    }
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Component.onCompleted: {
        popoverHost.entered = true
        if (popoverHost.panelShaderEnabled) {
            panelTransition.play()
        }
        viewport.forceActiveFocus()
    }

    Component.onDestruction: {
        const win = viewport.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    FocusScope {
        id: viewport
        anchors.fill: parent
        focus: true

        Keys.onEscapePressed: function (event) {
            event.accepted = true
            popoverHost.closeRequested()
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onPressed: function (mouse) {
                mouse.accepted = true
                popoverHost.closeRequested()
            }
        }

        RectangularShadow {
            anchors.fill: cardFrame
            radius: popoverHost.cardRadius
            blur: 24
            spread: 1
            color: AetherBridge.themeMode === "light"
                ? Qt.rgba(0.06, 0.10, 0.18, 0.20)
                : Qt.rgba(0.0, 0.0, 0.0, 0.46)
            opacity: popoverHost.entered ? 1.0 : 0.0

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
        }

        Item {
            id: cardFrame
            LayoutMirroring.enabled: AetherBridge.isRtl
            LayoutMirroring.childrenInherit: true
            x: popoverHost.resolvedX
            y: popoverHost.entered ? popoverHost.resolvedY : popoverHost.resolvedY + 4
            width: popoverHost.effectiveWidth
            height: popoverHost.effectiveHeight
            opacity: popoverHost.entered ? 1.0 : 0.0
            scale: popoverHost.entered ? 1.0 : 0.96

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
            Behavior on y {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: function (mouse) {
                    mouse.accepted = true
                }
            }

            AetherGlassCard {
                id: cardBody
                anchors.fill: parent
                cardRadius: popoverHost.cardRadius
                popoverSurface: true
                padding: popoverHost.cardPadding
            }

            AetherPanelTransition {
                id: panelTransition
                anchors.fill: cardBody
                targetItem: cardBody
            }
        }
    }
}
