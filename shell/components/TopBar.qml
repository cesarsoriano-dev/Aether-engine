import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "../bridge"

// Modular reactive top bar with ZERO idle polling timers (0 FPS / 0.0% GPU in idle).
PanelWindow {
    id: barWindow

    required property var targetScreen
    property string activeWorkspaceLabel: "1"
    property string mediaSummary: ""
    property string powerStatusLabel: "AC"
    property string networkStatusLabel: "Online"
    property int unreadNotifications: 0

    screen: targetScreen
    implicitHeight: 34
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.namespace: "aether-topbar"
    color: "transparent"

    anchors {
        top: true
        left: true
        right: true
    }

    Rectangle {
        anchors.fill: parent
        anchors.leftMargin: 8
        anchors.rightMargin: 8
        anchors.topMargin: 4
        radius: 10
        color: AetherBridge.surfaceColor
        border.width: 1
        border.color: AetherBridge.accentColor

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 12

            Text {
                text: "WS " + barWindow.activeWorkspaceLabel
                color: AetherBridge.accentColor
                font.bold: true
                font.pixelSize: 13
            }

            Text {
                text: AetherBridge.activeTheme
                color: AetherBridge.textColor
                font.pixelSize: 12
            }

            Item {
                Layout.fillWidth: true
            }

            Text {
                visible: barWindow.mediaSummary.length > 0
                text: barWindow.mediaSummary
                color: AetherBridge.textColor
                font.pixelSize: 12
                elide: Text.ElideRight
                Layout.maximumWidth: 260
            }

            Item {
                Layout.fillWidth: true
            }

            Text {
                text: barWindow.networkStatusLabel
                color: AetherBridge.textColor
                font.pixelSize: 12
            }

            Text {
                text: barWindow.powerStatusLabel
                color: AetherBridge.textColor
                font.pixelSize: 12
            }

            Text {
                visible: barWindow.unreadNotifications > 0
                text: "N:" + barWindow.unreadNotifications
                color: AetherBridge.accentColor
                font.bold: true
                font.pixelSize: 12
            }
        }
    }
}
