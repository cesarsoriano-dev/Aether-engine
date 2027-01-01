pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../../bridge"

Item {
    id: riverRoot

    property bool isVertical: false
    property string barStyle: "minimal_pill"
    property string barEdge: "top"
    property int islandRadius: 4
    property bool compact: true
    property bool wrappedInCapsule: false
    property var workspaceRange: [1, 2, 3, 4, 5, 6, 7, 8, 9]

    readonly property var tagData: AetherBridge.tagBitmaskState || ({
        focusedMask: 1,
        occupiedMask: 1,
        urgentMask: 0,
        tagCount: 9,
        layoutSymbol: "rivertile",
        layoutNamespace: "rivertile",
        focusedTitle: ""
    })
    readonly property int focusedMask: Number(riverRoot.tagData.focusedMask || 0)
    readonly property int occupiedMask: Number(riverRoot.tagData.occupiedMask || 0)
    readonly property int urgentMask: Number(riverRoot.tagData.urgentMask || 0)
    readonly property int visibleTagCount: Math.min(9, Math.max(1, Number(riverRoot.tagData.tagCount || 9)))
    readonly property int focusedTagCount: riverRoot.countSetBits(riverRoot.focusedMask)
    readonly property bool isMultiTagView: riverRoot.focusedTagCount > 1
    readonly property string layoutLabel: {
        const ns = String(riverRoot.tagData.layoutNamespace || "").trim()
        if (ns.length > 0) {
            return ns
        }
        const sym = String(riverRoot.tagData.layoutSymbol || "").trim()
        return sym.length > 0 ? sym : "rivertile"
    }
    readonly property var tagIndices: {
        const list = []
        for (let i = 0; i < riverRoot.visibleTagCount; i++) {
            list.push(i)
        }
        return list
    }

    property int mainLocationIdx: 0
    readonly property var mainLocations: ["left", "top", "right", "bottom"]

    implicitWidth: riverRoot.isVertical ? vCol.implicitWidth : hRow.implicitWidth
    implicitHeight: riverRoot.isVertical ? vCol.implicitHeight : 20

    function isBitSet(mask, index) {
        return (mask & (1 << index)) !== 0
    }

    function countSetBits(mask) {
        let count = 0
        for (let i = 0; i < riverRoot.visibleTagCount; i++) {
            if ((mask & (1 << i)) !== 0) {
                count += 1
            }
        }
        return count
    }

    function handleTagClick(index, button) {
        const bit = 1 << index
        if (button === Qt.RightButton) {
            AetherBridge.dispatchRiverAction("toggle_focused_tags", { mask: bit })
        } else if (button === Qt.MiddleButton) {
            AetherBridge.dispatchRiverAction("set_view_tags", { mask: bit })
        } else {
            AetherBridge.dispatchRiverAction("set_focused_tags", { mask: bit })
        }
    }

    function cycleMainLocation() {
        const nextIdx = (riverRoot.mainLocationIdx + 1) % riverRoot.mainLocations.length
        riverRoot.mainLocationIdx = nextIdx
        AetherBridge.dispatchRiverAction("send_layout_cmd", {
            namespace: riverRoot.layoutLabel,
            command: "main-location " + riverRoot.mainLocations[nextIdx]
        })
    }

    function stepMainRatio(delta) {
        const cmd = delta > 0 ? "main-ratio +0.05" : "main-ratio -0.05"
        AetherBridge.dispatchRiverAction("send_layout_cmd", {
            namespace: riverRoot.layoutLabel,
            command: cmd
        })
    }

    RowLayout {
        id: hRow
        visible: !riverRoot.isVertical
        anchors.centerIn: parent
        spacing: 4

        Rectangle {
            implicitWidth: hTagRow.implicitWidth + 4
            implicitHeight: 20
            radius: 3
            color: riverRoot.isMultiTagView ? AetherBridge.primarySubtle : "transparent"
            border.width: riverRoot.isMultiTagView ? 1 : 0
            border.color: AetherBridge.safeAccent

            RowLayout {
                id: hTagRow
                anchors.centerIn: parent
                spacing: riverRoot.isMultiTagView ? 1 : 2

                Repeater {
                    model: riverRoot.isVertical ? [] : riverRoot.tagIndices

                    Rectangle {
                        id: hCell
                        required property int modelData
                        readonly property bool isFocused: riverRoot.isBitSet(riverRoot.focusedMask, hCell.modelData)
                        readonly property bool isOccupied: riverRoot.isBitSet(riverRoot.occupiedMask, hCell.modelData)
                        readonly property bool isUrgent: riverRoot.isBitSet(riverRoot.urgentMask, hCell.modelData)

                        implicitWidth: 18
                        implicitHeight: 16
                        radius: riverRoot.isMultiTagView && hCell.isFocused ? 1 : 2
                        color: hCell.isUrgent
                            ? AetherBridge.dangerColor
                            : (hCell.isFocused
                                ? AetherBridge.safeAccent
                                : (hCellMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"))
                        border.width: 1
                        border.color: hCell.isUrgent
                            ? AetherBridge.dangerColor
                            : (hCell.isFocused ? AetherBridge.safeAccent : AetherBridge.outline)

                        Rectangle {
                            visible: hCell.isOccupied
                            anchors.top: parent.top
                            anchors.right: parent.right
                            anchors.topMargin: 2
                            anchors.rightMargin: 2
                            width: 3
                            height: 3
                            color: (hCell.isFocused || hCell.isUrgent)
                                ? AetherBridge.surfaceColor
                                : AetherBridge.onSurface
                        }

                        Text {
                            anchors.centerIn: parent
                            text: String(hCell.modelData + 1)
                            font.family: "monospace"
                            font.pixelSize: 10
                            font.bold: hCell.isFocused || hCell.isUrgent
                            color: (hCell.isFocused || hCell.isUrgent)
                                ? AetherBridge.surfaceColor
                                : AetherBridge.onSurface
                        }

                        Controls.ToolTip.visible: hCellMouse.containsMouse
                        Controls.ToolTip.text: AetherI18n.t("river_tag_tooltip")

                        MouseArea {
                            id: hCellMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                            cursorShape: Qt.PointingHandCursor
                            onClicked: function (mouse) {
                                riverRoot.handleTagClick(hCell.modelData, mouse.button)
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            implicitWidth: Math.max(40, hLayoutText.implicitWidth + 10)
            implicitHeight: 18
            radius: 3
            color: hLayoutMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.surfaceColor
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                id: hLayoutText
                anchors.centerIn: parent
                text: riverRoot.layoutLabel
                font.family: "monospace"
                font.pixelSize: 9
                font.bold: true
                color: AetherBridge.onSurface
            }

            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: function (wheel) {
                    if (wheel.angleDelta.y > 0 || wheel.angleDelta.x > 0) {
                        riverRoot.stepMainRatio(1)
                    } else if (wheel.angleDelta.y < 0 || wheel.angleDelta.x < 0) {
                        riverRoot.stepMainRatio(-1)
                    }
                }
            }

            Controls.ToolTip.visible: hLayoutMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("river_layout_tooltip")

            MouseArea {
                id: hLayoutMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: riverRoot.cycleMainLocation()
            }
        }
    }

    ColumnLayout {
        id: vCol
        visible: riverRoot.isVertical
        anchors.centerIn: parent
        spacing: 2

        Repeater {
            model: riverRoot.isVertical ? riverRoot.tagIndices : []

            Rectangle {
                id: vCell
                required property int modelData
                readonly property bool isFocused: riverRoot.isBitSet(riverRoot.focusedMask, vCell.modelData)
                readonly property bool isOccupied: riverRoot.isBitSet(riverRoot.occupiedMask, vCell.modelData)
                readonly property bool isUrgent: riverRoot.isBitSet(riverRoot.urgentMask, vCell.modelData)

                Layout.alignment: Qt.AlignHCenter
                implicitWidth: 20
                implicitHeight: 18
                radius: riverRoot.isMultiTagView && vCell.isFocused ? 1 : 2
                color: vCell.isUrgent
                    ? AetherBridge.dangerColor
                    : (vCell.isFocused
                        ? AetherBridge.safeAccent
                        : (vCellMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"))
                border.width: 1
                border.color: vCell.isUrgent
                    ? AetherBridge.dangerColor
                    : (vCell.isFocused ? AetherBridge.safeAccent : AetherBridge.outline)

                Rectangle {
                    visible: vCell.isOccupied
                    anchors.top: parent.top
                    anchors.right: parent.right
                    anchors.topMargin: 2
                    anchors.rightMargin: 2
                    width: 3
                    height: 3
                    color: (vCell.isFocused || vCell.isUrgent)
                        ? AetherBridge.surfaceColor
                        : AetherBridge.onSurface
                }

                Text {
                    anchors.centerIn: parent
                    text: String(vCell.modelData + 1)
                    font.family: "monospace"
                    font.pixelSize: 10
                    font.bold: vCell.isFocused || vCell.isUrgent
                    color: (vCell.isFocused || vCell.isUrgent)
                        ? AetherBridge.surfaceColor
                        : AetherBridge.onSurface
                }

                Controls.ToolTip.visible: vCellMouse.containsMouse
                Controls.ToolTip.text: AetherI18n.t("river_tag_tooltip")

                MouseArea {
                    id: vCellMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        riverRoot.handleTagClick(vCell.modelData, mouse.button)
                    }
                }
            }
        }

        Rectangle {
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 24
            implicitHeight: 18
            radius: 3
            color: vLayoutMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.surfaceColor
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                anchors.centerIn: parent
                text: riverRoot.layoutLabel.slice(0, 3)
                font.family: "monospace"
                font.pixelSize: 9
                font.bold: true
                color: AetherBridge.onSurface
            }

            Controls.ToolTip.visible: vLayoutMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("river_layout_tooltip")

            MouseArea {
                id: vLayoutMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: riverRoot.cycleMainLocation()
            }
        }
    }
}
