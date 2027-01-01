pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../../bridge"

Item {
    id: mangoRoot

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
        layoutSymbol: "[]=",
        layoutNamespace: "",
        focusedTitle: ""
    })
    readonly property int focusedMask: Number(mangoRoot.tagData.focusedMask || 0)
    readonly property int occupiedMask: Number(mangoRoot.tagData.occupiedMask || 0)
    readonly property int urgentMask: Number(mangoRoot.tagData.urgentMask || 0)
    readonly property int visibleTagCount: Math.min(9, Math.max(1, Number(mangoRoot.tagData.tagCount || 9)))
    readonly property string layoutSymbol: (typeof mangoRoot.tagData.layoutSymbol === "string" && mangoRoot.tagData.layoutSymbol.length > 0)
        ? mangoRoot.tagData.layoutSymbol
        : "[]="
    readonly property var tagIndices: {
        const list = []
        for (let i = 0; i < mangoRoot.visibleTagCount; i++) {
            list.push(i)
        }
        return list
    }

    implicitWidth: mangoRoot.isVertical ? vCol.implicitWidth : hRow.implicitWidth
    implicitHeight: mangoRoot.isVertical ? vCol.implicitHeight : 20

    function isBitSet(mask, index) {
        return (mask & (1 << index)) !== 0
    }

    function handleTagClick(index, button) {
        const bit = 1 << index
        if (button === Qt.RightButton) {
            AetherBridge.dispatchMangoAction("toggle_tag", { mask: bit })
        } else {
            AetherBridge.dispatchMangoAction("view_tag", { mask: bit })
        }
    }

    RowLayout {
        id: hRow
        visible: !mangoRoot.isVertical
        anchors.centerIn: parent
        spacing: 4

        RowLayout {
            spacing: 2

            Repeater {
                model: mangoRoot.isVertical ? [] : mangoRoot.tagIndices

                Rectangle {
                    id: hCell
                    required property int modelData
                    readonly property bool isFocused: mangoRoot.isBitSet(mangoRoot.focusedMask, hCell.modelData)
                    readonly property bool isOccupied: mangoRoot.isBitSet(mangoRoot.occupiedMask, hCell.modelData)
                    readonly property bool isUrgent: mangoRoot.isBitSet(mangoRoot.urgentMask, hCell.modelData)

                    implicitWidth: 18
                    implicitHeight: 18
                    radius: 2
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
                        anchors.left: parent.left
                        anchors.topMargin: 2
                        anchors.leftMargin: 2
                        width: 4
                        height: 4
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
                    Controls.ToolTip.text: AetherI18n.t("mango_tag_tooltip")

                    MouseArea {
                        id: hCellMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onClicked: function (mouse) {
                            mangoRoot.handleTagClick(hCell.modelData, mouse.button)
                        }
                    }
                }
            }
        }

        Rectangle {
            id: hLayoutBadge
            implicitWidth: Math.max(26, hLayoutText.implicitWidth + 8)
            implicitHeight: 18
            radius: 2
            color: hLayoutMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.surfaceColor
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                id: hLayoutText
                anchors.centerIn: parent
                text: mangoRoot.layoutSymbol
                font.family: "monospace"
                font.pixelSize: 10
                font.bold: true
                color: AetherBridge.onSurface
            }

            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: function (wheel) {
                    if (wheel.angleDelta.y > 0 || wheel.angleDelta.x > 0) {
                        AetherBridge.dispatchMangoAction("focus_stack_prev", null)
                    } else if (wheel.angleDelta.y < 0 || wheel.angleDelta.x < 0) {
                        AetherBridge.dispatchMangoAction("focus_stack_next", null)
                    }
                }
            }

            Controls.ToolTip.visible: hLayoutMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("mango_layout_tooltip")

            MouseArea {
                id: hLayoutMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: AetherBridge.dispatchMangoAction("cycle_layout", null)
            }
        }
    }

    ColumnLayout {
        id: vCol
        visible: mangoRoot.isVertical
        anchors.centerIn: parent
        spacing: 2

        Repeater {
            model: mangoRoot.isVertical ? mangoRoot.tagIndices : []

            Rectangle {
                id: vCell
                required property int modelData
                readonly property bool isFocused: mangoRoot.isBitSet(mangoRoot.focusedMask, vCell.modelData)
                readonly property bool isOccupied: mangoRoot.isBitSet(mangoRoot.occupiedMask, vCell.modelData)
                readonly property bool isUrgent: mangoRoot.isBitSet(mangoRoot.urgentMask, vCell.modelData)

                Layout.alignment: Qt.AlignHCenter
                implicitWidth: 20
                implicitHeight: 18
                radius: 2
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
                    anchors.left: parent.left
                    anchors.topMargin: 2
                    anchors.leftMargin: 2
                    width: 4
                    height: 4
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
                Controls.ToolTip.text: AetherI18n.t("mango_tag_tooltip")

                MouseArea {
                    id: vCellMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        mangoRoot.handleTagClick(vCell.modelData, mouse.button)
                    }
                }
            }
        }

        Rectangle {
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 24
            implicitHeight: 18
            radius: 2
            color: vLayoutMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.surfaceColor
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                anchors.centerIn: parent
                text: mangoRoot.layoutSymbol
                font.family: "monospace"
                font.pixelSize: 9
                font.bold: true
                color: AetherBridge.onSurface
            }

            Controls.ToolTip.visible: vLayoutMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("mango_layout_tooltip")

            MouseArea {
                id: vLayoutMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: AetherBridge.dispatchMangoAction("cycle_layout", null)
            }
        }
    }
}
