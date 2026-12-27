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
    property int currentIndex: 0
    property bool entered: false
    property bool suppressCardClick: false
    property real wheelAccum: 0
    property Item blurTarget: panelCard

    signal queryChangedByUser(string query)
    signal categoryChangedByUser(string categoryId)
    signal sortOrderChangedByUser(string order)
    signal launchRequested(var entry)
    signal expandFullViewRequested()
    signal closeRequested()

    readonly property int barGap: Math.max(6, AetherBridge.geometryGapsOut)
    readonly property bool barIsFullGlass: AetherBridge.barStyle === "full_glass"
    readonly property int topInset: AetherBridge.barPosition === "top" ? (40 + (view.barIsFullGlass ? 0 : view.barGap) + 16) : 24
    readonly property int leftBarInset: AetherBridge.barPosition === "left" ? (50 + (view.barIsFullGlass ? 0 : view.barGap) + 16) : 24
    readonly property int rightBarInset: AetherBridge.barPosition === "right" ? (50 + (view.barIsFullGlass ? 0 : view.barGap) + 16) : 24
    readonly property var overview: Engine.buildCategoryOverview(view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking)
    readonly property var filterItems: Engine.buildDockRailItems(view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking)
    readonly property var quickAccessItems: view.overview.quickAccess || []
    readonly property var displayItems: Engine.buildCarouselApps(view.desktopEntries, AetherBridge.favoriteApps, AetherBridge.launcherUsageRanking, view.selectedCategory, view.searchQuery)
    readonly property int itemCount: view.displayItems.length
    readonly property int clampedIndex: Engine.clampCarouselIndex(view.currentIndex, view.itemCount)
    readonly property var centerItem: view.itemCount > 0 ? view.displayItems[view.clampedIndex] : null
    readonly property var centerEntry: view.centerItem ? view.centerItem.entry : null
    readonly property int panelTargetWidth: Math.max(640, Math.min(view.width - view.leftBarInset - view.rightBarInset - 16, 1220))
    readonly property int panelTargetHeight: Math.max(480, Math.min(view.height - view.topInset - 24, 620))
    readonly property int panelTopY: Math.max(view.topInset, Math.round(view.topInset + (view.height - view.topInset - 24 - view.panelTargetHeight) * 0.5))
    readonly property int maxSideSlots: view.panelTargetWidth >= 1040 ? 2 : 1
    readonly property int sideSpacing: view.maxSideSlots === 2 ? 236 : 248
    readonly property int rtlSign: AetherBridge.isRtl ? -1 : 1
    readonly property bool isSearching: view.searchQuery.trim().length > 0
    readonly property var slotOffsets: view.maxSideSlots === 2 ? [-2, -1, 0, 1, 2] : [-1, 0, 1]
    readonly property color hairlineHighlight: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, AetherBridge.themeMode === "light" ? 0.14 : 0.18)

    anchors.fill: parent

    onSearchQueryChanged: view.currentIndex = 0
    onSelectedCategoryChanged: view.currentIndex = 0
    onItemCountChanged: view.currentIndex = Engine.clampCarouselIndex(view.currentIndex, view.itemCount)
    Component.onCompleted: {
        view.entered = true
        backdrop.forceActiveFocus()
    }
    Component.onDestruction: view.releaseResources()

    Shortcut { sequence: "Ctrl+D"; enabled: view.launcherVisible && view.visible; onActivated: view.toggleCenterFavorite() }
    Shortcut { sequence: "Ctrl+F"; enabled: view.launcherVisible && view.visible; onActivated: searchBar.focusInput() }
    Shortcut { sequence: "Ctrl+Return"; enabled: view.launcherVisible && view.visible; onActivated: view.triggerExpand() }
    Shortcut { sequence: "Ctrl+Enter"; enabled: view.launcherVisible && view.visible; onActivated: view.triggerExpand() }
    Shortcut { sequence: "Ctrl+Left"; enabled: view.launcherVisible && view.visible; onActivated: view.stepByVisualDir(-1) }
    Shortcut { sequence: "Ctrl+Right"; enabled: view.launcherVisible && view.visible; onActivated: view.stepByVisualDir(1) }

    function releaseResources() { actionMenu.menuOpen = false; actionMenu.targetEntry = null; view.wheelAccum = 0 }
    function triggerClose() { view.releaseResources(); view.closeRequested() }
    function triggerExpand() { view.releaseResources(); view.expandFullViewRequested() }
    function triggerLaunch(entry) { if (entry) view.launchRequested(entry) }
    function step(delta) { view.currentIndex = Engine.stepCarouselIndex(view.clampedIndex, delta, view.itemCount) }
    function stepByVisualDir(visualDelta) { view.step(visualDelta * view.rtlSign) }
    function toggleQuickFilter(id) { view.categoryChangedByUser(view.selectedCategory === id ? "all" : id); view.currentIndex = 0; backdrop.forceActiveFocus() }
    function toggleCenterFavorite() { if (view.centerEntry && view.centerEntry.id) AetherBridge.requestToggleFavoriteApp(String(view.centerEntry.id)) }
    function handleEscape() {
        if (actionMenu.menuOpen) { actionMenu.menuOpen = false; return }
        if (searchBar.inputActiveFocus) { searchBar.blurInput(); backdrop.forceActiveFocus(); return }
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
        id: backdrop; anchors.fill: parent; focus: true
        onDismissed: view.handleEscape()
        Keys.onEscapePressed: view.handleEscape()
        Keys.onPressed: function (event) {
            if (event.key === Qt.Key_Escape) { view.handleEscape(); event.accepted = true }
            else if (event.key === Qt.Key_Slash && !searchBar.inputActiveFocus) { searchBar.focusInput(); event.accepted = true }
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) { view.triggerLaunch(view.centerEntry); event.accepted = true }
            else if (event.key === Qt.Key_Right) { view.stepByVisualDir(1); event.accepted = true }
            else if (event.key === Qt.Key_Left) { view.stepByVisualDir(-1); event.accepted = true }
            else if (event.key === Qt.Key_Home) { view.currentIndex = 0; event.accepted = true }
            else if (event.key === Qt.Key_End) { view.currentIndex = Math.max(0, view.itemCount - 1); event.accepted = true }
            else if (event.key === Qt.Key_PageDown) { view.step(3); event.accepted = true }
            else if (event.key === Qt.Key_PageUp) { view.step(-3); event.accepted = true }
        }

        RectangularShadow {
            anchors.fill: panelCard; radius: Math.max(20, AetherBridge.geometryRounding + 4)
            blur: 32; spread: 2; color: AetherBridge.luminousHalo; opacity: view.entered ? 0.88 : 0.0
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
        }

        Item {
            id: panelCard; anchors.horizontalCenter: parent.horizontalCenter; y: view.panelTopY
            width: view.panelTargetWidth; height: view.panelTargetHeight
            opacity: view.entered ? 1.0 : 0.0; scale: view.entered ? 1.0 : 0.97
            Behavior on opacity { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
            Behavior on scale { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }

            Rectangle {
                anchors.fill: parent; radius: Math.max(20, AetherBridge.geometryRounding + 4)
                opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.72 : 0.48
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: AetherBridge.primary }
                    GradientStop { position: 0.5; color: AetherBridge.borderEndAccent }
                    GradientStop { position: 1.0; color: AetherBridge.isHybridPalette ? AetherBridge.tertiary : AetherBridge.primary }
                }
            }

            ClippingRectangle {
                anchors.fill: parent; anchors.margins: 1.5; radius: Math.max(18, AetherBridge.geometryRounding + 2)
                color: "transparent"; contentUnderBorder: true
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: AetherBridge.glassPopoverTop }
                        GradientStop { position: 1.0; color: AetherBridge.glassPopoverBottom }
                    }
                }
                Rectangle { anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.leftMargin: 22; anchors.rightMargin: 22; height: 1; color: view.hairlineHighlight }
                MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: function (mouse) { actionMenu.menuOpen = false; mouse.accepted = true } }

                ColumnLayout {
                    anchors.fill: parent; anchors.margins: 18; spacing: 10

                    LauncherSearchBar {
                        id: searchBar; Layout.fillWidth: true; text: view.searchQuery
                        shortcutLabel: view.shortcutLabel; clearOnEscape: false
                        onQueryEdited: function (newText) { view.queryChangedByUser(newText); view.currentIndex = 0 }
                        onAccepted: view.triggerLaunch(view.centerEntry)
                        onEscapePressed: view.handleEscape()
                        onNavigationKeyPressed: function (key) {
                            if (key === Qt.Key_Down || key === Qt.Key_Tab) { searchBar.blurInput(); backdrop.forceActiveFocus() }
                        }
                    }

                    Flickable {
                        Layout.fillWidth: true; implicitHeight: 32; contentWidth: chipRow.implicitWidth; contentHeight: 32
                        clip: true; flickableDirection: Flickable.HorizontalFlick; boundsBehavior: Flickable.StopAtBounds
                        RowLayout {
                            id: chipRow; height: 32; spacing: 6
                            Repeater {
                                model: view.filterItems
                                LauncherCategoryChip {
                                    id: fChip; required property var modelData; required property int index
                                    readonly property string fId: String(fChip.modelData.id)
                                    implicitHeight: 28; implicitWidth: Math.max(82, fProbe.implicitWidth + 78); showIndicator: false
                                    icon: String(fChip.modelData.iconName); label: AetherI18n.t(String(fChip.modelData.titleKey))
                                    count: Number(fChip.modelData.count || 0); selected: view.selectedCategory === fId
                                    accentColor: AetherBridge.accentAt(fChip.index); accentNextColor: AetherBridge.accentAt(fChip.index + 1)
                                    onActivated: { view.categoryChangedByUser(fId); view.currentIndex = 0; backdrop.forceActiveFocus() }
                                    Text { id: fProbe; visible: false; text: AetherI18n.t(String(fChip.modelData.titleKey)); font.pixelSize: 12; font.bold: true }
                                }
                            }
                        }
                    }

                    Item {
                        id: stage; Layout.fillWidth: true; Layout.fillHeight: true; clip: true

                        DragHandler {
                            id: stageDrag; target: null; xAxis.enabled: true; yAxis.enabled: false
                            onActiveChanged: {
                                if (stageDrag.active) {
                                    view.suppressCardClick = false
                                } else {
                                    const tx = stageDrag.translation.x
                                    if (Math.abs(tx) >= 48) {
                                        view.suppressCardClick = true
                                        view.stepByVisualDir(tx < 0 ? 1 : -1)
                                    }
                                }
                            }
                        }
                        WheelHandler {
                            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                            onWheel: function (event) {
                                const dx = event.angleDelta.x; const dy = event.angleDelta.y
                                const horiz = Math.abs(dx) >= Math.abs(dy)
                                view.wheelAccum += horiz ? dx : dy
                                if (Math.abs(view.wheelAccum) >= 80) {
                                    if (horiz) view.stepByVisualDir(view.wheelAccum < 0 ? 1 : -1)
                                    else view.step(view.wheelAccum < 0 ? 1 : -1)
                                    view.wheelAccum = 0
                                }
                                event.accepted = true
                            }
                        }

                        ColumnLayout {
                            visible: view.itemCount === 0; anchors.centerIn: parent; spacing: 8
                            Text { Layout.alignment: Qt.AlignHCenter; text: view.isSearching ? AetherI18n.t("launcher_empty") : AetherI18n.t("launcher_categories_empty"); color: AetherBridge.onSurface; font.pixelSize: 14; font.bold: true }
                            Text { visible: !view.isSearching; Layout.alignment: Qt.AlignHCenter; text: AetherI18n.t("launcher_categories_empty_hint"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 12 }
                            AetherButton {
                                visible: view.isSearching; Layout.alignment: Qt.AlignHCenter; implicitHeight: 32; variant: "secondary"; icon: "\uf00d"
                                text: AetherI18n.t("launcher_clear_search")
                                onClicked: { view.queryChangedByUser(""); backdrop.forceActiveFocus() }
                            }
                        }

                        Item {
                            visible: view.itemCount > 0; anchors.fill: parent
                            Repeater {
                                model: view.slotOffsets
                                LauncherCarouselCard {
                                    id: slotCard; required property int modelData
                                    readonly property int dist: slotCard.modelData
                                    readonly property int appIdx: view.clampedIndex + slotCard.dist
                                    readonly property bool inRange: slotCard.appIdx >= 0 && slotCard.appIdx < view.itemCount
                                    readonly property int slotX: Math.round((stage.width - slotCard.width) * 0.5 + (slotCard.dist * view.sideSpacing * view.rtlSign))
                                    visible: slotCard.inRange
                                    itemData: slotCard.inRange ? view.displayItems[slotCard.appIdx] : null
                                    distance: slotCard.dist
                                    interactive: slotCard.inRange && !stageDrag.active
                                    x: slotCard.slotX
                                    y: Math.round((stage.height - slotCard.height) * 0.5)
                                    Behavior on x { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                                    onActivated: {
                                        if (view.suppressCardClick) { view.suppressCardClick = false; return }
                                        view.currentIndex = slotCard.appIdx
                                        backdrop.forceActiveFocus()
                                    }
                                    onLaunchRequested: function (entry) {
                                        if (view.suppressCardClick) { view.suppressCardClick = false; return }
                                        view.triggerLaunch(entry)
                                    }
                                    onToggleFavoriteRequested: function (desktopId) { AetherBridge.requestToggleFavoriteApp(desktopId) }
                                    onContextMenuRequested: function (entry, sx, sy) { view.openContextMenu(entry, sx, sy) }
                                }
                            }
                        }

                        AetherButton {
                            visible: view.itemCount > 1; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; z: 20
                            implicitWidth: 38; implicitHeight: 38; horizontalPadding: 0; fontSize: 13; variant: "secondary"
                            opacity: view.clampedIndex > 0 ? 0.92 : 0.35
                            Accessible.name: AetherI18n.t("launcher_carousel_prev")
                            icon: AetherBridge.isRtl ? "\uf054" : "\uf053"; text: ""
                            onClicked: view.step(-1)
                        }
                        AetherButton {
                            visible: view.itemCount > 1; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; z: 20
                            implicitWidth: 38; implicitHeight: 38; horizontalPadding: 0; fontSize: 13; variant: "secondary"
                            opacity: view.clampedIndex < view.itemCount - 1 ? 0.92 : 0.35
                            Accessible.name: AetherI18n.t("launcher_carousel_next")
                            icon: AetherBridge.isRtl ? "\uf053" : "\uf054"; text: ""
                            onClicked: view.step(1)
                        }
                    }

                    RowLayout {
                        visible: view.itemCount > 0; Layout.fillWidth: true; Layout.alignment: Qt.AlignHCenter; spacing: 10
                        Item { Layout.fillWidth: true }
                        Row {
                            visible: view.itemCount <= 12; spacing: 6
                            Repeater {
                                model: view.itemCount <= 12 ? view.itemCount : 0
                                Rectangle {
                                    id: dot; required property int index
                                    readonly property bool active: dot.index === view.clampedIndex
                                    width: dot.active ? 22 : 7; height: 7; radius: 3.5
                                    color: dot.active ? AetherBridge.primary : AetherBridge.outline
                                    Behavior on width { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { view.currentIndex = dot.index; backdrop.forceActiveFocus() } }
                                }
                            }
                        }
                        Rectangle {
                            visible: view.itemCount > 12; Layout.preferredWidth: 180; implicitHeight: 6; radius: 3; color: AetherBridge.glassPillBg
                            Rectangle {
                                height: parent.height; radius: 3; color: AetherBridge.primary
                                width: Math.max(18, Math.round(parent.width * Engine.carouselProgressRatio(view.clampedIndex, view.itemCount)))
                                Behavior on width { enabled: AetherBridge.effectiveMotionMs > 0; NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                            }
                        }
                        Text {
                            text: String(view.clampedIndex + 1) + " / " + String(view.itemCount)
                            color: AetherBridge.onSurfaceMuted; font.pixelSize: 11; font.bold: true; font.features: ({ "tnum": 1 })
                        }
                        Item { Layout.fillWidth: true }
                    }

                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: view.hairlineHighlight }

                    RowLayout {
                        Layout.fillWidth: true; spacing: 8
                        Repeater {
                            model: view.quickAccessItems
                            LauncherCategoryChip {
                                id: qaChip; required property var modelData; required property int index
                                readonly property string qaId: String(qaChip.modelData.id)
                                implicitHeight: 28; implicitWidth: Math.max(96, qaProbe.implicitWidth + 78); showIndicator: false
                                icon: String(qaChip.modelData.iconName); label: AetherI18n.t(String(qaChip.modelData.titleKey))
                                count: Number(qaChip.modelData.count || 0); selected: view.selectedCategory === qaId
                                accentColor: AetherBridge.accentAt(qaChip.index); accentNextColor: AetherBridge.accentAt(qaChip.index + 1)
                                onActivated: view.toggleQuickFilter(qaId)
                                Text { id: qaProbe; visible: false; text: AetherI18n.t(String(qaChip.modelData.titleKey)); font.pixelSize: 12; font.bold: true }
                            }
                        }
                        Item { Layout.fillWidth: true }
                        AetherButton {
                            implicitHeight: 28; horizontalPadding: 10; fontSize: 11; variant: "ghost"; icon: "\uf00a"
                            text: AetherI18n.t("launcher_show_all")
                            onClicked: view.triggerExpand()
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true; spacing: 12
                        Text { text: "←→ " + AetherI18n.t("launcher_hint_nav"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { text: "↵ " + AetherI18n.t("launcher_hint_open"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { text: "Ctrl+D " + AetherI18n.t("launcher_hint_favorite"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text { text: "Ctrl+↵ " + AetherI18n.t("launcher_hint_expand"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Item { Layout.fillWidth: true }
                        Text { text: "Esc " + AetherI18n.t("launcher_hint_close"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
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
