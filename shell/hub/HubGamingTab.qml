pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

// Section 5: Surgical Game Mode & Performance (lazy-loaded).
ColumnLayout {
    id: gamingTab

    spacing: 12

    property bool surgicalGameMode: true
    property bool gamingVrrEnabled: true
    property bool gamingAllowTearing: false

    Text {
        text: AetherI18n.t("nav_gaming")
        color: AetherBridge.onSurface
        font.pixelSize: 16
        font.bold: true
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 100

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            Text {
                text: AetherI18n.t("power_profile")
                color: AetherBridge.primary
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf06c"
                    text: AetherI18n.t("profile_eco")
                    active: AetherBridge.performanceProfile === "power_saver"
                    onClicked: AetherBridge.requestSetPerformanceProfile("power_saver")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf24e"
                    text: AetherI18n.t("profile_balanced")
                    active: AetherBridge.performanceProfile === "balanced"
                    onClicked: AetherBridge.requestSetPerformanceProfile("balanced")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf0e7"
                    text: AetherI18n.t("profile_performance")
                    active: AetherBridge.performanceProfile === "performance"
                    onClicked: AetherBridge.requestSetPerformanceProfile("performance")
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 100

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            Text {
                text: AetherI18n.t("pointer_accel")
                color: AetherBridge.primary
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf05b"
                    text: AetherI18n.t("accel_flat")
                    active: AetherBridge.pointerAccel === "flat"
                    onClicked: AetherBridge.requestSetPointerAccel("flat")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf245"
                    text: AetherI18n.t("accel_adaptive")
                    active: AetherBridge.pointerAccel === "adaptive"
                    onClicked: AetherBridge.requestSetPointerAccel("adaptive")
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 152

        ColumnLayout {
            anchors.fill: parent
            spacing: 8

            Text {
                text: AetherI18n.t("game_mode_title")
                color: AetherBridge.primary
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: "Surgical Game Mode"
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    Layout.fillWidth: true
                }
                AetherSwitch {
                    checked: gamingTab.surgicalGameMode
                    onToggled: function (checked) { gamingTab.surgicalGameMode = checked }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: "Variable Refresh Rate (VRR)"
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    Layout.fillWidth: true
                }
                AetherSwitch {
                    checked: gamingTab.gamingVrrEnabled
                    onToggled: function (checked) { gamingTab.gamingVrrEnabled = checked }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: "Allow Tearing"
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    Layout.fillWidth: true
                }
                AetherSwitch {
                    checked: gamingTab.gamingAllowTearing
                    onToggled: function (checked) { gamingTab.gamingAllowTearing = checked }
                }
            }
        }
    }

    // Interface Motion Preference (Auto-Off 0 ms in Game Mode / PowerSaver).
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 108

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf0e7"
                    text: AetherI18n.t("motion_title")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.primary
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 7
                }

                Item { Layout.fillWidth: true }

                Rectangle {
                    visible: AetherBridge.effectiveMotionMs === 0
                        && AetherBridge.motionPreference !== "disabled"
                    implicitWidth: autoOffText.implicitWidth + 14
                    implicitHeight: 20
                    radius: 10
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.warningColor

                    Text {
                        id: autoOffText
                        anchors.centerIn: parent
                        text: AetherI18n.t("motion_auto_off")
                        color: AetherBridge.warningColor
                        font.pixelSize: 10
                        font.bold: true
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("motion_full") + " (180 ms)"
                    active: AetherBridge.motionPreference === "full"
                    onClicked: AetherBridge.requestSetMotionPreference("full")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("motion_reduced") + " (90 ms)"
                    active: AetherBridge.motionPreference === "reduced"
                    onClicked: AetherBridge.requestSetMotionPreference("reduced")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("motion_disabled") + " (0 ms)"
                    active: AetherBridge.motionPreference === "disabled"
                    onClicked: AetherBridge.requestSetMotionPreference("disabled")
                }
            }
        }
    }
}
