pragma ComponentBehavior: Bound

import QtQuick
import "../bridge"

Item {
    id: sw

    property bool checked: false
    property bool enabledState: true

    signal toggled(bool checked)

    implicitWidth: 44
    implicitHeight: 24
    width: implicitWidth
    height: implicitHeight
    opacity: sw.enabledState ? 1.0 : 0.45

    Rectangle {
        id: track
        anchors.fill: parent
        readonly property real resolvedWidth: track.width > 0 ? track.width : sw.implicitWidth
        radius: height / 2
        color: sw.checked ? AetherBridge.safeAccent : AetherBridge.glassPillBg
        border.width: 1
        border.color: sw.checked
            ? AetherBridge.safeAccent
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
            x: (sw.LayoutMirroring.enabled ? sw.checked : !sw.checked) ? 3 : (track.resolvedWidth - width - 3)
            color: sw.checked ? AetherBridge.safeAccentText : AetherBridge.onSurface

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
