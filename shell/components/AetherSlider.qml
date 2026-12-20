pragma ComponentBehavior: Bound

import QtQuick
import "../bridge"

// Adaptive dark glassmorphism slider with primary active fill and glowing drag handle.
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

    implicitWidth: 180
    implicitHeight: 26

    function updateFromX(posX) {
        const usable = Math.max(1, slider.width - 16)
        const ratio = Math.max(0, Math.min(1, (posX - 8) / usable))
        let raw = slider.from + ratio * (slider.to - slider.from)
        if (slider.stepSize > 0) {
            raw = Math.round((raw - slider.from) / slider.stepSize) * slider.stepSize + slider.from
        }
        const clamped = Math.max(slider.from, Math.min(slider.to, raw))
        if (Math.abs(clamped - slider.value) > 0.0001) {
            slider.moved(clamped)
        }
    }

    // Dark recessed track.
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

        // Active filled bar in primary accent.
        Rectangle {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: Math.max(height, groove.width * slider.normalizedRatio)
            radius: 3
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: AetherBridge.primary }
                GradientStop { position: 1.0; color: Qt.lighter(AetherBridge.primary, 1.18) }
            }
        }
    }

    // Soft halo ring visible while hovering or dragging.
    Rectangle {
        width: 24
        height: 24
        radius: 12
        anchors.verticalCenter: parent.verticalCenter
        x: Math.round(groove.x + (groove.width * slider.normalizedRatio) - 12)
        color: AetherBridge.primaryGlow
        opacity: dragArea.pressed || dragArea.containsMouse ? 1.0 : 0.0

        Behavior on opacity {
            NumberAnimation { duration: 140 }
        }
    }

    // Circular handle knob.
    Rectangle {
        width: 14
        height: 14
        radius: 7
        anchors.verticalCenter: parent.verticalCenter
        x: Math.round(groove.x + (groove.width * slider.normalizedRatio) - 7)
        color: AetherBridge.onSurface
        border.width: 2
        border.color: AetherBridge.primary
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
