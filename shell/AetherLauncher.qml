pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"

// Prototype-grade Adaptive Glassmorphism App Launcher (`Super + Space`, hybrid + monochrome).
// Lazy-mounted via Loader in shell.qml; consumes 0 FPS / 0 MB when closed.
PanelWindow {
    id: launcherWindow

    signal closeRequested()

    property string searchQuery: ""
    property string activeCategory: "all"
    property int selectedIndex: 0
    property bool entered: false
    // Focus zones for Hyprland/Niri Shift navigation: "search" | "categories" | "grid"
    property string focusZone: "search"

    readonly property int gridColumns: 4

    readonly property var categories: [
        { id: "all", icon: "\uf00a", titleKey: "cat_all" },
        { id: "favorites", icon: "\uf005", titleKey: "cat_favorites" },
        { id: "internet", icon: "\uf0ac", titleKey: "cat_internet" },
        { id: "work", icon: "\uf0b1", titleKey: "cat_work" },
        { id: "multimedia", icon: "\uf001", titleKey: "cat_multimedia" },
        { id: "graphics", icon: "\uf53f", titleKey: "cat_graphics" },
        { id: "games", icon: "\uf11b", titleKey: "cat_games" },
        { id: "system", icon: "\uf085", titleKey: "cat_system" },
        { id: "utilities", icon: "\uf0ad", titleKey: "cat_utilities" },
        { id: "other", icon: "\uf12e", titleKey: "cat_other" }
    ]

    readonly property var visibleDesktopEntries: {
        const rawEntries = DesktopEntries.applications.values
        const visible = []
        for (let i = 0; i < rawEntries.length; i++) {
            const entry = rawEntries[i]
            if (entry && !entry.noDisplay) {
                visible.push(entry)
            }
        }
        return visible
    }

    readonly property var categoryCounts: {
        const favs = AetherBridge.favoriteApps
        const counts = {
            all: 0,
            favorites: 0,
            internet: 0,
            work: 0,
            multimedia: 0,
            graphics: 0,
            games: 0,
            system: 0,
            utilities: 0,
            other: 0
        }
        const entries = launcherWindow.visibleDesktopEntries
        for (let i = 0; i < entries.length; i++) {
            const entry = entries[i]
            counts.all += 1
            if (Array.isArray(favs) && favs.indexOf(String(entry.id)) !== -1) {
                counts.favorites += 1
            }
            const bucket = launcherWindow.classifyEntryCategory(entry)
            counts[bucket] = (counts[bucket] || 0) + 1
        }
        return counts
    }

    readonly property var filteredApps: {
        const favs = AetherBridge.favoriteApps
        const q = launcherWindow.searchQuery.trim().toLowerCase()
        const cat = launcherWindow.activeCategory
        const entries = launcherWindow.visibleDesktopEntries
        const results = []

        for (let i = 0; i < entries.length; i++) {
            const entry = entries[i]
            if (!launcherWindow.matchesCategory(entry, cat, favs)) {
                continue
            }
            if (q.length > 0 && !launcherWindow.matchesQuery(entry, q)) {
                continue
            }
            results.push(entry)
        }

        results.sort(function (a, b) {
            const favA = favs.indexOf(String(a.id)) !== -1 ? 0 : 1
            const favB = favs.indexOf(String(b.id)) !== -1 ? 0 : 1
            if (favA !== favB && q.length === 0 && cat === "all") {
                return favA - favB
            }
            return String(a.name || "").localeCompare(String(b.name || ""))
        })
        return results
    }

    readonly property var selectedEntry: {
        const list = launcherWindow.filteredApps
        if (list.length === 0) {
            return null
        }
        const safeIdx = Math.max(0, Math.min(list.length - 1, launcherWindow.selectedIndex))
        return list[safeIdx]
    }

    readonly property string selectedEntryCategoryLabel: {
        if (!launcherWindow.selectedEntry) {
            return ""
        }
        const bucket = launcherWindow.classifyEntryCategory(launcherWindow.selectedEntry)
        return AetherI18n.t("cat_" + bucket)
    }

    readonly property string resolvedLauncherFetchUrl: AetherBridge.toFileUrl(
        AetherBridge.resolvedFetchAsset.length > 0
            ? AetherBridge.resolvedFetchAsset
            : AetherBridge.resolvedPetAsset
    )

    readonly property color focusedRimStart: AetherBridge.primary
    readonly property color focusedRimMid: AetherBridge.isHybridPalette
        ? AetherBridge.secondary
        : Qt.lighter(AetherBridge.primary, 1.24)
    readonly property color focusedRimEnd: AetherBridge.isHybridPalette
        ? AetherBridge.tertiary
        : Qt.darker(AetherBridge.primary, 1.24)

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:launcher"
    BackgroundEffect.blurRegion: Region {
        item: modalCard
        radius: Math.max(16, AetherBridge.geometryRounding + 2)
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    onFilteredAppsChanged: {
        if (launcherWindow.selectedIndex >= launcherWindow.filteredApps.length) {
            launcherWindow.selectedIndex = Math.max(0, launcherWindow.filteredApps.length - 1)
        }
    }

    Component.onCompleted: {
        launcherWindow.entered = true
        launcherWindow.focusZone = "search"
        searchField.focusInput()
        AetherBridge.requestPlaySound("overlay_open")
    }

    Component.onDestruction: {
        launcherFetchImage.source = ""
        launcherWindow.releaseGpuResources()
    }

    function releaseGpuResources() {
        const win = modalCard.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    function closeLauncher() {
        launcherWindow.releaseGpuResources()
        launcherWindow.closeRequested()
    }

    function resolveVerifiedIcon(candidate) {
        const name = String(candidate || "").trim()
        if (name.length === 0) {
            return ""
        }
        if (name.startsWith("file://")) {
            return name
        }
        if (name.startsWith("/")) {
            return "file://" + name
        }
        const verified = Quickshell.iconPath(name, true)
        if (verified && verified.length > 0) {
            return verified
        }
        if (Quickshell.hasThemeIcon(name)) {
            return Quickshell.iconPath(name, "")
        }
        return ""
    }

    function resolveIconSource(entry) {
        if (!entry) {
            return ""
        }
        const direct = launcherWindow.resolveVerifiedIcon(entry.icon || "")
        if (direct.length > 0) {
            return direct
        }
        const bucket = launcherWindow.classifyEntryCategory(entry)
        const fallbacks = {
            internet: "internet-web-browser",
            work: "applications-development",
            multimedia: "applications-multimedia",
            graphics: "applications-graphics",
            games: "applications-games",
            system: "applications-system",
            utilities: "applications-utilities",
            other: "application-x-executable"
        }
        return launcherWindow.resolveVerifiedIcon(fallbacks[bucket] || "application-x-executable")
    }

    function matchesQuery(entry, queryLower) {
        const name = String(entry.name || "").toLowerCase()
        const generic = String(entry.genericName || "").toLowerCase()
        const comment = String(entry.comment || "").toLowerCase()
        const idText = String(entry.id || "").toLowerCase()
        if (name.indexOf(queryLower) !== -1
            || generic.indexOf(queryLower) !== -1
            || comment.indexOf(queryLower) !== -1
            || idText.indexOf(queryLower) !== -1) {
            return true
        }
        const kw = entry.keywords
        if (kw && kw.length > 0) {
            for (let k = 0; k < kw.length; k++) {
                if (String(kw[k] || "").toLowerCase().indexOf(queryLower) !== -1) {
                    return true
                }
            }
        }
        return false
    }

    function classifyEntryCategory(entry) {
        const cats = entry.categories
        if (!cats || cats.length === 0) {
            return "other"
        }
        let hasNetwork = false
        let hasWork = false
        let hasMedia = false
        let hasGraphics = false
        let hasGame = false
        let hasSystem = false
        let hasUtility = false

        for (let i = 0; i < cats.length; i++) {
            const c = String(cats[i] || "")
            if (c === "Network") {
                hasNetwork = true
            } else if (c === "Office" || c === "Development") {
                hasWork = true
            } else if (c === "AudioVideo" || c === "Audio" || c === "Video") {
                hasMedia = true
            } else if (c === "Graphics") {
                hasGraphics = true
            } else if (c === "Game") {
                hasGame = true
            } else if (c === "System" || c === "Settings") {
                hasSystem = true
            } else if (c === "Utility") {
                hasUtility = true
            }
        }

        if (hasGame) return "games"
        if (hasNetwork) return "internet"
        if (hasWork) return "work"
        if (hasMedia) return "multimedia"
        if (hasGraphics) return "graphics"
        if (hasSystem) return "system"
        if (hasUtility) return "utilities"
        return "other"
    }

    function matchesCategory(entry, categoryId, favs) {
        if (categoryId === "all") {
            return true
        }
        if (categoryId === "favorites") {
            return Array.isArray(favs) && favs.indexOf(String(entry.id)) !== -1
        }
        return launcherWindow.classifyEntryCategory(entry) === categoryId
    }

    function launchEntry(entry) {
        if (!entry) {
            return
        }
        entry.execute()
        launcherWindow.closeLauncher()
    }

    function stepCategory(delta) {
        const list = launcherWindow.categories
        let idx = 0
        for (let i = 0; i < list.length; i++) {
            if (list[i].id === launcherWindow.activeCategory) {
                idx = i
                break
            }
        }
        const nextIdx = (idx + delta + list.length) % list.length
        launcherWindow.activeCategory = String(list[nextIdx].id)
        launcherWindow.selectedIndex = 0
    }

    function moveGridSelection(delta) {
        const total = launcherWindow.filteredApps.length
        if (total === 0) {
            return
        }
        const next = Math.max(0, Math.min(total - 1, launcherWindow.selectedIndex + delta))
        launcherWindow.selectedIndex = next
        appGrid.positionViewAtIndex(next, GridView.Contain)
    }

    function cycleFocusBackward() {
        if (searchField.inputActiveFocus || launcherWindow.focusZone === "search") {
            searchField.blurInput()
            launcherWindow.focusZone = "grid"
            launcherBackdrop.forceActiveFocus()
        } else if (launcherWindow.focusZone === "grid") {
            launcherWindow.focusZone = "categories"
            launcherBackdrop.forceActiveFocus()
        } else {
            launcherWindow.focusZone = "search"
            searchField.focusInput()
        }
    }

    function handleShiftNavigationKey(key) {
        if (key === Qt.Key_Up || key === Qt.Key_K) {
            launcherWindow.focusZone = "categories"
            launcherWindow.stepCategory(-1)
            return true
        }
        if (key === Qt.Key_Down || key === Qt.Key_J) {
            launcherWindow.focusZone = "categories"
            launcherWindow.stepCategory(1)
            return true
        }
        if (key === Qt.Key_Left || key === Qt.Key_H) {
            searchField.blurInput()
            if (launcherWindow.focusZone === "grid") {
                if ((launcherWindow.selectedIndex % launcherWindow.gridColumns) === 0) {
                    launcherWindow.focusZone = "categories"
                } else {
                    launcherWindow.moveGridSelection(-1)
                }
            } else {
                launcherWindow.focusZone = "categories"
            }
            launcherBackdrop.forceActiveFocus()
            return true
        }
        if (key === Qt.Key_Right || key === Qt.Key_L) {
            searchField.blurInput()
            if (launcherWindow.focusZone === "grid") {
                launcherWindow.moveGridSelection(1)
            } else {
                launcherWindow.focusZone = "grid"
            }
            launcherBackdrop.forceActiveFocus()
            return true
        }
        if (key === Qt.Key_Backtab) {
            launcherWindow.cycleFocusBackward()
            return true
        }
        return false
    }

    function handleNavigationKey(key) {
        if (key === Qt.Key_Tab) {
            launcherWindow.stepCategory(1)
            return
        }
        if (key === Qt.Key_Right) {
            launcherWindow.moveGridSelection(1)
        } else if (key === Qt.Key_Left) {
            launcherWindow.moveGridSelection(-1)
        } else if (key === Qt.Key_Down) {
            launcherWindow.moveGridSelection(launcherWindow.gridColumns)
        } else if (key === Qt.Key_Up) {
            launcherWindow.moveGridSelection(-launcherWindow.gridColumns)
        }
    }

    // Translucent backdrop dismissing launcher on outside click.
    Rectangle {
        id: launcherBackdrop
        anchors.fill: parent
        color: Qt.rgba(4 / 255.0, 3 / 255.0, 7 / 255.0, 0.56)
        focus: true

        Keys.onEscapePressed: launcherWindow.closeLauncher()
        Keys.onPressed: function (event) {
            const hasShift = Boolean(event.modifiers & Qt.ShiftModifier)
            if (event.key === Qt.Key_Backtab) {
                launcherWindow.cycleFocusBackward()
                event.accepted = true
                return
            }
            if (hasShift && !searchField.inputActiveFocus) {
                if (launcherWindow.handleShiftNavigationKey(event.key)) {
                    event.accepted = true
                    return
                }
            }
            if (searchField.inputActiveFocus) {
                return
            }
            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                launcherWindow.launchEntry(launcherWindow.selectedEntry)
                event.accepted = true
            } else if (event.key === Qt.Key_Tab) {
                launcherWindow.stepCategory(1)
                event.accepted = true
            } else if (event.key === Qt.Key_Slash) {
                launcherWindow.focusZone = "search"
                searchField.focusInput()
                event.accepted = true
            } else if (launcherWindow.focusZone === "categories") {
                if (event.key === Qt.Key_Up || event.key === Qt.Key_K) {
                    launcherWindow.stepCategory(-1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Down || event.key === Qt.Key_J) {
                    launcherWindow.stepCategory(1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Right || event.key === Qt.Key_L) {
                    launcherWindow.focusZone = "grid"
                    event.accepted = true
                }
            } else {
                if (event.key === Qt.Key_Right || event.key === Qt.Key_L) {
                    launcherWindow.moveGridSelection(1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Left || event.key === Qt.Key_H) {
                    launcherWindow.moveGridSelection(-1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Down || event.key === Qt.Key_J) {
                    launcherWindow.moveGridSelection(launcherWindow.gridColumns)
                    event.accepted = true
                } else if (event.key === Qt.Key_Up || event.key === Qt.Key_K) {
                    launcherWindow.moveGridSelection(-launcherWindow.gridColumns)
                    event.accepted = true
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            onClicked: launcherWindow.closeLauncher()
        }

        // Static SDF luminous modal halo (0 FPS idle).
        RectangularShadow {
            anchors.fill: modalCard
            radius: Math.max(18, AetherBridge.geometryRounding + 2)
            blur: 32
            spread: 2
            color: AetherBridge.luminousHalo
            opacity: launcherWindow.entered ? 0.92 : 0.0

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
        }

        // Centered Prototype-Grade Adaptive Glassmorphism Modal.
        Item {
            id: modalCard
            anchors.centerIn: parent
            width: Math.min(parent.width - 48, 1080)
            height: Math.min(parent.height - 52, 712)
            opacity: launcherWindow.entered ? 1.0 : 0.0
            scale: launcherWindow.entered ? 1.0 : 0.96

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }

            // Luminous diagonal adaptive outer rim (primary -> secondary -> tertiary/transparent).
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

                // Deep dark translucent obsidian glass backdrop.
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop {
                            position: 0.0
                            color: Qt.rgba(
                                AetherBridge.surfaceContainerColor.r * 0.65,
                                AetherBridge.surfaceContainerColor.g * 0.65,
                                AetherBridge.surfaceContainerColor.b * 0.72,
                                0.84
                            )
                        }
                        GradientStop {
                            position: 1.0
                            color: Qt.rgba(
                                AetherBridge.surfaceColor.r * 0.62,
                                AetherBridge.surfaceColor.g * 0.62,
                                AetherBridge.surfaceColor.b * 0.70,
                                0.92
                            )
                        }
                    }
                }

                // Specular 1px top crystal highlight (#ffffff at 15%).
                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.leftMargin: 22
                    anchors.rightMargin: 22
                    height: 1
                    color: Qt.rgba(1.0, 1.0, 1.0, 0.15)
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: function (mouse) { mouse.accepted = true }
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 18
                    spacing: 14

                    // =========================================================
                    // 1. TOP HEADER: A-Glass Box + Title/Subtitle | Pill Search | Super+Space + Min + Close
                    // =========================================================
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 14

                        // Stylized 'A' glass badge with gradient rim.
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
                                color: Qt.rgba(
                                    AetherBridge.surfaceColor.r * 0.55,
                                    AetherBridge.surfaceColor.g * 0.55,
                                    AetherBridge.surfaceColor.b * 0.65,
                                    0.88
                                )

                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.leftMargin: 6
                                    anchors.rightMargin: 6
                                    height: 1
                                    color: Qt.rgba(1.0, 1.0, 1.0, 0.18)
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
                                text: "Todas las Aplicaciones"
                                color: "#ffffff"
                                font.pixelSize: 15
                                font.bold: true
                            }

                            Text {
                                text: "Explora y ejecuta tus aplicaciones"
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                            }
                        }

                        Item { Layout.preferredWidth: 10 }

                        // Center dark pill search bar.
                        AetherSearchField {
                            id: searchField
                            Layout.fillWidth: true
                            implicitHeight: 38
                            text: launcherWindow.searchQuery
                            placeholderText: "Buscar aplicaciones..."
                            onQueryEdited: function (newText) {
                                launcherWindow.searchQuery = newText
                                launcherWindow.selectedIndex = 0
                            }
                            onAccepted: launcherWindow.launchEntry(launcherWindow.selectedEntry)
                            onEscapePressed: launcherWindow.closeLauncher()
                            onNavigationKeyPressed: function (key) {
                                launcherWindow.handleNavigationKey(key)
                            }
                            onShiftNavigationKeyPressed: function (key) {
                                launcherWindow.handleShiftNavigationKey(key)
                            }
                        }

                        // Right shortcut pill badge (`Super + Space`).
                        Rectangle {
                            implicitWidth: shortcutRow.implicitWidth + 20
                            implicitHeight: 30
                            radius: 15
                            color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.16)
                            border.width: 1
                            border.color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.45)

                            RowLayout {
                                id: shortcutRow
                                anchors.centerIn: parent
                                spacing: 6

                                Text {
                                    text: "\uf11c"
                                    color: AetherBridge.primary
                                    font.pixelSize: 11
                                }

                                Text {
                                    text: "Super + Space"
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 11
                                    font.bold: true
                                }
                            }
                        }

                        // Minimize button (−)
                        Rectangle {
                            implicitWidth: 30
                            implicitHeight: 30
                            radius: 15
                            color: minMouse.containsMouse ? AetherBridge.primarySubtle : Qt.rgba(1, 1, 1, 0.05)
                            border.width: 1
                            border.color: minMouse.containsMouse ? AetherBridge.primary : Qt.rgba(1, 1, 1, 0.10)

                            Text {
                                anchors.centerIn: parent
                                text: "\uf068"
                                color: minMouse.containsMouse ? "#ffffff" : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                            }

                            MouseArea {
                                id: minMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: launcherWindow.closeLauncher()
                            }
                        }

                        // Close button (×)
                        Rectangle {
                            implicitWidth: 30
                            implicitHeight: 30
                            radius: 15
                            color: closeMouse.containsMouse ? Qt.rgba(0.94, 0.27, 0.27, 0.26) : Qt.rgba(1, 1, 1, 0.05)
                            border.width: 1
                            border.color: closeMouse.containsMouse ? AetherBridge.dangerColor : Qt.rgba(1, 1, 1, 0.10)

                            Text {
                                anchors.centerIn: parent
                                text: "\uf00d"
                                color: closeMouse.containsMouse ? "#ffffff" : AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                            }

                            MouseArea {
                                id: closeMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: launcherWindow.closeLauncher()
                            }
                        }
                    }

                    // =========================================================
                    // 2. BODY: Left Sidebar (Categories + Fetch Mascot Card) + 4-Col Grid
                    // =========================================================
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 14

                        // Left Sidebar Column (Categories + Lower-Left Fetch Mascot Card).
                        ColumnLayout {
                            id: sidebarColumn
                            Layout.preferredWidth: 230
                            Layout.minimumWidth: 210
                            Layout.maximumWidth: 250
                            Layout.fillWidth: false
                            Layout.fillHeight: true
                            spacing: 10

                            // Categories Glass Panel.
                            ClippingRectangle {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                radius: 16
                                color: Qt.rgba(AetherBridge.surfaceColor.r * 0.55, AetherBridge.surfaceColor.g * 0.55, AetherBridge.surfaceColor.b * 0.65, 0.56)
                                contentUnderBorder: true
                                border.width: 1
                                border.color: launcherWindow.focusZone === "categories"
                                    ? AetherBridge.primary
                                    : AetherBridge.outline

                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    height: 1
                                    color: Qt.rgba(1.0, 1.0, 1.0, 0.14)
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
                                            model: launcherWindow.categories

                                            Rectangle {
                                                id: catItem
                                                required property var modelData
                                                required property int index
                                                readonly property string catId: String(catItem.modelData.id)
                                                readonly property bool selected: launcherWindow.activeCategory === catItem.catId
                                                readonly property int itemCount: Number(launcherWindow.categoryCounts[catItem.catId] || 0)
                                                readonly property color catAccent: AetherBridge.accentAt(catItem.index)

                                                Layout.fillWidth: true
                                                implicitHeight: 33
                                                radius: 10
                                                color: "transparent"

                                                // Active horizontal glass gradient (harmonic category accent -> transparent).
                                                Rectangle {
                                                    anchors.fill: parent
                                                    radius: 10
                                                    opacity: catItem.selected ? 1.0 : (catMouse.containsMouse ? 0.45 : 0.0)
                                                    gradient: Gradient {
                                                        orientation: Gradient.Horizontal
                                                        GradientStop {
                                                            position: 0.0
                                                            color: Qt.rgba(catItem.catAccent.r, catItem.catAccent.g, catItem.catAccent.b, 0.34)
                                                        }
                                                        GradientStop {
                                                            position: 0.72
                                                            color: Qt.rgba(AetherBridge.accentAt(catItem.index + 1).r, AetherBridge.accentAt(catItem.index + 1).g, AetherBridge.accentAt(catItem.index + 1).b, 0.14)
                                                        }
                                                        GradientStop { position: 1.0; color: "transparent" }
                                                    }

                                                    Behavior on opacity {
                                                        NumberAnimation { duration: AetherBridge.effectiveMotionMs }
                                                    }
                                                }

                                                // Crisp 3px vertical left indicator bar on active category.
                                                Rectangle {
                                                    anchors.left: parent.left
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    width: 3
                                                    height: catItem.selected ? 20 : 0
                                                    radius: 2
                                                    color: catItem.catAccent

                                                    Behavior on height {
                                                        NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
                                                    }
                                                }

                                                RowLayout {
                                                    anchors.fill: parent
                                                    anchors.leftMargin: 11
                                                    anchors.rightMargin: 8
                                                    spacing: 8

                                                    Text {
                                                        text: String(catItem.modelData.icon)
                                                        color: catItem.selected
                                                            ? catItem.catAccent
                                                            : (AetherBridge.isHybridPalette ? Qt.rgba(catItem.catAccent.r, catItem.catAccent.g, catItem.catAccent.b, 0.85) : AetherBridge.onSurfaceMuted)
                                                        font.pixelSize: 13
                                                        Layout.preferredWidth: 18
                                                        horizontalAlignment: Text.AlignHCenter
                                                    }

                                                    Text {
                                                        Layout.fillWidth: true
                                                        text: AetherI18n.t(String(catItem.modelData.titleKey))
                                                        color: catItem.selected ? "#ffffff" : AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 12
                                                        font.bold: catItem.selected
                                                        elide: Text.ElideRight
                                                    }

                                                    // Circular dark count pill on right.
                                                    Rectangle {
                                                        implicitWidth: Math.max(24, countLabel.implicitWidth + 10)
                                                        implicitHeight: 19
                                                        radius: 9.5
                                                        color: catItem.selected
                                                            ? Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.30)
                                                            : Qt.rgba(1.0, 1.0, 1.0, 0.08)
                                                        border.width: catItem.selected ? 1 : 0
                                                        border.color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.55)

                                                        Text {
                                                            id: countLabel
                                                            anchors.centerIn: parent
                                                            text: String(catItem.itemCount)
                                                            color: catItem.selected ? "#ffffff" : AetherBridge.onSurfaceMuted
                                                            font.pixelSize: 10
                                                            font.bold: catItem.selected
                                                            font.features: ({ "tnum": 1 })
                                                        }
                                                    }
                                                }

                                                MouseArea {
                                                    id: catMouse
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: {
                                                        launcherWindow.activeCategory = catItem.catId
                                                        launcherWindow.selectedIndex = 0
                                                        launcherWindow.focusZone = "grid"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Lower-Left dark_glass Fetch Mascot Card (below "Otros", ~88% centered resolvedFetchAsset).
                            Item {
                                id: launcherMascotCard
                                Layout.fillWidth: true
                                Layout.preferredHeight: 140
                                Layout.minimumHeight: 140
                                Layout.maximumHeight: 140

                                function reloadLauncherFetch() {
                                    launcherFetchImage.source = ""
                                    const nextUrl = launcherWindow.resolvedLauncherFetchUrl
                                    if (nextUrl.length > 0) {
                                        Qt.callLater(function () {
                                            if (launcherWindow.resolvedLauncherFetchUrl === nextUrl) {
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

                                // 1px diagonal outer rim (primary -> borderEndAccent -> transparent).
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
                                    color: Qt.rgba(
                                        AetherBridge.surfaceColor.r * 0.42,
                                        AetherBridge.surfaceColor.g * 0.42,
                                        AetherBridge.surfaceColor.b * 0.50,
                                        0.76
                                    )
                                    contentUnderBorder: true

                                    // 1px top crystal specular highlight (#ffffff at 15%).
                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 12
                                        height: 1
                                        color: Qt.rgba(1.0, 1.0, 1.0, 0.15)
                                    }

                                    // Centered soft radial glow mixing primary & secondary.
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

                                    // Centered terminal fetch avatar (~88% of card, PreserveAspectFit).
                                    AnimatedImage {
                                        id: launcherFetchImage
                                        anchors.fill: parent
                                        anchors.margins: Math.max(4, Math.round(Math.min(parent.width, parent.height) * 0.06))
                                        visible: launcherWindow.resolvedLauncherFetchUrl.length > 0 && status !== Image.Error
                                        playing: launcherWindow.visible && status === Image.Ready && String(source).length > 0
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

                        // 4-Column Application Grid.
                        Item {
                            id: gridContainer
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.minimumWidth: 400

                            Text {
                                visible: launcherWindow.filteredApps.length === 0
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
                                cellWidth: Math.max(100, Math.floor(width / 4))
                                cellHeight: Math.max(146, Math.floor((height - 6) / 3))
                                model: launcherWindow.filteredApps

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

                                    readonly property bool isSelected: tileWrapper.index === launcherWindow.selectedIndex
                                    readonly property bool isHovered: tileMouse.containsMouse
                                    readonly property bool isFavorite: AetherBridge.isFavoriteApp(
                                        tileWrapper.modelData ? tileWrapper.modelData.id : ""
                                    )
                                    readonly property string iconSource: launcherWindow.resolveIconSource(
                                        tileWrapper.modelData
                                    )

                                    width: appGrid.cellWidth
                                    height: appGrid.cellHeight

                                    // Soft glow behind focused app card (0 FPS static SDF).
                                    RectangularShadow {
                                        visible: tileWrapper.isSelected
                                        anchors.fill: appCardOuter
                                        radius: 16
                                        blur: 20
                                        spread: 1
                                        opacity: 0.72
                                        color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.44)
                                    }

                                    Item {
                                        id: appCardOuter
                                        anchors.fill: parent
                                        anchors.margins: 6

                                        // Adaptive outer border: luminous 2px hybrid/mono gradient when selected, subtle 1px rim otherwise.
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
                                                    GradientStop { position: 0.0; color: launcherWindow.focusedRimStart }
                                                    GradientStop { position: 1.0; color: launcherWindow.focusedRimEnd }
                                                }
                                            }

                                            Behavior on opacity { NumberAnimation { duration: 150 } }
                                        }

                                        ClippingRectangle {
                                            anchors.fill: parent
                                            anchors.margins: tileWrapper.isSelected ? 2 : 1
                                            radius: tileWrapper.isSelected ? 14 : 15
                                            color: "transparent"
                                            contentUnderBorder: true

                                            // Dark translucent glass card fill with subtle active theme wash.
                                            Rectangle {
                                                anchors.fill: parent
                                                gradient: Gradient {
                                                    GradientStop {
                                                        position: 0.0
                                                        color: tileWrapper.isSelected
                                                            ? Qt.rgba(
                                                                AetherBridge.primary.r * 0.32 + AetherBridge.surfaceContainerColor.r * 0.68,
                                                                AetherBridge.primary.g * 0.32 + AetherBridge.surfaceContainerColor.g * 0.68,
                                                                AetherBridge.primary.b * 0.32 + AetherBridge.surfaceContainerColor.b * 0.68,
                                                                0.86
                                                            )
                                                            : Qt.rgba(
                                                                AetherBridge.surfaceContainerColor.r * 0.72,
                                                                AetherBridge.surfaceContainerColor.g * 0.72,
                                                                AetherBridge.surfaceContainerColor.b * 0.80,
                                                                0.66
                                                            )
                                                    }
                                                    GradientStop {
                                                        position: 1.0
                                                        color: Qt.rgba(
                                                            AetherBridge.surfaceColor.r * 0.65,
                                                            AetherBridge.surfaceColor.g * 0.65,
                                                            AetherBridge.surfaceColor.b * 0.72,
                                                            0.82
                                                        )
                                                    }
                                                }
                                            }

                                            // Top 1px specular glass sheen.
                                            Rectangle {
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.top: parent.top
                                                anchors.leftMargin: 12
                                                anchors.rightMargin: 12
                                                height: 1
                                                color: Qt.rgba(1.0, 1.0, 1.0, tileWrapper.isSelected ? 0.24 : 0.14)
                                            }

                                            // Top-Left "Destacado ★" pill badge on selected card.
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
                                                color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.28)
                                                border.width: 1
                                                border.color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.65)

                                                RowLayout {
                                                    id: featuredRow
                                                    anchors.centerIn: parent
                                                    spacing: 4

                                                    Text {
                                                        text: "Destacado"
                                                        color: "#ffffff"
                                                        font.pixelSize: 9
                                                        font.bold: true
                                                    }
                                                    Text {
                                                        text: "\uf005"
                                                        color: AetherBridge.isHybridPalette ? AetherBridge.secondary : AetherBridge.primary
                                                        font.pixelSize: 8
                                                    }
                                                }
                                            }

                                            // Top-Right favorite star toggle (☆ / ★).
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
                                                    color: tileWrapper.isFavorite ? AetherBridge.primary : AetherBridge.onSurfaceMuted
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

                                                // Centered app icon.
                                                Item {
                                                    Layout.alignment: Qt.AlignHCenter
                                                    Layout.topMargin: 6
                                                    implicitWidth: 50
                                                    implicitHeight: 50

                                                    IconImage {
                                                        visible: tileWrapper.iconSource.length > 0
                                                        anchors.centerIn: parent
                                                        implicitSize: 48
                                                        asynchronous: true
                                                        mipmap: true
                                                        source: tileWrapper.iconSource
                                                    }

                                                    Rectangle {
                                                        visible: tileWrapper.iconSource.length === 0
                                                        anchors.fill: parent
                                                        radius: 12
                                                        color: AetherBridge.primarySubtle
                                                        border.width: 1
                                                        border.color: AetherBridge.outline

                                                        Text {
                                                            anchors.centerIn: parent
                                                            text: "\uf2d0"
                                                            color: AetherBridge.primary
                                                            font.pixelSize: 20
                                                        }
                                                    }
                                                }

                                                Item { Layout.fillHeight: true }

                                                // Bold app name.
                                                Text {
                                                    Layout.fillWidth: true
                                                    text: tileWrapper.modelData && tileWrapper.modelData.name
                                                        ? String(tileWrapper.modelData.name)
                                                        : ""
                                                    color: "#ffffff"
                                                    font.pixelSize: 12
                                                    font.bold: true
                                                    elide: Text.ElideRight
                                                }

                                                // Description (1-line truncated) + circular chevron '>' button.
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    spacing: 6

                                                    Text {
                                                        Layout.fillWidth: true
                                                        text: {
                                                            const e = tileWrapper.modelData
                                                            if (!e) return ""
                                                            if (e.comment && String(e.comment).length > 0) {
                                                                return String(e.comment)
                                                            }
                                                            if (e.genericName && String(e.genericName).length > 0) {
                                                                return String(e.genericName)
                                                            }
                                                            return AetherI18n.t("launcher_no_desc")
                                                        }
                                                        color: AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 10
                                                        elide: Text.ElideRight
                                                    }

                                                    Rectangle {
                                                        implicitWidth: 20
                                                        implicitHeight: 20
                                                        radius: 10
                                                        color: tileWrapper.isSelected
                                                            ? Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.25)
                                                            : Qt.rgba(1.0, 1.0, 1.0, 0.06)
                                                        border.width: 1
                                                        border.color: tileWrapper.isSelected
                                                            ? AetherBridge.primary
                                                            : Qt.rgba(1.0, 1.0, 1.0, 0.14)

                                                        Text {
                                                            anchors.centerIn: parent
                                                            text: "\uf105"
                                                            color: tileWrapper.isSelected ? "#ffffff" : AetherBridge.onSurfaceMuted
                                                            font.pixelSize: 10
                                                        }
                                                    }
                                                }
                                            }

                                            MouseArea {
                                                id: tileMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                cursorShape: Qt.PointingHandCursor
                                                onEntered: {
                                                    launcherWindow.selectedIndex = tileWrapper.index
                                                }
                                                onClicked: {
                                                    launcherWindow.selectedIndex = tileWrapper.index
                                                    launcherWindow.launchEntry(tileWrapper.modelData)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // =========================================================
                    // 3. BOTTOM DETAIL & EXECUTION FOOTER BAR
                    // =========================================================
                    Item {
                        Layout.fillWidth: true
                        implicitHeight: 68

                        // Outer diagonal rim gradient.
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
                            color: Qt.rgba(
                                AetherBridge.surfaceColor.r * 0.58,
                                AetherBridge.surfaceColor.g * 0.58,
                                AetherBridge.surfaceColor.b * 0.68,
                                0.84
                            )
                            contentUnderBorder: true

                            // Top 1px crystal reflection.
                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.leftMargin: 16
                                anchors.rightMargin: 16
                                height: 1
                                color: Qt.rgba(1.0, 1.0, 1.0, 0.15)
                            }

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 14
                                anchors.rightMargin: 14
                                spacing: 14

                                // Selected app icon.
                                Item {
                                    implicitWidth: 42
                                    implicitHeight: 42

                                    readonly property string detailIcon: launcherWindow.resolveIconSource(
                                        launcherWindow.selectedEntry
                                    )

                                    IconImage {
                                        visible: parent.detailIcon.length > 0
                                        anchors.centerIn: parent
                                        implicitSize: 40
                                        asynchronous: true
                                        mipmap: true
                                        source: parent.detailIcon
                                    }

                                    Rectangle {
                                        visible: parent.detailIcon.length === 0
                                        anchors.fill: parent
                                        radius: 10
                                        color: AetherBridge.primarySubtle
                                        border.width: 1
                                        border.color: AetherBridge.outline

                                        Text {
                                            anchors.centerIn: parent
                                            text: "\uf2d0"
                                            color: AetherBridge.primary
                                            font.pixelSize: 18
                                        }
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 3

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8

                                        Text {
                                            text: launcherWindow.selectedEntry
                                                ? String(launcherWindow.selectedEntry.name || "")
                                                : AetherI18n.t("launcher_empty")
                                            color: "#ffffff"
                                            font.pixelSize: 14
                                            font.bold: true
                                            elide: Text.ElideRight
                                            Layout.maximumWidth: 280
                                        }

                                        // Category pill chip (e.g. Utilidades).
                                        Rectangle {
                                            visible: launcherWindow.selectedEntryCategoryLabel.length > 0
                                            implicitWidth: catChipText.implicitWidth + 16
                                            implicitHeight: 21
                                            radius: 10.5
                                            color: AetherBridge.isHybridPalette
                                                ? AetherBridge.secondarySubtle
                                                : AetherBridge.primarySubtle
                                            border.width: 1
                                            border.color: AetherBridge.isHybridPalette
                                                ? Qt.rgba(AetherBridge.secondary.r, AetherBridge.secondary.g, AetherBridge.secondary.b, 0.55)
                                                : AetherBridge.outline

                                            Text {
                                                id: catChipText
                                                anchors.centerIn: parent
                                                text: launcherWindow.selectedEntryCategoryLabel
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 10
                                                font.bold: true
                                            }
                                        }

                                        Item { Layout.fillWidth: true }
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: {
                                            const e = launcherWindow.selectedEntry
                                            if (!e) return ""
                                            if (e.comment && String(e.comment).length > 0) {
                                                return String(e.comment)
                                            }
                                            if (e.genericName && String(e.genericName).length > 0) {
                                                return String(e.genericName)
                                            }
                                            return AetherI18n.t("launcher_no_desc")
                                        }
                                        color: AetherBridge.onSurfaceMuted
                                        font.pixelSize: 11
                                        elide: Text.ElideRight
                                    }
                                }

                                // Luminous gradient pill "▶ Ejecutar" button.
                                Item {
                                    implicitWidth: launchBtnRow.implicitWidth + 34
                                    implicitHeight: 38
                                    opacity: launcherWindow.selectedEntry !== null ? 1.0 : 0.45

                                    RectangularShadow {
                                        visible: launcherWindow.selectedEntry !== null
                                        anchors.fill: launchPillRect
                                        radius: 19
                                        blur: launchMouse.containsMouse ? 20 : 14
                                        spread: 1
                                        color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.55)
                                    }

                                    Rectangle {
                                        id: launchPillRect
                                        anchors.fill: parent
                                        radius: 19
                                        scale: launchMouse.pressed ? 0.96 : (launchMouse.containsMouse ? 1.03 : 1.0)
                                        gradient: Gradient {
                                            orientation: Gradient.Horizontal
                                            GradientStop { position: 0.0; color: AetherBridge.primary }
                                            GradientStop {
                                                position: 1.0
                                                color: AetherBridge.isHybridPalette
                                                    ? AetherBridge.gradientEndAccent
                                                    : Qt.lighter(AetherBridge.primary, 1.22)
                                            }
                                        }

                                        // Top 1px pill specular highlight.
                                        Rectangle {
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.top: parent.top
                                            anchors.leftMargin: 12
                                            anchors.rightMargin: 12
                                            anchors.topMargin: 1
                                            height: 1
                                            color: Qt.rgba(1.0, 1.0, 1.0, 0.30)
                                        }

                                        Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }

                                        RowLayout {
                                            id: launchBtnRow
                                            anchors.centerIn: parent
                                            spacing: 8

                                            Text {
                                                text: "\uf04b"
                                                color: AetherBridge.surfaceColor
                                                font.pixelSize: 11
                                            }

                                            Text {
                                                text: "Ejecutar"
                                                color: AetherBridge.surfaceColor
                                                font.pixelSize: 12
                                                font.bold: true
                                            }
                                        }

                                        MouseArea {
                                            id: launchMouse
                                            anchors.fill: parent
                                            enabled: launcherWindow.selectedEntry !== null
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: launcherWindow.launchEntry(launcherWindow.selectedEntry)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
