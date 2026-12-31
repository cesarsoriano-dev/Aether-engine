pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../../bridge"

Item {
    id: hyprNav

    property bool isVertical: false
    property string barStyle: "floating_islands"
    property string barEdge: "top"
    property int islandRadius: 12
    property bool compact: false
    property bool wrappedInCapsule: false
    property var workspaceRange: [1, 2, 3, 4, 5]

    readonly property bool useCapsule: !hyprNav.isVertical && hyprNav.wrappedInCapsule
    readonly property int hPad: hyprNav.useCapsule ? 12 : 0
    readonly property int vHeight: hyprNav.useCapsule ? 26 : 18
    readonly property int springMs: (AetherBridge.ecoMode
        || AetherBridge.effectiveMotionMs === 0
        || AetherBridge.edition.motionLanguage !== "cinematic_spring")
        ? 0
        : 180
    readonly property bool showSpecialBadge: AetherBridge.specialWorkspaceActive
        || AetherBridge.specialWorkspaceWindowCount > 0
    readonly property string specialLabel: AetherBridge.specialWorkspaceName.length > 0
        ? AetherBridge.specialWorkspaceName.charAt(0).toUpperCase()
        : "S"

    implicitWidth: hyprNav.isVertical
        ? vCol.implicitWidth
        : (hRow.implicitWidth + hyprNav.hPad)
    implicitHeight: hyprNav.isVertical
        ? vCol.implicitHeight
        : hyprNav.vHeight

    function stepWorkspace(delta) {
        const next = Math.max(1, Math.min(99, AetherBridge.activeWorkspace + delta))
        if (next !== AetherBridge.activeWorkspace) {
            AetherBridge.requestSwitchWorkspace(next)
        }
    }

    Rectangle {
        visible: hyprNav.useCapsule
        anchors.fill: parent
        radius: Math.max(6, hyprNav.islandRadius - 5)
        color: AetherBridge.glassPillBg
        border.width: 1
        border.color: AetherBridge.outline

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.NoButton
            onWheel: function (wheel) {
                if (wheel.angleDelta.y > 0) hyprNav.stepWorkspace(-1)
                else if (wheel.angleDelta.y < 0) hyprNav.stepWorkspace(1)
            }
        }
    }

    RowLayout {
        id: hRow
        visible: !hyprNav.isVertical
        anchors.centerIn: parent
        spacing: 4

        Repeater {
            model: hyprNav.isVertical ? [] : hyprNav.workspaceRange

            Rectangle {
                id: hWs
                required property int modelData
                readonly property bool isActive: hWs.modelData === AetherBridge.activeWorkspace
                readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(hWs.modelData)

                implicitWidth: Math.max(
                    hWs.isActive ? (hyprNav.compact ? 24 : 26) : (hyprNav.compact ? 18 : 19),
                    hWsText.implicitWidth + (hWs.isActive ? 12 : 8)
                )
                implicitHeight: 18
                radius: 9
                color: hWs.isActive
                    ? AetherBridge.safeAccent
                    : ((hWs.isOccupied || hWsMouse.containsMouse) ? AetherBridge.primarySubtle : "transparent")
                border.width: !hWs.isActive && (hWsMouse.containsMouse || hWs.isOccupied) ? 1 : 0
                border.color: hWsMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                Behavior on implicitWidth { NumberAnimation { duration: hyprNav.springMs; easing.type: Easing.OutBack } }
                Behavior on color { ColorAnimation { duration: hyprNav.springMs } }

                Text {
                    id: hWsText
                    anchors.centerIn: parent
                    text: String(hWs.modelData)
                    color: hWs.isActive
                        ? AetherBridge.surfaceColor
                        : ((hWs.isOccupied || hWsMouse.containsMouse) ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                    font.pixelSize: 10
                    font.bold: hWs.isActive || hWs.isOccupied
                }

                MouseArea {
                    id: hWsMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        if (mouse.modifiers & Qt.ShiftModifier) {
                            AetherBridge.requestMoveWindowToWorkspace(hWs.modelData)
                        } else {
                            AetherBridge.requestSwitchWorkspace(hWs.modelData)
                        }
                    }
                    onWheel: function (wheel) {
                        if (wheel.angleDelta.y > 0) hyprNav.stepWorkspace(-1)
                        else if (wheel.angleDelta.y < 0) hyprNav.stepWorkspace(1)
                    }
                }
            }
        }

        Rectangle {
            id: hSpecialBadge
            visible: hyprNav.showSpecialBadge
            implicitWidth: Math.max(20, hSpecialRow.implicitWidth + 10)
            implicitHeight: 18
            radius: 9
            color: AetherBridge.specialWorkspaceActive ? AetherBridge.secondaryColor : AetherBridge.primarySubtle
            border.width: 1
            border.color: AetherBridge.specialWorkspaceActive ? AetherBridge.secondaryColor : AetherBridge.outline

            Behavior on color { ColorAnimation { duration: hyprNav.springMs } }

            RowLayout {
                id: hSpecialRow
                anchors.centerIn: parent
                spacing: 3

                Text {
                    text: hyprNav.specialLabel
                    color: AetherBridge.specialWorkspaceActive ? AetherBridge.surfaceColor : AetherBridge.onSurface
                    font.pixelSize: 9
                    font.bold: true
                }

                Text {
                    visible: AetherBridge.specialWorkspaceWindowCount > 0
                    text: String(AetherBridge.specialWorkspaceWindowCount)
                    color: AetherBridge.specialWorkspaceActive ? AetherBridge.surfaceColor : AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                }
            }

            Controls.ToolTip.visible: hSpecialMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("bar_special_workspace_tooltip")

            MouseArea {
                id: hSpecialMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    AetherBridge.requestToggleSpecialWorkspace(AetherBridge.specialWorkspaceName)
                }
            }
        }
    }

    ColumnLayout {
        id: vCol
        visible: hyprNav.isVertical
        anchors.centerIn: parent
        spacing: hyprNav.compact ? 4 : 5

        Repeater {
            model: hyprNav.isVertical ? hyprNav.workspaceRange : []

            Rectangle {
                id: vWs
                required property int modelData
                readonly property bool isActive: vWs.modelData === AetherBridge.activeWorkspace
                readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(vWs.modelData)

                Layout.alignment: Qt.AlignHCenter
                implicitWidth: Math.max(hyprNav.compact ? 24 : 26, vWsText.implicitWidth + 10)
                implicitHeight: vWs.isActive ? (hyprNav.compact ? 26 : 28) : (hyprNav.compact ? 18 : 20)
                radius: 9
                color: vWs.isActive
                    ? AetherBridge.safeAccent
                    : ((vWs.isOccupied || vWsMouse.containsMouse) ? AetherBridge.primarySubtle : "transparent")
                border.width: !vWs.isActive && (vWsMouse.containsMouse || vWs.isOccupied) ? 1 : 0
                border.color: vWsMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                Behavior on implicitHeight { NumberAnimation { duration: hyprNav.springMs; easing.type: Easing.OutBack } }
                Behavior on color { ColorAnimation { duration: hyprNav.springMs } }

                Text {
                    id: vWsText
                    anchors.centerIn: parent
                    text: String(vWs.modelData)
                    color: vWs.isActive
                        ? AetherBridge.surfaceColor
                        : ((vWs.isOccupied || vWsMouse.containsMouse) ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                    font.pixelSize: 10
                    font.bold: vWs.isActive || vWs.isOccupied
                }

                MouseArea {
                    id: vWsMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        if (mouse.modifiers & Qt.ShiftModifier) {
                            AetherBridge.requestMoveWindowToWorkspace(vWs.modelData)
                        } else {
                            AetherBridge.requestSwitchWorkspace(vWs.modelData)
                        }
                    }
                    onWheel: function (wheel) {
                        if (wheel.angleDelta.y > 0) hyprNav.stepWorkspace(-1)
                        else if (wheel.angleDelta.y < 0) hyprNav.stepWorkspace(1)
                    }
                }
            }
        }

        Rectangle {
            id: vSpecialBadge
            visible: hyprNav.showSpecialBadge
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: hyprNav.compact ? 24 : 26
            implicitHeight: 18
            radius: 9
            color: AetherBridge.specialWorkspaceActive ? AetherBridge.secondaryColor : AetherBridge.primarySubtle
            border.width: 1
            border.color: AetherBridge.specialWorkspaceActive ? AetherBridge.secondaryColor : AetherBridge.outline

            Text {
                anchors.centerIn: parent
                text: hyprNav.specialLabel
                color: AetherBridge.specialWorkspaceActive ? AetherBridge.surfaceColor : AetherBridge.onSurface
                font.pixelSize: 9
                font.bold: true
            }

            Controls.ToolTip.visible: vSpecialMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("bar_special_workspace_tooltip")

            MouseArea {
                id: vSpecialMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    AetherBridge.requestToggleSpecialWorkspace(AetherBridge.specialWorkspaceName)
                }
            }
        }
    }
}
