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
    property string sortOrder: "name"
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

    readonly property string activeSortOrder: Engine.normalizeSortOrder(view.sortOrder)
    readonly property var sortOptions: [
        { id: "name", titleKey: "launcher_sort_name", icon: "\uf15d" },
        { id: "recent", titleKey: "launcher_sort_recent", icon: "\uf017" },
        { id: "favorites", titleKey: "launcher_sort_favorites", icon: "\uf005" }
    ]
    readonly property var displayItems: Engine.buildSmartListApps(
        view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking,
        view.selectedCategory, view.searchQuery, view.activeSortOrder
    )
    readonly property var selectedItem: {
        const list = view.displayItems
        if (!list || list.length === 0) return null
        return list[Math.max(0, Math.min(list.length - 1, view.selectedIndex))]
    }
    readonly property int rowHeight: 54
    readonly property int panelTargetWidth: Math.max(640, Math.min(view.width - 72, 1080))
    readonly property int panelTargetHeight: Math.max(440, Math.min(view.height - 96, 650))
    readonly property bool showLateralDetail: view.panelTargetWidth >= 900
    readonly property int panelTopY: Math.max(52, Math.min(Math.max(52, view.height - view.panelTargetHeight - 24), Math.round((view.height - view.panelTargetHeight) * 0.5)))
    readonly property color hairlineHighlight: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, AetherBridge.themeMode === "light" ? 0.14 : 0.18)

    anchors.fill: parent

    onSearchQueryChanged: view.resetSelection()
    onSelectedCategoryChanged: view.resetSelection()
    onActiveSortOrderChanged: view.resetSelection()
    onDisplayItemsChanged: {
        if (view.selectedIndex >= view.displayItems.length) {
            view.selectedIndex = Math.max(0, view.displayItems.length - 1)
        }
    }
    Component.onCompleted: {
        view.entered = true
        searchBar.focusInput()
    }
    Component.onDestruction: view.releaseResources()

    Shortcut { sequence: "Ctrl+D"; enabled: view.launcherVisible && view.visible; onActivated: view.toggleSelectedFavorite() }
    Shortcut { sequence: "Ctrl+1"; enabled: view.launcherVisible && view.visible; onActivated: view.setSortOrder("name") }
    Shortcut { sequence: "Ctrl+2"; enabled: view.launcherVisible && view.visible; onActivated: view.setSortOrder("recent") }
    Shortcut { sequence: "Ctrl+3"; enabled: view.launcherVisible && view.visible; onActivated: view.setSortOrder("favorites") }

    function resetSelection() {
        view.selectedIndex = 0
        if (view.displayItems.length > 0) smartList.positionViewAtBeginning()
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
    function setSortOrder(order) {
        view.sortOrderChangedByUser(Engine.normalizeSortOrder(order))
        view.resetSelection()
        searchBar.focusInput()
    }
    function toggleSelectedFavorite() {
        if (view.selectedItem && view.selectedItem.entry && view.selectedItem.entry.id) {
            AetherBridge.requestToggleFavoriteApp(String(view.selectedItem.entry.id))
        }
    }
    function moveSelectionTo(index) {
        const total = view.displayItems.length
        if (total === 0) return
        const next = Math.max(0, Math.min(total - 1, index))
        view.selectedIndex = next
        smartList.positionViewAtIndex(next, ListView.Contain)
    }
    function handleKeyNavigation(key) {
        const step = Math.max(1, Math.floor(smartList.height / view.rowHeight))
        if (key === Qt.Key_Down) view.moveSelectionTo(view.selectedIndex + 1)
        else if (key === Qt.Key_Up) view.moveSelectionTo(view.selectedIndex - 1)
        else if (key === Qt.Key_PageDown) view.moveSelectionTo(view.selectedIndex + step)
        else if (key === Qt.Key_PageUp) view.moveSelectionTo(view.selectedIndex - step)
        else if (key === Qt.Key_Home) view.moveSelectionTo(0)
        else if (key === Qt.Key_End) view.moveSelectionTo(view.displayItems.length - 1)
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
                if (view.selectedItem) view.triggerLaunch(view.selectedItem.entry)
                event.accepted = true
            } else if (event.key === Qt.Key_Escape) {
                view.handleEscape()
                event.accepted = true
            } else if (event.key === Qt.Key_Down || event.key === Qt.Key_Up
                || event.key === Qt.Key_PageDown || event.key === Qt.Key_PageUp
                || event.key === Qt.Key_Home || event.key === Qt.Key_End) {
                view.handleKeyNavigation(event.key)
                event.accepted = true
            }
        }

        RectangularShadow {
            anchors.fill: panelCard
            radius: Math.max(18, AetherBridge.geometryRounding + 2)
            blur: 30; spread: 2; color: AetherBridge.luminousHalo
            opacity: view.entered ? 0.88 : 0.0
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
        }

        Item {
            id: panelCard
            anchors.horizontalCenter: parent.horizontalCenter
            y: view.panelTopY
            width: view.panelTargetWidth
            height: view.panelTargetHeight
            opacity: view.entered ? 1.0 : 0.0
            scale: view.entered ? 1.0 : 0.98
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
            Behavior on scale { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }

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
                anchors.fill: parent; anchors.margins: 1.5
                radius: Math.max(16, AetherBridge.geometryRounding)
                color: "transparent"; contentUnderBorder: true

                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: AetherBridge.glassPopoverTop }
                        GradientStop { position: 1.0; color: AetherBridge.glassPopoverBottom }
                    }
                }
                Rectangle {
                    anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                    anchors.leftMargin: 20; anchors.rightMargin: 20; height: 1; color: view.hairlineHighlight
                }
                MouseArea {
                    anchors.fill: parent; acceptedButtons: Qt.AllButtons
                    onPressed: function (mouse) { actionMenu.menuOpen = false; mouse.accepted = true }
                }

                ColumnLayout {
                    anchors.fill: parent; anchors.margins: 16; spacing: 10

                    RowLayout {
                        Layout.fillWidth: true; spacing: 12
                        Text { text: AetherI18n.t("launcher_title"); color: AetherBridge.onSurface; font.pixelSize: 16; font.bold: true }
                        Rectangle {
                            implicitWidth: Math.max(26, totalLabel.implicitWidth + 12); implicitHeight: 20; radius: 10
                            color: AetherBridge.primarySubtle; border.width: 1; border.color: AetherBridge.outline
                            Text { id: totalLabel; anchors.centerIn: parent; text: String(view.displayItems.length); color: AetherBridge.safeAccent; font.pixelSize: 10; font.bold: true; font.features: ({ "tnum": 1 }) }
                        }
                        Item { Layout.fillWidth: true }
                        Rectangle {
                            implicitHeight: 30; implicitWidth: sortRow.implicitWidth + 6; radius: 10
                            color: AetherBridge.glassPillBg; border.width: 1; border.color: AetherBridge.outline
                            RowLayout {
                                id: sortRow; anchors.centerIn: parent; spacing: 2
                                Repeater {
                                    model: view.sortOptions
                                    Rectangle {
                                        id: sortBtn; required property var modelData
                                        readonly property bool active: view.activeSortOrder === String(sortBtn.modelData.id)
                                        implicitHeight: 24; implicitWidth: sortTextRow.implicitWidth + 16; radius: 7
                                        color: sortBtn.active ? AetherBridge.primarySubtle : (sortMouse.containsMouse ? AetherBridge.glassSurfaceTop : "transparent")
                                        border.width: sortBtn.active ? 1 : 0; border.color: AetherBridge.primary
                                        RowLayout {
                                            id: sortTextRow; anchors.centerIn: parent; spacing: 5
                                            Text { text: String(sortBtn.modelData.icon); color: sortBtn.active ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                                            Text { text: AetherI18n.t(String(sortBtn.modelData.titleKey)); color: sortBtn.active ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted; font.pixelSize: 11; font.bold: sortBtn.active }
                                        }
                                        MouseArea { id: sortMouse; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: view.setSortOrder(String(sortBtn.modelData.id)) }
                                    }
                                }
                            }
                        }
                    }

                    LauncherSearchBar {
                        id: searchBar; Layout.fillWidth: true; text: view.searchQuery
                        shortcutLabel: view.shortcutLabel; clearOnEscape: false
                        onQueryEdited: function (newText) { view.queryChangedByUser(newText); view.resetSelection() }
                        onAccepted: { if (view.selectedItem) view.triggerLaunch(view.selectedItem.entry) }
                        onEscapePressed: view.handleEscape()
                        onNavigationKeyPressed: function (key) { view.handleKeyNavigation(key) }
                    }

                    Flickable {
                        Layout.fillWidth: true; implicitHeight: 32; contentWidth: chipRow.implicitWidth; contentHeight: 32
                        clip: true; flickableDirection: Flickable.HorizontalFlick; boundsBehavior: Flickable.StopAtBounds
                        RowLayout {
                            id: chipRow; height: 32; spacing: 6
                            Repeater {
                                model: Engine.CATEGORY_LIST
                                LauncherCategoryChip {
                                    id: catChip; required property var modelData; required property int index
                                    readonly property string catId: String(catChip.modelData.id)
                                    implicitHeight: 28; implicitWidth: Math.max(82, catLabelProbe.implicitWidth + 78); showIndicator: false
                                    icon: String(catChip.modelData.icon); label: AetherI18n.t(String(catChip.modelData.titleKey))
                                    count: Number((view.categoryCounts && view.categoryCounts[catId]) || 0)
                                    selected: view.selectedCategory === catId
                                    accentColor: AetherBridge.accentAt(catChip.index)
                                    accentNextColor: AetherBridge.accentAt(catChip.index + 1)
                                    onActivated: { view.categoryChangedByUser(catId); view.resetSelection(); searchBar.focusInput() }
                                    Text { id: catLabelProbe; visible: false; text: AetherI18n.t(String(catChip.modelData.titleKey)); font.pixelSize: 12; font.bold: true }
                                }
                            }
                        }
                    }

                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                    GridLayout {
                        Layout.fillWidth: true; Layout.fillHeight: true
                        columns: view.showLateralDetail ? 3 : 1; rows: view.showLateralDetail ? 1 : 3
                        columnSpacing: 0; rowSpacing: 0

                        Item {
                            Layout.fillWidth: true; Layout.fillHeight: true

                            ColumnLayout {
                                visible: view.displayItems.length === 0; anchors.centerIn: parent; spacing: 10
                                Text { Layout.alignment: Qt.AlignHCenter; text: AetherI18n.t("launcher_empty"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 13 }
                                AetherButton {
                                    visible: view.searchQuery.length > 0 || view.selectedCategory !== "all"
                                    Layout.alignment: Qt.AlignHCenter; implicitHeight: 32; variant: "secondary"; icon: "\uf00d"
                                    text: AetherI18n.t("launcher_clear_search")
                                    onClicked: { view.queryChangedByUser(""); view.categoryChangedByUser("all"); searchBar.focusInput() }
                                }
                            }

                            ListView {
                                id: smartList; anchors.fill: parent; anchors.rightMargin: view.showLateralDetail ? 8 : 0; reuseItems: true
                                clip: true; boundsBehavior: Flickable.StopAtBounds; cacheBuffer: 220; model: view.displayItems
                                Controls.ScrollBar.vertical: Controls.ScrollBar {
                                    id: vScroll; policy: Controls.ScrollBar.AsNeeded; width: 4
                                    contentItem: Rectangle { implicitWidth: 4; radius: 2; color: AetherBridge.primary; opacity: vScroll.active ? 0.85 : 0.30 }
                                    background: Rectangle { color: "transparent" }
                                }
                                delegate: Rectangle {
                                    id: rowItem; required property var modelData; required property int index
                                    readonly property var rowEntry: rowItem.modelData ? rowItem.modelData.entry : null
                                    readonly property string rowId: rowEntry && rowEntry.id ? String(rowEntry.id) : ""
                                    readonly property bool isSelected: rowItem.index === view.selectedIndex
                                    readonly property bool isFav: Boolean(rowItem.modelData && rowItem.modelData.isFavorite)
                                    width: smartList.width; height: view.rowHeight; radius: 10
                                    color: rowItem.isSelected ? AetherBridge.primarySubtle : (rowMouse.containsMouse ? AetherBridge.glassSurfaceTop : "transparent")
                                    border.width: rowItem.isSelected ? 1 : 0; border.color: AetherBridge.primary

                                    MouseArea {
                                        id: rowMouse; anchors.fill: parent; hoverEnabled: true
                                        acceptedButtons: Qt.LeftButton | Qt.RightButton; cursorShape: Qt.PointingHandCursor
                                        onEntered: view.selectedIndex = rowItem.index
                                        onClicked: function (mouse) {
                                            view.selectedIndex = rowItem.index
                                            if (mouse.button === Qt.RightButton) {
                                                const pt = rowMouse.mapToItem(panelCard, mouse.x, mouse.y)
                                                view.openContextMenu(rowItem.rowEntry, pt.x, pt.y)
                                            }
                                        }
                                        onDoubleClicked: function (mouse) { if (mouse.button === Qt.LeftButton) view.triggerLaunch(rowItem.rowEntry) }
                                    }

                                    RowLayout {
                                        anchors.fill: parent; anchors.leftMargin: 10; anchors.rightMargin: 8; spacing: 10
                                        LauncherAppIcon { entry: rowItem.rowEntry; iconSize: 32; containerRadius: 8 }
                                        ColumnLayout {
                                            Layout.fillWidth: true; spacing: 1
                                            Text { Layout.fillWidth: true; text: rowItem.rowEntry && rowItem.rowEntry.name ? String(rowItem.rowEntry.name) : ""; color: AetherBridge.onSurface; font.pixelSize: 13; font.bold: rowItem.isSelected; elide: Text.ElideRight }
                                            Text { Layout.fillWidth: true; text: Engine.appDescription(rowItem.rowEntry, AetherI18n.t("launcher_no_desc")); color: AetherBridge.onSurfaceMuted; font.pixelSize: 11; elide: Text.ElideRight }
                                        }
                                        Rectangle {
                                            visible: smartList.width >= 430
                                            implicitWidth: rowCatText.implicitWidth + 12; implicitHeight: 20; radius: 10
                                            color: AetherBridge.glassPillBg; border.width: 1; border.color: AetherBridge.outline
                                            Text { id: rowCatText; anchors.centerIn: parent; text: AetherI18n.t(Engine.categoryTitleKey(rowItem.modelData ? rowItem.modelData.primaryCategory : "other")); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                                        }
                                        Rectangle {
                                            implicitWidth: 28; implicitHeight: 28; radius: 8
                                            color: favMouse.containsMouse ? AetherBridge.glassPillBg : "transparent"
                                            Text { anchors.centerIn: parent; text: rowItem.isFav ? "\uf005" : "\uf006"; color: rowItem.isFav ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted; font.pixelSize: 12 }
                                            MouseArea {
                                                id: favMouse; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                                onClicked: { view.selectedIndex = rowItem.index; if (rowItem.rowId.length > 0) AetherBridge.requestToggleFavoriteApp(rowItem.rowId) }
                                            }
                                        }
                                        AetherButton { implicitWidth: 32; implicitHeight: 28; horizontalPadding: 0; fontSize: 10; variant: rowItem.isSelected ? "primary" : "secondary"; icon: "\uf04b"; text: ""; onClicked: view.triggerLaunch(rowItem.rowEntry) }
                                    }
                                }
                            }
                        }

                        Rectangle { Layout.fillHeight: view.showLateralDetail; Layout.fillWidth: !view.showLateralDetail; Layout.preferredWidth: view.showLateralDetail ? 1 : 0; Layout.preferredHeight: view.showLateralDetail ? 0 : 1; color: view.hairlineHighlight }

                        LauncherDetailPane {
                            Layout.preferredWidth: view.showLateralDetail ? 280 : -1
                            Layout.preferredHeight: view.showLateralDetail ? -1 : 82
                            Layout.fillHeight: view.showLateralDetail; Layout.fillWidth: !view.showLateralDetail
                            compactLayout: !view.showLateralDetail
                            entry: view.selectedItem ? view.selectedItem.entry : null
                            isFavorite: Boolean(view.selectedItem && view.selectedItem.isFavorite)
                            launchCount: view.selectedItem ? Number(view.selectedItem.launchCount || 0) : 0
                            lastLaunchedUnix: view.selectedItem ? Number(view.selectedItem.lastLaunchedUnix || 0) : 0
                            categories: view.selectedItem ? view.selectedItem.categories : []
                            onLaunchRequested: function (entry) { view.triggerLaunch(entry) }
                            onToggleFavoriteRequested: function (desktopId) { AetherBridge.requestToggleFavoriteApp(desktopId) }
                        }
                    }

                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                    RowLayout {
                        Layout.fillWidth: true; spacing: 14
                        Text { text: "↵ " + AetherI18n.t("launcher_hint_open"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { text: "↑↓ " + AetherI18n.t("launcher_hint_nav"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { text: "Ctrl+D " + AetherI18n.t("launcher_hint_favorite"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Item { Layout.fillWidth: true }
                        Text { text: "Ctrl+1–3 · Esc " + AetherI18n.t("launcher_hint_close"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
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
