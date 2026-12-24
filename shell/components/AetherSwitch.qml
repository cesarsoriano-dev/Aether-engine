pragma ComponentBehavior: Bound

import QtQuick
import "../bridge"

Item {
    id: sw

    property bool checked: false
    property bool enabledState: true

    readonly property real primaryLum: 0.2126 * AetherBridge.primary.r + 0.7152 * AetherBridge.primary.g + 0.0722 * AetherBridge.primary.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property color activeTrackColor: Math.abs(sw.primaryLum - sw.surfaceLum) < 0.24
        ? AetherBridge.onSurface
        : AetherBridge.primary

    signal toggled(bool checked)

    implicitWidth: 44
    implicitHeight: 24
    opacity: sw.enabledState ? 1.0 : 0.45

    Rectangle {
        id: track
        anchors.fill: parent
        radius: height / 2
        color: sw.checked ? sw.activeTrackColor : AetherBridge.glassPillBg
        border.width: 1
        border.color: sw.checked
            ? sw.activeTrackColor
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
