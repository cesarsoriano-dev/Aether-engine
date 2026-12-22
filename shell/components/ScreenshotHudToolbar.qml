pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"

AetherGlassCard {
    id: hudRoot

    property string currentMode: "region_editor"
    signal modeSelected(string modeKey)
    signal recaptureRequested()

    readonly property var modeDefs: [
        { key: "region_editor", icon: "\uf125", labelKey: "shot_mode_region", hotkey: "1" },
        { key: "active_window", icon: "\uf2d0", labelKey: "shot_mode_window", hotkey: "2" },
        { key: "full_screen_preview", icon: "\uf108", labelKey: "shot_mode_full", hotkey: "3" },
        { key: "last_region", icon: "\uf01e", labelKey: "shot_mode_last", hotkey: "4" }
    ]
    readonly property var delayPresets: [0, 3, 5, 10]

    padding: 8
    cardRadius: 14
    popoverSurface: true
    showGlow: true
    implicitWidth: hudRow.implicitWidth + 22
    implicitHeight: 44

    RowLayout {
        id: hudRow
        anchors.centerIn: parent
        spacing: 6

        Repeater {
            model: hudRoot.modeDefs

            Rectangle {
                id: modeChip
                required property var modelData
                readonly property bool isActive: hudRoot.currentMode === String(modeChip.modelData.key)

                implicitWidth: chipRow.implicitWidth + 14
                implicitHeight: 28
                radius: 8
                color: modeChip.isActive
                    ? AetherBridge.primary
                    : (chipMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")
                border.width: modeChip.isActive ? 0 : 1
                border.color: chipMouse.containsMouse ? AetherBridge.primary : AetherBridge.outline

                RowLayout {
                    id: chipRow
                    anchors.centerIn: parent
                    spacing: 5

                    Text {
                        text: String(modeChip.modelData.icon)
                        color: modeChip.isActive ? AetherBridge.surfaceColor : AetherBridge.primary
                        font.pixelSize: 11
                    }

                    Text {
                        text: AetherI18n.t(String(modeChip.modelData.labelKey))
                        color: modeChip.isActive ? AetherBridge.surfaceColor : AetherBridge.onSurface
                        font.pixelSize: 11
                        font.bold: modeChip.isActive
                    }
                }

                MouseArea {
                    id: chipMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: hudRoot.modeSelected(String(modeChip.modelData.key))
                }

                Controls.ToolTip.visible: chipMouse.containsMouse
                Controls.ToolTip.delay: 300
                Controls.ToolTip.text: AetherI18n.t(String(modeChip.modelData.labelKey)) + " (" + modeChip.modelData.hotkey + ")"
            }
        }

        Rectangle { implicitWidth: 1; implicitHeight: 20; color: AetherBridge.outline }

        Text {
            text: "\uf017"
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 11
        }

        Repeater {
            model: hudRoot.delayPresets

            Rectangle {
                id: delayChip
                required property int modelData
                readonly property bool isSelected: AetherBridge.screenshotDelaySecs === delayChip.modelData

                implicitWidth: 28
                implicitHeight: 26
                radius: 7
                color: delayChip.isSelected
                    ? AetherBridge.primary
                    : (delayMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")
                border.width: delayChip.isSelected ? 0 : 1
                border.color: AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: delayChip.modelData + "s"
                    color: delayChip.isSelected ? AetherBridge.surfaceColor : AetherBridge.onSurface
                    font.pixelSize: 10
                    font.bold: delayChip.isSelected
                    font.features: ({ "tnum": 1 })
                }

                MouseArea {
                    id: delayMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: AetherBridge.setScreenshotDelaySecs(delayChip.modelData)
                }
            }
        }

        Rectangle {
            implicitWidth: stepRow.implicitWidth + 8
            implicitHeight: 26
            radius: 7
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            RowLayout {
                id: stepRow
                anchors.centerIn: parent
                spacing: 4

                Text {
                    text: "−"
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    font.bold: true
                    MouseArea {
                        anchors.fill: parent
                        anchors.margins: -3
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.setScreenshotDelaySecs(AetherBridge.screenshotDelaySecs - 1)
                    }
                }

                Text {
                    text: AetherBridge.screenshotDelaySecs + "s"
                    color: AetherBridge.primary
                    font.pixelSize: 10
                    font.bold: true
                    font.features: ({ "tnum": 1 })
                    Layout.minimumWidth: 22
                    horizontalAlignment: Text.AlignHCenter
                }

                Text {
                    text: "+"
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    font.bold: true
                    MouseArea {
                        anchors.fill: parent
                        anchors.margins: -3
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.setScreenshotDelaySecs(AetherBridge.screenshotDelaySecs + 1)
                    }
                }
            }
        }

        AetherButton {
            icon: "\uf030"
            text: AetherI18n.t("shot_recapture")
            implicitHeight: 28
            fontSize: 11
            horizontalPadding: 10
            onClicked: hudRoot.recaptureRequested()
        }
    }
}
