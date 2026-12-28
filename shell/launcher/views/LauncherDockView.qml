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
    property bool railExpanded: false
    property bool entered: false
    property Item blurTarget: dockPanel

    signal queryChangedByUser(string query)
    signal categoryChangedByUser(string categoryId)
    signal sortOrderChangedByUser(string order)
    signal launchRequested(var entry)
    signal closeRequested()

    readonly property int barGap: Math.max(6, AetherBridge.geometryGapsOut)
    readonly property bool barIsFullGlass: AetherBridge.barStyle === "full_glass"
    readonly property int topInset: AetherBridge.barPosition === "top" ? (40 + (view.barIsFullGlass ? 0 : view.barGap) + 12) : 18
    readonly property int bottomInset: 18
    readonly property int leftBarInset: AetherBridge.barPosition === "left" ? (50 + (view.barIsFullGlass ? 0 : view.barGap) + 12) : 18
    readonly property int rightBarInset: AetherBridge.barPosition === "right" ? (50 + (view.barIsFullGlass ? 0 : view.barGap) + 12) : 18
    readonly property var railItems: Engine.buildDockRailItems(view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking)
    readonly property string effectiveCategory: {
        const list = view.railItems
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].id) === view.selectedCategory) return view.selectedCategory
        }
        return "all"
    }
    readonly property var displayItems: Engine.buildDockApps(view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking, view.effectiveCategory, view.searchQuery)
    readonly property var selectedItem: {
        const list = view.displayItems
        if (!list || list.length === 0) return null
        return list[Math.max(0, Math.min(list.length - 1, view.selectedIndex))]
    }
    readonly property int rowHeight: 54
    readonly property int baseTargetWidth: view.railExpanded ? 740 : 628
    readonly property int panelTargetWidth: Math.max(480, Math.min(view.baseTargetWidth, view.width - view.leftBarInset - view.rightBarInset - 12))
    readonly property int panelTargetHeight: Math.max(420, Math.min(view.height - view.topInset - view.bottomInset, 760))
    readonly property int targetPanelX: AetherBridge.isRtl
        ? Math.max(view.leftBarInset, view.width - view.rightBarInset - view.panelTargetWidth)
        : view.leftBarInset
    readonly property int slideDistance: AetherBridge.isRtl ? 36 : -36
    readonly property bool isSearching: view.searchQuery.trim().length > 0
    readonly property color hairlineHighlight: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, AetherBridge.themeMode === "light" ? 0.14 : 0.18)

    anchors.fill: parent

    onSearchQueryChanged: view.resetSelection()
    onEffectiveCategoryChanged: view.resetSelection()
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
    Shortcut { sequence: "Ctrl+Tab"; enabled: view.launcherVisible && view.visible; onActivated: dockRail.stepCategory(1) }
    Shortcut { sequence: "Ctrl+Shift+Tab"; enabled: view.launcherVisible && view.visible; onActivated: dockRail.stepCategory(-1) }
    Shortcut { sequence: "Alt+Down"; enabled: view.launcherVisible && view.visible; onActivated: dockRail.stepCategory(1) }
    Shortcut { sequence: "Alt+Up"; enabled: view.launcherVisible && view.visible; onActivated: dockRail.stepCategory(-1) }

    function resetSelection() {
        view.selectedIndex = 0
        if (view.displayItems && view.displayItems.length > 0) dockList.positionViewAtBeginning()
    }
    function releaseResources() {
        actionMenu.menuOpen = false
        actionMenu.targetEntry = null
    }
    function triggerClose() { view.releaseResources(); view.closeRequested() }
    function triggerLaunch(entry) { if (entry) view.launchRequested(entry) }
    function selectCategory(catId) {
        actionMenu.menuOpen = false
        view.categoryChangedByUser(String(catId))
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
        dockList.positionViewAtIndex(next, ListView.Contain)
    }
    function handleKeyNavigation(key) {
        const step = Math.max(1, Math.floor(dockList.height / view.rowHeight))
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
        actionMenu.x = Math.max(10, Math.min(dockPanel.width - actionMenu.implicitWidth - 10, xPos))
        actionMenu.y = Math.max(10, Math.min(dockPanel.height - actionMenu.implicitHeight - 10, yPos))
        actionMenu.menuOpen = true
    }

    LauncherBackdrop {
        anchors.fill: parent
        scrimOpacity: AetherBridge.themeMode === "light" ? 0.14 : 0.30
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
            anchors.fill: dockPanel; radius: Math.max(18, AetherBridge.geometryRounding + 2)
            blur: 28; spread: 2; color: AetherBridge.luminousHalo; opacity: view.entered ? 0.85 : 0.0
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
        }

        Item {
            id: dockPanel
            x: view.entered ? view.targetPanelX : (view.targetPanelX + view.slideDistance)
            y: view.topInset
            width: view.panelTargetWidth
            height: view.panelTargetHeight
            opacity: view.entered ? 1.0 : 0.0
            Behavior on x { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
            Behavior on width { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }

            Rectangle {
                anchors.fill: parent; radius: Math.max(18, AetherBridge.geometryRounding + 2)
                opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.72 : 0.48
                gradient: Gradient {
                    orientation: Gradient.Vertical
                    GradientStop { position: 0.0; color: AetherBridge.primary }
                    GradientStop { position: 0.55; color: AetherBridge.borderEndAccent }
                    GradientStop { position: 1.0; color: AetherBridge.isHybridPalette ? AetherBridge.tertiary : AetherBridge.primary }
                }
            }

            ClippingRectangle {
                anchors.fill: parent; anchors.margins: 1.5; radius: Math.max(16, AetherBridge.geometryRounding)
                color: "transparent"; contentUnderBorder: true

                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: AetherBridge.glassPopoverTop }
                        GradientStop { position: 1.0; color: AetherBridge.glassPopoverBottom }
                    }
                }
                Rectangle { anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.leftMargin: 18; anchors.rightMargin: 18; height: 1; color: view.hairlineHighlight }
                MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: function (mouse) { actionMenu.menuOpen = false; mouse.accepted = true } }

                RowLayout {
                    anchors.fill: parent; spacing: 0

                    LauncherDockRail {
                        id: dockRail
                        Layout.fillHeight: true
                        Layout.preferredWidth: dockRail.railWidth
                        items: view.railItems
                        selectedId: view.effectiveCategory
                        expanded: view.railExpanded
                        onCategorySelected: function (catId) { view.selectCategory(catId) }
                        onToggleExpandRequested: view.railExpanded = !view.railExpanded
                    }

                    Rectangle { Layout.fillHeight: true; Layout.preferredWidth: 1; color: view.hairlineHighlight }

                    ColumnLayout {
                        Layout.fillWidth: true; Layout.fillHeight: true
                        Layout.margins: 14; spacing: 10

                        RowLayout {
                            Layout.fillWidth: true; spacing: 10
                            Text {
                                text: AetherI18n.t(Engine.categoryTitleKey(view.effectiveCategory))
                                color: AetherBridge.onSurface; font.pixelSize: 16; font.bold: true
                            }
                            Rectangle {
                                implicitWidth: Math.max(26, countBadge.implicitWidth + 12); implicitHeight: 20; radius: 10
                                color: AetherBridge.primarySubtle; border.width: 1; border.color: AetherBridge.outline
                                Text { id: countBadge; anchors.centerIn: parent; text: String(view.displayItems.length); color: AetherBridge.safeAccent; font.pixelSize: 10; font.bold: true; font.features: ({ "tnum": 1 }) }
                            }
                            Item { Layout.fillWidth: true }
                        }

                        LauncherSearchBar {
                            id: searchBar; Layout.fillWidth: true; text: view.searchQuery
                            shortcutLabel: view.shortcutLabel; showShortcutChip: view.panelTargetWidth >= 600
                            clearOnEscape: false
                            onQueryEdited: function (newText) { view.queryChangedByUser(newText); view.resetSelection() }
                            onAccepted: { if (view.selectedItem) view.triggerLaunch(view.selectedItem.entry) }
                            onEscapePressed: view.handleEscape()
                            onNavigationKeyPressed: function (key) { view.handleKeyNavigation(key) }
                        }

                        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                        Item {
                            Layout.fillWidth: true; Layout.fillHeight: true

                            ColumnLayout {
                                visible: view.displayItems.length === 0; anchors.centerIn: parent; spacing: 8
                                Text { Layout.alignment: Qt.AlignHCenter; text: view.isSearching ? AetherI18n.t("launcher_empty") : AetherI18n.t("launcher_categories_empty"); color: AetherBridge.onSurface; font.pixelSize: 13; font.bold: true }
                                Text { visible: !view.isSearching; Layout.alignment: Qt.AlignHCenter; text: AetherI18n.t("launcher_categories_empty_hint"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 11; wrapMode: Text.Wrap; horizontalAlignment: Text.AlignHCenter }
                                AetherButton {
                                    visible: view.isSearching; Layout.alignment: Qt.AlignHCenter; implicitHeight: 30; variant: "secondary"; icon: "\uf00d"
                                    text: AetherI18n.t("launcher_clear_search")
                                    onClicked: { view.queryChangedByUser(""); searchBar.focusInput() }
                                }
                            }

                            ListView {
                                id: dockList; anchors.fill: parent; clip: true; reuseItems: true
                                boundsBehavior: Flickable.StopAtBounds; cacheBuffer: 220; model: view.displayItems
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
                                    width: dockList.width; height: view.rowHeight; radius: 10
                                    color: rowItem.isSelected ? AetherBridge.primarySubtle : (rowMouse.containsMouse ? AetherBridge.glassSurfaceTop : "transparent")
                                    border.width: rowItem.isSelected ? 1 : 0; border.color: AetherBridge.primary

                                    MouseArea {
                                        id: rowMouse; anchors.fill: parent; hoverEnabled: true
                                        acceptedButtons: Qt.LeftButton | Qt.RightButton; cursorShape: Qt.PointingHandCursor
                                        onEntered: view.selectedIndex = rowItem.index
                                        onClicked: function (mouse) {
                                            view.selectedIndex = rowItem.index
                                            if (mouse.button === Qt.RightButton) {
                                                const pt = rowMouse.mapToItem(dockPanel, mouse.x, mouse.y)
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

                        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                        LauncherDetailPane {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 74
                            compactLayout: true
                            entry: view.selectedItem ? view.selectedItem.entry : null
                            isFavorite: Boolean(view.selectedItem && view.selectedItem.isFavorite)
                            launchCount: view.selectedItem ? Number(view.selectedItem.launchCount || 0) : 0
                            lastLaunchedUnix: view.selectedItem ? Number(view.selectedItem.lastLaunchedUnix || 0) : 0
                            categories: view.selectedItem ? view.selectedItem.categories : []
                            onLaunchRequested: function (entry) { view.triggerLaunch(entry) }
                            onToggleFavoriteRequested: function (desktopId) { AetherBridge.requestToggleFavoriteApp(desktopId) }
                        }

                        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                        RowLayout {
                            Layout.fillWidth: true; spacing: 12
                            Text { text: "↵ " + AetherI18n.t("launcher_hint_open"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                            Text { text: "Ctrl+Tab " + AetherI18n.t("launcher_hint_switch_category"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                            Text { text: "Ctrl+D " + AetherI18n.t("launcher_hint_favorite"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                            Item { Layout.fillWidth: true }
                            Text { text: "Esc " + AetherI18n.t("launcher_hint_close"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        }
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
