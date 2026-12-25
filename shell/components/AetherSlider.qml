pragma ComponentBehavior: Bound

import QtQuick
import "../bridge"

Item {
    id: slider

    property real from: 0
    property real to: 100
    property real value: 50
    property real stepSize: 1

    signal moved(real newValue)

    readonly property real normalizedRatio: {
        const span = slider.to - slider.from
        if (span <= 0) {
            return 0
        }
        return Math.max(0, Math.min(1, (slider.value - slider.from) / span))
    }
    readonly property real visualRatio: slider.LayoutMirroring.enabled
        ? (1.0 - slider.normalizedRatio)
        : slider.normalizedRatio

    implicitWidth: 180
    implicitHeight: 26

    function updateFromX(posX) {
        const usable = Math.max(1, slider.width - 16)
        const rawRatio = Math.max(0, Math.min(1, (posX - 8) / usable))
        const ratio = slider.LayoutMirroring.enabled ? (1.0 - rawRatio) : rawRatio
        let raw = slider.from + ratio * (slider.to - slider.from)
        if (slider.stepSize > 0) {
            raw = Math.round((raw - slider.from) / slider.stepSize) * slider.stepSize + slider.from
        }
        const clamped = Math.max(slider.from, Math.min(slider.to, raw))
        if (Math.abs(clamped - slider.value) > 0.0001) {
            slider.moved(clamped)
        }
    }

    Rectangle {
        id: groove
        anchors.verticalCenter: parent.verticalCenter
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: 8
        anchors.rightMargin: 8
        height: 6
        radius: 3
        color: Qt.rgba(0, 0, 0, 0.36)
        border.width: 1
        border.color: AetherBridge.outline

        Rectangle {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: Math.max(height, groove.width * slider.normalizedRatio)
            radius: 3
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: AetherBridge.safeAccent }
                GradientStop { position: 1.0; color: AetherBridge.safeAccent }
            }
        }
    }

    Rectangle {
        width: 24
        height: 24
        radius: 12
        anchors.verticalCenter: parent.verticalCenter
        x: Math.round(groove.x + (groove.width * slider.visualRatio) - 12)
        color: AetherBridge.primaryGlow
        opacity: dragArea.pressed || dragArea.containsMouse ? 1.0 : 0.0

        Behavior on opacity {
            NumberAnimation { duration: 140 }
        }
    }

    Rectangle {
        width: 14
        height: 14
        radius: 7
        anchors.verticalCenter: parent.verticalCenter
        x: Math.round(groove.x + (groove.width * slider.visualRatio) - 7)
        color: AetherBridge.onSurface
        border.width: 2
        border.color: AetherBridge.safeAccent
    }

    MouseArea {
        id: dragArea
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onPressed: function (mouse) {
            slider.updateFromX(mouse.x)
        }
        onPositionChanged: function (mouse) {
            if (pressed) {
                slider.updateFromX(mouse.x)
            }
        }
    }
}
