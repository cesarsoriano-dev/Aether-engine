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
    property int selectedCategoryIndex: 0
    property int selectedAppIndex: 0
    property int lastEnteredCategoryIndex: 0
    property bool entered: false
    property real contentSlideX: 0
    property real contentOpacity: 1
    property Item blurTarget: panelCard

    signal queryChangedByUser(string query)
    signal categoryChangedByUser(string categoryId)
    signal sortOrderChangedByUser(string order)
    signal launchRequested(var entry)
    signal closeRequested()

    readonly property bool isSearching: view.searchQuery.trim().length > 0
    readonly property bool inDrilldown: view.selectedCategory !== "all" || view.isSearching
    readonly property var overview: Engine.buildCategoryOverview(view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking)
    readonly property var categoryBlocks: view.overview.categories || []
    readonly property var quickAccessItems: view.overview.quickAccess || []
    readonly property var drilldownApps: view.inDrilldown
        ? Engine.buildCategoryDrilldownApps(view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking, view.selectedCategory, view.searchQuery)
        : []
    readonly property var selectedAppEntry: {
        const list = view.drilldownApps
        if (!list || list.length === 0) return null
        return list[Math.max(0, Math.min(list.length - 1, view.selectedAppIndex))]
    }
    readonly property int panelTargetWidth: Math.max(600, Math.min(view.width - 72, 1020))
    readonly property int panelTargetHeight: Math.max(440, Math.min(view.height - 96, 640))
    readonly property int panelTopY: Math.max(52, Math.min(Math.max(52, view.height - view.panelTargetHeight - 24), Math.round((view.height - view.panelTargetHeight) * 0.5)))
    readonly property int catColumns: view.panelTargetWidth >= 820 ? 3 : 2
    readonly property int appColumns: view.panelTargetWidth >= 880 ? 5 : 4
    readonly property color hairlineHighlight: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, AetherBridge.themeMode === "light" ? 0.14 : 0.18)

    anchors.fill: parent

    onSearchQueryChanged: view.selectedAppIndex = 0
    onCategoryBlocksChanged: {
        if (view.selectedCategoryIndex >= view.categoryBlocks.length) {
            view.selectedCategoryIndex = Math.max(0, view.categoryBlocks.length - 1)
        }
    }
    onDrilldownAppsChanged: {
        if (view.selectedAppIndex >= view.drilldownApps.length) {
            view.selectedAppIndex = Math.max(0, view.drilldownApps.length - 1)
        }
    }
    Component.onCompleted: {
        view.entered = true
        backdrop.forceActiveFocus()
    }
    Component.onDestruction: view.releaseResources()

    Shortcut { sequence: "Ctrl+D"; enabled: view.launcherVisible && view.visible && view.inDrilldown; onActivated: view.toggleSelectedFavorite() }
    Shortcut { sequence: "Ctrl+F"; enabled: view.launcherVisible && view.visible; onActivated: searchBar.focusInput() }

    NumberAnimation { id: slideAnim; target: view; property: "contentSlideX"; to: 0; duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
    NumberAnimation { id: fadeAnim; target: view; property: "contentOpacity"; to: 1; duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }

    function runLateralTransition(forward) {
        if (AetherBridge.effectiveMotionMs <= 0) {
            view.contentSlideX = 0; view.contentOpacity = 1
            return
        }
        const dir = AetherBridge.isRtl ? -1 : 1
        slideAnim.stop(); fadeAnim.stop()
        view.contentSlideX = (forward ? 28 : -28) * dir
        view.contentOpacity = 0.0
        slideAnim.start(); fadeAnim.start()
    }
    function releaseResources() {
        slideAnim.stop(); fadeAnim.stop()
        actionMenu.menuOpen = false; actionMenu.targetEntry = null
    }
    function triggerClose() { view.releaseResources(); view.closeRequested() }
    function triggerLaunch(entry) { if (entry) view.launchRequested(entry) }
    function enterCategory(catId, fromIndex) {
        actionMenu.menuOpen = false
        if (fromIndex >= 0) view.lastEnteredCategoryIndex = fromIndex
        view.selectedAppIndex = 0
        view.categoryChangedByUser(String(catId))
        view.runLateralTransition(true)
        backdrop.forceActiveFocus()
    }
    function goHome() {
        actionMenu.menuOpen = false
        const hadDrill = view.selectedCategory !== "all" || view.isSearching
        if (view.isSearching) view.queryChangedByUser("")
        if (view.selectedCategory !== "all") view.categoryChangedByUser("all")
        view.selectedCategoryIndex = Math.max(0, Math.min(Math.max(0, view.categoryBlocks.length - 1), view.lastEnteredCategoryIndex))
        if (hadDrill) view.runLateralTransition(false)
        backdrop.forceActiveFocus()
    }
    function toggleSelectedFavorite() {
        if (view.selectedAppEntry && view.selectedAppEntry.id) {
            AetherBridge.requestToggleFavoriteApp(String(view.selectedAppEntry.id))
        }
    }
    function moveCategorySelection(delta) {
        const total = view.categoryBlocks.length
        if (total === 0) return
        const next = Math.max(0, Math.min(total - 1, view.selectedCategoryIndex + delta))
        view.selectedCategoryIndex = next
        catGrid.positionViewAtIndex(next, GridView.Contain)
    }
    function moveAppSelection(delta) {
        const total = view.drilldownApps.length
        if (total === 0) return
        const next = Math.max(0, Math.min(total - 1, view.selectedAppIndex + delta))
        view.selectedAppIndex = next
        appGrid.positionViewAtIndex(next, GridView.Contain)
    }
    function handleNavigation(key) {
        const rtlSwap = AetherBridge.isRtl ? -1 : 1
        if (view.inDrilldown) {
            if (key === Qt.Key_Right) view.moveAppSelection(1 * rtlSwap)
            else if (key === Qt.Key_Left) view.moveAppSelection(-1 * rtlSwap)
            else if (key === Qt.Key_Down) view.moveAppSelection(view.appColumns)
            else if (key === Qt.Key_Up) view.moveAppSelection(-view.appColumns)
        } else {
            if (key === Qt.Key_Right) view.moveCategorySelection(1 * rtlSwap)
            else if (key === Qt.Key_Left) view.moveCategorySelection(-1 * rtlSwap)
            else if (key === Qt.Key_Down) view.moveCategorySelection(view.catColumns)
            else if (key === Qt.Key_Up) view.moveCategorySelection(-view.catColumns)
        }
    }
    function handleEscape() {
        if (actionMenu.menuOpen) { actionMenu.menuOpen = false; return }
        if (view.inDrilldown) { view.goHome(); return }
        if (searchBar.inputActiveFocus) { searchBar.blurInput(); backdrop.forceActiveFocus(); return }
        view.triggerClose()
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
        id: backdrop; anchors.fill: parent; focus: true
        onDismissed: view.handleEscape()
        Keys.onEscapePressed: view.handleEscape()
        Keys.onPressed: function (event) {
            if (event.key === Qt.Key_Escape) { view.handleEscape(); event.accepted = true }
            else if (event.key === Qt.Key_Slash && !searchBar.inputActiveFocus) { searchBar.focusInput(); event.accepted = true }
            else if (event.key === Qt.Key_Backspace && view.inDrilldown && !searchBar.inputActiveFocus) { view.goHome(); event.accepted = true }
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || (event.key === Qt.Key_Space && !view.inDrilldown)) {
                if (view.inDrilldown) view.triggerLaunch(view.selectedAppEntry)
                else if (view.categoryBlocks.length > 0) view.enterCategory(view.categoryBlocks[view.selectedCategoryIndex].id, view.selectedCategoryIndex)
                event.accepted = true
            } else if (event.key === Qt.Key_Left || event.key === Qt.Key_Right || event.key === Qt.Key_Up || event.key === Qt.Key_Down) {
                view.handleNavigation(event.key); event.accepted = true
            }
        }

        RectangularShadow {
            anchors.fill: panelCard; radius: Math.max(18, AetherBridge.geometryRounding + 2)
            blur: 30; spread: 2; color: AetherBridge.luminousHalo; opacity: view.entered ? 0.88 : 0.0
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
        }

        Item {
            id: panelCard; anchors.horizontalCenter: parent.horizontalCenter; y: view.panelTopY
            width: view.panelTargetWidth; height: view.panelTargetHeight; opacity: view.entered ? 1.0 : 0.0
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }

            Rectangle {
                anchors.fill: parent; radius: Math.max(18, AetherBridge.geometryRounding + 2)
                opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.72 : 0.48
                gradient: Gradient {
                    orientation: Gradient.Horizontal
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
                Rectangle { anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.leftMargin: 20; anchors.rightMargin: 20; height: 1; color: view.hairlineHighlight }
                MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: function (mouse) { actionMenu.menuOpen = false; mouse.accepted = true } }

                ColumnLayout {
                    anchors.fill: parent; anchors.margins: 18; spacing: 12

                    RowLayout {
                        Layout.fillWidth: true; spacing: 8

                        AetherButton {
                            visible: view.inDrilldown
                            implicitHeight: 30; horizontalPadding: 10; fontSize: 11; variant: "secondary"
                            icon: AetherBridge.isRtl ? "\uf061" : "\uf060"
                            text: AetherI18n.t("launcher_categories_back")
                            onClicked: view.goHome()
                        }

                        Text {
                            text: AetherI18n.t("launcher_categories_home")
                            color: view.inDrilldown ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                            font.pixelSize: 15; font.bold: !view.inDrilldown
                            MouseArea { anchors.fill: parent; enabled: view.inDrilldown; cursorShape: Qt.PointingHandCursor; onClicked: view.goHome() }
                        }
                        Text { visible: view.selectedCategory !== "all"; text: "/"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 14 }
                        Text {
                            visible: view.selectedCategory !== "all"
                            text: AetherI18n.t(Engine.categoryTitleKey(view.selectedCategory))
                            color: AetherBridge.onSurface; font.pixelSize: 15; font.bold: true
                        }
                        Item { Layout.fillWidth: true }
                        Repeater {
                            model: view.quickAccessItems
                            LauncherCategoryChip {
                                id: qaChip; required property var modelData; required property int index
                                readonly property string qaId: String(qaChip.modelData.id)
                                implicitHeight: 30; implicitWidth: Math.max(96, qaProbe.implicitWidth + 78); showIndicator: false
                                opacity: qaChip.modelData.disabled && view.selectedCategory !== qaId ? 0.58 : 1.0
                                icon: String(qaChip.modelData.iconName)
                                label: AetherI18n.t(String(qaChip.modelData.titleKey))
                                count: Number(qaChip.modelData.count || 0)
                                selected: view.selectedCategory === qaId
                                accentColor: AetherBridge.accentAt(qaChip.index)
                                accentNextColor: AetherBridge.accentAt(qaChip.index + 1)
                                onActivated: view.enterCategory(qaId, -1)
                                Text { id: qaProbe; visible: false; text: AetherI18n.t(String(qaChip.modelData.titleKey)); font.pixelSize: 12; font.bold: true }
                            }
                        }
                    }

                    LauncherSearchBar {
                        id: searchBar; Layout.fillWidth: true; text: view.searchQuery
                        shortcutLabel: view.shortcutLabel; clearOnEscape: false
                        onQueryEdited: function (newText) { view.queryChangedByUser(newText); view.selectedAppIndex = 0 }
                        onAccepted: { if (view.inDrilldown) view.triggerLaunch(view.selectedAppEntry) }
                        onEscapePressed: view.handleEscape()
                        onNavigationKeyPressed: function (key) { view.handleNavigation(key) }
                    }

                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                    Item {
                        Layout.fillWidth: true; Layout.fillHeight: true; clip: true

                        Item {
                            anchors.fill: parent; opacity: view.contentOpacity
                            transform: Translate { x: view.contentSlideX }

                            GridView {
                                id: catGrid; visible: !view.inDrilldown; anchors.fill: parent; clip: true
                                boundsBehavior: Flickable.StopAtBounds
                                cellWidth: Math.floor(width / view.catColumns)
                                cellHeight: Math.max(122, Math.min(156, Math.floor(height / Math.max(1, Math.ceil(Math.max(1, view.categoryBlocks.length) / view.catColumns)))))
                                model: view.categoryBlocks
                                Controls.ScrollBar.vertical: Controls.ScrollBar {
                                    id: catScroll; policy: Controls.ScrollBar.AsNeeded; width: 4
                                    contentItem: Rectangle { implicitWidth: 4; radius: 2; color: AetherBridge.primary; opacity: catScroll.active ? 0.85 : 0.30 }
                                    background: Rectangle { color: "transparent" }
                                }
                                delegate: Item {
                                    id: catDelegate; required property var modelData; required property int index
                                    width: catGrid.cellWidth; height: catGrid.cellHeight
                                    LauncherCategoryCard {
                                        anchors.fill: parent; anchors.margins: 6
                                        iconName: String(catDelegate.modelData.iconName)
                                        title: AetherI18n.t(String(catDelegate.modelData.titleKey))
                                        count: Number(catDelegate.modelData.count || 0)
                                        countLabel: AetherI18n.t("launcher_categories_apps_count").replace("{count}", String(Number(catDelegate.modelData.count || 0)))
                                        selected: catDelegate.index === view.selectedCategoryIndex
                                        disabled: Boolean(catDelegate.modelData.disabled)
                                        accentColor: AetherBridge.accentAt(catDelegate.index)
                                        accentNextColor: AetherBridge.accentAt(catDelegate.index + 1)
                                        onHovered: view.selectedCategoryIndex = catDelegate.index
                                        onActivated: view.enterCategory(String(catDelegate.modelData.id), catDelegate.index)
                                    }
                                }
                            }

                            ColumnLayout {
                                visible: view.inDrilldown && view.drilldownApps.length === 0
                                anchors.centerIn: parent; spacing: 8
                                Text { Layout.alignment: Qt.AlignHCenter; text: view.isSearching ? AetherI18n.t("launcher_empty") : AetherI18n.t("launcher_categories_empty"); color: AetherBridge.onSurface; font.pixelSize: 14; font.bold: true }
                                Text { visible: !view.isSearching; Layout.alignment: Qt.AlignHCenter; text: AetherI18n.t("launcher_categories_empty_hint"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 12 }
                                AetherButton {
                                    visible: view.isSearching; Layout.alignment: Qt.AlignHCenter; implicitHeight: 32; variant: "secondary"; icon: "\uf00d"
                                    text: AetherI18n.t("launcher_clear_search")
                                    onClicked: { view.queryChangedByUser(""); backdrop.forceActiveFocus() }
                                }
                            }

                            GridView {
                                id: appGrid; visible: view.inDrilldown && view.drilldownApps.length > 0; anchors.fill: parent; clip: true
                                boundsBehavior: Flickable.StopAtBounds
                                cellWidth: Math.max(96, Math.floor(width / view.appColumns)); cellHeight: 112
                                model: view.drilldownApps
                                Controls.ScrollBar.vertical: Controls.ScrollBar {
                                    id: appScroll; policy: Controls.ScrollBar.AsNeeded; width: 4
                                    contentItem: Rectangle { implicitWidth: 4; radius: 2; color: AetherBridge.primary; opacity: appScroll.active ? 0.85 : 0.30 }
                                    background: Rectangle { color: "transparent" }
                                }
                                delegate: Item {
                                    id: appTile; required property var modelData; required property int index
                                    readonly property bool isSelected: appTile.index === view.selectedAppIndex
                                    readonly property bool isFav: AetherBridge.isFavoriteApp(appTile.modelData ? appTile.modelData.id : "")
                                    width: appGrid.cellWidth; height: appGrid.cellHeight
                                    Rectangle {
                                        anchors.fill: parent; anchors.margins: 4; radius: 14
                                        color: appTile.isSelected ? AetherBridge.primarySubtle : (appMouse.containsMouse ? AetherBridge.glassSurfaceTop : "transparent")
                                        border.width: appTile.isSelected ? 1.5 : (appMouse.containsMouse ? 1 : 0)
                                        border.color: appTile.isSelected ? AetherBridge.primary : AetherBridge.outline
                                        Text { visible: appTile.isFav; anchors.top: parent.top; anchors.right: parent.right; anchors.topMargin: 7; anchors.rightMargin: 8; text: "\uf005"; color: AetherBridge.safeAccent; font.pixelSize: 9 }
                                        ColumnLayout {
                                            anchors.fill: parent; anchors.margins: 8; spacing: 6
                                            LauncherAppIcon { Layout.alignment: Qt.AlignHCenter; entry: appTile.modelData; iconSize: 44; containerRadius: 12 }
                                            Text { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: appTile.modelData && appTile.modelData.name ? String(appTile.modelData.name) : ""; color: AetherBridge.onSurface; font.pixelSize: 11; font.bold: appTile.isSelected; elide: Text.ElideRight; maximumLineCount: 2; wrapMode: Text.Wrap }
                                        }
                                        MouseArea {
                                            id: appMouse; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; cursorShape: Qt.PointingHandCursor
                                            onEntered: view.selectedAppIndex = appTile.index
                                            onClicked: function (mouse) {
                                                view.selectedAppIndex = appTile.index
                                                if (mouse.button === Qt.RightButton) {
                                                    const pt = appMouse.mapToItem(panelCard, mouse.x, mouse.y)
                                                    view.openContextMenu(appTile.modelData, pt.x, pt.y)
                                                    return
                                                }
                                                view.triggerLaunch(appTile.modelData)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                    RowLayout {
                        Layout.fillWidth: true; spacing: 14
                        Text { text: "↵ " + AetherI18n.t("launcher_hint_open"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { text: "←↑↓→ " + AetherI18n.t("launcher_hint_nav"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { visible: !view.inDrilldown; text: "/ " + AetherI18n.t("launcher_hint_search"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { visible: view.inDrilldown; text: "⌫ " + AetherI18n.t("launcher_hint_back"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { visible: view.inDrilldown; text: "Ctrl+D " + AetherI18n.t("launcher_hint_favorite"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Item { Layout.fillWidth: true }
                        Text { text: "Esc " + AetherI18n.t(view.inDrilldown ? "launcher_hint_back" : "launcher_hint_close"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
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
