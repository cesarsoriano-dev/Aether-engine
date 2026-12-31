pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

AetherPopoverHost {
    id: scratchPopup

    panelShaderEnabled: false
    cardWidth: 340
    cardHeight: 310
    cardPadding: 14
    horizontalAlign: "start"
    verticalAlign: "start"

    property int selectedIndex: 0
    readonly property var entries: Array.isArray(AetherBridge.swayScratchpadEntries)
        ? AetherBridge.swayScratchpadEntries
        : []

    Component.onCompleted: {
        AetherBridge.requestSwayScratchpadList()
        keyRoot.forceActiveFocus()
    }

    onEntriesChanged: {
        if (scratchPopup.entries.length === 0) {
            scratchPopup.selectedIndex = 0
        } else if (scratchPopup.selectedIndex >= scratchPopup.entries.length) {
            scratchPopup.selectedIndex = scratchPopup.entries.length - 1
        }
    }

    function summonSelected() {
        const list = scratchPopup.entries
        if (!Array.isArray(list) || list.length === 0) {
            return
        }
        const idx = Math.max(0, Math.min(list.length - 1, scratchPopup.selectedIndex))
        const item = list[idx]
        if (item && item.con_id !== undefined) {
            AetherBridge.focusSwayScratchpadCon(item.con_id)
            scratchPopup.closeRequested()
        }
    }

    Item {
        id: keyRoot
        anchors.fill: parent
        focus: true

        Keys.onEscapePressed: scratchPopup.closeRequested()
        Keys.onUpPressed: {
            if (scratchPopup.entries.length > 0) {
                scratchPopup.selectedIndex = (scratchPopup.selectedIndex - 1 + scratchPopup.entries.length) % scratchPopup.entries.length
                scratchList.positionViewAtIndex(scratchPopup.selectedIndex, ListView.Contain)
            }
        }
        Keys.onDownPressed: {
            if (scratchPopup.entries.length > 0) {
                scratchPopup.selectedIndex = (scratchPopup.selectedIndex + 1) % scratchPopup.entries.length
                scratchList.positionViewAtIndex(scratchPopup.selectedIndex, ListView.Contain)
            }
        }
        Keys.onReturnPressed: scratchPopup.summonSelected()
        Keys.onEnterPressed: scratchPopup.summonSelected()

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: AetherI18n.t("sway_scratchpad_title")
                    color: AetherBridge.onSurface
                    font.pixelSize: 13
                    font.bold: true
                }

                Rectangle {
                    visible: scratchPopup.entries.length > 0
                    implicitWidth: countText.implicitWidth + 10
                    implicitHeight: 18
                    radius: 5
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.safeAccent

                    Text {
                        id: countText
                        anchors.centerIn: parent
                        text: String(scratchPopup.entries.length)
                        color: AetherBridge.onSurface
                        font.pixelSize: 10
                        font.bold: true
                    }
                }

                Item { Layout.fillWidth: true }

                Text {
                    text: AetherI18n.t("sway_scratchpad_hint")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 1
                color: AetherBridge.outline
            }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                Text {
                    visible: scratchPopup.entries.length === 0
                    anchors.centerIn: parent
                    text: AetherI18n.t("sway_scratchpad_empty")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                ListView {
                    id: scratchList
                    visible: scratchPopup.entries.length > 0
                    anchors.fill: parent
                    clip: true
                    spacing: 4
                    model: scratchPopup.entries
                    currentIndex: scratchPopup.selectedIndex

                    delegate: Rectangle {
                        id: entryRow
                        required property int index
                        required property var modelData

                        readonly property bool isSelected: entryRow.index === scratchPopup.selectedIndex
                        readonly property string appIdText: String(entryRow.modelData.app_id || "window")
                        readonly property string titleText: String(entryRow.modelData.title || "")
                        readonly property var markList: Array.isArray(entryRow.modelData.marks) ? entryRow.modelData.marks : []

                        width: ListView.view ? ListView.view.width : 0
                        height: 46
                        radius: Math.max(4, Math.min(8, AetherBridge.geometryRounding - 4))
                        color: entryRow.isSelected
                            ? AetherBridge.primarySubtle
                            : (rowMouse.containsMouse ? AetherBridge.glassPillBg : "transparent")
                        border.width: 1
                        border.color: entryRow.isSelected ? AetherBridge.safeAccent : AetherBridge.outline

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            anchors.topMargin: 5
                            anchors.bottomMargin: 5
                            spacing: 2

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6

                                Text {
                                    text: entryRow.appIdText
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 11
                                    font.bold: true
                                    elide: Text.ElideRight
                                }

                                Repeater {
                                    model: entryRow.markList

                                    Rectangle {
                                        id: markBadge
                                        required property var modelData
                                        implicitWidth: markLabel.implicitWidth + 8
                                        implicitHeight: 14
                                        radius: 3
                                        color: AetherBridge.glassPillBg
                                        border.width: 1
                                        border.color: AetherBridge.outline

                                        Text {
                                            id: markLabel
                                            anchors.centerIn: parent
                                            text: "[" + String(markBadge.modelData) + "]"
                                            color: AetherBridge.safeAccent
                                            font.pixelSize: 8
                                            font.family: "monospace"
                                        }
                                    }
                                }

                                Item { Layout.fillWidth: true }
                            }

                            Text {
                                Layout.fillWidth: true
                                text: entryRow.titleText
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                elide: Text.ElideRight
                            }
                        }

                        MouseArea {
                            id: rowMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: scratchPopup.selectedIndex = entryRow.index
                            onClicked: {
                                scratchPopup.selectedIndex = entryRow.index
                                scratchPopup.summonSelected()
                            }
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 1
                color: AetherBridge.outline
            }

            Rectangle {
                id: stashBtn
                Layout.fillWidth: true
                implicitHeight: 30
                radius: Math.max(4, Math.min(8, AetherBridge.geometryRounding - 4))
                color: stashMouse.containsMouse ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                border.width: 1
                border.color: stashMouse.containsMouse ? AetherBridge.safeAccent : AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: AetherI18n.t("sway_scratchpad_stash_btn")
                    color: stashMouse.containsMouse ? AetherBridge.surfaceColor : AetherBridge.onSurface
                    font.pixelSize: 11
                    font.bold: true
                }

                MouseArea {
                    id: stashMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        AetherBridge.dispatchSwayAction("move_focused_to_scratchpad", null)
                        scratchPopup.closeRequested()
                    }
                }
            }
        }
    }
}
