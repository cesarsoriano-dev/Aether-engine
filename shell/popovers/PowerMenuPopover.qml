pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import "../bridge"
import "../components"

AetherPopoverHost {
    id: powerPopup

    horizontalAlign: "end"
    verticalAlign: "end"
    cardWidth: 264
    cardHeight: Math.max(248, powerCol.implicitHeight + 32)
    cardPadding: 14

    function runSystemctl(verb) {
        powerActionProc.command = ["systemctl", verb]
        powerActionProc.running = true
        powerPopup.closeRequested()
    }

    Process {
        id: powerActionProc
        running: false
        command: ["true"]
    }

    ColumnLayout {
        id: powerCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                implicitWidth: 26
                implicitHeight: 26
                radius: 8
                color: AetherBridge.primarySubtle
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: "\uf011"
                    color: AetherBridge.primary
                    font.pixelSize: 12
                }
            }

            Text {
                Layout.fillWidth: true
                text: AetherI18n.t("session_actions")
                color: AetherBridge.onSurface
                font.pixelSize: 13
                font.weight: Font.Bold
                elide: Text.ElideRight
            }

            AetherButton {
                icon: "\uf00d"
                variant: "ghost"
                implicitHeight: 26
                horizontalPadding: 7
                onClicked: powerPopup.closeRequested()
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 1
            color: AetherBridge.outline
            opacity: 0.65
        }

        AetherButton {
            Layout.fillWidth: true
            icon: "\uf023"
            text: AetherI18n.t("lock_session")
            variant: "primary"
            implicitHeight: 36
            onClicked: {
                AetherBridge.requestLockSession()
                powerPopup.closeRequested()
            }
        }

        AetherButton {
            Layout.fillWidth: true
            icon: "\uf186"
            text: AetherI18n.t("suspend")
            implicitHeight: 36
            onClicked: {
                powerPopup.closeRequested()
                AetherBridge.requestToggleSessionOverlay()
            }
        }

        AetherButton {
            Layout.fillWidth: true
            icon: "\uf01e"
            text: AetherI18n.t("reboot")
            variant: "danger"
            implicitHeight: 36
            onClicked: powerPopup.runSystemctl("reboot")
        }

        AetherButton {
            Layout.fillWidth: true
            icon: "\uf011"
            text: AetherI18n.t("poweroff")
            variant: "danger"
            implicitHeight: 36
            onClicked: powerPopup.runSystemctl("poweroff")
        }
    }
}
