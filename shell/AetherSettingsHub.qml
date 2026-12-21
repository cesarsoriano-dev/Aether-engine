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
import "hub/HubSearchIndex.js" as HubSearchIndex

// Premium Adaptive Glassmorphism Settings Hub (Super + Enter).
// Thin container mounting ONLY the active tab via asynchronous Loader; 0 FPS and ~0 MB when closed.
PanelWindow {
    id: hubWindow

    signal closeRequested()
    signal openToolRequested(string toolUrl)

    property string activeSection: "dashboard"
    property string hubFocusZone: "sidebar"
    property string searchQuery: ""
    property bool entered: false

    readonly property var sections: HubSearchIndex.SECTIONS
    readonly property string activeTabSource: HubSearchIndex.sourceForSection(hubWindow.activeSection)
    readonly property var filteredSearchResults: HubSearchIndex.filterCatalog(
        hubWindow.searchQuery,
        function (key) { return AetherI18n.t(key) }
    )

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:hub"
    BackgroundEffect.blurRegion: Region {
        item: modalCard
        radius: AetherBridge.geometryRounding
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Component.onCompleted: {
        hubWindow.entered = true
        if (AetherBridge.requestedHubSection.length > 0) {
            hubWindow.activeSection = AetherBridge.requestedHubSection
            AetherBridge.requestedHubSection = ""
        }
        AetherBridge.requestFullSnapshot()
        searchField.focusInput()
        AetherBridge.requestPlaySound("overlay_open")
    }

    Connections {
        target: AetherBridge
        function onRequestedHubSectionChanged() {
            if (AetherBridge.requestedHubSection.length > 0) {
                hubWindow.selectSection(AetherBridge.requestedHubSection)
                AetherBridge.requestedHubSection = ""
            }
        }
    }

    Component.onDestruction: {
        hubWindow.releaseGpuResources()
    }

    function releaseGpuResources() {
        activeTabLoader.active = false
        activeTabLoader.source = ""
        const win = modalCard.Window.window
        if (win) {
            win.releaseResources()
        }
        gc()
    }

    function closeHub() {
        hubWindow.releaseGpuResources()
        hubWindow.closeRequested()
    }

    function selectSection(sectionId) {
        hubWindow.activeSection = sectionId
        hubWindow.searchQuery = ""
        rightFlickable.contentY = 0
    }

    function launchTool(toolUrl) {
        hubWindow.releaseGpuResources()
        hubWindow.openToolRequested(toolUrl)
    }

    function stepSection(delta) {
        const list = hubWindow.sections
        if (!Array.isArray(list) || list.length === 0) {
            return
        }
        let idx = 0
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].id) === hubWindow.activeSection) {
                idx = i
                break
            }
        }
        const nextIdx = ((idx + delta) % list.length + list.length) % list.length
        hubWindow.selectSection(String(list[nextIdx].id))
    }

    function cycleHubFocusBackward() {
        if (searchField.inputActiveFocus || hubWindow.hubFocusZone === "search") {
            searchField.blurInput()
            hubWindow.hubFocusZone = "content"
            backdrop.forceActiveFocus()
        } else if (hubWindow.hubFocusZone === "content") {
            hubWindow.hubFocusZone = "sidebar"
            backdrop.forceActiveFocus()
        } else {
            hubWindow.hubFocusZone = "search"
            searchField.focusInput()
        }
    }

    function handleHubShiftKey(key) {
        if (key === Qt.Key_Up || key === Qt.Key_K) {
            hubWindow.hubFocusZone = "sidebar"
            hubWindow.stepSection(-1)
            return true
        }
        if (key === Qt.Key_Down || key === Qt.Key_J) {
            hubWindow.hubFocusZone = "sidebar"
            hubWindow.stepSection(1)
            return true
        }
        if (key === Qt.Key_Left || key === Qt.Key_H) {
            searchField.blurInput()
            hubWindow.hubFocusZone = "sidebar"
            backdrop.forceActiveFocus()
            return true
        }
        if (key === Qt.Key_Right || key === Qt.Key_L) {
            searchField.blurInput()
            hubWindow.hubFocusZone = "content"
            backdrop.forceActiveFocus()
            return true
        }
        if (key === Qt.Key_Backtab) {
            hubWindow.cycleHubFocusBackward()
            return true
        }
        return false
    }

    // Translucent backdrop dismissing the hub when clicked outside.
    Rectangle {
        id: backdrop
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.48)
        focus: true

        Keys.onEscapePressed: hubWindow.closeHub()
        Keys.onPressed: function (event) {
            const hasShift = Boolean(event.modifiers & Qt.ShiftModifier)
            if (event.key === Qt.Key_Backtab) {
                hubWindow.cycleHubFocusBackward()
                event.accepted = true
                return
            }
            if (hasShift && !searchField.inputActiveFocus) {
                if (hubWindow.handleHubShiftKey(event.key)) {
                    event.accepted = true
                    return
                }
            }
            if (!searchField.inputActiveFocus && hubWindow.hubFocusZone === "content") {
                if (event.key === Qt.Key_Down || event.key === Qt.Key_J) {
                    rightFlickable.contentY = Math.min(
                        Math.max(0, rightFlickable.contentHeight - rightFlickable.height),
                        rightFlickable.contentY + 96
                    )
                    event.accepted = true
                } else if (event.key === Qt.Key_Up || event.key === Qt.Key_K) {
                    rightFlickable.contentY = Math.max(0, rightFlickable.contentY - 96)
                    event.accepted = true
                }
            } else if (!searchField.inputActiveFocus && hubWindow.hubFocusZone === "sidebar") {
                if (event.key === Qt.Key_Down) {
                    hubWindow.stepSection(1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Up) {
                    hubWindow.stepSection(-1)
                    event.accepted = true
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            onClicked: hubWindow.closeHub()
        }

        // Static SDF luminous modal halo (0 FPS idle).
        RectangularShadow {
            anchors.fill: modalCard
            radius: AetherBridge.geometryRounding
            blur: 28
            spread: 2
            color: AetherBridge.luminousHalo
            opacity: hubWindow.entered ? 0.9 : 0.0

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
        }

        // Main Floating Adaptive Glassmorphism Shell Container with Specular Rim Light.
        Item {
            id: modalCard
            anchors.centerIn: parent
            width: Math.min(parent.width - 56, 1020)
            height: Math.min(parent.height - 56, 668)
            opacity: hubWindow.entered ? 1.0 : 0.0
            scale: hubWindow.entered ? 1.0 : 0.96

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }

            // Subtle diagonal outer rim gradient (primary -> secondary/mono -> transparent).
            Rectangle {
                anchors.fill: parent
                radius: AetherBridge.geometryRounding
                opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.62 : 0.42
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: AetherBridge.primary }
                    GradientStop { position: 0.58; color: AetherBridge.borderEndAccent }
                    GradientStop { position: 1.0; color: "transparent" }
                }

                Rectangle {
                    anchors.fill: parent
                    radius: parent.radius
                    opacity: 0.52
                    gradient: Gradient {
                        orientation: Gradient.Vertical
                        GradientStop { position: 0.0; color: AetherBridge.primary }
                        GradientStop { position: 0.58; color: AetherBridge.borderEndAccent }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                }
            }

            ClippingRectangle {
                id: modalInnerFrame
                anchors.fill: parent
                anchors.margins: 1
                radius: Math.max(0, AetherBridge.geometryRounding - 1)
                color: "transparent"
                contentUnderBorder: true

                // Dark translucent glass background gradient.
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: AetherBridge.glassSurfaceTop }
                        GradientStop { position: 1.0; color: AetherBridge.glassSurfaceBottom }
                    }
                }

                // Specular 1px top crystal sheen (#ffffff at 15% opacity in dark mode).
                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.leftMargin: 18
                    anchors.rightMargin: 18
                    height: 1
                    color: AetherBridge.themeMode === "light"
                        ? Qt.rgba(1.0, 1.0, 1.0, 0.35)
                        : Qt.rgba(1.0, 1.0, 1.0, 0.15)
                }

                // Prevent clicks inside modal from dismissing via backdrop.
                MouseArea {
                    anchors.fill: parent
                    onClicked: function (mouse) {
                        mouse.accepted = true
                    }
                }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 18
                spacing: 14

                // Minimalist Header: Logo + Title | Search Field + Esc Chip + Close.
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    AetherLogo {
                        size: 34
                    }

                    ColumnLayout {
                        spacing: 1

                        Text {
                            text: AetherI18n.t("hub_title")
                            color: AetherBridge.onSurface
                            font.pixelSize: 16
                            font.bold: true
                        }

                        Text {
                            text: AetherBridge.activeTheme
                                + "  ·  " + AetherBridge.keyboardLayout.toUpperCase()
                                + "  ·  " + AetherBridge.performanceProfile
                            color: AetherBridge.primary
                            font.pixelSize: 11
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                    }

                    AetherSearchField {
                        id: searchField
                        Layout.preferredWidth: 330
                        text: hubWindow.searchQuery
                        placeholderText: AetherI18n.t("search_placeholder")
                        onQueryEdited: function (newText) {
                            hubWindow.searchQuery = newText
                        }
                        onEscapePressed: hubWindow.closeHub()
                        onShiftNavigationKeyPressed: function (key) {
                            hubWindow.handleHubShiftKey(key)
                        }
                        onAccepted: {
                            if (hubWindow.filteredSearchResults.length > 0) {
                                hubWindow.selectSection(hubWindow.filteredSearchResults[0].section)
                            }
                        }
                    }

                    AetherButton {
                        text: "Esc"
                        variant: "secondary"
                        horizontalPadding: 10
                        onClicked: hubWindow.closeHub()
                    }

                    AetherButton {
                        icon: "\uf00d"
                        variant: "ghost"
                        horizontalPadding: 10
                        onClicked: hubWindow.closeHub()
                    }
                }

                // Inline non-fatal IPC error banner.
                AetherGlassCard {
                    visible: AetherBridge.lastErrorMessage.length > 0
                    Layout.fillWidth: true
                    implicitHeight: 44
                    padding: 10
                    customBorderColor: AetherBridge.warningColor

                    RowLayout {
                        anchors.fill: parent
                        spacing: 10

                        AetherIconLabel {
                            icon: "\uf071"
                            text: AetherBridge.lastErrorMessage
                            iconColor: AetherBridge.warningColor
                            textColor: AetherBridge.warningColor
                            fontSize: 12
                            fillText: true
                            Layout.fillWidth: true
                        }

                        AetherButton {
                            text: "OK"
                            variant: "ghost"
                            implicitHeight: 26
                            onClicked: AetherBridge.lastErrorMessage = ""
                        }
                    }
                }

                // Split Body: Expressive Sidebar + Scrollable Viewport.
                RowLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 16

                    // Left Navigation Sidebar with Bottom Ambient Wallpaper Vignette.
                    ClippingRectangle {
                        Layout.preferredWidth: 238
                        Layout.fillHeight: true
                        radius: Math.max(8, AetherBridge.geometryRounding - 4)
                        color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.52)
                        contentUnderBorder: true
                        border.width: 1
                        border.color: AetherBridge.outline

                        // Bottom ambient wallpaper vignette fading smoothly upwards (0 FPS static).
                        Item {
                            visible: AetherBridge.activeWallpaperThumb.length > 0
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            height: 128

                            Image {
                                anchors.fill: parent
                                source: AetherBridge.activeWallpaperThumb
                                fillMode: Image.PreserveAspectCrop
                                asynchronous: true
                                cache: false
                                opacity: 0.34
                            }

                            Rectangle {
                                anchors.fill: parent
                                gradient: Gradient {
                                    GradientStop { position: 0.0; color: AetherBridge.glassSurfaceBottom }
                                    GradientStop { position: 0.55; color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.55) }
                                    GradientStop { position: 1.0; color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.85) }
                                }
                            }
                        }

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 6

                            Repeater {
                                model: hubWindow.sections

                                Rectangle {
                                    id: navItem
                                    required property var modelData
                                    readonly property bool selected: hubWindow.activeSection === navItem.modelData.id
                                        && hubWindow.searchQuery.trim().length === 0

                                    Layout.fillWidth: true
                                    implicitHeight: 46
                                    radius: Math.max(6, AetherBridge.geometryRounding - 6)
                                    color: "transparent"

                                    // Horizontal luminous primary gradient when active.
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: parent.radius
                                        opacity: navItem.selected ? 1.0 : (navHover.containsMouse ? 0.45 : 0.0)
                                        gradient: Gradient {
                                            orientation: Gradient.Horizontal
                                            GradientStop { position: 0.0; color: AetherBridge.primaryGlow }
                                            GradientStop { position: 1.0; color: "transparent" }
                                        }

                                        Behavior on opacity {
                                            NumberAnimation { duration: 160 }
                                        }
                                    }

                                    // Bright 3px left indicator bar on active section.
                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 3
                                        height: navItem.selected ? 26 : 0
                                        radius: 2
                                        color: AetherBridge.primary

                                        Behavior on height {
                                            NumberAnimation { duration: 160; easing.type: Easing.OutCubic }
                                        }
                                    }

                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 10
                                        spacing: 10

                                        Text {
                                            text: String(navItem.modelData.icon)
                                            color: navItem.selected
                                                ? AetherBridge.primary
                                                : AetherBridge.onSurfaceMuted
                                            font.pixelSize: 15
                                            Layout.preferredWidth: 20
                                            horizontalAlignment: Text.AlignHCenter
                                        }

                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 0

                                            Text {
                                                text: String(navItem.modelData.tag)
                                                color: AetherBridge.primary
                                                font.pixelSize: 9
                                                font.bold: true
                                                opacity: navItem.selected ? 1.0 : 0.72
                                            }

                                            Text {
                                                text: AetherI18n.t(String(navItem.modelData.titleKey))
                                                color: navItem.selected
                                                    ? AetherBridge.onSurface
                                                    : AetherBridge.onSurfaceMuted
                                                font.pixelSize: 12
                                                font.bold: navItem.selected
                                                elide: Text.ElideRight
                                                Layout.fillWidth: true
                                            }
                                        }
                                    }

                                    MouseArea {
                                        id: navHover
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: hubWindow.selectSection(String(navItem.modelData.id))
                                    }
                                }
                            }

                            // Lower-Left Integrated Mascot Showcase Card (dark_glass + 1px diagonal rim + radial glow + ambient particles).
                            Item {
                                id: sidebarMascotCard
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                Layout.minimumHeight: 132
                                Layout.maximumHeight: 168
                                Layout.topMargin: 4
                                Layout.bottomMargin: 2

                                readonly property string fetchAssetUrl: AetherBridge.toFileUrl(
                                    AetherBridge.resolvedFetchAsset.length > 0
                                        ? AetherBridge.resolvedFetchAsset
                                        : AetherBridge.resolvedPetAsset
                                )

                                function reloadSidebarPet() {
                                    sidebarPetImage.source = ""
                                    const nextUrl = sidebarMascotCard.fetchAssetUrl
                                    if (nextUrl.length > 0) {
                                        Qt.callLater(function () {
                                            if (sidebarMascotCard.fetchAssetUrl === nextUrl) {
                                                sidebarPetImage.source = nextUrl
                                            }
                                        })
                                    }
                                }

                                Component.onCompleted: sidebarMascotCard.reloadSidebarPet()
                                Connections {
                                    target: AetherBridge
                                    function onResolvedFetchAssetChanged() {
                                        sidebarMascotCard.reloadSidebarPet()
                                    }
                                    function onResolvedPetAssetChanged() {
                                        sidebarMascotCard.reloadSidebarPet()
                                    }
                                }

                                // 1px diagonal gradient rim (primary -> secondary/mono -> transparent).
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 16
                                    opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.68 : 0.46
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

                                // Hyper-translucent dark_glass body (radius 16).
                                ClippingRectangle {
                                    anchors.fill: parent
                                    anchors.margins: 1
                                    radius: 15
                                    color: Qt.rgba(
                                        AetherBridge.surfaceColor.r * 0.42,
                                        AetherBridge.surfaceColor.g * 0.42,
                                        AetherBridge.surfaceColor.b * 0.50,
                                        0.72
                                    )
                                    contentUnderBorder: true

                                    // 1px Specular Rim Light at top internal edge (#ffffff 15%).
                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 12
                                        height: 1
                                        color: Qt.rgba(1.0, 1.0, 1.0, 0.15)
                                    }

                                    // Soft radial glow mixing primary & secondary at ~15% opacity behind mascot.
                                    Shape {
                                        id: mascotRadialAura
                                        width: Math.min(parent.width, parent.height) * 1.05
                                        height: width
                                        anchors.centerIn: parent
                                        preferredRendererType: Shape.CurveRenderer

                                        ShapePath {
                                            strokeWidth: 0
                                            strokeColor: "transparent"
                                            fillGradient: RadialGradient {
                                                centerX: mascotRadialAura.width * 0.5
                                                centerY: mascotRadialAura.height * 0.5
                                                centerRadius: mascotRadialAura.width * 0.5
                                                focalX: centerX
                                                focalY: centerY

                                                GradientStop {
                                                    position: 0.0
                                                    color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.17)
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
                                                centerX: mascotRadialAura.width * 0.5
                                                centerY: mascotRadialAura.height * 0.5
                                                radiusX: mascotRadialAura.width * 0.5
                                                radiusY: mascotRadialAura.height * 0.5
                                                startAngle: 0
                                                sweepAngle: 360
                                            }
                                        }
                                    }

                                    // Subtle theme-coupled rising embers / spores / astral motes (active only while Hub open).
                                    Repeater {
                                        model: [
                                            { xFrac: 0.22, size: 3, dur: 3400, delay: 0, tone: 0 },
                                            { xFrac: 0.38, size: 2, dur: 4100, delay: 700, tone: 1 },
                                            { xFrac: 0.52, size: 3, dur: 3700, delay: 1300, tone: 2 },
                                            { xFrac: 0.68, size: 2, dur: 4300, delay: 400, tone: 0 },
                                            { xFrac: 0.78, size: 3, dur: 3600, delay: 1700, tone: 1 },
                                            { xFrac: 0.30, size: 2, dur: 3900, delay: 2100, tone: 2 }
                                        ]

                                        Rectangle {
                                            id: petMote
                                            required property var modelData
                                            width: modelData.size
                                            height: modelData.size
                                            radius: width / 2
                                            x: Math.round(parent.width * modelData.xFrac)
                                            y: parent.height - 8
                                            opacity: 0.0
                                            color: modelData.tone === 0
                                                ? AetherBridge.primary
                                                : (modelData.tone === 1 ? AetherBridge.gradientMidAccent : AetherBridge.gradientEndAccent)

                                            SequentialAnimation {
                                                running: hubWindow.visible && AetherBridge.effectiveMotionMs > 0
                                                loops: Animation.Infinite

                                                PauseAnimation { duration: petMote.modelData.delay }
                                                ParallelAnimation {
                                                    NumberAnimation {
                                                        target: petMote
                                                        property: "y"
                                                        from: sidebarMascotCard.height - 14
                                                        to: 10
                                                        duration: petMote.modelData.dur
                                                        easing.type: Easing.InOutSine
                                                    }
                                                    SequentialAnimation {
                                                        NumberAnimation {
                                                            target: petMote
                                                            property: "opacity"
                                                            from: 0.0
                                                            to: 0.62
                                                            duration: Math.round(petMote.modelData.dur * 0.35)
                                                        }
                                                        NumberAnimation {
                                                            target: petMote
                                                            property: "opacity"
                                                            from: 0.62
                                                            to: 0.0
                                                            duration: Math.round(petMote.modelData.dur * 0.65)
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Centered terminal fetch mascot (~88% of card, PreserveAspectFit, idle in-place).
                                    AnimatedImage {
                                        id: sidebarPetImage
                                        anchors.fill: parent
                                        anchors.margins: Math.max(4, Math.round(Math.min(parent.width, parent.height) * 0.06))
                                        visible: sidebarMascotCard.fetchAssetUrl.length > 0 && status !== Image.Error
                                        playing: hubWindow.visible && status === Image.Ready && String(source).length > 0
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                        cache: false
                                        smooth: true
                                    }

                                    // Fallback emblem when active theme has no mascot asset.
                                    AetherLogo {
                                        visible: !sidebarPetImage.visible || sidebarPetImage.status !== Image.Ready
                                        anchors.centerIn: parent
                                        size: 54
                                    }
                                }
                            }

                            // Daemon status footer sitting cleanly at base below mascot card.
                            RowLayout {
                                Layout.fillWidth: true
                                Layout.leftMargin: 6
                                Layout.rightMargin: 6
                                spacing: 6

                                Rectangle {
                                    implicitWidth: 7
                                    implicitHeight: 7
                                    radius: 4
                                    color: AetherBridge.connected
                                        ? AetherBridge.primary
                                        : AetherBridge.warningColor
                                }

                                Text {
                                    text: "aetherd | "
                                        + (AetherBridge.connected
                                            ? AetherI18n.t("connected") + " (rev " + AetherBridge.stateRevision + ")"
                                            : AetherI18n.t("disconnected"))
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }
                        }
                    }

                    // Right Scrollable Content Pane with soft top/bottom fade edges & subtle scrollbar.
                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true

                        Flickable {
                            id: rightFlickable
                            anchors.fill: parent
                            clip: true
                            bottomMargin: 44
                            boundsBehavior: Flickable.StopAtBounds
                            flickableDirection: Flickable.VerticalFlick
                            contentWidth: width
                            contentHeight: contentColumn.implicitHeight + 56

                        Controls.ScrollBar.vertical: Controls.ScrollBar {
                            id: hubScrollBar
                            policy: Controls.ScrollBar.AsNeeded
                            width: 5
                            contentItem: Rectangle {
                                implicitWidth: 4
                                radius: 2
                                color: AetherBridge.primary
                                opacity: hubScrollBar.active ? 0.85 : 0.30
                            }
                            background: Rectangle {
                                color: "transparent"
                            }
                        }

                        ColumnLayout {
                            id: contentColumn
                            width: parent.width - 10
                            spacing: 14

                            // Instant Multilingual Search Results.
                            ColumnLayout {
                                visible: hubWindow.searchQuery.trim().length > 0
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    text: AetherI18n.t("results") + " (" + hubWindow.filteredSearchResults.length + ")"
                                    color: AetherBridge.primary
                                    font.pixelSize: 14
                                    font.bold: true
                                }

                                Repeater {
                                    model: hubWindow.filteredSearchResults

                                    AetherGlassCard {
                                        id: resultCard
                                        required property var modelData
                                        Layout.fillWidth: true
                                        implicitHeight: 54
                                        interactive: true
                                        padding: 12
                                        onClicked: hubWindow.selectSection(String(resultCard.modelData.section))

                                        RowLayout {
                                            anchors.fill: parent

                                            Text {
                                                text: String(resultCard.modelData.title)
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 13
                                                font.bold: true
                                                Layout.fillWidth: true
                                            }

                                            Text {
                                                text: "\uf054"
                                                color: AetherBridge.primary
                                                font.pixelSize: 12
                                            }
                                        }
                                    }
                                }

                                Text {
                                    visible: hubWindow.filteredSearchResults.length === 0
                                    text: AetherI18n.t("no_results") + " \"" + hubWindow.searchQuery + "\""
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 12
                                }
                            }

                            // Lazy-loaded active tab: mounts ONLY the selected section asynchronously.
                            Loader {
                                id: activeTabLoader
                                Layout.fillWidth: true
                                active: hubWindow.searchQuery.trim().length === 0
                                visible: active
                                asynchronous: true
                                source: active ? hubWindow.activeTabSource : ""

                                onStatusChanged: {
                                    if (status === Loader.Ready) {
                                        rightFlickable.contentY = 0
                                    }
                                }
                            }

                            Connections {
                                target: activeTabLoader.item
                                ignoreUnknownSignals: true
                                function onCloseRequested() {
                                    hubWindow.closeHub()
                                }
                                function onOpenToolRequested(toolUrl) {
                                    hubWindow.launchTool(toolUrl)
                                }
                            }

                            // Generous bottom clearance spacer so last card shadow never clips in any tab.
                            Item {
                                Layout.fillWidth: true
                                implicitHeight: 20
                            }
                        }
                        }

                        // Soft top scroll edge fade (0 FPS static gradient, hidden at top).
                        Rectangle {
                            visible: rightFlickable.contentY > 2
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.rightMargin: 6
                            height: 22
                            z: 5
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: AetherBridge.glassSurfaceTop }
                                GradientStop { position: 1.0; color: "transparent" }
                            }
                        }

                        // Soft bottom scroll edge fade (0 FPS static gradient, hidden at bottom).
                        Rectangle {
                            visible: !rightFlickable.atYEnd
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.rightMargin: 6
                            height: 24
                            z: 5
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: "transparent" }
                                GradientStop { position: 1.0; color: AetherBridge.glassSurfaceBottom }
                            }
                        }
                    }
                }
            }
            }
        }
    }
}
