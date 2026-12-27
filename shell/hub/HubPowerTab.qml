pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import "../bridge"
import "../components"

ColumnLayout {
    id: powerTab

    signal closeRequested()

    spacing: 12

    property string pendingPowerAction: ""

    Component.onCompleted: AetherBridge.requestGetPowerControlState()

    function executePowerAction(verb) {
        powerProc.command = ["systemctl", verb]
        powerProc.running = true
        powerTab.closeRequested()
    }

    Process {
        id: powerProc
        running: false
        command: ["true"]
    }

    Text {
        text: AetherI18n.t("nav_power")
        color: AetherBridge.onSurface
        font.pixelSize: 16
        font.bold: true
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: powerTab.pendingPowerAction.length > 0 ? 148 : 98

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            Text {
                text: AetherI18n.t("session_actions")
                color: AetherBridge.primary
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf023"
                    text: AetherI18n.t("lock_session")
                    variant: "primary"
                    onClicked: {
                        AetherBridge.requestLockSession()
                        powerTab.closeRequested()
                    }
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf2f5"
                    text: AetherI18n.t("logout_session")
                    onClicked: {
                        AetherBridge.requestLogoutSession()
                        powerTab.closeRequested()
                    }
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf186"
                    text: AetherI18n.t("suspend")
                    onClicked: powerTab.executePowerAction("suspend")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf01e"
                    text: AetherI18n.t("reboot")
                    variant: "danger"
                    onClicked: powerTab.pendingPowerAction = "reboot"
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf011"
                    text: AetherI18n.t("poweroff")
                    variant: "danger"
                    onClicked: powerTab.pendingPowerAction = "poweroff"
                }
            }

            AetherGlassCard {
                visible: powerTab.pendingPowerAction.length > 0
                Layout.fillWidth: true
                implicitHeight: 46
                padding: 8
                customBorderColor: AetherBridge.dangerColor

                RowLayout {
                    anchors.fill: parent
                    spacing: 8

                    Text {
                        text: powerTab.pendingPowerAction === "reboot"
                            ? AetherI18n.t("confirm_reboot")
                            : AetherI18n.t("confirm_poweroff")
                        color: AetherBridge.dangerColor
                        font.pixelSize: 12
                        font.bold: true
                        Layout.fillWidth: true
                    }

                    AetherButton {
                        text: AetherI18n.t("cancel")
                        variant: "ghost"
                        implicitHeight: 28
                        onClicked: powerTab.pendingPowerAction = ""
                    }

                    AetherButton {
                        text: AetherI18n.t("confirm")
                        variant: "danger"
                        implicitHeight: 28
                        onClicked: powerTab.executePowerAction(powerTab.pendingPowerAction)
                    }
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: advPowerCol.implicitHeight + 24

        ColumnLayout {
            id: advPowerCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            Text {
                text: AetherI18n.t("power_advanced_title")
                color: AetherBridge.primary
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: AetherI18n.t("power_battery_limit_label")
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    Layout.fillWidth: true
                }

                Text {
                    visible: !AetherBridge.powerControlState.available
                    text: AetherI18n.t("power_battery_unsupported")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                Text {
                    visible: AetherBridge.powerControlState.available && !AetherBridge.powerControlState.writable
                    text: (AetherBridge.powerControlState.threshold_percent || 100) + "% · " + AetherI18n.t("power_battery_readonly")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                Repeater {
                    model: [80, 90, 100]

                    delegate: AetherButton {
                        id: thresholdBtn
                        required property int modelData
                        visible: AetherBridge.powerControlState.available && AetherBridge.powerControlState.writable
                        text: thresholdBtn.modelData + "%"
                        active: Number(AetherBridge.powerControlState.threshold_percent) === thresholdBtn.modelData
                        implicitHeight: 28
                        onClicked: AetherBridge.requestSetBatteryChargeThreshold(thresholdBtn.modelData)
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: AetherI18n.t("power_tdp_label")
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    Layout.fillWidth: true
                }

                Repeater {
                    model: [
                        { id: "eco", key: "power_tdp_eco" },
                        { id: "balanced", key: "power_tdp_balanced" },
                        { id: "performance", key: "power_tdp_perf" }
                    ]

                    delegate: AetherButton {
                        id: tdpBtn
                        required property var modelData
                        text: AetherI18n.t(tdpBtn.modelData.key)
                        active: String(AetherBridge.powerControlState.tdp_profile || "balanced") === tdpBtn.modelData.id
                        enabled: Boolean(AetherBridge.powerControlState.platform_profile_writable)
                        implicitHeight: 28
                        onClicked: AetherBridge.requestSetTdpProfile(tdpBtn.modelData.id)
                    }
                }
            }

            Text {
                visible: AetherBridge.powerControlError.length > 0
                text: AetherBridge.powerControlError
                color: AetherBridge.dangerColor
                font.pixelSize: 11
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 234

        ColumnLayout {
            anchors.fill: parent
            spacing: 8

            AetherIconLabel {
                icon: "\uf11c"
                text: AetherI18n.t("shortcuts_title")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.primary
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 16
                rowSpacing: 6

                Text { text: "Super + Enter"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                Text { text: "Aether Settings Hub"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                Text { text: "Super + Space"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                Text { text: "Aether App Launcher"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                Text { text: "Super + V"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                Text { text: "Aether Clipboard History"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                Text { text: "Super + T"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                Text { text: "Ghostty Terminal"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                Text { text: "Super + Q"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                Text { text: "Kill Active Window"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                Text { text: "Super + L"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                Text { text: "Lockscreen (ext-session-lock-v1)"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                Text { text: "Super + W"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                Text { text: "Next Theme Wallpaper (< 15 ms)"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                Text { text: "Super + 1..9 / Shift+1..9"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                Text { text: "Switch / Move Window to Workspace"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                Text { text: "Super + LMB / RMB"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                Text { text: "Drag Move / Resize Window"; color: AetherBridge.onSurface; font.pixelSize: 12 }
            }
        }
    }
}
