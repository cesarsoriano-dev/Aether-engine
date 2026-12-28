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
    property bool editMode: false
    property var workingConfig: Engine.normalizeModularConfig(AetherBridge.launcherModularConfig)
    property var focusedEntry: null
    property bool entered: false
    property Item blurTarget: panelCard

    signal queryChangedByUser(string query)
    signal categoryChangedByUser(string categoryId)
    signal sortOrderChangedByUser(string order)
    signal launchRequested(var entry)
    signal closeRequested()

    readonly property int barGap: Math.max(6, AetherBridge.geometryGapsOut)
    readonly property bool barIsFullGlass: AetherBridge.barStyle === "full_glass"
    readonly property int topInset: AetherBridge.barPosition === "top" ? (40 + (view.barIsFullGlass ? 0 : view.barGap) + 14) : 20
    readonly property int leftBarInset: AetherBridge.barPosition === "left" ? (50 + (view.barIsFullGlass ? 0 : view.barGap) + 14) : 20
    readonly property int rightBarInset: AetherBridge.barPosition === "right" ? (50 + (view.barIsFullGlass ? 0 : view.barGap) + 14) : 20
    readonly property int panelTargetWidth: Math.max(520, Math.min(view.width - view.leftBarInset - view.rightBarInset - 16, 1120))
    readonly property int panelTargetHeight: Math.max(440, Math.min(view.height - view.topInset - 20, 740))
    readonly property int panelTopY: Math.max(view.topInset, Math.round(view.topInset + (view.height - view.topInset - 20 - view.panelTargetHeight) * 0.5))
    readonly property bool wideLayout: view.panelTargetWidth >= 860
    readonly property bool isSearching: view.searchQuery.trim().length > 0
    readonly property bool hasCategoryFilter: view.selectedCategory !== "all"
    readonly property var normalizedBlocks: Engine.normalizeModularConfig(view.workingConfig).blocks
    readonly property int visibleBlockCount: {
        let count = 0
        for (let i = 0; i < view.normalizedBlocks.length; i++) {
            if (view.normalizedBlocks[i].visible) count += 1
        }
        return count
    }
    readonly property var categoryFilterApps: view.hasCategoryFilter
        ? Engine.buildCategoryDrilldownApps(view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking, view.selectedCategory, view.searchQuery)
        : []
    readonly property var blockDataById: {
        const map = ({})
        for (let i = 0; i < view.normalizedBlocks.length; i++) {
            const blk = view.normalizedBlocks[i]
            if (!blk.visible && !view.editMode) continue
            map[blk.id] = Engine.buildModularBlockData(view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking, blk.id, view.searchQuery)
        }
        return map
    }
    readonly property bool allBlocksEmptyOnSearch: {
        if (!view.isSearching || view.editMode || view.hasCategoryFilter) return false
        for (let i = 0; i < view.normalizedBlocks.length; i++) {
            const blk = view.normalizedBlocks[i]
            if (!blk.visible) continue
            const data = view.blockDataById[blk.id]
            if (data && data.items && data.items.length > 0) return false
        }
        return true
    }
    readonly property color hairlineHighlight: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, AetherBridge.themeMode === "light" ? 0.14 : 0.18)

    anchors.fill: parent

    Component.onCompleted: {
        view.syncWorkingFromBridge()
        view.entered = true
        searchBar.focusInput()
    }
    Component.onDestruction: view.releaseResources()

    Connections {
        target: AetherBridge
        function onLauncherModularConfigChanged() {
            if (!view.editMode) view.syncWorkingFromBridge()
        }
    }

    Shortcut { sequence: "Ctrl+D"; enabled: view.launcherVisible && view.visible; onActivated: view.toggleFocusedFavorite() }

    function syncWorkingFromBridge() {
        view.workingConfig = Engine.normalizeModularConfig(AetherBridge.launcherModularConfig)
    }
    function releaseResources() { actionMenu.menuOpen = false; actionMenu.targetEntry = null }
    function triggerClose() { view.releaseResources(); view.closeRequested() }
    function triggerLaunch(entry) { if (entry && !view.editMode) view.launchRequested(entry) }
    function enterEditMode() { view.syncWorkingFromBridge(); view.editMode = true }
    function cancelEditMode() { view.syncWorkingFromBridge(); view.editMode = false; searchBar.focusInput() }
    function saveAndExitEditMode() {
        const clean = Engine.normalizeModularConfig(view.workingConfig)
        AetherBridge.setLauncherModularConfig(clean)
        view.workingConfig = clean
        view.editMode = false
        searchBar.focusInput()
    }
    function resetLayout() {
        AetherBridge.resetLauncherModularConfig()
        view.syncWorkingFromBridge()
    }
    function toggleFocusedFavorite() {
        if (view.focusedEntry && view.focusedEntry.id) {
            AetherBridge.requestToggleFavoriteApp(String(view.focusedEntry.id))
        }
    }
    function handleEscape() {
        if (actionMenu.menuOpen) { actionMenu.menuOpen = false; return }
        if (view.editMode) { view.cancelEditMode(); return }
        if (view.hasCategoryFilter) { view.categoryChangedByUser("all"); return }
        view.triggerClose()
    }
    function openContextMenu(entry, sceneX, sceneY) {
        if (!entry) return
        const pt = panelCard.mapFromItem(null, sceneX, sceneY)
        actionMenu.targetEntry = entry
        actionMenu.isFavorite = AetherBridge.isFavoriteApp(entry.id ? String(entry.id) : "")
        actionMenu.x = Math.max(12, Math.min(panelCard.width - actionMenu.implicitWidth - 12, pt.x))
        actionMenu.y = Math.max(12, Math.min(panelCard.height - actionMenu.implicitHeight - 12, pt.y))
        actionMenu.menuOpen = true
    }

    LauncherBackdrop {
        anchors.fill: parent; focus: true
        onDismissed: view.handleEscape()
        Keys.onEscapePressed: view.handleEscape()

        RectangularShadow {
            anchors.fill: panelCard; radius: Math.max(18, AetherBridge.geometryRounding + 2)
            blur: 30; spread: 2; color: AetherBridge.luminousHalo; opacity: view.entered ? 0.88 : 0.0
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
        }

        Item {
            id: panelCard; anchors.horizontalCenter: parent.horizontalCenter; y: view.panelTopY
            width: view.panelTargetWidth; height: view.panelTargetHeight
            opacity: view.entered ? 1.0 : 0.0; scale: view.entered ? 1.0 : 0.98
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
            Behavior on scale { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }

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
                    anchors.fill: parent; anchors.margins: 16; spacing: 10

                    RowLayout {
                        Layout.fillWidth: true; spacing: 8
                        Text { text: AetherI18n.t("launcher_title"); color: AetherBridge.onSurface; font.pixelSize: 16; font.bold: true }
                        Rectangle {
                            visible: view.hasCategoryFilter
                            implicitWidth: catFilterRow.implicitWidth + 16; implicitHeight: 24; radius: 12
                            color: AetherBridge.primarySubtle; border.width: 1; border.color: AetherBridge.primary
                            RowLayout {
                                id: catFilterRow; anchors.centerIn: parent; spacing: 6
                                Text { text: AetherI18n.t(Engine.categoryTitleKey(view.selectedCategory)); color: AetherBridge.onSurface; font.pixelSize: 11; font.bold: true }
                                Text { text: "\uf00d"; color: AetherBridge.safeAccent; font.pixelSize: 10 }
                            }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: view.categoryChangedByUser("all") }
                        }
                        Item { Layout.fillWidth: true }
                        AetherButton {
                            visible: view.editMode; implicitHeight: 30; horizontalPadding: 10; fontSize: 11; variant: "ghost"; icon: "\uf0e2"
                            text: AetherI18n.t("launcher_modular_reset")
                            onClicked: view.resetLayout()
                        }
                        AetherButton {
                            visible: !view.editMode; implicitHeight: 30; horizontalPadding: 12; fontSize: 11; variant: "secondary"; icon: "\uf044"
                            text: AetherI18n.t("launcher_modular_edit")
                            onClicked: view.enterEditMode()
                        }
                        AetherButton {
                            visible: view.editMode; implicitHeight: 30; horizontalPadding: 14; fontSize: 11; variant: "primary"; icon: "\uf00c"
                            text: AetherI18n.t("launcher_modular_done")
                            onClicked: view.saveAndExitEditMode()
                        }
                    }

                    LauncherSearchBar {
                        id: searchBar; Layout.fillWidth: true; text: view.searchQuery
                        shortcutLabel: view.shortcutLabel; clearOnEscape: false
                        onQueryEdited: function (newText) { view.queryChangedByUser(newText) }
                        onAccepted: { if (view.focusedEntry) view.triggerLaunch(view.focusedEntry) }
                        onEscapePressed: view.handleEscape()
                    }

                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                    Item {
                        Layout.fillWidth: true; Layout.fillHeight: true

                        ColumnLayout {
                            visible: view.allBlocksEmptyOnSearch || (view.hasCategoryFilter && view.categoryFilterApps.length === 0)
                            anchors.centerIn: parent; spacing: 10
                            Text { Layout.alignment: Qt.AlignHCenter; text: AetherI18n.t("launcher_empty"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 13 }
                            AetherButton {
                                Layout.alignment: Qt.AlignHCenter; implicitHeight: 32; variant: "secondary"; icon: "\uf00d"
                                text: AetherI18n.t("launcher_clear_search")
                                onClicked: { view.queryChangedByUser(""); view.categoryChangedByUser("all"); searchBar.focusInput() }
                            }
                        }

                        Flickable {
                            id: boardScroll; anchors.fill: parent
                            visible: !view.allBlocksEmptyOnSearch && !(view.hasCategoryFilter && view.categoryFilterApps.length === 0)
                            contentWidth: width
                            contentHeight: view.hasCategoryFilter ? catResultsFlow.implicitHeight : blocksFlow.implicitHeight
                            clip: true; boundsBehavior: Flickable.StopAtBounds
                            Controls.ScrollBar.vertical: Controls.ScrollBar {
                                id: vScroll; policy: Controls.ScrollBar.AsNeeded; width: 4
                                contentItem: Rectangle { implicitWidth: 4; radius: 2; color: AetherBridge.primary; opacity: vScroll.active ? 0.85 : 0.30 }
                                background: Rectangle { color: "transparent" }
                            }

                            GridLayout {
                                id: catResultsFlow
                                visible: view.hasCategoryFilter
                                width: boardScroll.width
                                columns: view.wideLayout ? 4 : 2
                                columnSpacing: 8; rowSpacing: 8
                                Repeater {
                                    model: view.categoryFilterApps
                                    Rectangle {
                                        id: catAppTile; required property var modelData
                                        Layout.fillWidth: true; implicitHeight: 54; radius: 11
                                        color: cMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                                        border.width: 1; border.color: cMouse.containsMouse ? AetherBridge.primary : AetherBridge.outline
                                        RowLayout {
                                            anchors.fill: parent; anchors.margins: 10; spacing: 8
                                            LauncherAppIcon { entry: catAppTile.modelData; iconSize: 32; containerRadius: 8 }
                                            Text { Layout.fillWidth: true; text: catAppTile.modelData && catAppTile.modelData.name ? String(catAppTile.modelData.name) : ""; color: AetherBridge.onSurface; font.pixelSize: 12; font.bold: true; elide: Text.ElideRight }
                                        }
                                        MouseArea {
                                            id: cMouse; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; cursorShape: Qt.PointingHandCursor
                                            onEntered: view.focusedEntry = catAppTile.modelData
                                            onClicked: function (mouse) {
                                                if (mouse.button === Qt.RightButton) {
                                                    const pt = cMouse.mapToItem(null, mouse.x, mouse.y)
                                                    view.openContextMenu(catAppTile.modelData, pt.x, pt.y)
                                                    return
                                                }
                                                view.triggerLaunch(catAppTile.modelData)
                                            }
                                        }
                                    }
                                }
                            }

                            Flow {
                                id: blocksFlow
                                visible: !view.hasCategoryFilter
                                width: boardScroll.width
                                spacing: 12
                                Repeater {
                                    model: view.normalizedBlocks
                                    ModularBlockFrame {
                                        id: blkFrame; required property var modelData; required property int index
                                        readonly property bool isFullRow: !view.wideLayout || String(blkFrame.modelData.size) === "grid_2_col"
                                        readonly property bool showThis: Boolean(blkFrame.modelData.visible) || view.editMode
                                        visible: blkFrame.showThis
                                        width: blkFrame.isFullRow ? boardScroll.width : Math.max(240, Math.floor((boardScroll.width - 12) * 0.5))
                                        blockId: String(blkFrame.modelData.id)
                                        blockSize: String(blkFrame.modelData.size)
                                        blockVisible: Boolean(blkFrame.modelData.visible)
                                        editMode: view.editMode
                                        isOnlyVisible: view.visibleBlockCount <= 1
                                        blockIndex: blkFrame.index
                                        totalBlocks: view.normalizedBlocks.length
                                        selectedAppId: view.focusedEntry && view.focusedEntry.id ? String(view.focusedEntry.id) : ""
                                        blockData: view.blockDataById[blkFrame.blockId] || ({ kind: "apps", items: [] })
                                        onLaunchRequested: function (entry) { view.triggerLaunch(entry) }
                                        onCategoryClicked: function (catId) { if (!view.editMode) view.categoryChangedByUser(catId) }
                                        onAppFocused: function (entry) { view.focusedEntry = entry }
                                        onToggleFavoriteRequested: function (desktopId) { AetherBridge.requestToggleFavoriteApp(desktopId) }
                                        onContextMenuRequested: function (entry, sx, sy) { view.openContextMenu(entry, sx, sy) }
                                        onMoveRequested: function (delta) { view.workingConfig = Engine.moveModularBlock(view.workingConfig, blkFrame.blockId, blkFrame.index + delta) }
                                        onDragDropRequested: function (delta) { view.workingConfig = Engine.moveModularBlock(view.workingConfig, blkFrame.blockId, blkFrame.index + delta) }
                                        onSizeSelected: function (size) { view.workingConfig = Engine.setModularBlockSize(view.workingConfig, blkFrame.blockId, size) }
                                        onVisibilityToggled: view.workingConfig = Engine.toggleModularBlockVisibility(view.workingConfig, blkFrame.blockId)
                                    }
                                }
                            }
                        }
                    }

                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                    RowLayout {
                        Layout.fillWidth: true; spacing: 14
                        Text { text: "↵ " + AetherI18n.t("launcher_hint_open"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { text: "Ctrl+D " + AetherI18n.t("launcher_hint_favorite"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Item { Layout.fillWidth: true }
                        Text { text: "Esc " + AetherI18n.t(view.editMode ? "launcher_modular_done" : "launcher_hint_close"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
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
