pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"

Item {
    id: navRoot

    property bool isVertical: false
    property string barStyle: "floating_islands"
    property string barEdge: "top"
    property int islandRadius: 12
    property bool compact: false
    property bool wrappedInCapsule: false
    property var workspaceRange: [1, 2, 3, 4, 5]

    readonly property bool useCapsule: !navRoot.isVertical && navRoot.wrappedInCapsule
    readonly property int hPad: navRoot.useCapsule ? 12 : 0
    readonly property int vHeight: navRoot.useCapsule ? 26 : 18
    readonly property int vPillWidth: navRoot.compact ? 24 : 26
    readonly property int vPillActiveHeight: navRoot.compact ? 26 : 28
    readonly property int vPillIdleHeight: navRoot.compact ? 18 : 20
    readonly property int hPillActiveWidth: navRoot.compact ? 24 : 26
    readonly property int hPillIdleWidth: navRoot.compact ? 18 : 19

    implicitWidth: navRoot.isVertical
        ? vLayout.implicitWidth
        : (hLayout.implicitWidth + navRoot.hPad)
    implicitHeight: navRoot.isVertical
        ? vLayout.implicitHeight
        : navRoot.vHeight

    function stepWorkspace(delta) {
        const next = Math.max(1, Math.min(99, AetherBridge.activeWorkspace + delta))
        if (next !== AetherBridge.activeWorkspace) {
            AetherBridge.requestSwitchWorkspace(next)
        }
    }

    Rectangle {
        visible: navRoot.useCapsule
        anchors.fill: parent
        radius: Math.max(6, navRoot.islandRadius - 5)
        color: AetherBridge.glassPillBg
        border.width: 1
        border.color: AetherBridge.outline

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.NoButton
            onWheel: function (wheel) {
                if (wheel.angleDelta.y > 0) navRoot.stepWorkspace(-1)
                else if (wheel.angleDelta.y < 0) navRoot.stepWorkspace(1)
            }
        }
    }

    RowLayout {
        id: hLayout
        visible: !navRoot.isVertical
        anchors.centerIn: parent
        spacing: 4

        Repeater {
            model: navRoot.isVertical ? [] : navRoot.workspaceRange

            Rectangle {
                id: hPill
                required property int modelData
                readonly property bool isActive: hPill.modelData === AetherBridge.activeWorkspace
                readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(hPill.modelData)

                implicitWidth: Math.max(
                    hPill.isActive ? navRoot.hPillActiveWidth : navRoot.hPillIdleWidth,
                    hPillText.implicitWidth + (hPill.isActive ? 12 : 8)
                )
                implicitHeight: 18
                radius: 9
                color: hPill.isActive
                    ? AetherBridge.safeAccent
                    : ((hPill.isOccupied || hPillMouse.containsMouse) ? AetherBridge.primarySubtle : "transparent")
                border.width: !hPill.isActive && (hPillMouse.containsMouse || hPill.isOccupied) ? 1 : 0
                border.color: hPillMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                Behavior on implicitWidth { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                Behavior on color { ColorAnimation { duration: AetherBridge.effectiveMotionMs } }

                Text {
                    id: hPillText
                    anchors.centerIn: parent
                    text: String(hPill.modelData)
                    color: hPill.isActive
                        ? AetherBridge.surfaceColor
                        : ((hPill.isOccupied || hPillMouse.containsMouse) ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                    font.pixelSize: 10
                    font.bold: hPill.isActive || hPill.isOccupied
                }

                MouseArea {
                    id: hPillMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        if (mouse.modifiers & Qt.ShiftModifier) {
                            AetherBridge.requestMoveWindowToWorkspace(hPill.modelData)
                        } else {
                            AetherBridge.requestSwitchWorkspace(hPill.modelData)
                        }
                    }
                    onWheel: function (wheel) {
                        if (wheel.angleDelta.y > 0) navRoot.stepWorkspace(-1)
                        else if (wheel.angleDelta.y < 0) navRoot.stepWorkspace(1)
                    }
                }
            }
        }
    }

    ColumnLayout {
        id: vLayout
        visible: navRoot.isVertical
        anchors.centerIn: parent
        spacing: navRoot.compact ? 4 : 5

        Repeater {
            model: navRoot.isVertical ? navRoot.workspaceRange : []

            Rectangle {
                id: vPill
                required property int modelData
                readonly property bool isActive: vPill.modelData === AetherBridge.activeWorkspace
                readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(vPill.modelData)

                Layout.alignment: Qt.AlignHCenter
                implicitWidth: Math.max(navRoot.vPillWidth, vPillText.implicitWidth + 10)
                implicitHeight: vPill.isActive ? navRoot.vPillActiveHeight : navRoot.vPillIdleHeight
                radius: 9
                color: vPill.isActive
                    ? AetherBridge.safeAccent
                    : ((vPill.isOccupied || vPillMouse.containsMouse) ? AetherBridge.primarySubtle : "transparent")
                border.width: !vPill.isActive && (vPillMouse.containsMouse || vPill.isOccupied) ? 1 : 0
                border.color: vPillMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                Behavior on implicitHeight { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                Behavior on color { ColorAnimation { duration: AetherBridge.effectiveMotionMs } }

                Text {
                    id: vPillText
                    anchors.centerIn: parent
                    text: String(vPill.modelData)
                    color: vPill.isActive
                        ? AetherBridge.surfaceColor
                        : ((vPill.isOccupied || vPillMouse.containsMouse) ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                    font.pixelSize: 10
                    font.bold: vPill.isActive || vPill.isOccupied
                }

                MouseArea {
                    id: vPillMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        if (mouse.modifiers & Qt.ShiftModifier) {
                            AetherBridge.requestMoveWindowToWorkspace(vPill.modelData)
                        } else {
                            AetherBridge.requestSwitchWorkspace(vPill.modelData)
                        }
                    }
                    onWheel: function (wheel) {
                        if (wheel.angleDelta.y > 0) navRoot.stepWorkspace(-1)
                        else if (wheel.angleDelta.y < 0) navRoot.stepWorkspace(1)
                    }
                }
            }
        }
    }
}
