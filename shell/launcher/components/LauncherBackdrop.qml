pragma ComponentBehavior: Bound

import QtQuick
import "../../bridge"

Rectangle {
    id: backdrop

    property real scrimOpacity: AetherBridge.themeMode === "light" ? 0.28 : 0.56

    signal dismissed()

    LayoutMirroring.enabled: AetherBridge.isRtl
    LayoutMirroring.childrenInherit: true
    color: AetherBridge.themeMode === "light"
        ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, backdrop.scrimOpacity)
        : Qt.rgba(AetherBridge.surfaceColor.r * 0.25, AetherBridge.surfaceColor.g * 0.25, AetherBridge.surfaceColor.b * 0.35, backdrop.scrimOpacity)

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: function (mouse) {
            mouse.accepted = true
            backdrop.dismissed()
        }
    }
}
