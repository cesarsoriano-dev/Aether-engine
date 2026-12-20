pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

// Adaptive dark glassmorphism button (zero native white Qt6 controls).
// Variants: "primary", "secondary", "ghost", "danger".
Rectangle {
    id: btn

    property string text: ""
    property string icon: ""
    property string variant: "secondary"
    property bool active: false
    property bool enabledState: true
    property int fontSize: 12
    property int horizontalPadding: 12

    signal clicked()

    readonly property bool isPrimaryStyle: btn.variant === "primary" || btn.active
    readonly property bool isDanger: btn.variant === "danger"
    readonly property bool isGhost: btn.variant === "ghost" && !btn.active

    implicitWidth: contentRow.implicitWidth + (btn.horizontalPadding * 2)
    implicitHeight: 34
    radius: Math.max(6, Math.min(12, AetherBridge.geometryRounding - 4))
    opacity: btn.enabledState ? 1.0 : 0.45

    color: {
        if (btn.isDanger) {
            return mouseArea.containsMouse
                ? Qt.rgba(0.94, 0.27, 0.27, 0.36)
                : Qt.rgba(0.94, 0.27, 0.27, 0.20)
        }
        if (btn.isPrimaryStyle) {
            return mouseArea.containsMouse
                ? Qt.lighter(AetherBridge.primary, 1.12)
                : AetherBridge.primary
        }
        if (btn.isGhost) {
            return mouseArea.containsMouse ? AetherBridge.primarySubtle : "transparent"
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
            return AetherBridge.primary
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
            visible: btn.icon.length > 0
            text: btn.icon
            font.pixelSize: btn.fontSize + 1
            color: btn.isPrimaryStyle
                ? AetherBridge.surfaceColor
                : (btn.isDanger ? AetherBridge.dangerColor : AetherBridge.primary)
        }

        Text {
            visible: btn.text.length > 0
            text: btn.text
            font.pixelSize: btn.fontSize
            font.bold: btn.isPrimaryStyle || btn.isDanger
            color: btn.isPrimaryStyle
                ? AetherBridge.surfaceColor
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
