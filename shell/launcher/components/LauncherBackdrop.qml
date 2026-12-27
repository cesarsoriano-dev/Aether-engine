pragma ComponentBehavior: Bound

import QtQuick
import "../../bridge"

Rectangle {
    id: backdrop

    signal dismissed()

    LayoutMirroring.enabled: AetherBridge.isRtl
    LayoutMirroring.childrenInherit: true
    color: AetherBridge.themeMode === "light"
        ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.28)
        : Qt.rgba(AetherBridge.surfaceColor.r * 0.25, AetherBridge.surfaceColor.g * 0.25, AetherBridge.surfaceColor.b * 0.35, 0.56)

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: function (mouse) {
            mouse.accepted = true
            backdrop.dismissed()
        }
    }
}
