pragma ComponentBehavior: Bound

import QtQuick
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
    property Item blurTarget: compactCard

    signal queryChangedByUser(string query)
    signal categoryChangedByUser(string categoryId)
    signal sortOrderChangedByUser(string order)
    signal launchRequested(var entry)
    signal expandFullViewRequested()
    signal closeRequested()

    readonly property int panelTargetWidth: Math.max(360, Math.min(560, view.width - 32))
    readonly property int gridColumns: view.panelTargetWidth >= 460 ? 4 : 3
    readonly property int maxRows: view.height < 640 ? 2 : (view.gridColumns === 4 ? 2 : 3)
    readonly property int maxVisibleApps: view.gridColumns * view.maxRows
    readonly property var compactResult: Engine.buildCompactApps(
        view.desktopEntries,
        AetherBridge.favoriteApps,
        AetherBridge.launcherUsageRanking,
        view.searchQuery,
        view.maxVisibleApps
    )
    readonly property var displayApps: view.compactResult.items || []
    readonly property int totalMatches: Number(view.compactResult.totalMatches || 0)
    readonly property bool hasMoreMatches: Boolean(view.compactResult.hasMore)
    readonly property var selectedEntry: {
        const list = view.displayApps
        if (!list || list.length === 0) return null
        return list[Math.max(0, Math.min(list.length - 1, view.selectedIndex))]
    }
    readonly property int rowCount: Math.max(1, Math.ceil(Math.max(1, view.displayApps.length) / view.gridColumns))
    readonly property int gridHeight: Math.min(view.maxRows, view.rowCount) * 86
    readonly property int panelTargetHeight: Math.min(view.height - 48, 32 + 38 + 12 + view.gridHeight + 12 + 1 + 8 + 30)
    readonly property int panelTopY: Math.max(20, Math.min(Math.max(20, view.height - view.panelTargetHeight - 20), Math.round(view.height * 0.45 - view.panelTargetHeight * 0.5)))
    readonly property color hairlineHighlight: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, AetherBridge.themeMode === "light" ? 0.14 : 0.18)
    readonly property int extraCount: Math.max(0, view.totalMatches - view.displayApps.length)

    anchors.fill: parent

    onSearchQueryChanged: view.selectedIndex = 0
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
    Shortcut {
        sequence: "Ctrl+Return"
        enabled: view.launcherVisible && view.visible
        onActivated: view.triggerExpand()
    }
    Shortcut {
        sequence: "Ctrl+Enter"
        enabled: view.launcherVisible && view.visible
        onActivated: view.triggerExpand()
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
    function triggerExpand() {
        view.releaseResources()
        view.expandFullViewRequested()
    }
    function toggleSelectedFavorite() {
        if (view.selectedEntry && view.selectedEntry.id) {
            AetherBridge.requestToggleFavoriteApp(String(view.selectedEntry.id))
        }
    }
    function moveSelection(delta) {
        const total = view.displayApps.length
        if (total === 0) return
        view.selectedIndex = Math.max(0, Math.min(total - 1, view.selectedIndex + delta))
    }
    function handleKeyNavigation(key) {
        if (key === Qt.Key_Right) view.moveSelection(1)
        else if (key === Qt.Key_Left) view.moveSelection(-1)
        else if (key === Qt.Key_Down) view.moveSelection(view.gridColumns)
        else if (key === Qt.Key_Up) view.moveSelection(-view.gridColumns)
        else if (key === Qt.Key_Tab) expandButton.forceActiveFocus()
    }
    function handleEscape() {
        if (actionMenu.menuOpen) actionMenu.menuOpen = false
        else view.triggerClose()
    }
    function openContextMenu(entry, xPos, yPos) {
        const target = entry || view.selectedEntry
        if (!target) return
        actionMenu.targetEntry = target
        actionMenu.isFavorite = AetherBridge.isFavoriteApp(target.id ? String(target.id) : "")
        actionMenu.x = Math.max(10, Math.min(compactCard.width - actionMenu.implicitWidth - 10, xPos))
        actionMenu.y = Math.max(10, Math.min(compactCard.height - actionMenu.implicitHeight - 10, yPos))
        actionMenu.menuOpen = true
    }

    LauncherBackdrop {
        anchors.fill: parent
        focus: true
        scrimOpacity: AetherBridge.themeMode === "light" ? 0.10 : 0.22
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
            anchors.fill: compactCard
            radius: Math.max(16, AetherBridge.geometryRounding)
            blur: 24
            spread: 1
            color: AetherBridge.luminousHalo
            opacity: view.entered ? 0.72 : 0.0
            Behavior on opacity {
                enabled: AetherBridge.effectiveMotionMs > 0
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
        }

        Item {
            id: compactCard
            anchors.horizontalCenter: parent.horizontalCenter
            y: view.panelTopY
            width: view.panelTargetWidth
            height: view.panelTargetHeight
            opacity: view.entered ? 1.0 : 0.0
            scale: view.entered ? 1.0 : 0.97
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
                radius: Math.max(16, AetherBridge.geometryRounding)
                opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.65 : 0.42
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: AetherBridge.primary }
                    GradientStop { position: 1.0; color: AetherBridge.isHybridPalette ? AetherBridge.borderEndAccent : AetherBridge.primary }
                }
            }

            ClippingRectangle {
                anchors.fill: parent
                anchors.margins: 1
                radius: Math.max(15, AetherBridge.geometryRounding - 1)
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
                    anchors.leftMargin: 16; anchors.rightMargin: 16; height: 1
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

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        LauncherSearchBar {
                            id: searchBar
                            Layout.fillWidth: true
                            text: view.searchQuery
                            shortcutLabel: view.shortcutLabel
                            showShortcutChip: view.panelTargetWidth >= 470
                            clearOnEscape: false
                            onQueryEdited: function (newText) { view.queryChangedByUser(newText); view.selectedIndex = 0 }
                            onAccepted: view.triggerLaunch(view.selectedEntry)
                            onEscapePressed: view.handleEscape()
                            onNavigationKeyPressed: function (key) { view.handleKeyNavigation(key) }
                        }

                        Rectangle {
                            id: moreBtn
                            implicitWidth: 32; implicitHeight: 32; radius: 10
                            color: moreMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                            border.width: 1; border.color: moreMouse.containsMouse ? AetherBridge.primary : AetherBridge.outline
                            Text {
                                anchors.centerIn: parent
                                text: "\uf141"
                                color: AetherBridge.onSurface
                                font.pixelSize: 12
                            }
                            MouseArea {
                                id: moreMouse
                                anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (actionMenu.menuOpen) {
                                        actionMenu.menuOpen = false
                                        return
                                    }
                                    const pt = moreBtn.mapToItem(compactCard, moreBtn.width - actionMenu.implicitWidth, moreBtn.height + 6)
                                    view.openContextMenu(view.selectedEntry, pt.x, pt.y)
                                }
                            }
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        Layout.preferredHeight: view.gridHeight

                        ColumnLayout {
                            visible: view.displayApps.length === 0
                            anchors.centerIn: parent
                            spacing: 8
                            Text {
                                Layout.alignment: Qt.AlignHCenter
                                text: AetherI18n.t("launcher_empty")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 12
                            }
                            AetherButton {
                                visible: view.searchQuery.length > 0
                                Layout.alignment: Qt.AlignHCenter
                                implicitHeight: 28
                                variant: "secondary"
                                icon: "\uf00d"
                                text: AetherI18n.t("launcher_clear_search")
                                onClicked: { view.queryChangedByUser(""); searchBar.focusInput() }
                            }
                        }

                        GridView {
                            id: miniGrid
                            anchors.fill: parent
                            clip: true
                            interactive: false
                            cellWidth: Math.max(82, Math.floor(width / view.gridColumns))
                            cellHeight: 86
                            model: view.displayApps
                            delegate: Item {
                                id: tile
                                required property var modelData
                                required property int index
                                readonly property bool isSelected: tile.index === view.selectedIndex
                                readonly property bool isFav: AetherBridge.isFavoriteApp(tile.modelData ? tile.modelData.id : "")
                                width: miniGrid.cellWidth
                                height: miniGrid.cellHeight

                                Rectangle {
                                    anchors.fill: parent; anchors.margins: 4; radius: 12
                                    color: tile.isSelected ? AetherBridge.primarySubtle : (tileMouse.containsMouse ? AetherBridge.glassSurfaceTop : "transparent")
                                    border.width: tile.isSelected ? 1.5 : (tileMouse.containsMouse ? 1 : 0)
                                    border.color: tile.isSelected ? AetherBridge.primary : AetherBridge.outline

                                    Text {
                                        visible: tile.isFav
                                        anchors.top: parent.top; anchors.right: parent.right
                                        anchors.topMargin: 5; anchors.rightMargin: 6
                                        text: "\uf005"; color: AetherBridge.safeAccent; font.pixelSize: 8
                                    }
                                    ColumnLayout {
                                        anchors.fill: parent; anchors.margins: 6; spacing: 5
                                        LauncherAppIcon { Layout.alignment: Qt.AlignHCenter; entry: tile.modelData; iconSize: 38; containerRadius: 10 }
                                        Text {
                                            Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter
                                            text: tile.modelData && tile.modelData.name ? String(tile.modelData.name) : ""
                                            color: AetherBridge.onSurface; font.pixelSize: 11; font.bold: tile.isSelected
                                            elide: Text.ElideRight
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
                                                const pt = tileMouse.mapToItem(compactCard, mouse.x, mouse.y)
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
                        spacing: 10

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: view.hasMoreMatches
                                ? AetherI18n.t("launcher_compact_more_matches").replace("{count}", String(view.extraCount))
                                : ("↵ " + AetherI18n.t("launcher_hint_open") + " · Ctrl+D " + AetherI18n.t("launcher_hint_favorite"))
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                        }

                        AetherButton {
                            id: expandButton
                            activeFocusOnTab: true
                            implicitHeight: 28
                            fontSize: 11
                            horizontalPadding: 10
                            variant: view.hasMoreMatches && view.searchQuery.length > 0 ? "primary" : "ghost"
                            icon: "\uf00a"
                            text: AetherI18n.t("launcher_show_all")
                            Keys.onReturnPressed: view.triggerExpand()
                            Keys.onEnterPressed: view.triggerExpand()
                            onClicked: view.triggerExpand()
                        }
                    }
                }

                LauncherActionMenu {
                    id: actionMenu
                    showExpandAction: true
                    onLaunchRequested: function (entry) { view.triggerLaunch(entry) }
                    onToggleFavoriteRequested: function (desktopId) { AetherBridge.requestToggleFavoriteApp(desktopId) }
                    onExpandRequested: view.triggerExpand()
                }
            }
        }
    }
}
