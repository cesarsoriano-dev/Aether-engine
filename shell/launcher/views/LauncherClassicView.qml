pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Window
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
    property string focusZone: "search"
    property Item blurTarget: modalCard

    signal queryChangedByUser(string query)
    signal categoryChangedByUser(string categoryId)
    signal sortOrderChangedByUser(string order)
    signal launchRequested(var entry)
    signal closeRequested()

    readonly property int gridColumns: 4
    readonly property var categories: Engine.CATEGORY_LIST

    readonly property var selectedEntry: {
        const list = view.filteredApps
        if (!list || list.length === 0) {
            return null
        }
        const safeIdx = Math.max(0, Math.min(list.length - 1, view.selectedIndex))
        return list[safeIdx]
    }

    readonly property string selectedEntryCategoryLabel: {
        if (!view.selectedEntry) {
            return ""
        }
        const bucket = Engine.classifyPrimaryCategory(view.selectedEntry)
        return AetherI18n.t("cat_" + bucket)
    }

    readonly property string resolvedLauncherFetchUrl: AetherBridge.toFileUrl(
        AetherBridge.resolvedFetchAsset.length > 0
            ? AetherBridge.resolvedFetchAsset
            : AetherBridge.resolvedPetAsset
    )

    readonly property color focusedRimStart: AetherBridge.primary
    readonly property color focusedRimEnd: AetherBridge.isHybridPalette
        ? AetherBridge.tertiary
        : Qt.darker(AetherBridge.primary, 1.24)
    readonly property color modalTopColor: AetherBridge.glassPopoverTop
    readonly property color modalBottomColor: AetherBridge.glassPopoverBottom
    readonly property color hairlineHighlight: Qt.rgba(
        AetherBridge.onSurface.r,
        AetherBridge.onSurface.g,
        AetherBridge.onSurface.b,
        AetherBridge.themeMode === "light" ? 0.14 : 0.18
    )

    anchors.fill: parent

    onFilteredAppsChanged: {
        if (view.selectedIndex >= view.filteredApps.length) {
            view.selectedIndex = Math.max(0, view.filteredApps.length - 1)
        }
    }

    Component.onCompleted: {
        view.entered = true
        view.focusZone = "search"
        searchBar.focusInput()
    }

    Component.onDestruction: {
        view.releaseResources()
    }

    function releaseResources() {
        launcherFetchImage.source = ""
        actionMenu.menuOpen = false
        actionMenu.targetEntry = null
    }

    function triggerClose() {
        view.releaseResources()
        view.closeRequested()
    }

    function triggerLaunch(entry) {
        if (!entry) {
            return
        }
        view.launchRequested(entry)
    }

    function stepCategory(delta) {
        const list = view.categories
        let idx = 0
        for (let i = 0; i < list.length; i++) {
            if (list[i].id === view.selectedCategory) {
                idx = i
                break
            }
        }
        const nextIdx = (idx + delta + list.length) % list.length
        view.categoryChangedByUser(String(list[nextIdx].id))
        view.selectedIndex = 0
    }

    function moveGridSelection(delta) {
        const total = view.filteredApps.length
        if (total === 0) {
            return
        }
        const next = Math.max(0, Math.min(total - 1, view.selectedIndex + delta))
        view.selectedIndex = next
        appGrid.positionViewAtIndex(next, GridView.Contain)
    }

    function cycleFocusBackward() {
        if (searchBar.inputActiveFocus || view.focusZone === "search") {
            searchBar.blurInput()
            view.focusZone = "grid"
            rootFocus.forceActiveFocus()
        } else if (view.focusZone === "grid") {
            view.focusZone = "categories"
            rootFocus.forceActiveFocus()
        } else {
            view.focusZone = "search"
            searchBar.focusInput()
        }
    }

    function handleShiftNavigationKey(key) {
        if (key === Qt.Key_Up || key === Qt.Key_K) {
            view.focusZone = "categories"
            view.stepCategory(-1)
            return true
        }
        if (key === Qt.Key_Down || key === Qt.Key_J) {
            view.focusZone = "categories"
            view.stepCategory(1)
            return true
        }
        if (key === Qt.Key_Left || key === Qt.Key_H) {
            searchBar.blurInput()
            if (view.focusZone === "grid") {
                if ((view.selectedIndex % view.gridColumns) === 0) {
                    view.focusZone = "categories"
                } else {
                    view.moveGridSelection(-1)
                }
            } else {
                view.focusZone = "categories"
            }
            rootFocus.forceActiveFocus()
            return true
        }
        if (key === Qt.Key_Right || key === Qt.Key_L) {
            searchBar.blurInput()
            if (view.focusZone === "grid") {
                view.moveGridSelection(1)
            } else {
                view.focusZone = "grid"
            }
            rootFocus.forceActiveFocus()
            return true
        }
        if (key === Qt.Key_Backtab) {
            view.cycleFocusBackward()
            return true
        }
        return false
    }

    function handleNavigationKey(key) {
        if (key === Qt.Key_Tab) {
            view.stepCategory(1)
            return
        }
        if (key === Qt.Key_Right) {
            view.moveGridSelection(1)
        } else if (key === Qt.Key_Left) {
            view.moveGridSelection(-1)
        } else if (key === Qt.Key_Down) {
            view.moveGridSelection(view.gridColumns)
        } else if (key === Qt.Key_Up) {
            view.moveGridSelection(-view.gridColumns)
        }
    }

    function openContextMenu(entry, xPos, yPos) {
        if (!entry) {
            return
        }
        actionMenu.targetEntry = entry
        actionMenu.isFavorite = AetherBridge.isFavoriteApp(entry.id ? String(entry.id) : "")
        actionMenu.x = Math.max(12, Math.min(modalCard.width - actionMenu.implicitWidth - 12, xPos))
        actionMenu.y = Math.max(12, Math.min(modalCard.height - actionMenu.implicitHeight - 12, yPos))
        actionMenu.menuOpen = true
    }

    LauncherBackdrop {
        id: rootFocus
        anchors.fill: parent
        focus: true
        onDismissed: {
            if (actionMenu.menuOpen) {
                actionMenu.menuOpen = false
                return
            }
            view.triggerClose()
        }

        Keys.onEscapePressed: {
            if (actionMenu.menuOpen) {
                actionMenu.menuOpen = false
                return
            }
            view.triggerClose()
        }

        Keys.onPressed: function (event) {
            const hasShift = Boolean(event.modifiers & Qt.ShiftModifier)
            if (event.key === Qt.Key_Backtab) {
                view.cycleFocusBackward()
                event.accepted = true
                return
            }
            if (hasShift && !searchBar.inputActiveFocus) {
                if (view.handleShiftNavigationKey(event.key)) {
                    event.accepted = true
                    return
                }
            }
            if (searchBar.inputActiveFocus) {
                return
            }
            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                view.triggerLaunch(view.selectedEntry)
                event.accepted = true
            } else if (event.key === Qt.Key_Tab) {
                view.stepCategory(1)
                event.accepted = true
            } else if (event.key === Qt.Key_Slash) {
                view.focusZone = "search"
                searchBar.focusInput()
                event.accepted = true
            } else if (view.focusZone === "categories") {
                if (event.key === Qt.Key_Up || event.key === Qt.Key_K) {
                    view.stepCategory(-1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Down || event.key === Qt.Key_J) {
                    view.stepCategory(1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Right || event.key === Qt.Key_L) {
                    view.focusZone = "grid"
                    event.accepted = true
                }
            } else {
                if (event.key === Qt.Key_Right || event.key === Qt.Key_L) {
                    view.moveGridSelection(1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Left || event.key === Qt.Key_H) {
                    view.moveGridSelection(-1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Down || event.key === Qt.Key_J) {
                    view.moveGridSelection(view.gridColumns)
                    event.accepted = true
                } else if (event.key === Qt.Key_Up || event.key === Qt.Key_K) {
                    view.moveGridSelection(-view.gridColumns)
                    event.accepted = true
                }
            }
        }

        RectangularShadow {
            anchors.fill: modalCard
            radius: Math.max(18, AetherBridge.geometryRounding + 2)
            blur: 32
            spread: 2
            color: AetherBridge.luminousHalo
            opacity: view.entered ? 0.92 : 0.0

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
        }

        Item {
            id: modalCard
            anchors.centerIn: parent
            width: Math.min(parent.width - 48, 1080)
            height: Math.min(parent.height - 52, 712)
            opacity: view.entered ? 1.0 : 0.0
            scale: view.entered ? 1.0 : 0.96

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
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
                    GradientStop { position: 1.0; color: AetherBridge.isHybridPalette ? AetherBridge.tertiary : "transparent" }
                }
                Rectangle {
                    anchors.fill: parent
                    radius: parent.radius
                    opacity: 0.48
                    gradient: Gradient {
                        orientation: Gradient.Vertical
                        GradientStop { position: 0.0; color: AetherBridge.primary }
                        GradientStop { position: 1.0; color: AetherBridge.gradientEndAccent }
                    }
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
                        GradientStop { position: 0.0; color: view.modalTopColor }
                        GradientStop { position: 1.0; color: view.modalBottomColor }
                    }
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.leftMargin: 22
                    anchors.rightMargin: 22
                    height: 1
                    color: view.hairlineHighlight
                }

                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.AllButtons
                    onPressed: function (mouse) {
                        if (actionMenu.menuOpen) {
                            actionMenu.menuOpen = false
                        }
                        mouse.accepted = true
                    }
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 18
                    spacing: 14

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 14

                        Item {
                            implicitWidth: 42
                            implicitHeight: 42

                            Rectangle {
                                anchors.fill: parent
                                radius: 12
                                opacity: 0.82
                                gradient: Gradient {
                                    orientation: Gradient.Horizontal
                                    GradientStop { position: 0.0; color: AetherBridge.primary }
                                    GradientStop { position: 1.0; color: AetherBridge.borderEndAccent }
                                }
                            }

                            Rectangle {
                                anchors.fill: parent
                                anchors.margins: 1
                                radius: 11
                                color: AetherBridge.glassSurfaceBottom

                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.leftMargin: 6
                                    anchors.rightMargin: 6
                                    height: 1
                                    color: view.hairlineHighlight
                                }

                                AetherLogo {
                                    anchors.centerIn: parent
                                    size: 28
                                }
                            }
                        }

                        ColumnLayout {
                            spacing: 1

                            Text {
                                text: AetherI18n.t("launcher_title")
                                color: AetherBridge.onSurface
                                font.pixelSize: 15
                                font.bold: true
                            }

                            Text {
                                text: AetherI18n.t("launcher_subtitle")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                            }
                        }

                        Item { Layout.preferredWidth: 10 }

                        LauncherSearchBar {
                            id: searchBar
                            Layout.fillWidth: true
                            text: view.searchQuery
                            shortcutLabel: view.shortcutLabel
                            onQueryEdited: function (newText) {
                                view.queryChangedByUser(newText)
                                view.selectedIndex = 0
                            }
                            onAccepted: view.triggerLaunch(view.selectedEntry)
                            onEscapePressed: view.triggerClose()
                            onNavigationKeyPressed: function (key) {
                                view.handleNavigationKey(key)
                            }
                            onShiftNavigationKeyPressed: function (key) {
                                view.handleShiftNavigationKey(key)
                            }
                        }

                        Rectangle {
                            implicitWidth: 30
                            implicitHeight: 30
                            radius: 15
                            color: minMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: minMouse.containsMouse ? AetherBridge.primary : AetherBridge.outline

                            Text {
                                anchors.centerIn: parent
                                text: "\uf068"
                                color: minMouse.containsMouse ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                            }

                            MouseArea {
                                id: minMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: view.triggerClose()
                            }
                        }

                        Rectangle {
                            implicitWidth: 30
                            implicitHeight: 30
                            radius: 15
                            color: closeMouse.containsMouse
                                ? Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.26)
                                : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: closeMouse.containsMouse ? AetherBridge.dangerColor : AetherBridge.outline

                            Text {
                                anchors.centerIn: parent
                                text: "\uf00d"
                                color: closeMouse.containsMouse ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                            }

                            MouseArea {
                                id: closeMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: view.triggerClose()
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 14

                        ColumnLayout {
                            id: sidebarColumn
                            Layout.preferredWidth: 230
                            Layout.minimumWidth: 210
                            Layout.maximumWidth: 250
                            Layout.fillWidth: false
                            Layout.fillHeight: true
                            spacing: 10

                            ClippingRectangle {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                radius: 16
                                color: AetherBridge.glassSurfaceBottom
                                contentUnderBorder: true
                                border.width: 1
                                border.color: view.focusZone === "categories"
                                    ? AetherBridge.primary
                                    : AetherBridge.outline

                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    height: 1
                                    color: view.hairlineHighlight
                                }

                                Flickable {
                                    anchors.fill: parent
                                    anchors.margins: 7
                                    clip: true
                                    contentWidth: width
                                    contentHeight: catCol.implicitHeight
                                    boundsBehavior: Flickable.StopAtBounds

                                    ColumnLayout {
                                        id: catCol
                                        width: parent.width
                                        spacing: 2

                                        Repeater {
                                            model: view.categories

                                            LauncherCategoryChip {
                                                required property var modelData
                                                required property int index
                                                readonly property string catId: String(modelData.id)

                                                Layout.fillWidth: true
                                                icon: String(modelData.icon)
                                                label: AetherI18n.t(String(modelData.titleKey))
                                                count: Number(view.categoryCounts[catId] || 0)
                                                selected: view.selectedCategory === catId
                                                accentColor: AetherBridge.accentAt(index)
                                                accentNextColor: AetherBridge.accentAt(index + 1)
                                                onActivated: {
                                                    view.categoryChangedByUser(catId)
                                                    view.selectedIndex = 0
                                                    view.focusZone = "grid"
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            Item {
                                id: launcherMascotCard
                                Layout.fillWidth: true
                                Layout.preferredHeight: 140
                                Layout.minimumHeight: 140
                                Layout.maximumHeight: 140

                                function reloadLauncherFetch() {
                                    launcherFetchImage.source = ""
                                    const nextUrl = view.resolvedLauncherFetchUrl
                                    if (nextUrl.length > 0) {
                                        Qt.callLater(function () {
                                            if (view.resolvedLauncherFetchUrl === nextUrl) {
                                                launcherFetchImage.source = nextUrl
                                            }
                                        })
                                    }
                                }

                                Component.onCompleted: launcherMascotCard.reloadLauncherFetch()
                                Connections {
                                    target: AetherBridge
                                    function onResolvedFetchAssetChanged() {
                                        launcherMascotCard.reloadLauncherFetch()
                                    }
                                    function onResolvedPetAssetChanged() {
                                        launcherMascotCard.reloadLauncherFetch()
                                    }
                                }

                                Rectangle {
                                    anchors.fill: parent
                                    radius: 16
                                    opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.72 : 0.48
                                    gradient: Gradient {
                                        orientation: Gradient.Horizontal
                                        GradientStop { position: 0.0; color: AetherBridge.primary }
                                        GradientStop { position: 0.62; color: AetherBridge.borderEndAccent }
                                        GradientStop { position: 1.0; color: "transparent" }
                                    }
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: 16
                                        opacity: 0.55
                                        gradient: Gradient {
                                            orientation: Gradient.Vertical
                                            GradientStop { position: 0.0; color: AetherBridge.primary }
                                            GradientStop { position: 0.62; color: AetherBridge.borderEndAccent }
                                            GradientStop { position: 1.0; color: "transparent" }
                                        }
                                    }
                                }

                                ClippingRectangle {
                                    anchors.fill: parent
                                    anchors.margins: 1
                                    radius: 15
                                    color: AetherBridge.glassSurfaceBottom
                                    contentUnderBorder: true

                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 12
                                        height: 1
                                        color: view.hairlineHighlight
                                    }

                                    Shape {
                                        id: launcherAura
                                        width: Math.min(parent.width, parent.height) * 1.15
                                        height: width
                                        anchors.centerIn: parent
                                        preferredRendererType: Shape.CurveRenderer

                                        ShapePath {
                                            strokeWidth: 0
                                            strokeColor: "transparent"
                                            fillGradient: RadialGradient {
                                                centerX: launcherAura.width * 0.5
                                                centerY: launcherAura.height * 0.5
                                                centerRadius: launcherAura.width * 0.5
                                                focalX: centerX
                                                focalY: centerY

                                                GradientStop {
                                                    position: 0.0
                                                    color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.22)
                                                }
                                                GradientStop {
                                                    position: 0.55
                                                    color: Qt.rgba(AetherBridge.gradientMidAccent.r, AetherBridge.gradientMidAccent.g, AetherBridge.gradientMidAccent.b, 0.12)
                                                }
                                                GradientStop {
                                                    position: 1.0
                                                    color: "transparent"
                                                }
                                            }

                                            PathAngleArc {
                                                centerX: launcherAura.width * 0.5
                                                centerY: launcherAura.height * 0.5
                                                radiusX: launcherAura.width * 0.5
                                                radiusY: launcherAura.height * 0.5
                                                startAngle: 0
                                                sweepAngle: 360
                                            }
                                        }
                                    }

                                    AnimatedImage {
                                        id: launcherFetchImage
                                        anchors.fill: parent
                                        anchors.margins: Math.max(4, Math.round(Math.min(parent.width, parent.height) * 0.06))
                                        visible: view.resolvedLauncherFetchUrl.length > 0 && status !== Image.Error
                                        playing: view.launcherVisible
                                            && view.visible
                                            && AetherBridge.effectiveMotionMs > 0
                                            && status === Image.Ready
                                            && String(source).length > 0
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                        cache: false
                                        smooth: true
                                    }

                                    AetherLogo {
                                        visible: !launcherFetchImage.visible || launcherFetchImage.status !== Image.Ready
                                        anchors.centerIn: parent
                                        size: 54
                                    }
                                }
                            }
                        }

                        Item {
                            id: gridContainer
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.minimumWidth: 400

                            Text {
                                visible: view.filteredApps.length === 0
                                anchors.centerIn: parent
                                text: AetherI18n.t("launcher_empty")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 13
                            }

                            GridView {
                                id: appGrid
                                anchors.fill: parent
                                anchors.rightMargin: 6
                                clip: true
                                topMargin: 2
                                bottomMargin: 4
                                boundsBehavior: Flickable.StopAtBounds
                                cellWidth: Math.max(100, Math.floor(width / view.gridColumns))
                                cellHeight: Math.max(146, Math.floor((height - 6) / 3))
                                model: view.filteredApps

                                Controls.ScrollBar.vertical: Controls.ScrollBar {
                                    id: gridScrollBar
                                    policy: Controls.ScrollBar.AsNeeded
                                    width: 5
                                    contentItem: Rectangle {
                                        implicitWidth: 4
                                        radius: 2
                                        color: AetherBridge.primary
                                        opacity: gridScrollBar.active ? 0.85 : 0.32
                                    }
                                    background: Rectangle { color: "transparent" }
                                }

                                delegate: Item {
                                    id: tileWrapper
                                    required property var modelData
                                    required property int index

                                    readonly property bool isSelected: tileWrapper.index === view.selectedIndex
                                    readonly property bool isHovered: tileMouse.containsMouse
                                    readonly property bool isFavorite: AetherBridge.isFavoriteApp(
                                        tileWrapper.modelData ? tileWrapper.modelData.id : ""
                                    )

                                    width: appGrid.cellWidth
                                    height: appGrid.cellHeight

                                    RectangularShadow {
                                        visible: tileWrapper.isSelected
                                        anchors.fill: appCardOuter
                                        radius: 16
                                        blur: 20
                                        spread: 1
                                        opacity: 0.72
                                        color: AetherBridge.primaryGlow
                                    }

                                    Item {
                                        id: appCardOuter
                                        anchors.fill: parent
                                        anchors.margins: 6

                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 16
                                            opacity: tileWrapper.isSelected ? 1.0 : (tileWrapper.isHovered ? 0.65 : 0.30)
                                            gradient: AetherSpectrumGradient {}
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 16
                                                opacity: tileWrapper.isSelected ? 0.55 : 0.35
                                                gradient: Gradient {
                                                    orientation: Gradient.Vertical
                                                    GradientStop { position: 0.0; color: view.focusedRimStart }
                                                    GradientStop { position: 1.0; color: view.focusedRimEnd }
                                                }
                                            }

                                            Behavior on opacity {
                                                NumberAnimation { duration: AetherBridge.effectiveMotionMs }
                                            }
                                        }

                                        ClippingRectangle {
                                            anchors.fill: parent
                                            anchors.margins: tileWrapper.isSelected ? 2 : 1
                                            radius: tileWrapper.isSelected ? 14 : 15
                                            color: "transparent"
                                            contentUnderBorder: true

                                            Rectangle {
                                                anchors.fill: parent
                                                gradient: Gradient {
                                                    GradientStop {
                                                        position: 0.0
                                                        color: tileWrapper.isSelected
                                                            ? AetherBridge.primarySubtle
                                                            : AetherBridge.glassSurfaceTop
                                                    }
                                                    GradientStop {
                                                        position: 1.0
                                                        color: AetherBridge.glassSurfaceBottom
                                                    }
                                                }
                                            }

                                            Rectangle {
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.top: parent.top
                                                anchors.leftMargin: 12
                                                anchors.rightMargin: 12
                                                height: 1
                                                color: view.hairlineHighlight
                                            }

                                            Rectangle {
                                                visible: tileWrapper.isSelected
                                                anchors.top: parent.top
                                                anchors.left: parent.left
                                                anchors.topMargin: 8
                                                anchors.leftMargin: 8
                                                implicitWidth: featuredRow.implicitWidth + 12
                                                implicitHeight: 20
                                                radius: 10
                                                z: 3
                                                color: AetherBridge.primarySubtle
                                                border.width: 1
                                                border.color: AetherBridge.outline

                                                RowLayout {
                                                    id: featuredRow
                                                    anchors.centerIn: parent
                                                    spacing: 4

                                                    Text {
                                                        text: AetherI18n.t("launcher_featured")
                                                        color: AetherBridge.onSurface
                                                        font.pixelSize: 9
                                                        font.bold: true
                                                    }
                                                    Text {
                                                        text: "\uf005"
                                                        color: AetherBridge.safeAccent
                                                        font.pixelSize: 8
                                                    }
                                                }
                                            }

                                            Rectangle {
                                                anchors.top: parent.top
                                                anchors.right: parent.right
                                                anchors.topMargin: 7
                                                anchors.rightMargin: 7
                                                width: 24
                                                height: 24
                                                radius: 12
                                                z: 3
                                                color: starMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"

                                                Text {
                                                    anchors.centerIn: parent
                                                    text: tileWrapper.isFavorite ? "\uf005" : "\uf006"
                                                    color: tileWrapper.isFavorite ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                                    font.pixelSize: 12
                                                }

                                                MouseArea {
                                                    id: starMouse
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: function (mouse) {
                                                        mouse.accepted = true
                                                        if (tileWrapper.modelData && tileWrapper.modelData.id) {
                                                            AetherBridge.requestToggleFavoriteApp(String(tileWrapper.modelData.id))
                                                        }
                                                    }
                                                }
                                            }

                                            ColumnLayout {
                                                anchors.fill: parent
                                                anchors.leftMargin: 12
                                                anchors.rightMargin: 12
                                                anchors.topMargin: 16
                                                anchors.bottomMargin: 10
                                                spacing: 6

                                                LauncherAppIcon {
                                                    Layout.alignment: Qt.AlignHCenter
                                                    Layout.topMargin: 6
                                                    entry: tileWrapper.modelData
                                                    iconSize: 48
                                                }

                                                Item { Layout.fillHeight: true }

                                                Text {
                                                    Layout.fillWidth: true
                                                    text: tileWrapper.modelData && tileWrapper.modelData.name
                                                        ? String(tileWrapper.modelData.name)
                                                        : ""
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 12
                                                    font.bold: true
                                                    elide: Text.ElideRight
                                                }

                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    spacing: 6

                                                    Text {
                                                        Layout.fillWidth: true
                                                        text: Engine.appDescription(
                                                            tileWrapper.modelData,
                                                            AetherI18n.t("launcher_no_desc")
                                                        )
                                                        color: AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 10
                                                        elide: Text.ElideRight
                                                    }

                                                    Rectangle {
                                                        implicitWidth: 20
                                                        implicitHeight: 20
                                                        radius: 10
                                                        color: tileWrapper.isSelected
                                                            ? AetherBridge.primarySubtle
                                                            : AetherBridge.glassPillBg
                                                        border.width: 1
                                                        border.color: tileWrapper.isSelected
                                                            ? AetherBridge.primary
                                                            : AetherBridge.outline

                                                        Text {
                                                            anchors.centerIn: parent
                                                            text: "\uf105"
                                                            color: tileWrapper.isSelected
                                                                ? AetherBridge.onSurface
                                                                : AetherBridge.onSurfaceMuted
                                                            font.pixelSize: 10
                                                        }
                                                    }
                                                }
                                            }

                                            MouseArea {
                                                id: tileMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                acceptedButtons: Qt.LeftButton | Qt.RightButton
                                                cursorShape: Qt.PointingHandCursor
                                                onEntered: {
                                                    view.selectedIndex = tileWrapper.index
                                                }
                                                onClicked: function (mouse) {
                                                    view.selectedIndex = tileWrapper.index
                                                    if (mouse.button === Qt.RightButton) {
                                                        const pt = tileMouse.mapToItem(modalCard, mouse.x, mouse.y)
                                                        view.openContextMenu(tileWrapper.modelData, pt.x, pt.y)
                                                        return
                                                    }
                                                    view.triggerLaunch(tileWrapper.modelData)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        implicitHeight: 68

                        Rectangle {
                            anchors.fill: parent
                            radius: 16
                            opacity: 0.65
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0.0; color: AetherBridge.primary }
                                GradientStop { position: 0.55; color: AetherBridge.borderEndAccent }
                                GradientStop { position: 1.0; color: AetherBridge.isHybridPalette ? AetherBridge.tertiary : AetherBridge.primary }
                            }
                        }

                        ClippingRectangle {
                            anchors.fill: parent
                            anchors.margins: 1
                            radius: 15
                            color: AetherBridge.glassSurfaceBottom
                            contentUnderBorder: true

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.leftMargin: 16
                                anchors.rightMargin: 16
                                height: 1
                                color: view.hairlineHighlight
                            }

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 14
                                anchors.rightMargin: 14
                                spacing: 14

                                LauncherAppIcon {
                                    entry: view.selectedEntry
                                    iconSize: 40
                                    containerRadius: 10
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 3

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8

                                        Text {
                                            text: view.selectedEntry
                                                ? String(view.selectedEntry.name || "")
                                                : AetherI18n.t("launcher_empty")
                                            color: AetherBridge.onSurface
                                            font.pixelSize: 14
                                            font.bold: true
                                            elide: Text.ElideRight
                                            Layout.maximumWidth: 280
                                        }

                                        Rectangle {
                                            visible: view.selectedEntryCategoryLabel.length > 0
                                            implicitWidth: catChipText.implicitWidth + 16
                                            implicitHeight: 21
                                            radius: 10.5
                                            color: AetherBridge.isHybridPalette
                                                ? AetherBridge.secondarySubtle
                                                : AetherBridge.primarySubtle
                                            border.width: 1
                                            border.color: AetherBridge.outline

                                            Text {
                                                id: catChipText
                                                anchors.centerIn: parent
                                                text: view.selectedEntryCategoryLabel
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 10
                                                font.bold: true
                                            }
                                        }

                                        Item { Layout.fillWidth: true }
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: Engine.appDescription(
                                            view.selectedEntry,
                                            AetherI18n.t("launcher_no_desc")
                                        )
                                        color: AetherBridge.onSurfaceMuted
                                        font.pixelSize: 11
                                        elide: Text.ElideRight
                                    }
                                }

                                AetherButton {
                                    implicitHeight: 38
                                    horizontalPadding: 18
                                    variant: "primary"
                                    enabledState: view.selectedEntry !== null
                                    icon: "\uf04b"
                                    text: AetherI18n.t("launcher_launch")
                                    onClicked: view.triggerLaunch(view.selectedEntry)
                                }
                            }
                        }
                    }
                }

                LauncherActionMenu {
                    id: actionMenu
                    onLaunchRequested: function (entry) {
                        view.triggerLaunch(entry)
                    }
                    onToggleFavoriteRequested: function (desktopId) {
                        AetherBridge.requestToggleFavoriteApp(desktopId)
                    }
                }
            }
        }
    }
}
