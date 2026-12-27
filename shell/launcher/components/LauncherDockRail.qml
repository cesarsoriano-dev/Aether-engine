pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../../bridge"

Rectangle {
    id: rail

    property var items: []
    property string selectedId: "all"
    property bool expanded: false
    readonly property int railWidth: rail.expanded ? 168 : 56

    signal categorySelected(string categoryId)
    signal toggleExpandRequested()

    implicitWidth: rail.railWidth
    color: "transparent"

    Behavior on implicitWidth {
        enabled: AetherBridge.effectiveMotionMs > 0
        NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
    }

    function stepCategory(delta) {
        const list = rail.items || []
        if (list.length === 0) return
        let idx = 0
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].id) === rail.selectedId) {
                idx = i
                break
            }
        }
        const next = (idx + delta + list.length) % list.length
        rail.categorySelected(String(list[next].id))
        railList.positionViewAtIndex(next, ListView.Contain)
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.topMargin: 10
        anchors.bottomMargin: 10
        anchors.leftMargin: 6
        anchors.rightMargin: 6
        spacing: 6

        ListView {
            id: railList
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 4
            boundsBehavior: Flickable.StopAtBounds
            model: rail.items

            Controls.ScrollBar.vertical: Controls.ScrollBar {
                id: railScroll
                policy: Controls.ScrollBar.AsNeeded
                width: 3
                contentItem: Rectangle {
                    implicitWidth: 3
                    radius: 1.5
                    color: AetherBridge.primary
                    opacity: railScroll.active ? 0.8 : 0.25
                }
                background: Rectangle { color: "transparent" }
            }

            delegate: ColumnLayout {
                id: railEntry
                required property var modelData
                required property int index
                readonly property string itemId: String(railEntry.modelData.id)
                readonly property bool isSelected: rail.selectedId === itemId
                readonly property bool isDisabled: Boolean(railEntry.modelData.disabled)
                readonly property string itemLabel: AetherI18n.t(String(railEntry.modelData.titleKey))
                readonly property int itemCount: Number(railEntry.modelData.count || 0)

                width: railList.width
                spacing: 4

                Rectangle {
                    id: btn
                    Layout.fillWidth: true
                    implicitHeight: 40
                    radius: 10
                    activeFocusOnTab: true
                    opacity: railEntry.isDisabled && !railEntry.isSelected ? 0.52 : 1.0
                    color: railEntry.isSelected
                        ? AetherBridge.primarySubtle
                        : (btnMouse.containsMouse || btn.activeFocus ? AetherBridge.glassSurfaceTop : "transparent")
                    border.width: railEntry.isSelected || btn.activeFocus ? 1 : 0
                    border.color: railEntry.isSelected ? AetherBridge.primary : AetherBridge.outline

                    Keys.onReturnPressed: rail.categorySelected(railEntry.itemId)
                    Keys.onEnterPressed: rail.categorySelected(railEntry.itemId)
                    Keys.onSpacePressed: rail.categorySelected(railEntry.itemId)
                    Keys.onUpPressed: rail.stepCategory(-1)
                    Keys.onDownPressed: rail.stepCategory(1)

                    Rectangle {
                        visible: railEntry.isSelected
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        width: 3
                        height: 20
                        radius: 1.5
                        color: AetherBridge.primary
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: rail.expanded ? 11 : 0
                        anchors.rightMargin: rail.expanded ? 8 : 0
                        spacing: 8

                        Text {
                            Layout.alignment: Qt.AlignVCenter | (rail.expanded ? Qt.AlignLeft : Qt.AlignHCenter)
                            Layout.fillWidth: !rail.expanded
                            horizontalAlignment: Text.AlignHCenter
                            text: String(railEntry.modelData.iconName)
                            color: railEntry.isSelected ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                            font.pixelSize: 14
                        }

                        Text {
                            visible: rail.expanded
                            Layout.fillWidth: true
                            text: railEntry.itemLabel
                            color: railEntry.isSelected ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                            font.bold: railEntry.isSelected
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            visible: rail.expanded
                            implicitWidth: Math.max(22, countLabel.implicitWidth + 8)
                            implicitHeight: 18
                            radius: 9
                            color: railEntry.isSelected ? AetherBridge.glassSurfaceTop : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: AetherBridge.outline

                            Text {
                                id: countLabel
                                anchors.centerIn: parent
                                text: String(railEntry.itemCount)
                                color: railEntry.isSelected ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                font.bold: railEntry.isSelected
                                font.features: ({ "tnum": 1 })
                            }
                        }
                    }

                    Controls.ToolTip.visible: !rail.expanded && (btnMouse.containsMouse || btn.activeFocus)
                    Controls.ToolTip.delay: 250
                    Controls.ToolTip.text: railEntry.itemLabel + " (" + String(railEntry.itemCount) + ")"

                    MouseArea {
                        id: btnMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: rail.categorySelected(railEntry.itemId)
                    }
                }

                Rectangle {
                    visible: railEntry.index === 2 && (rail.items || []).length > 3
                    Layout.fillWidth: true
                    Layout.leftMargin: 6
                    Layout.rightMargin: 6
                    Layout.preferredHeight: 1
                    color: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, AetherBridge.themeMode === "light" ? 0.14 : 0.18)
                }
            }
        }

        Rectangle {
            id: expandBtn
            Layout.fillWidth: true
            implicitHeight: 34
            radius: 9
            activeFocusOnTab: true
            color: expandMouse.containsMouse || expandBtn.activeFocus ? AetherBridge.glassSurfaceTop : "transparent"
            border.width: expandBtn.activeFocus ? 1 : 0
            border.color: AetherBridge.outline

            Keys.onReturnPressed: rail.toggleExpandRequested()
            Keys.onEnterPressed: rail.toggleExpandRequested()
            Keys.onSpacePressed: rail.toggleExpandRequested()

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: rail.expanded ? 11 : 0
                anchors.rightMargin: rail.expanded ? 10 : 0
                spacing: 8

                Text {
                    Layout.fillWidth: !rail.expanded
                    horizontalAlignment: Text.AlignHCenter
                    text: (rail.expanded !== AetherBridge.isRtl) ? "\uf100" : "\uf101"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 12
                }

                Text {
                    visible: rail.expanded
                    Layout.fillWidth: true
                    text: AetherI18n.t(rail.expanded ? "launcher_dock_collapse_rail" : "launcher_dock_expand_rail")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    elide: Text.ElideRight
                }
            }

            Controls.ToolTip.visible: !rail.expanded && (expandMouse.containsMouse || expandBtn.activeFocus)
            Controls.ToolTip.delay: 250
            Controls.ToolTip.text: AetherI18n.t(rail.expanded ? "launcher_dock_collapse_rail" : "launcher_dock_expand_rail")

            MouseArea {
                id: expandMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: rail.toggleExpandRequested()
            }
        }
    }
}
