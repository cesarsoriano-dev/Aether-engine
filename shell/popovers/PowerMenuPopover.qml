pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "../bridge"
import "../components"

// Lazy-loaded Glassmorphism Power Menu Popover (Lock, Suspend, Reboot, Poweroff).
PopupWindow {
    id: powerPopup

    signal closeRequested()

    property var parentBar: null
    property bool entered: false

    anchor.window: parentBar
    anchor.rect.x: {
        const gap = Math.max(8, AetherBridge.geometryGapsOut)
        if (!parentBar) return gap
        if (AetherBridge.barPosition === "left") return parentBar.width + 6
        if (AetherBridge.barPosition === "right") return -implicitWidth - 6
        return Math.max(gap, parentBar.width - implicitWidth - gap)
    }
    anchor.rect.y: {
        const gap = Math.max(8, AetherBridge.geometryGapsOut)
        if (!parentBar) return 48
        if (AetherBridge.barPosition === "top") return parentBar.height + 6
        return Math.max(gap, parentBar.height - implicitHeight - gap)
    }
    implicitWidth: 254
    implicitHeight: Math.max(232, powerCol.implicitHeight + 28)
    visible: parentBar !== null
    color: "transparent"

    BackgroundEffect.blurRegion: Region {
        item: cardRoot
        radius: AetherBridge.geometryRounding
    }

    Component.onCompleted: powerPopup.entered = true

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

    AetherGlassCard {
        id: cardRoot
        anchors.fill: parent
        cardRadius: AetherBridge.geometryRounding
        popoverSurface: true
        padding: 14
        opacity: powerPopup.entered ? 1.0 : 0.0
        scale: powerPopup.entered ? 1.0 : 0.96

        Behavior on opacity {
            NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
        }
        Behavior on scale {
            NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
        }

        ColumnLayout {
            id: powerCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 8

            AetherIconLabel {
                icon: "\uf011"
                text: AetherI18n.t("session_actions")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.onSurface
                iconSize: 13
                fontSize: 13
                bold: true
                gap: 8
            }

            AetherButton {
                Layout.fillWidth: true
                icon: "\uf023"
                text: AetherI18n.t("lock_session")
                variant: "primary"
                onClicked: {
                    AetherBridge.requestLockSession()
                    powerPopup.closeRequested()
                }
            }

            AetherButton {
                Layout.fillWidth: true
                icon: "\uf186"
                text: AetherI18n.t("suspend")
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
                onClicked: powerPopup.runSystemctl("reboot")
            }

            AetherButton {
                Layout.fillWidth: true
                icon: "\uf011"
                text: AetherI18n.t("poweroff")
                variant: "danger"
                onClicked: powerPopup.runSystemctl("poweroff")
            }
        }
    }
}
