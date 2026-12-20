pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"

// Cinematic Full-Screen Wallpaper & Theme Fast Picker (`Super + Shift + W`, WlrLayer.Overlay).
// Mounted strictly under Loader { active: AetherBridge.wallpaperPickerVisible } in shell.qml
// -> 0 MB RAM and 0 FPS when closed; ultra-deep 40px blur + ambient particles + Parallax Carousel.
PanelWindow {
    id: pickerWindow

    signal closeRequested()

    property bool entered: false
    property int focusedIndex: 0

    readonly property var wallpapersModel: Array.isArray(AetherBridge.availableWallpapers)
        ? AetherBridge.availableWallpapers
        : []
    readonly property var themesModel: Array.isArray(AetherBridge.availableThemes)
        ? AetherBridge.availableThemes
        : []

    readonly property string activeDesktopWallpaperPath: {
        const map = AetherBridge.wallpapersByMonitor || ({})
        const keys = Object.keys(map)
        if (keys.length > 0 && map[keys[0]] && map[keys[0]].path) {
            return String(map[keys[0]].path)
        }
        return ""
    }

    readonly property string focusedBackdropSource: {
        if (pickerWindow.wallpapersModel.length > 0) {
            const idx = Math.max(0, Math.min(pickerWindow.focusedIndex, pickerWindow.wallpapersModel.length - 1))
            const item = pickerWindow.wallpapersModel[idx]
            if (item) {
                if (item.thumbnail_path && String(item.thumbnail_path).length > 0) {
                    return AetherBridge.toFileUrl(String(item.thumbnail_path))
                }
                if (item.resolved_path && String(item.resolved_path).length > 0) {
                    return AetherBridge.toFileUrl(String(item.resolved_path))
                }
            }
        }
        return AetherBridge.activeWallpaperThumb
    }

    function syncFocusedToActiveWallpaper() {
        const list = pickerWindow.wallpapersModel
        if (list.length === 0) {
            pickerWindow.focusedIndex = 0
            return
        }
        const activePath = pickerWindow.activeDesktopWallpaperPath
        let found = 0
        for (let i = 0; i < list.length; i++) {
            if (list[i] && String(list[i].path) === activePath) {
                found = i
                break
            }
        }
        pickerWindow.focusedIndex = found
        carouselList.currentIndex = found
        carouselList.positionViewAtIndex(found, ListView.Center)
    }

    function stepWallpaper(delta) {
        const count = pickerWindow.wallpapersModel.length
        if (count <= 0) {
            return
        }
        const next = ((pickerWindow.focusedIndex + delta) % count + count) % count
        pickerWindow.focusedIndex = next
        carouselList.currentIndex = next
    }

    function stepTheme(delta) {
        const list = pickerWindow.themesModel
        if (list.length <= 1) {
            return
        }
        let currentIdx = 0
        for (let i = 0; i < list.length; i++) {
            if (list[i] && String(list[i].id) === AetherBridge.activeTheme) {
                currentIdx = i
                break
            }
        }
        const nextIdx = ((currentIdx + delta) % list.length + list.length) % list.length
        if (list[nextIdx] && list[nextIdx].id) {
            AetherBridge.requestApplyTheme(String(list[nextIdx].id))
        }
    }

    function applyWallpaperAt(index, autoClose) {
        const list = pickerWindow.wallpapersModel
        if (index < 0 || index >= list.length || !list[index] || !list[index].path) {
            return
        }
        const relPath = String(list[index].path)
        const map = AetherBridge.wallpapersByMonitor || ({})
        const monitors = Object.keys(map)
        if (monitors.length === 0) {
            AetherBridge.requestSetWallpaper("DP-1", relPath)
        } else {
            for (let i = 0; i < monitors.length; i++) {
                AetherBridge.requestSetWallpaper(monitors[i], relPath)
            }
        }
        if (autoClose !== false) {
            pickerWindow.closeRequested()
        }
    }

    function cleanWallpaperLabel(rawPath) {
        const base = String(rawPath || "").replace(/^(wallpapers|animated)\//, "")
        return base.replace(/\.[^.]+$/, "")
    }

    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:picker"
    BackgroundEffect.blurRegion: Region {
        item: pickerRoot
    }
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Component.onCompleted: {
        pickerWindow.syncFocusedToActiveWallpaper()
        pickerWindow.entered = true
    }

    Component.onDestruction: {
        const win = pickerRoot.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    Connections {
        target: AetherBridge
        function onAvailableWallpapersChanged() {
            Qt.callLater(pickerWindow.syncFocusedToActiveWallpaper)
        }
        function onActiveThemeChanged() {
            Qt.callLater(pickerWindow.syncFocusedToActiveWallpaper)
        }
    }

    Item {
        id: pickerRoot
        anchors.fill: parent
        focus: true
        opacity: pickerWindow.entered ? 1.0 : 0.0
        scale: pickerWindow.entered ? 1.0 : 0.95

        Behavior on opacity {
            NumberAnimation { duration: Math.max(140, AetherBridge.effectiveMotionMs + 40); easing.type: Easing.OutCubic }
        }
        Behavior on scale {
            NumberAnimation { duration: Math.max(140, AetherBridge.effectiveMotionMs + 40); easing.type: Easing.OutCubic }
        }

        Keys.onPressed: function (event) {
            const hasShift = Boolean(event.modifiers & Qt.ShiftModifier)
            if (event.key === Qt.Key_Escape) {
                pickerWindow.closeRequested()
                event.accepted = true
            } else if (event.key === Qt.Key_Backtab) {
                pickerWindow.stepTheme(-1)
                event.accepted = true
            } else if (event.key === Qt.Key_Tab) {
                pickerWindow.stepTheme(hasShift ? -1 : 1)
                event.accepted = true
            } else if (event.key === Qt.Key_Left || event.key === Qt.Key_H) {
                pickerWindow.stepWallpaper(hasShift ? -3 : -1)
                event.accepted = true
            } else if (event.key === Qt.Key_Right || event.key === Qt.Key_L) {
                pickerWindow.stepWallpaper(hasShift ? 3 : 1)
                event.accepted = true
            } else if (event.key === Qt.Key_Up || event.key === Qt.Key_K) {
                pickerWindow.stepTheme(-1)
                event.accepted = true
            } else if (event.key === Qt.Key_Down || event.key === Qt.Key_J) {
                pickerWindow.stepTheme(1)
                event.accepted = true
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                pickerWindow.applyWallpaperAt(pickerWindow.focusedIndex, true)
                event.accepted = true
            }
        }

        // Ultra-deep 40px blurred wallpaper backdrop with #060408 @ 65% dark obsidian tint.
        Image {
            id: backdropSourceImage
            anchors.fill: parent
            source: pickerWindow.focusedBackdropSource
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            visible: false
            sourceSize.width: 640
            sourceSize.height: 360
        }

        MultiEffect {
            anchors.fill: parent
            visible: backdropSourceImage.status === Image.Ready
            source: backdropSourceImage
            blurEnabled: true
            blur: 1.0
            blurMax: 40
            autoPaddingEnabled: false
        }

        Rectangle {
            anchors.fill: parent
            color: Qt.rgba(6 / 255.0, 4 / 255.0, 8 / 255.0, 0.65)
        }

        // Subtle atmospheric color wash keyed to active theme primary & secondary accents.
        Rectangle {
            anchors.fill: parent
            opacity: 0.24
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.35) }
                GradientStop { position: 0.5; color: "transparent" }
                GradientStop { position: 1.0; color: Qt.rgba(AetherBridge.gradientMidAccent.r, AetherBridge.gradientMidAccent.g, AetherBridge.gradientMidAccent.b, 0.35) }
            }
        }

        // Ambient floating micro-particles in the blurred background (embers, spores, snow, or astral dust).
        Item {
            id: ambientParticleLayer
            anchors.fill: parent
            clip: true

            Repeater {
                model: [
                    { x: 0.07, sz: 3, dur: 8200, delay: 0, tone: 0 },
                    { x: 0.14, sz: 2, dur: 9600, delay: 1200, tone: 1 },
                    { x: 0.21, sz: 4, dur: 7400, delay: 2400, tone: 2 },
                    { x: 0.29, sz: 2, dur: 8900, delay: 600, tone: 0 },
                    { x: 0.36, sz: 3, dur: 10200, delay: 1800, tone: 1 },
                    { x: 0.43, sz: 2, dur: 7900, delay: 3100, tone: 2 },
                    { x: 0.51, sz: 3, dur: 9100, delay: 900, tone: 0 },
                    { x: 0.58, sz: 4, dur: 8500, delay: 2200, tone: 1 },
                    { x: 0.64, sz: 2, dur: 10600, delay: 400, tone: 2 },
                    { x: 0.72, sz: 3, dur: 7700, delay: 1500, tone: 0 },
                    { x: 0.79, sz: 2, dur: 9300, delay: 2700, tone: 1 },
                    { x: 0.86, sz: 4, dur: 8100, delay: 1100, tone: 2 },
                    { x: 0.92, sz: 3, dur: 9800, delay: 2000, tone: 0 },
                    { x: 0.18, sz: 2, dur: 11000, delay: 3500, tone: 1 },
                    { x: 0.47, sz: 3, dur: 8600, delay: 2900, tone: 2 },
                    { x: 0.76, sz: 2, dur: 9400, delay: 3800, tone: 0 }
                ]

                Rectangle {
                    id: bgMote
                    required property var modelData
                    readonly property bool fallsDown: AetherBridge.ambientParticleKind === "snow"
                    width: modelData.sz
                    height: modelData.sz
                    radius: width / 2
                    x: Math.round(ambientParticleLayer.width * modelData.x)
                    y: fallsDown ? -10 : (ambientParticleLayer.height + 10)
                    opacity: 0.0
                    color: fallsDown
                        ? Qt.rgba(0.88, 0.96, 1.0, 0.85)
                        : (modelData.tone === 0
                            ? AetherBridge.primary
                            : (modelData.tone === 1 ? AetherBridge.gradientMidAccent : AetherBridge.gradientEndAccent))

                    SequentialAnimation {
                        running: pickerWindow.visible && AetherBridge.effectiveMotionMs > 0
                        loops: Animation.Infinite

                        PauseAnimation { duration: bgMote.modelData.delay }
                        ParallelAnimation {
                            NumberAnimation {
                                target: bgMote
                                property: "y"
                                from: bgMote.fallsDown ? -12 : (ambientParticleLayer.height + 12)
                                to: bgMote.fallsDown ? (ambientParticleLayer.height + 12) : -12
                                duration: bgMote.modelData.dur
                                easing.type: Easing.InOutSine
                            }
                            SequentialAnimation {
                                NumberAnimation {
                                    target: bgMote
                                    property: "opacity"
                                    from: 0.0
                                    to: 0.52
                                    duration: Math.round(bgMote.modelData.dur * 0.30)
                                }
                                NumberAnimation {
                                    target: bgMote
                                    property: "opacity"
                                    from: 0.52
                                    to: 0.0
                                    duration: Math.round(bgMote.modelData.dur * 0.70)
                                }
                            }
                        }
                    }
                }
            }
        }

        // Click anywhere on backdrop to dismiss cleanly; Wheel & Shift+Wheel scroll carousel smoothly.
        MouseArea {
            anchors.fill: parent
            onClicked: pickerWindow.closeRequested()
            onWheel: function (wheel) {
                const delta = wheel.angleDelta.x !== 0 ? wheel.angleDelta.x : wheel.angleDelta.y
                const step = (wheel.modifiers & Qt.ShiftModifier) ? 2 : 1
                if (delta > 0) {
                    pickerWindow.stepWallpaper(-step)
                } else if (delta < 0) {
                    pickerWindow.stepWallpaper(step)
                }
            }
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.topMargin: 34
            anchors.bottomMargin: 28
            anchors.leftMargin: 36
            anchors.rightMargin: 36
            spacing: 22

            // =================================================================
            // 1. TOP QUICK THEME SELECTOR DRAWER / BAR
            // =================================================================
            Item {
                id: topThemeBarWrap
                Layout.alignment: Qt.AlignHCenter
                implicitWidth: Math.min(pickerRoot.width - 72, Math.max(360, themeRow.implicitWidth + 32))
                implicitHeight: 64

                // 1px diagonal outer rim (primary -> secondary/mono -> transparent).
                Rectangle {
                    anchors.fill: parent
                    radius: 20
                    opacity: 0.65
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: AetherBridge.primary }
                        GradientStop { position: 0.58; color: AetherBridge.borderEndAccent }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                }

                ClippingRectangle {
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: 19
                    color: Qt.rgba(10 / 255.0, 8 / 255.0, 15 / 255.0, 0.78)
                    contentUnderBorder: true

                    // 1px top crystal specular highlight.
                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.leftMargin: 16
                        anchors.rightMargin: 16
                        height: 1
                        color: Qt.rgba(1.0, 1.0, 1.0, 0.16)
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: function (mouse) { mouse.accepted = true }
                    }

                    Flickable {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 14
                        contentWidth: themeRow.implicitWidth
                        contentHeight: height
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds

                        Row {
                            id: themeRow
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10

                            Repeater {
                                model: pickerWindow.themesModel

                                Item {
                                    id: themeBadge
                                    required property var modelData
                                    readonly property bool isActiveTheme: String(modelData.id) === AetherBridge.activeTheme
                                    readonly property color badgePrimary: modelData.primary_color
                                        ? String(modelData.primary_color)
                                        : AetherBridge.primary
                                    readonly property color badgeSecondary: modelData.secondary_color
                                        ? String(modelData.secondary_color)
                                        : badgePrimary
                                    readonly property color badgeTertiary: modelData.tertiary_color
                                        ? String(modelData.tertiary_color)
                                        : badgeSecondary
                                    readonly property bool badgeHybrid: String(modelData.harmony || "analogous") !== "monochrome"

                                    width: Math.max(146, badgeContent.implicitWidth + 24)
                                    height: 44

                                    Rectangle {
                                        anchors.fill: parent
                                        radius: 13
                                        opacity: themeBadge.isActiveTheme ? 0.92 : (themeMouse.containsMouse ? 0.55 : 0.22)
                                        gradient: Gradient {
                                            orientation: Gradient.Horizontal
                                            GradientStop { position: 0.0; color: themeBadge.badgePrimary }
                                            GradientStop { position: 1.0; color: themeBadge.badgeHybrid ? themeBadge.badgeSecondary : "transparent" }
                                        }
                                        Behavior on opacity { NumberAnimation { duration: 150 } }
                                    }

                                    Rectangle {
                                        anchors.fill: parent
                                        anchors.margins: themeBadge.isActiveTheme ? 1.5 : 1
                                        radius: 12
                                        color: themeBadge.isActiveTheme
                                            ? Qt.rgba(themeBadge.badgePrimary.r * 0.25 + 0.04, themeBadge.badgePrimary.g * 0.25 + 0.03, themeBadge.badgePrimary.b * 0.25 + 0.06, 0.90)
                                            : Qt.rgba(16 / 255.0, 14 / 255.0, 22 / 255.0, 0.84)

                                        RowLayout {
                                            id: badgeContent
                                            anchors.centerIn: parent
                                            spacing: 10

                                            // Theme palette circles (primary + secondary + tertiary for hybrid; primary + shade for mono).
                                            Row {
                                                spacing: -3

                                                Rectangle {
                                                    width: 11; height: 11; radius: 6
                                                    color: themeBadge.badgePrimary
                                                    border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.45)
                                                }
                                                Rectangle {
                                                    width: 11; height: 11; radius: 6
                                                    color: themeBadge.badgeSecondary
                                                    border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.45)
                                                }
                                                Rectangle {
                                                    visible: themeBadge.badgeHybrid
                                                    width: 11; height: 11; radius: 6
                                                    color: themeBadge.badgeTertiary
                                                    border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.45)
                                                }
                                            }

                                            ColumnLayout {
                                                spacing: 0

                                                Text {
                                                    text: String(themeBadge.modelData.name || themeBadge.modelData.id)
                                                    color: themeBadge.isActiveTheme ? "#ffffff" : AetherBridge.onSurface
                                                    font.pixelSize: 12
                                                    font.bold: true
                                                }

                                                Text {
                                                    text: String(themeBadge.modelData.author || "aether")
                                                    color: AetherBridge.onSurfaceMuted
                                                    font.pixelSize: 9
                                                }
                                            }
                                        }
                                    }

                                    MouseArea {
                                        id: themeMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: AetherBridge.requestApplyTheme(String(themeBadge.modelData.id))
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // =================================================================
            // 2. CENTER CINEMATIC HORIZONTAL WALLPAPER CAROUSEL
            // =================================================================
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                Text {
                    visible: pickerWindow.wallpapersModel.length === 0
                    anchors.centerIn: parent
                    text: "No se encontraron wallpapers para el tema activo."
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 14
                }

                ListView {
                    id: carouselList
                    visible: pickerWindow.wallpapersModel.length > 0
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    height: 468
                    orientation: ListView.Horizontal
                    spacing: 26
                    clip: false
                    interactive: true
                    boundsBehavior: Flickable.DragOverBounds
                    preferredHighlightBegin: Math.max(0, (width - 246) / 2)
                    preferredHighlightEnd: Math.max(246, (width + 246) / 2)
                    highlightRangeMode: ListView.StrictlyEnforceRange
                    highlightMoveDuration: 260
                    model: pickerWindow.wallpapersModel

                    onCurrentIndexChanged: {
                        if (currentIndex >= 0 && currentIndex !== pickerWindow.focusedIndex) {
                            pickerWindow.focusedIndex = currentIndex
                        }
                    }

                    delegate: Item {
                        id: cardSlot
                        required property var modelData
                        required property int index

                        readonly property bool isFocused: cardSlot.index === pickerWindow.focusedIndex
                        readonly property bool isHovered: cardMouse.containsMouse
                        readonly property bool isLifted: isFocused || isHovered
                        readonly property bool isActiveDesktop: String(modelData.path) === pickerWindow.activeDesktopWallpaperPath
                        readonly property bool isAnimated: String(modelData.kind) === "animated_webp" || String(modelData.kind) === "animated_gif" || String(modelData.kind) === "video"
                        readonly property string previewUrl: {
                            if (modelData.thumbnail_path && String(modelData.thumbnail_path).length > 0) {
                                return AetherBridge.toFileUrl(String(modelData.thumbnail_path))
                            }
                            if (modelData.resolved_path && String(modelData.resolved_path).length > 0) {
                                return AetherBridge.toFileUrl(String(modelData.resolved_path))
                            }
                            return ""
                        }

                        width: 246
                        height: 468
                        z: isFocused ? 20 : (isHovered ? 12 : 1)

                        Item {
                            id: cardBody
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.verticalCenterOffset: cardSlot.isFocused ? -12 : (cardSlot.isHovered ? -5 : 4)
                            width: 242
                            height: 396
                            scale: cardSlot.isFocused ? 1.08 : (cardSlot.isHovered ? 1.03 : 0.94)
                            opacity: cardSlot.isLifted ? 1.0 : 0.62

                            Behavior on scale {
                                NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
                            }
                            Behavior on anchors.verticalCenterOffset {
                                NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
                            }
                            Behavior on opacity {
                                NumberAnimation { duration: 200; easing.type: Easing.OutCubic }
                            }

                            // Elevated theme-tinted neon glow shadow on focused / active card.
                            RectangularShadow {
                                visible: cardSlot.isLifted || cardSlot.isActiveDesktop
                                anchors.fill: cardBorder
                                radius: 24
                                blur: cardSlot.isFocused ? 30 : 20
                                spread: cardSlot.isFocused ? 3 : 1
                                opacity: cardSlot.isFocused ? 0.85 : 0.55
                                color: cardSlot.isActiveDesktop
                                    ? Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.58)
                                    : Qt.rgba(AetherBridge.gradientMidAccent.r, AetherBridge.gradientMidAccent.g, AetherBridge.gradientMidAccent.b, 0.45)
                            }

                            // Diagonal neon gradient border (primary -> secondary/mono).
                            Rectangle {
                                id: cardBorder
                                anchors.fill: parent
                                radius: 24
                                opacity: cardSlot.isFocused || cardSlot.isActiveDesktop ? 1.0 : (cardSlot.isHovered ? 0.65 : 0.25)
                                gradient: AetherSpectrumGradient {}
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 24
                                    opacity: 0.50
                                    gradient: Gradient {
                                        orientation: Gradient.Vertical
                                        GradientStop { position: 0.0; color: AetherBridge.primary }
                                        GradientStop { position: 1.0; color: AetherBridge.gradientMidAccent }
                                    }
                                }
                            }

                            ClippingRectangle {
                                id: cardSurface
                                anchors.fill: parent
                                anchors.margins: (cardSlot.isFocused || cardSlot.isActiveDesktop) ? 2 : 1
                                radius: 22
                                color: "#0b0912"
                                contentUnderBorder: true

                                // Parallax thumbnail image (subtle horizontal shift when lifted).
                                Image {
                                    id: cardThumb
                                    width: parent.width + 26
                                    height: parent.height
                                    x: cardSlot.isFocused ? -13 : (cardSlot.index < pickerWindow.focusedIndex ? -22 : -4)
                                    y: 0
                                    source: cardSlot.previewUrl
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                    cache: false
                                    sourceSize.width: 520
                                    sourceSize.height: 680

                                    Behavior on x {
                                        NumberAnimation { duration: 280; easing.type: Easing.OutCubic }
                                    }
                                }

                                // Soft inactive dark scrim so focused card pops cleanly.
                                Rectangle {
                                    anchors.fill: parent
                                    color: Qt.rgba(6 / 255.0, 4 / 255.0, 10 / 255.0, cardSlot.isLifted ? 0.0 : 0.36)
                                    Behavior on color { ColorAnimation { duration: 200 } }
                                }

                                // Top 1px specular glass rim reflection.
                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.leftMargin: 16
                                    anchors.rightMargin: 16
                                    height: 1
                                    color: Qt.rgba(1.0, 1.0, 1.0, cardSlot.isFocused ? 0.24 : 0.14)
                                }

                                // Top-Left Badge: "Activo" when matching active desktop wallpaper.
                                Rectangle {
                                    visible: cardSlot.isActiveDesktop
                                    anchors.left: parent.left
                                    anchors.top: parent.top
                                    anchors.leftMargin: 12
                                    anchors.topMargin: 12
                                    implicitWidth: activeBadgeRow.implicitWidth + 16
                                    implicitHeight: 24
                                    radius: 12
                                    color: Qt.rgba(10 / 255.0, 8 / 255.0, 16 / 255.0, 0.80)
                                    border.width: 1
                                    border.color: AetherBridge.primary

                                    RowLayout {
                                        id: activeBadgeRow
                                        anchors.centerIn: parent
                                        spacing: 5

                                        Rectangle {
                                            width: 6; height: 6; radius: 3
                                            color: AetherBridge.primary
                                        }

                                        Text {
                                            text: "Activo"
                                            color: "#ffffff"
                                            font.pixelSize: 10
                                            font.bold: true
                                        }
                                    }
                                }

                                // Top-Right Badge: "▶ Animado" for animated WebP/GIF wallpapers.
                                Rectangle {
                                    visible: cardSlot.isAnimated
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.rightMargin: 12
                                    anchors.topMargin: 12
                                    implicitWidth: animBadgeRow.implicitWidth + 16
                                    implicitHeight: 24
                                    radius: 12
                                    color: Qt.rgba(10 / 255.0, 8 / 255.0, 16 / 255.0, 0.80)
                                    border.width: 1
                                    border.color: AetherBridge.gradientMidAccent

                                    RowLayout {
                                        id: animBadgeRow
                                        anchors.centerIn: parent
                                        spacing: 5

                                        Text {
                                            text: "\uf04b"
                                            color: AetherBridge.gradientMidAccent
                                            font.pixelSize: 9
                                        }

                                        Text {
                                            text: "Animado"
                                            color: "#ffffff"
                                            font.pixelSize: 10
                                            font.bold: true
                                        }
                                    }
                                }

                                // Bottom Cinematic Scrim + Monospace Filename + Gradient Accent Line.
                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    height: 82
                                    gradient: Gradient {
                                        GradientStop { position: 0.0; color: "transparent" }
                                        GradientStop { position: 0.45; color: Qt.rgba(6 / 255.0, 4 / 255.0, 10 / 255.0, 0.72) }
                                        GradientStop { position: 1.0; color: Qt.rgba(6 / 255.0, 4 / 255.0, 10 / 255.0, 0.94) }
                                    }

                                    ColumnLayout {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.bottom: parent.bottom
                                        anchors.leftMargin: 14
                                        anchors.rightMargin: 14
                                        anchors.bottomMargin: 12
                                        spacing: 5

                                        Text {
                                            Layout.fillWidth: true
                                            text: pickerWindow.cleanWallpaperLabel(cardSlot.modelData.path)
                                            color: cardSlot.isFocused ? "#ffffff" : AetherBridge.onSurface
                                            font.family: "monospace"
                                            font.pixelSize: 11
                                            font.bold: cardSlot.isFocused
                                            elide: Text.ElideRight
                                        }

                                        Rectangle {
                                            Layout.fillWidth: true
                                            implicitHeight: 2
                                            radius: 1
                                            opacity: cardSlot.isFocused ? 0.95 : 0.35
                                            gradient: Gradient {
                                                orientation: Gradient.Horizontal
                                                GradientStop { position: 0.0; color: AetherBridge.primary }
                                                GradientStop { position: 0.65; color: AetherBridge.gradientMidAccent }
                                                GradientStop { position: 1.0; color: "transparent" }
                                            }
                                        }
                                    }
                                }

                                MouseArea {
                                    id: cardMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onEntered: {
                                        if (pickerWindow.focusedIndex !== cardSlot.index) {
                                            pickerWindow.focusedIndex = cardSlot.index
                                            carouselList.currentIndex = cardSlot.index
                                        }
                                    }
                                    onClicked: function (mouse) {
                                        mouse.accepted = true
                                        if (cardSlot.isFocused) {
                                            pickerWindow.applyWallpaperAt(cardSlot.index, true)
                                        } else {
                                            pickerWindow.focusedIndex = cardSlot.index
                                            carouselList.currentIndex = cardSlot.index
                                        }
                                    }
                                    onDoubleClicked: function (mouse) {
                                        mouse.accepted = true
                                        pickerWindow.applyWallpaperAt(cardSlot.index, true)
                                    }
                                    onWheel: function (wheel) {
                                        const delta = wheel.angleDelta.x !== 0 ? wheel.angleDelta.x : wheel.angleDelta.y
                                        const step = (wheel.modifiers & Qt.ShiftModifier) ? 2 : 1
                                        if (delta > 0) {
                                            pickerWindow.stepWallpaper(-step)
                                        } else if (delta < 0) {
                                            pickerWindow.stepWallpaper(step)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // =================================================================
            // 3. BOTTOM COMPACT CONTROLS / KEYBIND HINTS PILL
            // =================================================================
            Rectangle {
                Layout.alignment: Qt.AlignHCenter
                implicitWidth: hintsRow.implicitWidth + 28
                implicitHeight: 34
                radius: 17
                color: Qt.rgba(10 / 255.0, 8 / 255.0, 15 / 255.0, 0.72)
                border.width: 1
                border.color: AetherBridge.outline

                RowLayout {
                    id: hintsRow
                    anchors.centerIn: parent
                    spacing: 14

                    Text {
                        text: "←/→ Navegar (Shift: rápido)"
                        color: AetherBridge.onSurfaceMuted
                        font.family: "monospace"
                        font.pixelSize: 11
                    }
                    Text {
                        text: "·"
                        color: AetherBridge.primary
                        font.pixelSize: 12
                    }
                    Text {
                        text: "Enter Aplicar y Cerrar"
                        color: AetherBridge.onSurface
                        font.family: "monospace"
                        font.pixelSize: 11
                        font.bold: true
                    }
                    Text {
                        text: "·"
                        color: AetherBridge.gradientMidAccent
                        font.pixelSize: 12
                    }
                    Text {
                        text: "Tab / Shift+Tab Tema"
                        color: AetherBridge.onSurfaceMuted
                        font.family: "monospace"
                        font.pixelSize: 11
                    }
                    Text {
                        text: "·"
                        color: AetherBridge.gradientEndAccent
                        font.pixelSize: 12
                    }
                    Text {
                        text: "Esc Salir"
                        color: AetherBridge.onSurfaceMuted
                        font.family: "monospace"
                        font.pixelSize: 11
                    }
                }
            }
        }
    }
}
