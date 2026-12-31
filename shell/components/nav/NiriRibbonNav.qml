pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../../bridge"

Item {
    id: niriRoot

    property bool isVertical: false
    property string barStyle: "minimal_pill"
    property string barEdge: "top"
    property int islandRadius: 12
    property bool compact: false
    property bool wrappedInCapsule: false
    property var workspaceRange: [1, 2, 3, 4, 5]

    readonly property var stripState: AetherBridge.niriStrip || ({
        workspaces: [],
        activeColumns: [],
        focusedColumnIndex: -1,
        floatingWindowCount: 0,
        overviewOpen: false
    })
    readonly property var columns: Array.isArray(niriRoot.stripState.activeColumns)
        ? niriRoot.stripState.activeColumns
        : []
    readonly property var wsList: (Array.isArray(niriRoot.stripState.workspaces) && niriRoot.stripState.workspaces.length > 0)
        ? niriRoot.stripState.workspaces
        : [{ id: 1, idx: AetherBridge.activeWorkspace, is_active: true, is_focused: true, column_count: 0 }]
    readonly property bool overviewOpen: Boolean(niriRoot.stripState.overviewOpen)
    readonly property int glideMs: (AetherBridge.ecoMode
        || AetherBridge.effectiveMotionMs === 0
        || String(AetherBridge.motionPreference || "") === "reduce")
        ? 0
        : 160
    readonly property bool useCapsule: !niriRoot.isVertical && niriRoot.wrappedInCapsule
    readonly property int hPad: niriRoot.useCapsule ? 12 : 0

    implicitWidth: niriRoot.isVertical
        ? vRibbon.implicitWidth
        : (hRibbon.implicitWidth + niriRoot.hPad)
    implicitHeight: niriRoot.isVertical
        ? vRibbon.implicitHeight
        : (niriRoot.useCapsule ? 26 : 20)

    Rectangle {
        visible: niriRoot.useCapsule
        anchors.fill: parent
        radius: Math.max(6, niriRoot.islandRadius - 5)
        color: AetherBridge.glassPillBg
        border.width: 1
        border.color: AetherBridge.outline
    }

    RowLayout {
        id: hRibbon
        visible: !niriRoot.isVertical
        anchors.centerIn: parent
        spacing: 6

        Rectangle {
            id: hOverviewBtn
            implicitWidth: 22
            implicitHeight: 18
            radius: 6
            color: niriRoot.overviewOpen
                ? AetherBridge.safeAccent
                : (hOverviewMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")
            border.width: 1
            border.color: niriRoot.overviewOpen ? AetherBridge.safeAccent : AetherBridge.outline

            Behavior on color { ColorAnimation { duration: niriRoot.glideMs } }

            Text {
                anchors.centerIn: parent
                text: "\u25a6"
                color: niriRoot.overviewOpen ? AetherBridge.surfaceColor : AetherBridge.onSurface
                font.pixelSize: 11
            }

            Controls.ToolTip.visible: hOverviewMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("niri_overview_tooltip")

            MouseArea {
                id: hOverviewMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: AetherBridge.dispatchNiriAction("toggle_overview", null)
            }
        }

        RowLayout {
            id: hColsRow
            spacing: 3

            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: function (wheel) {
                    if (wheel.angleDelta.y > 0 || wheel.angleDelta.x > 0) {
                        AetherBridge.dispatchNiriAction("focus_column_left", null)
                    } else if (wheel.angleDelta.y < 0 || wheel.angleDelta.x < 0) {
                        AetherBridge.dispatchNiriAction("focus_column_right", null)
                    }
                }
            }

            Rectangle {
                visible: niriRoot.columns.length === 0
                implicitWidth: 10
                implicitHeight: 10
                radius: 5
                color: AetherBridge.onSurfaceMuted
                opacity: 0.55

                Controls.ToolTip.visible: hEmptyMouse.containsMouse
                Controls.ToolTip.text: AetherI18n.t("niri_empty_canvas_tooltip")

                MouseArea {
                    id: hEmptyMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: AetherBridge.dispatchNiriAction("toggle_overview", null)
                }
            }

            Repeater {
                model: niriRoot.isVertical ? [] : niriRoot.columns

                Rectangle {
                    id: hColTile
                    required property var modelData
                    readonly property int colIndex: Number(hColTile.modelData.column_index || 1)
                    readonly property int winCount: Number(hColTile.modelData.window_count || 1)
                    readonly property bool isFocused: Boolean(hColTile.modelData.is_focused)
                    readonly property bool isTabbed: Boolean(hColTile.modelData.is_tabbed) || hColTile.winCount > 1
                    readonly property real widthProp: {
                        const raw = Number(hColTile.modelData.width_proportion || 0.35)
                        return isFinite(raw) ? Math.max(0.18, Math.min(1.0, raw)) : 0.35
                    }

                    implicitWidth: Math.round(18 + hColTile.widthProp * (hColTile.isFocused ? 24 : 14))
                    implicitHeight: 16
                    radius: 5
                    color: hColTile.isFocused
                        ? AetherBridge.safeAccent
                        : (hColMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg)
                    border.width: 1
                    border.color: hColTile.isFocused
                        ? AetherBridge.safeAccent
                        : (hColMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline)

                    Behavior on implicitWidth { NumberAnimation { duration: niriRoot.glideMs; easing.type: Easing.OutCubic } }
                    Behavior on color { ColorAnimation { duration: niriRoot.glideMs } }

                    Text {
                        visible: hColTile.isTabbed
                        anchors.centerIn: parent
                        text: String(hColTile.winCount)
                        color: hColTile.isFocused ? AetherBridge.surfaceColor : AetherBridge.onSurface
                        font.pixelSize: 9
                        font.bold: true
                    }

                    Controls.ToolTip.visible: hColMouse.containsMouse
                    Controls.ToolTip.text: AetherI18n.t("niri_column_tooltip")

                    MouseArea {
                        id: hColMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onClicked: function (mouse) {
                            if (mouse.button === Qt.MiddleButton && hColTile.isFocused) {
                                AetherBridge.dispatchNiriAction("center_column", null)
                            } else if (mouse.button === Qt.RightButton && hColTile.isFocused) {
                                AetherBridge.dispatchNiriAction("cycle_preset_column_width", null)
                            } else {
                                AetherBridge.dispatchNiriAction("focus_column", { index: hColTile.colIndex })
                            }
                        }
                        onWheel: function (wheel) {
                            if (wheel.angleDelta.y > 0 || wheel.angleDelta.x > 0) {
                                AetherBridge.dispatchNiriAction("focus_column_left", null)
                            } else if (wheel.angleDelta.y < 0 || wheel.angleDelta.x < 0) {
                                AetherBridge.dispatchNiriAction("focus_column_right", null)
                            }
                        }
                    }
                }
            }
        }

        ColumnLayout {
            id: hWsDots
            spacing: 2

            Repeater {
                model: niriRoot.isVertical ? [] : niriRoot.wsList

                Rectangle {
                    id: hWsDot
                    required property var modelData
                    readonly property int wsIdx: Number(hWsDot.modelData.idx || 1)
                    readonly property bool isActive: Boolean(hWsDot.modelData.is_focused || hWsDot.modelData.is_active)

                    implicitWidth: hWsDot.isActive ? 10 : 5
                    implicitHeight: 5
                    radius: 3
                    color: hWsDot.isActive ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                    opacity: hWsDot.isActive ? 1.0 : 0.45

                    Behavior on implicitWidth { NumberAnimation { duration: niriRoot.glideMs; easing.type: Easing.OutCubic } }

                    Controls.ToolTip.visible: hWsDotMouse.containsMouse
                    Controls.ToolTip.text: AetherI18n.t("niri_workspace_tooltip")

                    MouseArea {
                        id: hWsDotMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.requestSwitchWorkspace(hWsDot.wsIdx)
                        onWheel: function (wheel) {
                            if (wheel.angleDelta.y > 0) {
                                AetherBridge.dispatchNiriAction("focus_workspace_up", null)
                            } else if (wheel.angleDelta.y < 0) {
                                AetherBridge.dispatchNiriAction("focus_workspace_down", null)
                            }
                        }
                    }
                }
            }
        }
    }

    ColumnLayout {
        id: vRibbon
        visible: niriRoot.isVertical
        anchors.centerIn: parent
        spacing: 5

        Rectangle {
            id: vOverviewBtn
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 24
            implicitHeight: 20
            radius: 6
            color: niriRoot.overviewOpen
                ? AetherBridge.safeAccent
                : (vOverviewMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")
            border.width: 1
            border.color: niriRoot.overviewOpen ? AetherBridge.safeAccent : AetherBridge.outline

            Text {
                anchors.centerIn: parent
                text: "\u25a6"
                color: niriRoot.overviewOpen ? AetherBridge.surfaceColor : AetherBridge.onSurface
                font.pixelSize: 11
            }

            Controls.ToolTip.visible: vOverviewMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("niri_overview_tooltip")

            MouseArea {
                id: vOverviewMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: AetherBridge.dispatchNiriAction("toggle_overview", null)
            }
        }

        Repeater {
            model: niriRoot.isVertical ? niriRoot.columns : []

            Rectangle {
                id: vColTile
                required property var modelData
                readonly property int colIndex: Number(vColTile.modelData.column_index || 1)
                readonly property int winCount: Number(vColTile.modelData.window_count || 1)
                readonly property bool isFocused: Boolean(vColTile.modelData.is_focused)
                readonly property bool isTabbed: Boolean(vColTile.modelData.is_tabbed) || vColTile.winCount > 1

                Layout.alignment: Qt.AlignHCenter
                implicitWidth: 22
                implicitHeight: vColTile.isFocused ? 18 : 11
                radius: 5
                color: vColTile.isFocused ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                border.width: 1
                border.color: vColTile.isFocused ? AetherBridge.safeAccent : AetherBridge.outline

                Behavior on implicitHeight { NumberAnimation { duration: niriRoot.glideMs; easing.type: Easing.OutCubic } }

                Text {
                    visible: vColTile.isTabbed
                    anchors.centerIn: parent
                    text: String(vColTile.winCount)
                    color: vColTile.isFocused ? AetherBridge.surfaceColor : AetherBridge.onSurface
                    font.pixelSize: 9
                    font.bold: true
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                    onClicked: function (mouse) {
                        if (mouse.button === Qt.MiddleButton && vColTile.isFocused) {
                            AetherBridge.dispatchNiriAction("center_column", null)
                        } else if (mouse.button === Qt.RightButton && vColTile.isFocused) {
                            AetherBridge.dispatchNiriAction("cycle_preset_column_width", null)
                        } else {
                            AetherBridge.dispatchNiriAction("focus_column", { index: vColTile.colIndex })
                        }
                    }
                    onWheel: function (wheel) {
                        if (wheel.angleDelta.y > 0) {
                            AetherBridge.dispatchNiriAction("focus_column_left", null)
                        } else if (wheel.angleDelta.y < 0) {
                            AetherBridge.dispatchNiriAction("focus_column_right", null)
                        }
                    }
                }
            }
        }
    }
}
