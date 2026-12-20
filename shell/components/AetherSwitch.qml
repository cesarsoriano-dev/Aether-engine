pragma ComponentBehavior: Bound

import QtQuick
import "../bridge"

// Adaptive dark glassmorphism toggle switch with luminous primary fill (0 FPS at rest).
Item {
    id: sw

    property bool checked: false
    property bool enabledState: true

    signal toggled(bool checked)

    implicitWidth: 44
    implicitHeight: 24
    opacity: sw.enabledState ? 1.0 : 0.45

    Rectangle {
        id: track
        anchors.fill: parent
        radius: height / 2
        color: sw.checked ? AetherBridge.primary : AetherBridge.glassPillBg
        border.width: 1
        border.color: sw.checked
            ? AetherBridge.primary
            : (hoverArea.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline)

        Behavior on color {
            ColorAnimation { duration: 160 }
        }
        Behavior on border.color {
            ColorAnimation { duration: 160 }
        }

        Rectangle {
            id: thumb
            width: 18
            height: 18
            radius: 9
            y: 3
            x: sw.checked ? track.width - width - 3 : 3
            color: sw.checked ? AetherBridge.surfaceColor : AetherBridge.onSurface

            Behavior on x {
                NumberAnimation { duration: 160; easing.type: Easing.OutCubic }
            }
        }
    }

    MouseArea {
        id: hoverArea
        anchors.fill: parent
        enabled: sw.enabledState
        hoverEnabled: true
        cursorShape: sw.enabledState ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: sw.toggled(!sw.checked)
    }
}
