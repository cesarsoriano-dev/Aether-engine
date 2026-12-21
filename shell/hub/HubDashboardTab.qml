pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Services.UPower
import "../bridge"
import "../components"

// Section 1: Flagship Dashboard (lazy-loaded on demand by AetherSettingsHub).
ColumnLayout {
    id: dashboardTab

    spacing: 14

    readonly property bool hasBattery: UPower.displayDevice.ready && UPower.displayDevice.isLaptopBattery
    readonly property int batteryPercent: Math.round(UPower.displayDevice.percentage * 100)
    readonly property bool batteryCharging: UPower.displayDevice.state === UPowerDeviceState.Charging

    // Panoramic Hero Banner with Active Wallpaper Ambient Fade.
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 112
        ambientImageSource: AetherBridge.activeWallpaperThumb
        ambientOpacity: 0.56
        padding: 18

        RowLayout {
            anchors.fill: parent
            spacing: 16

            AetherLogo {
                size: 48
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3

                Text {
                    text: AetherI18n.t("nav_dashboard")
                    color: AetherBridge.onSurface
                    font.pixelSize: 20
                    font.bold: true
                }

                Text {
                    text: AetherI18n.t("hero_subtitle")
                        + " · " + AetherBridge.activeTheme
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 12
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
        }
    }

    // 2x2 Interactive Glass Cards (Night Light, DND, Caffeine, Eco).
    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 12
        rowSpacing: 12

        // Card 1: Night Light.
        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 82
            interactive: true
            active: AetherBridge.nightLightEnabled
            padding: 14
            onClicked: AetherBridge.requestSetNightLight(
                !AetherBridge.nightLightEnabled,
                AetherBridge.nightLightKelvin
            )

            RowLayout {
                anchors.fill: parent
                spacing: 12

                Rectangle {
                    implicitWidth: 40
                    implicitHeight: 40
                    radius: 20
                    color: AetherBridge.nightLightEnabled
                        ? AetherBridge.primary
                        : AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        anchors.centerIn: parent
                        text: "\uf186"
                        color: AetherBridge.nightLightEnabled
                            ? AetherBridge.surfaceColor
                            : AetherBridge.primary
                        font.pixelSize: 16
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        text: AetherI18n.t("night_light")
                        color: AetherBridge.onSurface
                        font.pixelSize: 13
                        font.bold: true
                    }

                    Text {
                        text: AetherBridge.nightLightEnabled
                            ? AetherI18n.t("night_light_on") + " (" + AetherBridge.nightLightKelvin + "K)"
                            : AetherI18n.t("night_light_off")
                        color: AetherBridge.nightLightEnabled
                            ? AetherBridge.primary
                            : AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }

                Text {
                    text: "\uf054"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }
            }
        }

        // Card 2: Do Not Disturb.
        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 82
            interactive: true
            active: AetherBridge.doNotDisturb
            padding: 14
            onClicked: AetherBridge.requestSetNotificationMode(!AetherBridge.doNotDisturb)

            RowLayout {
                anchors.fill: parent
                spacing: 12

                Rectangle {
                    implicitWidth: 40
                    implicitHeight: 40
                    radius: 20
                    color: AetherBridge.doNotDisturb
                        ? AetherBridge.primary
                        : AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        anchors.centerIn: parent
                        text: "\uf1f6"
                        color: AetherBridge.doNotDisturb
                            ? AetherBridge.surfaceColor
                            : AetherBridge.primary
                        font.pixelSize: 16
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        text: AetherI18n.t("dnd")
                        color: AetherBridge.onSurface
                        font.pixelSize: 13
                        font.bold: true
                    }

                    Text {
                        text: AetherBridge.doNotDisturb
                            ? AetherI18n.t("dnd_on")
                            : AetherI18n.t("dnd_off")
                        color: AetherBridge.doNotDisturb
                            ? AetherBridge.primary
                            : AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }

                Text {
                    text: "\uf054"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }
            }
        }

        // Card 3: Caffeine Mode.
        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 82
            interactive: true
            active: AetherBridge.caffeineActive
            padding: 14
            onClicked: AetherBridge.requestSetCaffeineMode(!AetherBridge.caffeineActive)

            RowLayout {
                anchors.fill: parent
                spacing: 12

                Rectangle {
                    implicitWidth: 40
                    implicitHeight: 40
                    radius: 20
                    color: AetherBridge.caffeineActive
                        ? AetherBridge.primary
                        : AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        anchors.centerIn: parent
                        text: "\uf0f4"
                        color: AetherBridge.caffeineActive
                            ? AetherBridge.surfaceColor
                            : AetherBridge.primary
                        font.pixelSize: 16
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        text: AetherI18n.t("caffeine")
                        color: AetherBridge.onSurface
                        font.pixelSize: 13
                        font.bold: true
                    }

                    Text {
                        text: AetherBridge.caffeineActive
                            ? AetherI18n.t("caffeine_on")
                            : AetherI18n.t("caffeine_off")
                        color: AetherBridge.caffeineActive
                            ? AetherBridge.primary
                            : AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }

                Text {
                    text: "\uf054"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }
            }
        }

        // Card 4: Eco Mode.
        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 82
            interactive: true
            active: AetherBridge.ecoMode
            padding: 14
            onClicked: AetherBridge.requestSetEcoMode(!AetherBridge.ecoMode)

            RowLayout {
                anchors.fill: parent
                spacing: 12

                Rectangle {
                    implicitWidth: 40
                    implicitHeight: 40
                    radius: 20
                    color: AetherBridge.ecoMode
                        ? AetherBridge.primary
                        : AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        anchors.centerIn: parent
                        text: "\uf06c"
                        color: AetherBridge.ecoMode
                            ? AetherBridge.surfaceColor
                            : AetherBridge.primary
                        font.pixelSize: 16
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        text: AetherI18n.t("eco_mode")
                        color: AetherBridge.onSurface
                        font.pixelSize: 13
                        font.bold: true
                    }

                    Text {
                        text: AetherBridge.ecoMode
                            ? AetherI18n.t("eco_on")
                            : AetherI18n.t("eco_off")
                        color: AetherBridge.ecoMode
                            ? AetherBridge.primary
                            : AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }

                Text {
                    text: "\uf054"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }
            }
        }
    }

    // Hardware Monitoring Panel: "Estado del Hardware (RTD3-Safe)".
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 196
        padding: 16

        ColumnLayout {
            anchors.fill: parent
            spacing: 12

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf2db"
                    text: AetherI18n.t("hw_title")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    gap: 8
                }

                Item {
                    Layout.fillWidth: true
                }

                Rectangle {
                    implicitWidth: safeBadgeRow.implicitWidth + 14
                    implicitHeight: 22
                    radius: 11
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.outline

                    RowLayout {
                        id: safeBadgeRow
                        anchors.centerIn: parent
                        spacing: 5

                        Rectangle {
                            implicitWidth: 6
                            implicitHeight: 6
                            radius: 3
                            color: AetherBridge.primary
                        }

                        Text {
                            text: AetherI18n.t("hw_safe")
                                + (AetherBridge.diskPercent >= 0
                                    ? " · " + AetherI18n.t("disk_root") + " " + AetherBridge.diskPercent + "%"
                                    : "")
                            color: AetherBridge.primary
                            font.pixelSize: 10
                            font.bold: true
                        }
                    }
                }
            }

            // 3-Column Row: CPU, RAM, dGPU.
            RowLayout {
                Layout.fillWidth: true
                spacing: 14

                // CPU Column.
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 5

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: "CPU"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                            font.bold: true
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: AetherBridge.cpuPercent + "%"
                                + (AetherBridge.cpuTempC >= 0 ? " · " + AetherBridge.cpuTempC + "°C" : "")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: true
                        }
                    }

                    AetherProgressBar {
                        Layout.fillWidth: true
                        value: AetherBridge.cpuPercent
                        accentColor: AetherBridge.primary
                        secondaryAccentColor: AetherBridge.gradientMidAccent
                    }
                }

                // RAM Column.
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 5

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: "RAM"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                            font.bold: true
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: (AetherBridge.ramUsedMib / 1024.0).toFixed(1)
                                + "/" + (AetherBridge.ramTotalMib / 1024.0).toFixed(1)
                                + "G (" + AetherBridge.ramPercent + "%)"
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: true
                        }
                    }

                    AetherProgressBar {
                        Layout.fillWidth: true
                        value: AetherBridge.ramPercent
                        accentColor: AetherBridge.primary
                        secondaryAccentColor: AetherBridge.secondary
                    }
                }

                // dGPU Column (RTD3-Safe).
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 5

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: "dGPU"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                            font.bold: true
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: AetherBridge.gpuTempC >= 0
                                ? AetherBridge.gpuTempC + "°C (" + AetherI18n.t("gpu_active") + ")"
                                : AetherI18n.t("gpu_suspended")
                            color: AetherBridge.gpuTempC >= 0
                                ? AetherBridge.onSurface
                                : AetherBridge.primary
                            font.pixelSize: 11
                            font.bold: true
                            elide: Text.ElideRight
                        }
                    }

                    AetherProgressBar {
                        Layout.fillWidth: true
                        value: AetherBridge.gpuTempC >= 0
                            ? Math.min(100, AetherBridge.gpuTempC)
                            : 0
                        accentColor: AetherBridge.gradientMidAccent
                        secondaryAccentColor: AetherBridge.gradientEndAccent
                    }
                }
            }

            // Full-width Battery Progress Row.
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 5

                RowLayout {
                    Layout.fillWidth: true

                    AetherIconLabel {
                        icon: dashboardTab.batteryCharging ? "\uf0e7" : "\uf240"
                        text: AetherI18n.t("battery")
                        iconColor: AetherBridge.primary
                        textColor: AetherBridge.onSurfaceMuted
                        iconSize: 12
                        fontSize: 11
                        bold: true
                        gap: 7
                    }

                    Item {
                        Layout.fillWidth: true
                    }

                    Text {
                        text: dashboardTab.hasBattery
                            ? dashboardTab.batteryPercent + "% · "
                                + (dashboardTab.batteryCharging
                                    ? AetherI18n.t("battery_charging")
                                    : AetherI18n.t("battery_discharging"))
                            : AetherI18n.t("battery_ac")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.bold: true
                    }
                }

                AetherProgressBar {
                    Layout.fillWidth: true
                    value: dashboardTab.hasBattery ? dashboardTab.batteryPercent : 100
                    invertWarning: dashboardTab.hasBattery && !dashboardTab.batteryCharging
                    accentColor: AetherBridge.primary
                    secondaryAccentColor: AetherBridge.gradientEndAccent
                }
            }
        }
    }

    // System Sounds Quick Control Card (Zero-Idle pw-play synthesis).
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 64
        padding: 14

        RowLayout {
            anchors.fill: parent
            spacing: 12

            AetherIconLabel {
                icon: AetherBridge.soundEffectsEnabled ? "\uf028" : "\uf026"
                text: AetherI18n.t("sound_title")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.onSurface
                iconSize: 15
                fontSize: 13
                bold: true
                gap: 8
            }

            Text {
                text: AetherI18n.t("sound_desc")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            AetherButton {
                icon: "\uf04b"
                text: AetherI18n.t("sound_test")
                variant: "ghost"
                implicitHeight: 28
                enabledState: AetherBridge.soundEffectsEnabled
                onClicked: AetherBridge.requestPlaySound("theme_changed")
            }

            AetherSwitch {
                checked: AetherBridge.soundEffectsEnabled
                onToggled: function (checked) {
                    AetherBridge.requestSetSoundEffectsMode(checked)
                }
            }
        }
    }
}
