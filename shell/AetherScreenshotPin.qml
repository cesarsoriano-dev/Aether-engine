pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Widgets
import "bridge"

FloatingWindow {
    id: pinWindow

    required property var pinData

    readonly property int pinId: pinData ? Number(pinData.pin_id || 0) : 0
    readonly property string imagePath: pinData ? String(pinData.image_path || "") : ""
    readonly property int rawW: pinData ? Math.max(80, Number(pinData.width || 320)) : 320
    readonly property int rawH: pinData ? Math.max(60, Number(pinData.height || 200)) : 200
    readonly property real screenMaxW: Math.max(360, (Screen.width > 0 ? Screen.width : 1280) * 0.55)
    readonly property real screenMaxH: Math.max(240, (Screen.height > 0 ? Screen.height : 720) * 0.55)
    readonly property real fitScale: Math.min(1.0, pinWindow.screenMaxW / pinWindow.rawW, pinWindow.screenMaxH / pinWindow.rawH)

    property real cardOpacity: 1.0
    property bool closeDispatched: false

    title: "Aether Screenshot Pin"
    implicitWidth: Math.max(200, Math.round(pinWindow.rawW * pinWindow.fitScale))
    implicitHeight: Math.max(140, Math.round(pinWindow.rawH * pinWindow.fitScale))
    minimumSize: Qt.size(160, 110)
    visible: pinWindow.imagePath.length > 0
    color: "transparent"

    onClosed: pinWindow.closePin()

    Component.onDestruction: {
        const win = pinCard.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    function cycleOpacity() {
        if (pinWindow.cardOpacity > 0.9) {
            pinWindow.cardOpacity = 0.72
        } else if (pinWindow.cardOpacity > 0.6) {
            pinWindow.cardOpacity = 0.45
        } else {
            pinWindow.cardOpacity = 1.0
        }
    }

    function closePin() {
        if (pinWindow.closeDispatched) {
            return
        }
        pinWindow.closeDispatched = true
        AetherBridge.requestUnpinScreenshot(pinWindow.pinId)
    }

    ClippingRectangle {
        id: pinCard
        anchors.fill: parent
        radius: 10
        opacity: pinWindow.cardOpacity
        color: AetherBridge.surfaceColor
        border.width: 2
        border.color: AetherBridge.primary

        HoverHandler {
            id: pinHover
        }

        Image {
            anchors.fill: parent
            anchors.margins: 2
            source: pinWindow.imagePath.length > 0 ? ("file://" + pinWindow.imagePath) : ""
            cache: false
            asynchronous: true
            fillMode: Image.PreserveAspectFit
            smooth: true
            mipmap: true
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton
            cursorShape: Qt.OpenHandCursor
            onPressed: function (mouse) {
                if (mouse.button === Qt.LeftButton) {
                    pinWindow.startSystemMove()
                }
            }
        }

        Rectangle {
            id: controlsBar
            visible: pinHover.hovered
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.margins: 8
            implicitWidth: btnRow.implicitWidth + 10
            implicitHeight: 30
            radius: 9
            color: AetherBridge.glassPopoverTop
            border.width: 1
            border.color: AetherBridge.primary

            RowLayout {
                id: btnRow
                anchors.centerIn: parent
                spacing: 4

                Rectangle {
                    implicitWidth: 24
                    implicitHeight: 22
                    radius: 6
                    color: opMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: "\uf042"
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: opMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: pinWindow.cycleOpacity()
                    }

                    Controls.ToolTip.visible: opMouse.containsMouse
                    Controls.ToolTip.delay: 250
                    Controls.ToolTip.text: AetherI18n.t("shot_pin_opacity") + " (" + Math.round(pinWindow.cardOpacity * 100) + "%)"
                }

                Rectangle {
                    implicitWidth: 24
                    implicitHeight: 22
                    radius: 6
                    color: copyMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: "\uf0c5"
                        color: AetherBridge.primary
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: copyMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.requestCopyPinnedScreenshot(pinWindow.pinId)
                    }

                    Controls.ToolTip.visible: copyMouse.containsMouse
                    Controls.ToolTip.delay: 250
                    Controls.ToolTip.text: AetherI18n.t("shot_copy")
                }

                Rectangle {
                    implicitWidth: 24
                    implicitHeight: 22
                    radius: 6
                    color: closeMouse.containsMouse ? Qt.rgba(0.94, 0.27, 0.27, 0.30) : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: "\uf00d"
                        color: AetherBridge.dangerColor
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: closeMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: pinWindow.closePin()
                    }

                    Controls.ToolTip.visible: closeMouse.containsMouse
                    Controls.ToolTip.delay: 250
                    Controls.ToolTip.text: AetherI18n.t("shot_pin_close")
                }
            }
        }
    }
}
