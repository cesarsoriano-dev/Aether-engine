pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

Rectangle {
    id: btn

    property string text: ""
    property string icon: ""
    property string variant: "secondary"
    property bool active: false
    property bool enabledState: true
    property int fontSize: 12
    property int horizontalPadding: 12
    property bool directionalIcon: false

    signal clicked()

    readonly property bool isPrimaryStyle: btn.variant === "primary" || btn.active
    readonly property bool isDanger: btn.variant === "danger"
    readonly property bool isGhost: btn.variant === "ghost" && !btn.active
    readonly property real primaryLum: 0.2126 * AetherBridge.primary.r + 0.7152 * AetherBridge.primary.g + 0.0722 * AetherBridge.primary.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property real textLum: 0.2126 * AetherBridge.onSurface.r + 0.7152 * AetherBridge.onSurface.g + 0.0722 * AetherBridge.onSurface.b
    readonly property bool primaryLowContrast: Math.abs(btn.primaryLum - btn.surfaceLum) < 0.24
    readonly property color effectiveActiveBg: btn.primaryLowContrast ? AetherBridge.onSurface : AetherBridge.primary
    readonly property real activeBgLum: 0.2126 * btn.effectiveActiveBg.r + 0.7152 * btn.effectiveActiveBg.g + 0.0722 * btn.effectiveActiveBg.b
    readonly property color effectiveActiveFg: Math.abs(btn.activeBgLum - btn.textLum) >= Math.abs(btn.activeBgLum - btn.surfaceLum)
        ? AetherBridge.onSurface
        : AetherBridge.surfaceColor
    readonly property color effectiveAccentIcon: btn.primaryLowContrast ? AetherBridge.onSurface : AetherBridge.accentLabel

    implicitWidth: contentRow.implicitWidth + (btn.horizontalPadding * 2)
    implicitHeight: 34
    radius: Math.max(6, Math.min(12, AetherBridge.geometryRounding - 4))
    opacity: btn.enabledState ? 1.0 : 0.45

    color: {
        if (btn.isDanger) {
            return mouseArea.containsMouse
                ? Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.28)
                : Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.14)
        }
        if (btn.isPrimaryStyle) {
            return mouseArea.containsMouse
                ? Qt.rgba(btn.effectiveActiveBg.r, btn.effectiveActiveBg.g, btn.effectiveActiveBg.b, 0.86)
                : btn.effectiveActiveBg
        }
        if (btn.isGhost) {
            return mouseArea.containsMouse
                ? Qt.rgba(btn.effectiveAccentIcon.r, btn.effectiveAccentIcon.g, btn.effectiveAccentIcon.b, 0.14)
                : Qt.rgba(0, 0, 0, 0)
        }
        return mouseArea.containsMouse
            ? AetherBridge.primaryGlow
            : AetherBridge.glassPillBg
    }

    border.width: btn.isGhost && !mouseArea.containsMouse ? 0 : 1
    border.color: {
        if (btn.isDanger) {
            return AetherBridge.dangerColor
        }
        if (btn.isPrimaryStyle) {
            return btn.effectiveActiveBg
        }
        return mouseArea.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline
    }

    Behavior on color {
        ColorAnimation { duration: 160 }
    }
    Behavior on border.color {
        ColorAnimation { duration: 160 }
    }

    RowLayout {
        id: contentRow
        anchors.centerIn: parent
        spacing: 6

        Text {
            id: btnIconGlyph
            visible: btn.icon.length > 0
            text: btn.icon
            font.pixelSize: btn.fontSize + 1
            color: btn.isPrimaryStyle
                ? btn.effectiveActiveFg
                : (btn.isDanger ? AetherBridge.dangerColor : btn.effectiveAccentIcon)
            transform: Scale {
                origin.x: btnIconGlyph.width / 2
                xScale: (btn.directionalIcon && btn.LayoutMirroring.enabled) ? -1 : 1
            }
        }

        Text {
            visible: btn.text.length > 0
            text: btn.text
            font.pixelSize: btn.fontSize
            font.bold: btn.isPrimaryStyle || btn.isDanger
            color: btn.isPrimaryStyle
                ? btn.effectiveActiveFg
                : (btn.isDanger ? AetherBridge.dangerColor : AetherBridge.onSurface)
        }
    }

    MouseArea {
        id: mouseArea
        anchors.fill: parent
        enabled: btn.enabledState
        hoverEnabled: true
        cursorShape: btn.enabledState ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: btn.clicked()
    }
}
