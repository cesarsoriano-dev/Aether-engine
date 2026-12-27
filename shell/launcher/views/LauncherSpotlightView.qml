pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Effects
import QtQuick.Layouts
import Quickshell.Widgets
import "../../bridge"
import "../../components"
import "../components"
import "../LauncherEngine.js" as Engine

Item {
    id: view

    property var host: null
    property bool launcherVisible: true
    property string searchQuery: ""
    property string selectedCategory: "all"
    property string sortOrder: "smart"
    property var desktopEntries: []
    property var categoryCounts: ({})
    property var filteredApps: []
    property string shortcutLabel: AetherBridge.launcherShortcutLabel
    property int selectedIndex: 0
    property bool entered: false
    property Item blurTarget: panelCard

    signal queryChangedByUser(string query)
    signal categoryChangedByUser(string categoryId)
    signal sortOrderChangedByUser(string order)
    signal launchRequested(var entry)
    signal closeRequested()

    readonly property int gridColumns: view.width >= 1500 ? 5 : 4
    readonly property var quickCategories: Engine.buildSpotlightCategories()
    readonly property var displayApps: Engine.buildSpotlightApps(
        view.desktopEntries, view.searchQuery, view.selectedCategory,
        AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking
    )
    readonly property var selectedEntry: {
        const list = view.displayApps
        if (!list || list.length === 0) return null
        return list[Math.max(0, Math.min(list.length - 1, view.selectedIndex))]
    }
    readonly property int panelTargetWidth: Math.max(540, Math.min(view.width - 48, view.width >= 1500 ? 840 : 720))
    readonly property int panelTargetHeight: Math.max(380, Math.min(view.height - 64, 520))
    readonly property int panelTopOffset: Math.max(24, Math.min(Math.max(24, view.height - view.panelTargetHeight - 24), Math.round(view.height * 0.14)))
    readonly property color hairlineHighlight: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, AetherBridge.themeMode === "light" ? 0.14 : 0.18)

    anchors.fill: parent

    onSearchQueryChanged: {
        view.selectedIndex = 0
        if (view.displayApps.length > 0) spotlightGrid.positionViewAtBeginning()
    }
    onDisplayAppsChanged: {
        if (view.selectedIndex >= view.displayApps.length) {
            view.selectedIndex = Math.max(0, view.displayApps.length - 1)
        }
    }
    Component.onCompleted: {
        view.entered = true
        searchBar.focusInput()
    }
    Component.onDestruction: view.releaseResources()

    Shortcut {
        sequence: "Ctrl+D"
        enabled: view.launcherVisible && view.visible
        onActivated: view.toggleSelectedFavorite()
    }

    function releaseResources() {
        actionMenu.menuOpen = false
        actionMenu.targetEntry = null
    }
    function triggerClose() {
        view.releaseResources()
        view.closeRequested()
    }
    function triggerLaunch(entry) {
        if (entry) view.launchRequested(entry)
    }
    function toggleSelectedFavorite() {
        if (view.selectedEntry && view.selectedEntry.id) {
            AetherBridge.requestToggleFavoriteApp(String(view.selectedEntry.id))
        }
    }
    function moveSelection(delta) {
        const total = view.displayApps.length
        if (total === 0) return
        const next = Math.max(0, Math.min(total - 1, view.selectedIndex + delta))
        view.selectedIndex = next
        spotlightGrid.positionViewAtIndex(next, GridView.Contain)
    }
    function stepCategory(delta) {
        const list = view.quickCategories
        let idx = 0
        for (let i = 0; i < list.length; i++) {
            if (list[i].id === view.selectedCategory) { idx = i; break }
        }
        view.categoryChangedByUser(String(list[(idx + delta + list.length) % list.length].id))
        view.selectedIndex = 0
    }
    function handleKeyNavigation(key) {
        if (key === Qt.Key_Right) view.moveSelection(1)
        else if (key === Qt.Key_Left) view.moveSelection(-1)
        else if (key === Qt.Key_Down) view.moveSelection(view.gridColumns)
        else if (key === Qt.Key_Up) view.moveSelection(-view.gridColumns)
        else if (key === Qt.Key_Tab) view.stepCategory(1)
    }
    function handleEscape() {
        if (actionMenu.menuOpen) actionMenu.menuOpen = false
        else view.triggerClose()
    }
    function openContextMenu(entry, xPos, yPos) {
        if (!entry) return
        actionMenu.targetEntry = entry
        actionMenu.isFavorite = AetherBridge.isFavoriteApp(entry.id ? String(entry.id) : "")
        actionMenu.x = Math.max(12, Math.min(panelCard.width - actionMenu.implicitWidth - 12, xPos))
        actionMenu.y = Math.max(12, Math.min(panelCard.height - actionMenu.implicitHeight - 12, yPos))
        actionMenu.menuOpen = true
    }

    LauncherBackdrop {
        anchors.fill: parent
        focus: true
        onDismissed: view.handleEscape()
        Keys.onEscapePressed: view.handleEscape()
        Keys.onPressed: function (event) {
            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                view.triggerLaunch(view.selectedEntry)
                event.accepted = true
            } else if (event.key === Qt.Key_Escape) {
                view.handleEscape()
                event.accepted = true
            } else if (event.key === Qt.Key_Right || event.key === Qt.Key_Left
                || event.key === Qt.Key_Down || event.key === Qt.Key_Up || event.key === Qt.Key_Tab) {
                view.handleKeyNavigation(event.key)
                event.accepted = true
            }
        }

        RectangularShadow {
            anchors.fill: panelCard
            radius: Math.max(18, AetherBridge.geometryRounding + 2)
            blur: 30
            spread: 2
            color: AetherBridge.luminousHalo
            opacity: view.entered ? 0.90 : 0.0
            Behavior on opacity {
                enabled: AetherBridge.effectiveMotionMs > 0
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
        }

        Item {
            id: panelCard
            anchors.horizontalCenter: parent.horizontalCenter
            y: view.panelTopOffset
            width: view.panelTargetWidth
            height: view.panelTargetHeight
            opacity: view.entered ? 1.0 : 0.0
            scale: view.entered ? 1.0 : 0.96
            Behavior on opacity {
                enabled: AetherBridge.effectiveMotionMs > 0
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
                enabled: AetherBridge.effectiveMotionMs > 0
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }

            Rectangle {
                anchors.fill: parent
                radius: Math.max(18, AetherBridge.geometryRounding + 2)
                opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.72 : 0.48
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: AetherBridge.primary }
                    GradientStop { position: 0.55; color: AetherBridge.borderEndAccent }
                    GradientStop { position: 1.0; color: AetherBridge.isHybridPalette ? AetherBridge.tertiary : AetherBridge.primary }
                }
            }

            ClippingRectangle {
                anchors.fill: parent
                anchors.margins: 1.5
                radius: Math.max(16, AetherBridge.geometryRounding)
                color: "transparent"
                contentUnderBorder: true

                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: AetherBridge.glassPopoverTop }
                        GradientStop { position: 1.0; color: AetherBridge.glassPopoverBottom }
                    }
                }
                Rectangle {
                    anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                    anchors.leftMargin: 20; anchors.rightMargin: 20; height: 1
                    color: view.hairlineHighlight
                }
                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.AllButtons
                    onPressed: function (mouse) { actionMenu.menuOpen = false; mouse.accepted = true }
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 16
                    spacing: 12

                    LauncherSearchBar {
                        id: searchBar
                        Layout.fillWidth: true
                        text: view.searchQuery
                        shortcutLabel: view.shortcutLabel
                        clearOnEscape: false
                        onQueryEdited: function (newText) { view.queryChangedByUser(newText); view.selectedIndex = 0 }
                        onAccepted: view.triggerLaunch(view.selectedEntry)
                        onEscapePressed: view.handleEscape()
                        onNavigationKeyPressed: function (key) { view.handleKeyNavigation(key) }
                        onShiftNavigationKeyPressed: function (key) { if (key === Qt.Key_Backtab) view.stepCategory(-1) }
                    }

                    Flickable {
                        Layout.fillWidth: true
                        implicitHeight: 34
                        contentWidth: chipRow.implicitWidth
                        contentHeight: 34
                        clip: true
                        flickableDirection: Flickable.HorizontalFlick
                        boundsBehavior: Flickable.StopAtBounds

                        RowLayout {
                            id: chipRow
                            height: 34
                            spacing: 6

                            Repeater {
                                model: view.quickCategories
                                LauncherCategoryChip {
                                    id: chipItem
                                    required property var modelData
                                    required property int index
                                    readonly property string catId: String(chipItem.modelData.id)
                                    implicitHeight: 30
                                    implicitWidth: Math.max(82, labelProbe.implicitWidth + 46)
                                    showIndicator: false
                                    icon: String(chipItem.modelData.icon)
                                    label: AetherI18n.t(String(chipItem.modelData.titleKey))
                                    count: -1
                                    selected: view.selectedCategory === catId
                                    accentColor: AetherBridge.accentAt(chipItem.index)
                                    accentNextColor: AetherBridge.accentAt(chipItem.index + 1)
                                    onActivated: {
                                        view.categoryChangedByUser(catId)
                                        view.selectedIndex = 0
                                        searchBar.focusInput()
                                    }
                                    Text {
                                        id: labelProbe
                                        visible: false
                                        text: AetherI18n.t(String(chipItem.modelData.titleKey))
                                        font.pixelSize: 12; font.bold: true
                                    }
                                }
                            }
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true

                        ColumnLayout {
                            visible: view.displayApps.length === 0
                            anchors.centerIn: parent
                            spacing: 10
                            Text {
                                Layout.alignment: Qt.AlignHCenter
                                text: AetherI18n.t("launcher_empty")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 13
                            }
                            AetherButton {
                                visible: view.searchQuery.length > 0
                                Layout.alignment: Qt.AlignHCenter
                                implicitHeight: 32
                                variant: "secondary"
                                icon: "\uf00d"
                                text: AetherI18n.t("launcher_clear_search")
                                onClicked: { view.queryChangedByUser(""); searchBar.focusInput() }
                            }
                        }

                        GridView {
                            id: spotlightGrid
                            anchors.fill: parent
                            anchors.rightMargin: 4
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            cellWidth: Math.max(96, Math.floor(width / view.gridColumns))
                            cellHeight: 108
                            model: view.displayApps
                            Controls.ScrollBar.vertical: Controls.ScrollBar {
                                id: vScroll
                                policy: Controls.ScrollBar.AsNeeded
                                width: 4
                                contentItem: Rectangle {
                                    implicitWidth: 4; radius: 2
                                    color: AetherBridge.primary
                                    opacity: vScroll.active ? 0.85 : 0.30
                                }
                                background: Rectangle { color: "transparent" }
                            }
                            delegate: Item {
                                id: tile
                                required property var modelData
                                required property int index
                                readonly property bool isSelected: tile.index === view.selectedIndex
                                readonly property bool isFav: AetherBridge.isFavoriteApp(tile.modelData ? tile.modelData.id : "")
                                width: spotlightGrid.cellWidth
                                height: spotlightGrid.cellHeight

                                Rectangle {
                                    anchors.fill: parent; anchors.margins: 4; radius: 14
                                    color: tile.isSelected ? AetherBridge.primarySubtle : (tileMouse.containsMouse ? AetherBridge.glassSurfaceTop : "transparent")
                                    border.width: tile.isSelected ? 1.5 : (tileMouse.containsMouse ? 1 : 0)
                                    border.color: tile.isSelected ? AetherBridge.primary : AetherBridge.outline

                                    Text {
                                        visible: tile.isFav
                                        anchors.top: parent.top; anchors.right: parent.right
                                        anchors.topMargin: 7; anchors.rightMargin: 8
                                        text: "\uf005"; color: AetherBridge.safeAccent; font.pixelSize: 9
                                    }
                                    ColumnLayout {
                                        anchors.fill: parent; anchors.margins: 8; spacing: 6
                                        LauncherAppIcon { Layout.alignment: Qt.AlignHCenter; entry: tile.modelData; iconSize: 44; containerRadius: 12 }
                                        Text {
                                            Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter
                                            text: tile.modelData && tile.modelData.name ? String(tile.modelData.name) : ""
                                            color: AetherBridge.onSurface; font.pixelSize: 11; font.bold: tile.isSelected
                                            elide: Text.ElideRight; maximumLineCount: 2; wrapMode: Text.Wrap
                                        }
                                    }
                                    MouseArea {
                                        id: tileMouse
                                        anchors.fill: parent; hoverEnabled: true
                                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                                        cursorShape: Qt.PointingHandCursor
                                        onEntered: view.selectedIndex = tile.index
                                        onClicked: function (mouse) {
                                            view.selectedIndex = tile.index
                                            if (mouse.button === Qt.RightButton) {
                                                const pt = tileMouse.mapToItem(panelCard, mouse.x, mouse.y)
                                                view.openContextMenu(tile.modelData, pt.x, pt.y)
                                                return
                                            }
                                            view.triggerLaunch(tile.modelData)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 14
                        Text { text: "↵ " + AetherI18n.t("launcher_hint_open"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { text: "←↑↓→ " + AetherI18n.t("launcher_hint_nav"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { text: "Ctrl+D " + AetherI18n.t("launcher_hint_favorite"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Item { Layout.fillWidth: true }
                        Text { text: "Esc " + AetherI18n.t("launcher_hint_close"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                    }
                }

                LauncherActionMenu {
                    id: actionMenu
                    onLaunchRequested: function (entry) { view.triggerLaunch(entry) }
                    onToggleFavoriteRequested: function (desktopId) { AetherBridge.requestToggleFavoriteApp(desktopId) }
                }
            }
        }
    }
}
