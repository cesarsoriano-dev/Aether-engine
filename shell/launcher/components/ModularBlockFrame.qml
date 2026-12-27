pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"
import "../LauncherEngine.js" as Engine

Rectangle {
    id: frame

    property string blockId: ""
    property string blockSize: "list"
    property bool blockVisible: true
    property bool editMode: false
    property bool isOnlyVisible: false
    property int blockIndex: 0
    property int totalBlocks: 5
    property var blockData: ({ kind: "apps", items: [] })
    property string selectedAppId: ""

    signal launchRequested(var entry)
    signal categoryClicked(string categoryId)
    signal appFocused(var entry)
    signal toggleFavoriteRequested(string desktopId)
    signal contextMenuRequested(var entry, real sceneX, real sceneY)
    signal moveRequested(int delta)
    signal dragDropRequested(int delta)
    signal sizeSelected(string size)
    signal visibilityToggled()

    readonly property var items: frame.blockData && Array.isArray(frame.blockData.items) ? frame.blockData.items : []
    readonly property bool isCategories: frame.blockData && frame.blockData.kind === "categories"
    readonly property var sizeChoices: [
        { id: "compact", key: "launcher_modular_size_compact" },
        { id: "list", key: "launcher_modular_size_list" },
        { id: "grid_2_col", key: "launcher_modular_size_grid2" }
    ]

    radius: Math.max(14, Math.min(18, AetherBridge.geometryRounding))
    implicitHeight: contentCol.implicitHeight + 24
    opacity: frame.blockVisible ? 1.0 : (frame.editMode ? 0.56 : 0.0)
    color: frame.editMode ? AetherBridge.glassSurfaceTop : AetherBridge.glassPillBg
    border.width: frame.editMode ? 1.5 : 1
    border.color: frame.editMode
        ? AetherBridge.primary
        : Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.78)

    Behavior on opacity {
        enabled: AetherBridge.effectiveMotionMs > 0
        NumberAnimation { duration: AetherBridge.effectiveMotionMs }
    }

    ColumnLayout {
        id: contentCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 12
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                visible: frame.editMode
                implicitWidth: 26
                implicitHeight: 26
                radius: 7
                color: dragArea.containsMouse || blockDrag.active ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: "\uf0c9"
                    color: AetherBridge.safeAccent
                    font.pixelSize: 11
                }

                MouseArea {
                    id: dragArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.OpenHandCursor
                }

                DragHandler {
                    id: blockDrag
                    target: null
                    xAxis.enabled: false
                    yAxis.enabled: true
                    onActiveChanged: {
                        if (!blockDrag.active) {
                            const ty = blockDrag.translation.y
                            if (Math.abs(ty) >= 48) {
                                frame.dragDropRequested(ty > 0 ? 1 : -1)
                            }
                        }
                    }
                }
            }

            Text {
                text: Engine.modularBlockIconName(frame.blockId)
                color: AetherBridge.safeAccent
                font.pixelSize: 13
            }

            Text {
                Layout.fillWidth: true
                text: AetherI18n.t(Engine.modularBlockTitleKey(frame.blockId))
                color: AetherBridge.onSurface
                font.pixelSize: 13
                font.bold: true
                elide: Text.ElideRight
            }

            Rectangle {
                implicitWidth: Math.max(24, cntLabel.implicitWidth + 10)
                implicitHeight: 19
                radius: 9.5
                color: AetherBridge.primarySubtle
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    id: cntLabel
                    anchors.centerIn: parent
                    text: String(frame.items.length)
                    color: AetherBridge.safeAccent
                    font.pixelSize: 10
                    font.bold: true
                    font.features: ({ "tnum": 1 })
                }
            }
        }

        RowLayout {
            visible: frame.editMode
            Layout.fillWidth: true
            spacing: 4

            AetherButton {
                implicitWidth: 28; implicitHeight: 26; horizontalPadding: 0; fontSize: 10
                variant: "secondary"; icon: "\uf062"; text: ""
                enabled: frame.blockIndex > 0
                opacity: enabled ? 1.0 : 0.4
                Accessible.name: AetherI18n.t("launcher_modular_move_up")
                onClicked: frame.moveRequested(-1)
            }
            AetherButton {
                implicitWidth: 28; implicitHeight: 26; horizontalPadding: 0; fontSize: 10
                variant: "secondary"; icon: "\uf063"; text: ""
                enabled: frame.blockIndex < frame.totalBlocks - 1
                opacity: enabled ? 1.0 : 0.4
                Accessible.name: AetherI18n.t("launcher_modular_move_down")
                onClicked: frame.moveRequested(1)
            }

            Item { Layout.fillWidth: true }

            Repeater {
                model: frame.sizeChoices
                Rectangle {
                    id: szBtn
                    required property var modelData
                    readonly property bool active: frame.blockSize === String(szBtn.modelData.id)
                    implicitHeight: 24
                    implicitWidth: szLabel.implicitWidth + 12
                    radius: 7
                    color: szBtn.active ? AetherBridge.primarySubtle : (szMouse.containsMouse ? AetherBridge.glassPopoverTop : "transparent")
                    border.width: 1
                    border.color: szBtn.active ? AetherBridge.primary : AetherBridge.outline

                    Text {
                        id: szLabel
                        anchors.centerIn: parent
                        text: AetherI18n.t(String(szBtn.modelData.key))
                        color: szBtn.active ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: szBtn.active
                    }
                    MouseArea {
                        id: szMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: frame.sizeSelected(String(szBtn.modelData.id))
                    }
                }
            }

            AetherButton {
                implicitHeight: 26; horizontalPadding: 8; fontSize: 10
                variant: frame.blockVisible ? "ghost" : "primary"
                icon: frame.blockVisible ? "\uf070" : "\uf06e"
                text: AetherI18n.t(frame.blockVisible ? "launcher_modular_hide" : "launcher_modular_show")
                enabled: !(frame.blockVisible && frame.isOnlyVisible)
                opacity: enabled ? 1.0 : 0.4
                onClicked: frame.visibilityToggled()
            }
        }

        Text {
            visible: frame.items.length === 0
            Layout.fillWidth: true
            text: AetherI18n.t("launcher_categories_empty")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 11
        }

        Flow {
            visible: frame.items.length > 0 && frame.blockSize === "compact"
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: frame.items
                Rectangle {
                    id: chipItem
                    required property var modelData
                    readonly property string cName: frame.isCategories
                        ? AetherI18n.t(String(chipItem.modelData.titleKey))
                        : (chipItem.modelData && chipItem.modelData.name ? String(chipItem.modelData.name) : "")
                    implicitWidth: Math.min(200, chipInner.implicitWidth + 16)
                    implicitHeight: 32
                    radius: 10
                    color: chipMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPopoverTop
                    border.width: 1
                    border.color: chipMouse.containsMouse ? AetherBridge.primary : AetherBridge.outline

                    RowLayout {
                        id: chipInner
                        anchors.centerIn: parent
                        spacing: 6
                        Text { visible: frame.isCategories; text: String(chipItem.modelData.iconName || ""); color: AetherBridge.safeAccent; font.pixelSize: 12 }
                        LauncherAppIcon { visible: !frame.isCategories; entry: chipItem.modelData; iconSize: 18; containerRadius: 5 }
                        Text { Layout.maximumWidth: 136; text: chipItem.cName; color: AetherBridge.onSurface; font.pixelSize: 11; elide: Text.ElideRight }
                    }
                    MouseArea {
                        id: chipMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onEntered: { if (!frame.isCategories && chipItem.modelData) frame.appFocused(chipItem.modelData) }
                        onClicked: function (mouse) {
                            if (frame.isCategories) {
                                frame.categoryClicked(String(chipItem.modelData.id))
                                return
                            }
                            if (mouse.button === Qt.RightButton) {
                                const pt = chipMouse.mapToItem(null, mouse.x, mouse.y)
                                frame.contextMenuRequested(chipItem.modelData, pt.x, pt.y)
                                return
                            }
                            if (!frame.editMode) frame.launchRequested(chipItem.modelData)
                        }
                    }
                }
            }
        }

        ColumnLayout {
            visible: frame.items.length > 0 && frame.blockSize === "list"
            Layout.fillWidth: true
            spacing: 4

            Repeater {
                model: frame.items
                Rectangle {
                    id: rowItem
                    required property var modelData
                    readonly property string rId: !frame.isCategories && rowItem.modelData && rowItem.modelData.id ? String(rowItem.modelData.id) : ""
                    readonly property bool isFav: rId.length > 0 && AetherBridge.isFavoriteApp(rId)
                    Layout.fillWidth: true
                    implicitHeight: 40
                    radius: 9
                    color: rowMouse.containsMouse || (rId.length > 0 && frame.selectedAppId === rId) ? AetherBridge.primarySubtle : "transparent"

                    MouseArea {
                        id: rowMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onEntered: { if (!frame.isCategories && rowItem.modelData) frame.appFocused(rowItem.modelData) }
                        onClicked: function (mouse) {
                            if (frame.isCategories) {
                                frame.categoryClicked(String(rowItem.modelData.id))
                                return
                            }
                            if (mouse.button === Qt.RightButton) {
                                const pt = rowMouse.mapToItem(null, mouse.x, mouse.y)
                                frame.contextMenuRequested(rowItem.modelData, pt.x, pt.y)
                                return
                            }
                            if (!frame.editMode) frame.launchRequested(rowItem.modelData)
                        }
                    }
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        spacing: 8
                        Text { visible: frame.isCategories; text: String(rowItem.modelData.iconName || ""); color: AetherBridge.safeAccent; font.pixelSize: 13; Layout.preferredWidth: 20; horizontalAlignment: Text.AlignHCenter }
                        LauncherAppIcon { visible: !frame.isCategories; entry: rowItem.modelData; iconSize: 24; containerRadius: 6 }
                        Text {
                            Layout.fillWidth: true
                            text: frame.isCategories ? AetherI18n.t(String(rowItem.modelData.titleKey)) : (rowItem.modelData && rowItem.modelData.name ? String(rowItem.modelData.name) : "")
                            color: AetherBridge.onSurface; font.pixelSize: 12; elide: Text.ElideRight
                        }
                        Text { visible: frame.isCategories; text: String(Number(rowItem.modelData.count || 0)); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.features: ({ "tnum": 1 }) }
                        Text {
                            visible: !frame.isCategories && rowItem.isFav
                            text: "\uf005"; color: AetherBridge.safeAccent; font.pixelSize: 10
                        }
                    }
                }
            }
        }

        GridLayout {
            visible: frame.items.length > 0 && frame.blockSize === "grid_2_col"
            Layout.fillWidth: true
            columns: frame.width >= 340 ? 2 : 1
            columnSpacing: 6
            rowSpacing: 6

            Repeater {
                model: frame.items
                Rectangle {
                    id: gridTile
                    required property var modelData
                    readonly property string gId: !frame.isCategories && gridTile.modelData && gridTile.modelData.id ? String(gridTile.modelData.id) : ""
                    Layout.fillWidth: true
                    implicitHeight: 46
                    radius: 10
                    color: gMouse.containsMouse || (gId.length > 0 && frame.selectedAppId === gId) ? AetherBridge.primarySubtle : AetherBridge.glassPopoverTop
                    border.width: 1
                    border.color: gMouse.containsMouse ? AetherBridge.primary : AetherBridge.outline

                    MouseArea {
                        id: gMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onEntered: { if (!frame.isCategories && gridTile.modelData) frame.appFocused(gridTile.modelData) }
                        onClicked: function (mouse) {
                            if (frame.isCategories) {
                                frame.categoryClicked(String(gridTile.modelData.id))
                                return
                            }
                            if (mouse.button === Qt.RightButton) {
                                const pt = gMouse.mapToItem(null, mouse.x, mouse.y)
                                frame.contextMenuRequested(gridTile.modelData, pt.x, pt.y)
                                return
                            }
                            if (!frame.editMode) frame.launchRequested(gridTile.modelData)
                        }
                    }
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 8
                        Text { visible: frame.isCategories; text: String(gridTile.modelData.iconName || ""); color: AetherBridge.safeAccent; font.pixelSize: 14 }
                        LauncherAppIcon { visible: !frame.isCategories; entry: gridTile.modelData; iconSize: 28; containerRadius: 7 }
                        Text {
                            Layout.fillWidth: true
                            text: frame.isCategories ? AetherI18n.t(String(gridTile.modelData.titleKey)) : (gridTile.modelData && gridTile.modelData.name ? String(gridTile.modelData.name) : "")
                            color: AetherBridge.onSurface; font.pixelSize: 12; font.bold: true; elide: Text.ElideRight
                        }
                        Text { visible: frame.isCategories; text: String(Number(gridTile.modelData.count || 0)); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.features: ({ "tnum": 1 }) }
                    }
                }
            }
        }
    }
}
