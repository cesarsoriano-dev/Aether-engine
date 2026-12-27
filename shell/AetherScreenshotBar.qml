pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import "bridge"
import "components"

PanelWindow {
    id: shotBarWindow

    readonly property bool isCountdown: AetherBridge.screenshotCountdownRemaining > 0
    readonly property bool hidingForCapture: AetherBridge.screenshotCapturePending
    readonly property string activeMode: shotBarWindow.isCountdown
        ? AetherBridge.screenshotCountdownMode
        : AetherBridge.screenshotBarMode
    readonly property string modeLabel: {
        const m = shotBarWindow.activeMode
        if (m === "active_window") return AetherI18n.t("shot_mode_window")
        if (m === "full_screen_preview") return AetherI18n.t("shot_mode_full")
        if (m === "last_region") return AetherI18n.t("shot_mode_last")
        return AetherI18n.t("shot_mode_region")
    }
    readonly property var modeDefs: [
        { key: "region_editor", icon: "\uf125", labelKey: "shot_mode_region", hotkey: "1" },
        { key: "active_window", icon: "\uf2d0", labelKey: "shot_mode_window", hotkey: "2" },
        { key: "full_screen_preview", icon: "\uf108", labelKey: "shot_mode_full", hotkey: "3" },
        { key: "last_region", icon: "\uf01e", labelKey: "shot_mode_last", hotkey: "4" }
    ]
    readonly property var delayPresets: [0, 3, 5, 10]

    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand
    WlrLayershell.namespace: "aether:screenshot-bar"
    color: "transparent"
    visible: !shotBarWindow.hidingForCapture

    implicitWidth: pillCard.implicitWidth + 16
    implicitHeight: pillCard.implicitHeight + 16
    margins.top: AetherBridge.barPosition === "top" ? 54 : 24

    anchors {
        top: true
    }

    BackgroundEffect.blurRegion: Region {
        item: shotBarWindow.visible ? pillCard : null
        radius: 16
    }

    Component.onDestruction: {
        const win = keyScope.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    FocusScope {
        id: keyScope
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        focus: true
        opacity: shotBarWindow.hidingForCapture ? 0.0 : 1.0

        Keys.onEscapePressed: function (event) {
            event.accepted = true
            AetherBridge.requestCancelScreenshot(0)
        }

        Keys.onReturnPressed: function (event) {
            if (!shotBarWindow.isCountdown && !shotBarWindow.hidingForCapture) {
                event.accepted = true
                AetherBridge.requestStartScreenshot(
                    AetherBridge.screenshotBarMode,
                    AetherBridge.screenshotDelaySecs
                )
            }
        }

        Keys.onPressed: function (event) {
            if (shotBarWindow.isCountdown) {
                return
            }
            if (event.key === Qt.Key_1) {
                AetherBridge.setScreenshotBarMode("region_editor")
                event.accepted = true
            } else if (event.key === Qt.Key_2) {
                AetherBridge.setScreenshotBarMode("active_window")
                event.accepted = true
            } else if (event.key === Qt.Key_3) {
                AetherBridge.setScreenshotBarMode("full_screen_preview")
                event.accepted = true
            } else if (event.key === Qt.Key_4) {
                AetherBridge.setScreenshotBarMode("last_region")
                event.accepted = true
            }
        }

        AetherGlassCard {
            id: pillCard
            visible: !shotBarWindow.hidingForCapture
            anchors.centerIn: parent
            implicitWidth: (shotBarWindow.isCountdown ? countdownRow.implicitWidth : controlRow.implicitWidth) + 24
            implicitHeight: shotBarWindow.isCountdown ? 52 : 46
            cardRadius: 16
            padding: 8
            popoverSurface: true
            showGlow: true

            Behavior on implicitWidth {
                enabled: !shotBarWindow.hidingForCapture
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }

            RowLayout {
                id: controlRow
                visible: !shotBarWindow.isCountdown
                anchors.centerIn: parent
                spacing: 6

                Repeater {
                    model: shotBarWindow.modeDefs

                    Rectangle {
                        id: modeBtn
                        required property var modelData
                        readonly property bool isActive: AetherBridge.screenshotBarMode === String(modeBtn.modelData.key)

                        implicitWidth: modeContent.implicitWidth + 14
                        implicitHeight: 30
                        radius: 9
                        color: modeBtn.isActive
                            ? AetherBridge.primary
                            : (modeMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")
                        border.width: modeBtn.isActive ? 0 : 1
                        border.color: modeMouse.containsMouse ? AetherBridge.primary : AetherBridge.outline

                        RowLayout {
                            id: modeContent
                            anchors.centerIn: parent
                            spacing: 5

                            Text {
                                text: String(modeBtn.modelData.icon)
                                color: modeBtn.isActive ? AetherBridge.surfaceColor : AetherBridge.primary
                                font.pixelSize: 11
                            }

                            Text {
                                text: AetherI18n.t(String(modeBtn.modelData.labelKey))
                                color: modeBtn.isActive ? AetherBridge.surfaceColor : AetherBridge.onSurface
                                font.pixelSize: 11
                                font.bold: modeBtn.isActive
                            }
                        }

                        MouseArea {
                            id: modeMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: AetherBridge.setScreenshotBarMode(String(modeBtn.modelData.key))
                        }

                        Controls.ToolTip.visible: modeMouse.containsMouse
                        Controls.ToolTip.delay: 300
                        Controls.ToolTip.text: AetherI18n.t(String(modeBtn.modelData.labelKey)) + " (" + modeBtn.modelData.hotkey + ")"
                    }
                }

                Rectangle { implicitWidth: 1; implicitHeight: 20; color: AetherBridge.outline }

                Text {
                    text: "\uf017"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                Repeater {
                    model: shotBarWindow.delayPresets

                    Rectangle {
                        id: delayBtn
                        required property int modelData
                        readonly property bool isSelected: AetherBridge.screenshotDelaySecs === delayBtn.modelData

                        implicitWidth: 28
                        implicitHeight: 28
                        radius: 8
                        color: delayBtn.isSelected
                            ? AetherBridge.primary
                            : (delayMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")
                        border.width: delayBtn.isSelected ? 0 : 1
                        border.color: AetherBridge.outline

                        Text {
                            anchors.centerIn: parent
                            text: delayBtn.modelData + "s"
                            color: delayBtn.isSelected ? AetherBridge.surfaceColor : AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: delayBtn.isSelected
                            font.features: ({ "tnum": 1 })
                        }

                        MouseArea {
                            id: delayMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: AetherBridge.setScreenshotDelaySecs(delayBtn.modelData)
                        }
                    }
                }

                Rectangle {
                    implicitWidth: stepRow.implicitWidth + 10
                    implicitHeight: 28
                    radius: 8
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: AetherBridge.outline

                    RowLayout {
                        id: stepRow
                        anchors.centerIn: parent
                        spacing: 5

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

                Rectangle { implicitWidth: 1; implicitHeight: 20; color: AetherBridge.outline }

                AetherButton {
                    icon: "\uf030"
                    text: AetherI18n.t("shot_capture")
                    active: true
                    enabled: !shotBarWindow.hidingForCapture
                    implicitHeight: 30
                    fontSize: 11
                    horizontalPadding: 12
                    onClicked: {
                        if (!shotBarWindow.hidingForCapture) {
                            AetherBridge.requestStartScreenshot(
                                AetherBridge.screenshotBarMode,
                                AetherBridge.screenshotDelaySecs
                            )
                        }
                    }
                }

                Rectangle {
                    implicitWidth: 30
                    implicitHeight: 30
                    radius: 9
                    color: closeMouse.containsMouse ? Qt.rgba(0.94, 0.27, 0.27, 0.26) : "transparent"
                    border.width: 1
                    border.color: closeMouse.containsMouse ? AetherBridge.dangerColor : AetherBridge.outline

                    Text {
                        anchors.centerIn: parent
                        text: "\uf00d"
                        color: closeMouse.containsMouse ? AetherBridge.dangerColor : AetherBridge.onSurfaceMuted
                        font.pixelSize: 12
                    }

                    MouseArea {
                        id: closeMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.requestCancelScreenshot(0)
                    }

                    Controls.ToolTip.visible: closeMouse.containsMouse
                    Controls.ToolTip.delay: 300
                    Controls.ToolTip.text: AetherI18n.t("shot_close") + " (Esc)"
                }
            }

            RowLayout {
                id: countdownRow
                visible: shotBarWindow.isCountdown
                anchors.centerIn: parent
                spacing: 12

                Rectangle {
                    implicitWidth: 34
                    implicitHeight: 34
                    radius: 17
                    color: AetherBridge.primary

                    Text {
                        anchors.centerIn: parent
                        text: String(AetherBridge.screenshotCountdownRemaining)
                        color: AetherBridge.surfaceColor
                        font.pixelSize: 16
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }
                }

                ColumnLayout {
                    spacing: 1

                    Text {
                        text: AetherI18n.t("shot_countdown_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                    }

                    Text {
                        text: shotBarWindow.modeLabel + " · Esc"
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }
                }

                AetherButton {
                    icon: "\uf00d"
                    text: AetherI18n.t("shot_countdown_cancel")
                    variant: "danger"
                    implicitHeight: 28
                    fontSize: 11
                    horizontalPadding: 10
                    onClicked: AetherBridge.requestCancelScreenshot(0)
                }
            }
        }
    }
}
