pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Window
import Quickshell
import Quickshell.Services.Mpris
import Quickshell.Services.UPower
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"

PanelWindow {
    id: widgetsWindow

    required property var targetScreen
    readonly property string monitorName: targetScreen ? targetScreen.name : ""
    readonly property bool hasActiveAppWindow: AetherBridge.activeWindowClass.length > 0
    readonly property bool desktopCovered: !AetherBridge.widgetEditModeActive
        && (AetherBridge.isMonitorPaused(monitorName) || widgetsWindow.hasActiveAppWindow)
    readonly property bool isPrimaryMonitor: {
        const screens = Quickshell.screens
        if (!screens || screens.length === 0 || !screens[0]) {
            return true
        }
        return widgetsWindow.targetScreen === screens[0]
            || (widgetsWindow.monitorName.length > 0 && widgetsWindow.monitorName === String(screens[0].name))
    }
    readonly property bool petEnabledOnMonitor: widgetsWindow.isPrimaryMonitor
        && AetherBridge.isWidgetVisible("theme_pet")
    readonly property real pixelRatio: Math.max(1.0, Number(Screen.devicePixelRatio || 1.0))
    readonly property bool shouldAnimatePet: AetherBridge.desktopWidgetsActive
        && !widgetsWindow.desktopCovered
        && !AetherBridge.gameModeActive
        && !AetherBridge.ecoMode

    readonly property int barGap: Math.max(6, AetherBridge.geometryGapsOut)
    readonly property int safeTopInset: AetherBridge.barPosition === "top"
        ? Math.max(86, 40 + barGap + 30)
        : 36
    readonly property int safeLeftInset: AetherBridge.barPosition === "left"
        ? Math.max(88, 50 + barGap + 22)
        : 32
    readonly property int safeRightInset: AetherBridge.barPosition === "right"
        ? Math.max(88, 50 + barGap + 22)
        : 32
    readonly property bool niriOverviewOpen: Boolean(AetherBridge.niriStrip && AetherBridge.niriStrip.overviewOpen)
    readonly property real overviewOpacity: (widgetsWindow.niriOverviewOpen && !AetherBridge.widgetEditModeActive) ? 0.25 : 1.0
    readonly property int overviewFadeMs: (AetherBridge.ecoMode || AetherBridge.effectiveMotionMs <= 0) ? 0 : 160
    readonly property int safeBottomInset: AetherBridge.edition.resolvedDockMode === "always_visible" ? 96 : 32
    readonly property int safeWidth: Math.max(360, widgetsWindow.width - widgetsWindow.safeLeftInset - widgetsWindow.safeRightInset)
    readonly property int safeHeight: Math.max(240, widgetsWindow.height - widgetsWindow.safeTopInset - widgetsWindow.safeBottomInset)

    readonly property bool hasBattery: UPower.displayDevice.ready && UPower.displayDevice.isLaptopBattery
    readonly property int batteryPercent: Math.round(UPower.displayDevice.percentage * 100)
    readonly property bool batteryCharging: UPower.displayDevice.state === UPowerDeviceState.Charging

    readonly property MprisPlayer activePlayer: {
        const players = Mpris.players.values
        for (let i = 0; i < players.length; i++) {
            if (players[i] && players[i].isPlaying) {
                return players[i]
            }
        }
        return players.length > 0 ? players[0] : null
    }
    readonly property bool isMediaPlaying: widgetsWindow.activePlayer !== null
        && widgetsWindow.activePlayer.isPlaying

    onIsMediaPlayingChanged: AetherBridge.requestSetAudioPlaybackState(widgetsWindow.isMediaPlaying)

    function buildAudioWaveSvg(w, h, closedArea) {
        const widthPx = Math.max(80, Math.round(w > 0 ? w : 228))
        const heightPx = Math.max(24, Math.round(h > 0 ? h : 44))
        const baseY = heightPx - 4
        const bands = Array.isArray(AetherBridge.audioSpectrumBands) ? AetherBridge.audioSpectrumBands : []
        const active = AetherBridge.audioSpectrumActive && bands.length >= 2

        if (!active) {
            if (closedArea) {
                return "M 0 " + baseY + " L " + widthPx + " " + baseY + " L " + widthPx + " " + heightPx + " L 0 " + heightPx + " Z"
            }
            return "M 0 " + baseY + " L " + widthPx + " " + baseY
        }

        const n = bands.length
        const pts = []
        for (let i = 0; i < n; i++) {
            const norm = Math.max(0, Math.min(100, Number(bands[i] || 0))) / 100.0
            const px = Math.round((i / (n - 1)) * widthPx)
            const py = Math.round(baseY - norm * (heightPx - 10))
            pts.push({ x: px, y: py })
        }

        let d = "M " + pts[0].x + " " + pts[0].y
        for (let i = 0; i < n - 1; i++) {
            const p0 = pts[Math.max(0, i - 1)]
            const p1 = pts[i]
            const p2 = pts[i + 1]
            const p3 = pts[Math.min(n - 1, i + 2)]
            const cp1x = Math.round(p1.x + (p2.x - p0.x) / 6.0)
            const cp1y = Math.round(Math.max(2, Math.min(baseY, p1.y + (p2.y - p0.y) / 6.0)))
            const cp2x = Math.round(p2.x - (p3.x - p1.x) / 6.0)
            const cp2y = Math.round(Math.max(2, Math.min(baseY, p2.y - (p3.y - p1.y) / 6.0)))
            d += " C " + cp1x + " " + cp1y + " " + cp2x + " " + cp2y + " " + p2.x + " " + p2.y
        }
        if (closedArea) {
            d += " L " + widthPx + " " + heightPx + " L 0 " + heightPx + " Z"
        }
        return d
    }

    readonly property bool isPatrolling: widgetsWindow.shouldAnimatePet
        && !AetherBridge.widgetEditModeActive
        && widgetsWindow.petEnabledOnMonitor
        && (AetherBridge.petMotionMode === "patrol_bottom" || AetherBridge.petMotionMode === "patrol_wallpaper")
    readonly property int petBasePx: Math.round(152 * (AetherBridge.petScale / 100.0))
    readonly property bool dockVisibleBottom: AetherBridge.dockMode !== "disabled"
    readonly property real dockRightClearX: Math.round((widgetsWindow.width * 0.5) + 236)
    readonly property real petRightLimitX: Math.max(
        widgetsWindow.safeLeftInset,
        widgetsWindow.width - widgetsWindow.safeRightInset - widgetsWindow.petBasePx
    )
    readonly property bool useRightDockCorridor: widgetsWindow.dockVisibleBottom
        && (widgetsWindow.petRightLimitX - widgetsWindow.dockRightClearX) >= (widgetsWindow.petBasePx * 1.4)
    readonly property real petLaneMinX: widgetsWindow.useRightDockCorridor
        ? widgetsWindow.dockRightClearX
        : widgetsWindow.safeLeftInset
    readonly property real petLaneSpan: Math.max(120, widgetsWindow.petRightLimitX - widgetsWindow.petLaneMinX)
    readonly property int patrolDurationMs: Math.max(
        2200,
        Math.round((widgetsWindow.petLaneSpan / Math.max(20, AetherBridge.petSpeed)) * 1000)
    )
    readonly property string resolvedPetUrl: AetherBridge.toFileUrl(AetherBridge.resolvedPetAsset)

    readonly property string resolvedTrackArtUrl: {
        if (!widgetsWindow.activePlayer) {
            return ""
        }
        const raw = String(widgetsWindow.activePlayer.trackArtUrl || "").trim()
        if (raw.length === 0) {
            return ""
        }
        if (raw.startsWith("file://") || raw.startsWith("https://") || raw.startsWith("http://") || raw.startsWith("qrc:/")) {
            return raw
        }
        if (raw.startsWith("/")) {
            return "file://" + raw
        }
        return raw
    }

    readonly property real mediaProgressRatio: {
        const p = widgetsWindow.activePlayer
        if (!p || !(p.length > 0)) {
            return 0.0
        }
        return Math.max(0.0, Math.min(1.0, Number(p.position || 0) / Number(p.length)))
    }

    function buildNetSparklinePoints(boxWidth, history) {
        const hist = Array.isArray(history) ? history : []
        const n = hist.length
        const w = Math.max(120, Math.round(boxWidth > 0 ? boxWidth : 224))
        const h = 36
        if (n < 2) {
            return [Qt.point(0, h - 3), Qt.point(w, h - 3)]
        }
        let peak = 16
        for (let i = 0; i < n; i++) {
            peak = Math.max(peak, Number(hist[i] || 0))
        }
        const pts = []
        for (let j = 0; j < n; j++) {
            const x = Math.round((j / (n - 1)) * w)
            const ratio = Math.min(1.0, Number(hist[j] || 0) / peak)
            const y = Math.round((h - 4) - (ratio * (h - 8)))
            pts.push(Qt.point(x, y))
        }
        return pts
    }

    function buildNetSparklineAreaPoints(linePts) {
        if (!linePts || linePts.length < 2) {
            return []
        }
        const h = 36
        const first = linePts[0]
        const last = linePts[linePts.length - 1]
        const area = linePts.slice()
        area.push(Qt.point(last.x, h))
        area.push(Qt.point(first.x, h))
        area.push(Qt.point(first.x, first.y))
        return area
    }

    function formatMediaTime(seconds) {
        const total = Math.max(0, Math.floor(Number(seconds || 0)))
        if (!isFinite(total)) {
            return "--:--"
        }
        const hrs = Math.floor(total / 3600)
        const mins = Math.floor((total % 3600) / 60)
        const secs = total % 60
        const pad2 = function (n) { return n < 10 ? ("0" + n) : String(n) }
        if (hrs > 0) {
            return hrs + ":" + pad2(mins) + ":" + pad2(secs)
        }
        return pad2(mins) + ":" + pad2(secs)
    }

    function formattedClockTime() {
        const d = desktopClock.date
        if (!d) return "--:--"
        const fmt = AetherBridge.clockWidgetFormat === "hour12" ? "hh:mm AP" : "HH:mm"
        return Qt.formatDateTime(d, fmt)
    }

    function formattedClockHour() {
        const d = desktopClock.date
        if (!d) return "--"
        return Qt.formatDateTime(d, AetherBridge.clockWidgetFormat === "hour12" ? "hh" : "HH")
    }

    function formattedClockMinute() {
        const d = desktopClock.date
        if (!d) return "--"
        return Qt.formatDateTime(d, "mm")
    }

    function formattedClockMeridiem() {
        const d = desktopClock.date
        if (!d || AetherBridge.clockWidgetFormat !== "hour12") return ""
        return Qt.formatDateTime(d, "AP")
    }

    function formattedClockDate() {
        const d = desktopClock.date
        if (!d) return ""
        return AetherI18n.formatDateLong(d)
    }

    function syncInteractiveMask() {
        interactiveMask.changed()
    }

    function weatherIconForCode(code) {
        const c = Number(code || 0)
        if (c === 0) return "\uf185"
        if (c >= 1 && c <= 3) return "\uf6c4"
        if (c === 45 || c === 48) return "\uf75f"
        if ((c >= 51 && c <= 67) || (c >= 80 && c <= 82)) return "\uf73d"
        if ((c >= 71 && c <= 77) || c === 85 || c === 86) return "\uf2dc"
        if (c >= 95 && c <= 99) return "\uf76c"
        return "\uf0c2"
    }

    function formatRate(kib) {
        const v = Number(kib || 0)
        if (v >= 1024) {
            return (v / 1024.0).toFixed(1) + " MB/s"
        }
        return v + " KB/s"
    }

    function computeAnchorX(anchorName, itemW) {
        const w = widgetsWindow.width
        if (anchorName === "top_left" || anchorName === "bottom_left") {
            return widgetsWindow.safeLeftInset
        }
        if (anchorName === "top_center" || anchorName === "center" || anchorName === "bottom_center") {
            return Math.round((w - itemW) / 2)
        }
        return Math.max(widgetsWindow.safeLeftInset, w - itemW - widgetsWindow.safeRightInset)
    }

    function computeAnchorY(anchorName, itemH) {
        const h = widgetsWindow.height
        if (anchorName === "top_left" || anchorName === "top_center" || anchorName === "top_right") {
            return widgetsWindow.safeTopInset
        }
        if (anchorName === "center") {
            return Math.round((h - itemH) / 2)
        }
        return Math.max(widgetsWindow.safeTopInset, h - itemH - widgetsWindow.safeBottomInset)
    }

    function buildEditGridSvg(w, h) {
        const widthPx = Math.max(64, Math.round(w))
        const heightPx = Math.max(64, Math.round(h))
        const step = 32
        let d = ""
        for (let gx = step; gx < widthPx; gx += step) {
            d += "M " + gx + " 0 L " + gx + " " + heightPx + " "
        }
        for (let gy = step; gy < heightPx; gy += step) {
            d += "M 0 " + gy + " L " + widthPx + " " + gy + " "
        }
        return d
    }

    property bool calendarWantsKeyboardFocus: false

    screen: targetScreen
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: AetherBridge.widgetEditModeActive ? WlrLayer.Overlay : WlrLayer.Bottom
    WlrLayershell.keyboardFocus: (AetherBridge.widgetEditModeActive
        || widgetsWindow.calendarWantsKeyboardFocus)
        ? WlrKeyboardFocus.OnDemand
        : WlrKeyboardFocus.None
    WlrLayershell.namespace: "aether:widgets"
    color: "transparent"

    mask: AetherBridge.widgetEditModeActive ? null : interactiveMask

    Region {
        id: interactiveMask
        Region { item: mediaLoader.slotItem && mediaLoader.slotItem.visible ? mediaLoader.slotItem : null }
        Region { item: notesLoader.slotItem && notesLoader.slotItem.visible ? notesLoader.slotItem : null }
        Region { item: calendarLoader.slotItem && calendarLoader.slotItem.visible ? calendarLoader.slotItem : null }
        Region { item: focusTimerLoader.slotItem && focusTimerLoader.slotItem.visible ? focusTimerLoader.slotItem : null }
        Region { item: devHudLoader.slotItem && devHudLoader.slotItem.visible ? devHudLoader.slotItem : null }
        Region { item: weatherLoader.slotItem && weatherLoader.slotItem.visible ? weatherLoader.slotItem : null }
    }

    onWidthChanged: widgetsWindow.syncInteractiveMask()
    onHeightChanged: widgetsWindow.syncInteractiveMask()
    Component.onCompleted: {
        Qt.callLater(widgetsWindow.syncInteractiveMask)
        AetherBridge.requestSetAudioPlaybackState(widgetsWindow.isMediaPlaying)
    }

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Item {
        id: windowAnchor
        visible: false
    }

    Component.onDestruction: {
        const win = windowAnchor.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    SystemClock {
        id: desktopClock
        precision: SystemClock.Minutes
        enabled: AetherBridge.desktopWidgetsActive
            && (AetherBridge.isWidgetVisible("clock") || AetherBridge.isWidgetVisible("calendar"))
    }

    Loader {
        id: editModeBackdropLoader
        anchors.fill: parent
        z: 1
        active: AetherBridge.widgetEditModeActive
        sourceComponent: Component {
            Item {
                id: editModeBackdrop
                anchors.fill: parent
                focus: true

        Keys.onEscapePressed: AetherBridge.requestSetWidgetEditMode(false)

        Rectangle {
            anchors.fill: parent
            color: Qt.rgba(0, 0, 0, 0.24)
        }

        Item {
            id: safeAreaGuide
            x: widgetsWindow.safeLeftInset
            y: widgetsWindow.safeTopInset
            width: widgetsWindow.safeWidth
            height: widgetsWindow.safeHeight

            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer

                ShapePath {
                    fillColor: "transparent"
                    strokeColor: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.14)
                    strokeWidth: 1

                    PathSvg {
                        path: widgetsWindow.buildEditGridSvg(safeAreaGuide.width, safeAreaGuide.height)
                    }
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: Math.max(8, AetherBridge.geometryRounding)
                color: "transparent"
                border.width: 1
                border.color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.42)
            }
        }
    }

        }
    }

    Loader {
        id: editModeToolbarLoader
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(16, widgetsWindow.safeTopInset - 44)
        z: 100
        active: AetherBridge.widgetEditModeActive
        sourceComponent: Component {
            AetherGlassCard {
                id: editModeToolbar
                LayoutMirroring.enabled: AetherBridge.isRtl
                LayoutMirroring.childrenInherit: true
                implicitWidth: editToolbarRow.implicitWidth + 28
                implicitHeight: 42
                padding: 7
                popoverSurface: true
                showGlow: true

        RowLayout {
            id: editToolbarRow
            anchors.centerIn: parent
            spacing: 10

            AetherIconLabel {
                icon: "\uf047"
                text: AetherI18n.t("wgt_edit_mode_banner")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.onSurface
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            Rectangle {
                implicitWidth: 1
                implicitHeight: 18
                color: AetherBridge.outline
            }

            AetherButton {
                icon: "\uf067"
                text: AetherI18n.t("wgt_add_widget")
                onClicked: AetherBridge.requestToggleWidgetGallery()
            }

            AetherButton {
                icon: "\uf0e2"
                text: AetherI18n.t("wgt_reset_layout")
                onClicked: AetherBridge.requestApplyWidgetLayoutPreset("aether_classic")
            }

            AetherButton {
                icon: "\uf00c"
                text: AetherI18n.t("wgt_save_done")
                active: true
                onClicked: AetherBridge.requestSetWidgetEditMode(false)
            }
        }
    }
        }
    }

    Timer {
        interval: 1000
        repeat: true
        running: AetherBridge.desktopWidgetsActive
            && !widgetsWindow.desktopCovered
            && AetherBridge.isWidgetVisible("media_player")
            && widgetsWindow.activePlayer !== null
            && widgetsWindow.activePlayer.isPlaying
        onTriggered: {
            if (widgetsWindow.activePlayer) {
                widgetsWindow.activePlayer.positionChanged()
            }
        }
    }

    Loader {
        id: hwLoader
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("system_hardware")
        z: slotItem ? slotItem.z : 5
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: hwSlot
        widgetKind: "system_hardware"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: 268
        baseHeight: hwCardCol.implicitHeight + 26
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        AetherGlassCard {
            id: hardwareWidget
            anchors.fill: parent
            cardRadius: AetherBridge.geometryRounding
            surfaceVariant: AetherBridge.resolvedWidgetStyle
            glowIntensity: AetherBridge.resolvedGlowLevel
            padding: 13
            showGlow: true
            interactive: !AetherBridge.widgetEditModeActive
            onClicked: AetherBridge.openWidgetPopover("system_hardware", {})

            ColumnLayout {
                id: hwCardCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text { text: "\uf2db"; color: AetherBridge.primary; font.pixelSize: 12 }
                    Text {
                        text: AetherI18n.t("hw_widget_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.bold: true
                        Layout.fillWidth: true
                    }
                    Text {
                        text: AetherBridge.gpuState === "suspended_rtd3"
                            ? "RTD3 0W"
                            : (AetherBridge.gpuTempC >= 0 ? ("GPU " + AetherBridge.formatTemp(AetherBridge.gpuTempC, true)) : "GPU")
                        color: AetherBridge.gpuState === "suspended_rtd3"
                            ? AetherBridge.tertiary
                            : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
                    }
                }

                GridLayout {
                    visible: AetherBridge.resolvedGaugeStyle === "radial_arc"
                    Layout.fillWidth: true
                    columns: 4
                    columnSpacing: 4

                    AetherCircularGauge {
                        Layout.alignment: Qt.AlignHCenter
                        ringSize: 50
                        value: AetherBridge.cpuPercent
                        label: "CPU"
                        displayValue: AetherBridge.cpuPercent + "%"
                        accentColor: AetherBridge.cpuPercent >= 85 ? AetherBridge.warningColor : AetherBridge.accentAt(0)
                    }

                    AetherCircularGauge {
                        Layout.alignment: Qt.AlignHCenter
                        ringSize: 50
                        value: AetherBridge.ramPercent
                        label: "RAM"
                        displayValue: AetherBridge.ramPercent + "%"
                        accentColor: AetherBridge.ramPercent >= 85 ? AetherBridge.warningColor : AetherBridge.accentAt(1)
                    }

                    AetherCircularGauge {
                        Layout.alignment: Qt.AlignHCenter
                        ringSize: 50
                        value: AetherBridge.diskPercent >= 0 ? AetherBridge.diskPercent : 0
                        label: "DISK"
                        displayValue: AetherBridge.diskPercent >= 0 ? (AetherBridge.diskPercent + "%") : "--"
                        accentColor: AetherBridge.diskPercent >= 90 ? AetherBridge.dangerColor : AetherBridge.accentAt(2)
                    }

                    AetherCircularGauge {
                        Layout.alignment: Qt.AlignHCenter
                        ringSize: 50
                        value: AetherBridge.cpuTempC >= 0 ? AetherBridge.cpuTempC : 0
                        maxValue: 100
                        label: "TEMP"
                        displayValue: AetherBridge.cpuTempC >= 0 ? AetherBridge.formatTemp(AetherBridge.cpuTempC, false) : "--"
                        accentColor: AetherBridge.cpuTempC >= 85
                            ? AetherBridge.dangerColor
                            : (AetherBridge.cpuTempC >= 75 ? AetherBridge.warningColor : AetherBridge.accentAt(3))
                    }
                }

                ColumnLayout {
                    visible: AetherBridge.resolvedGaugeStyle === "linear_bar"
                    Layout.fillWidth: true
                    spacing: 6

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        RowLayout {
                            Layout.fillWidth: true
                            Text { text: "CPU"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                            Item { Layout.fillWidth: true }
                            Text { text: AetherBridge.cpuPercent + "%"; color: AetherBridge.onSurface; font.pixelSize: 10; font.bold: true; font.features: ({ "tnum": 1 }) }
                        }
                        AetherProgressBar { Layout.fillWidth: true; value: AetherBridge.cpuPercent; accentColor: AetherBridge.primary }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        RowLayout {
                            Layout.fillWidth: true
                            Text { text: "RAM"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                            Item { Layout.fillWidth: true }
                            Text { text: AetherBridge.ramPercent + "%"; color: AetherBridge.onSurface; font.pixelSize: 10; font.bold: true; font.features: ({ "tnum": 1 }) }
                        }
                        AetherProgressBar { Layout.fillWidth: true; value: AetherBridge.ramPercent; accentColor: AetherBridge.secondary }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        RowLayout {
                            Layout.fillWidth: true
                            Text { text: "DISK"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                            Item { Layout.fillWidth: true }
                            Text { text: AetherBridge.diskPercent >= 0 ? (AetherBridge.diskPercent + "%") : "--"; color: AetherBridge.onSurface; font.pixelSize: 10; font.bold: true; font.features: ({ "tnum": 1 }) }
                        }
                        AetherProgressBar { Layout.fillWidth: true; value: AetherBridge.diskPercent >= 0 ? AetherBridge.diskPercent : 0; accentColor: AetherBridge.secondary }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        RowLayout {
                            Layout.fillWidth: true
                            Text { text: "TEMP"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                            Item { Layout.fillWidth: true }
                            Text { text: AetherBridge.cpuTempC >= 0 ? AetherBridge.formatTemp(AetherBridge.cpuTempC, true) : "--"; color: AetherBridge.onSurface; font.pixelSize: 10; font.bold: true; font.features: ({ "tnum": 1 }) }
                        }
                        AetherProgressBar { Layout.fillWidth: true; value: AetherBridge.cpuTempC >= 0 ? AetherBridge.cpuTempC : 0; accentColor: AetherBridge.tertiary }
                    }
                }

                GridLayout {
                    visible: AetherBridge.resolvedGaugeStyle === "compact_numeric"
                    Layout.fillWidth: true
                    columns: 2
                    columnSpacing: 8
                    rowSpacing: 6

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 38
                        radius: Math.max(6, AetherBridge.geometryRounding - 6)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8
                            Text { text: "CPU"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                            Item { Layout.fillWidth: true }
                            Text { text: AetherBridge.cpuPercent + "%"; color: AetherBridge.primary; font.pixelSize: 12; font.bold: true; font.features: ({ "tnum": 1 }) }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 38
                        radius: Math.max(6, AetherBridge.geometryRounding - 6)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8
                            Text { text: "RAM"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                            Item { Layout.fillWidth: true }
                            Text { text: AetherBridge.ramPercent + "%"; color: AetherBridge.secondary; font.pixelSize: 12; font.bold: true; font.features: ({ "tnum": 1 }) }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 38
                        radius: Math.max(6, AetherBridge.geometryRounding - 6)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8
                            Text { text: "DISK"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                            Item { Layout.fillWidth: true }
                            Text { text: AetherBridge.diskPercent >= 0 ? (AetherBridge.diskPercent + "%") : "--"; color: AetherBridge.onSurface; font.pixelSize: 12; font.bold: true; font.features: ({ "tnum": 1 }) }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 38
                        radius: Math.max(6, AetherBridge.geometryRounding - 6)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8
                            Text { text: "TEMP"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                            Item { Layout.fillWidth: true }
                            Text {
                                text: AetherBridge.cpuTempC >= 0 ? AetherBridge.formatTemp(AetherBridge.cpuTempC, false) : "--"
                                color: AetherBridge.cpuTempC >= 80 ? AetherBridge.warningColor : AetherBridge.onSurface
                                font.pixelSize: 12
                                font.bold: true
                                font.features: ({ "tnum": 1 })
                            }
                        }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: AetherI18n.t("battery")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.bold: true
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: widgetsWindow.hasBattery
                                ? (widgetsWindow.batteryPercent + "% · "
                                    + (widgetsWindow.batteryCharging
                                        ? AetherI18n.t("battery_charging")
                                        : AetherI18n.t("battery_discharging")))
                                : AetherI18n.t("battery_ac")
                            color: AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: true
                            font.features: ({ "tnum": 1 })
                        }
                    }

                    AetherProgressBar {
                        Layout.fillWidth: true
                        value: widgetsWindow.hasBattery ? widgetsWindow.batteryPercent : 100
                        invertWarning: widgetsWindow.hasBattery && !widgetsWindow.batteryCharging
                    }
                }
            }
        }
    }
        }
    }

    Loader {
        id: mediaLoader
        opacity: widgetsWindow.overviewOpacity
        Behavior on opacity { NumberAnimation { duration: widgetsWindow.overviewFadeMs; easing.type: Easing.OutCubic } }
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("media_player")
        z: slotItem ? slotItem.z : 5
        onItemChanged: Qt.callLater(widgetsWindow.syncInteractiveMask)
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: mediaSlot
        widgetKind: "media_player"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: 268
        baseHeight: mediaCol.implicitHeight + 26
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        AetherGlassCard {
            id: mediaWidget
            anchors.fill: parent
            cardRadius: AetherBridge.geometryRounding
            surfaceVariant: AetherBridge.resolvedWidgetStyle
            glowIntensity: AetherBridge.resolvedGlowLevel
            padding: 13

            ColumnLayout {
                id: mediaCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 8

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    ClippingRectangle {
                        implicitWidth: 48
                        implicitHeight: 48
                        radius: Math.max(8, AetherBridge.geometryRounding - 6)
                        color: AetherBridge.primarySubtle
                        contentUnderBorder: true
                        border.width: 1
                        border.color: AetherBridge.outline

                        Image {
                            id: coverArtImage
                            anchors.fill: parent
                            visible: status === Image.Ready
                            source: widgetsWindow.resolvedTrackArtUrl
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            cache: false
                            sourceSize.width: Math.max(1, Math.ceil(width * Math.max(1.0, Screen.devicePixelRatio || 1.0)))
                            sourceSize.height: Math.max(1, Math.ceil(height * Math.max(1.0, Screen.devicePixelRatio || 1.0)))
                        }

                        Text {
                            anchors.centerIn: parent
                            visible: coverArtImage.status !== Image.Ready
                            text: "\uf001"
                            color: AetherBridge.primary
                            font.pixelSize: 18
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        Text {
                            text: widgetsWindow.activePlayer && widgetsWindow.activePlayer.trackTitle
                                ? String(widgetsWindow.activePlayer.trackTitle)
                                : AetherI18n.t("media_idle")
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                            font.bold: true
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }

                        Text {
                            text: widgetsWindow.activePlayer && widgetsWindow.activePlayer.trackArtist
                                ? String(widgetsWindow.activePlayer.trackArtist)
                                : (widgetsWindow.activePlayer
                                    ? String(widgetsWindow.activePlayer.identity || "MPRIS")
                                    : AetherI18n.t("media_no_player"))
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                }

                ColumnLayout {
                    visible: widgetsWindow.activePlayer !== null && widgetsWindow.activePlayer.length > 0
                    Layout.fillWidth: true
                    spacing: 4

                    Item {
                        id: mediaSeekTrack
                        Layout.fillWidth: true
                        implicitHeight: 14
                        LayoutMirroring.enabled: false
                        LayoutMirroring.childrenInherit: true

                        Rectangle {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            height: 6
                            radius: 3
                            color: Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.32)
                            border.width: 1
                            border.color: AetherBridge.outline
                            clip: true

                            Rectangle {
                                anchors.left: parent.left
                                anchors.top: parent.top
                                anchors.bottom: parent.bottom
                                radius: 3
                                width: Math.round(parent.width * widgetsWindow.mediaProgressRatio)
                                gradient: Gradient {
                                    orientation: Gradient.Horizontal
                                    GradientStop { position: 0.0; color: AetherBridge.primary }
                                    GradientStop { position: 1.0; color: AetherBridge.secondary }
                                }

                                Behavior on width {
                                    NumberAnimation { duration: Math.min(150, AetherBridge.effectiveMotionMs); easing.type: Easing.OutCubic }
                                }
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            enabled: widgetsWindow.activePlayer !== null
                                && widgetsWindow.activePlayer.canSeek
                                && widgetsWindow.activePlayer.positionSupported
                                && widgetsWindow.activePlayer.length > 0
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: function (mouse) {
                                const p = widgetsWindow.activePlayer
                                if (!p || !p.canSeek || !p.positionSupported || !(p.length > 0)) {
                                    return
                                }
                                const ratio = Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width)))
                                p.position = ratio * p.length
                                p.positionChanged()
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true

                        Text {
                            text: widgetsWindow.activePlayer
                                ? widgetsWindow.formatMediaTime(widgetsWindow.activePlayer.position)
                                : "00:00"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            font.features: ({ "tnum": 1 })
                        }

                        Item { Layout.fillWidth: true }

                        Text {
                            text: widgetsWindow.activePlayer
                                ? widgetsWindow.formatMediaTime(widgetsWindow.activePlayer.length)
                                : "00:00"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            font.features: ({ "tnum": 1 })
                        }
                    }
                }

                RowLayout {
                    visible: widgetsWindow.activePlayer !== null
                    Layout.fillWidth: true
                    spacing: 6

                    Item { Layout.fillWidth: true }

                    AetherButton {
                        icon: "\uf074"
                        variant: "ghost"
                        implicitHeight: 26
                        horizontalPadding: 7
                        active: widgetsWindow.activePlayer !== null && Boolean(widgetsWindow.activePlayer.shuffle)
                        onClicked: {
                            if (widgetsWindow.activePlayer && widgetsWindow.activePlayer.shuffleSupported) {
                                widgetsWindow.activePlayer.shuffle = !widgetsWindow.activePlayer.shuffle
                            }
                        }
                    }

                    AetherButton {
                        icon: "\uf048"
                        variant: "ghost"
                        implicitHeight: 26
                        horizontalPadding: 8
                        onClicked: { if (widgetsWindow.activePlayer) widgetsWindow.activePlayer.previous() }
                    }

                    AetherButton {
                        icon: widgetsWindow.activePlayer && widgetsWindow.activePlayer.isPlaying ? "\uf04c" : "\uf04b"
                        variant: "primary"
                        implicitHeight: 28
                        horizontalPadding: 11
                        onClicked: { if (widgetsWindow.activePlayer) widgetsWindow.activePlayer.togglePlaying() }
                    }

                    AetherButton {
                        icon: "\uf051"
                        variant: "ghost"
                        implicitHeight: 26
                        horizontalPadding: 8
                        onClicked: { if (widgetsWindow.activePlayer) widgetsWindow.activePlayer.next() }
                    }

                    AetherButton {
                        icon: "\uf01e"
                        variant: "ghost"
                        implicitHeight: 26
                        horizontalPadding: 7
                        active: widgetsWindow.activePlayer !== null
                            && widgetsWindow.activePlayer.loopState !== MprisLoopState.None
                        onClicked: {
                            if (widgetsWindow.activePlayer && widgetsWindow.activePlayer.loopSupported) {
                                widgetsWindow.activePlayer.loopState =
                                    widgetsWindow.activePlayer.loopState === MprisLoopState.None
                                        ? MprisLoopState.Playlist
                                        : MprisLoopState.None
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }
                }
            }
        }
    }
        }
    }

    Loader {
        id: netLoader
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("network_monitor")
        z: slotItem ? slotItem.z : 5
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: netSlot
        widgetKind: "network_monitor"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: 268
        baseHeight: netCol.implicitHeight + 24
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        AetherGlassCard {
            id: networkWidget
            anchors.fill: parent
            cardRadius: AetherBridge.geometryRounding
            surfaceVariant: AetherBridge.resolvedWidgetStyle
            glowIntensity: AetherBridge.resolvedGlowLevel
            padding: 12
            interactive: !AetherBridge.widgetEditModeActive
            onClicked: AetherBridge.openWidgetPopover("network_monitor", {})

            ColumnLayout {
                id: netCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text { text: "\uf1eb"; color: AetherBridge.tertiary; font.pixelSize: 12 }
                    Text {
                        text: AetherI18n.t("net_widget_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.bold: true
                        Layout.fillWidth: true
                    }
                    Text {
                        text: AetherBridge.netState === "connected"
                            ? AetherI18n.t("net_online")
                            : AetherI18n.t("net_offline")
                        color: AetherBridge.netState === "connected"
                            ? AetherBridge.tertiary
                            : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    Text {
                        text: "↓ " + widgetsWindow.formatRate(AetherBridge.netRxKibS)
                        color: AetherBridge.accentAt(6)
                        font.pixelSize: 11
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }

                    Text {
                        text: "↑ " + widgetsWindow.formatRate(AetherBridge.netTxKibS)
                        color: AetherBridge.accentAt(7)
                        font.pixelSize: 11
                        font.features: ({ "tnum": 1 })
                    }
                }

                Item {
                    id: netChartBox
                    Layout.fillWidth: true
                    implicitHeight: 36
                    readonly property var sparklinePoints: widgetsWindow.buildNetSparklinePoints(
                        netChartBox.width,
                        AetherBridge.netRxHistory
                    )
                    readonly property var sparklineAreaPoints: widgetsWindow.buildNetSparklineAreaPoints(
                        netChartBox.sparklinePoints
                    )

                    Shape {
                        anchors.fill: parent
                        preferredRendererType: Shape.CurveRenderer

                        ShapePath {
                            strokeWidth: 0
                            strokeColor: "transparent"
                            fillGradient: LinearGradient {
                                x1: 0
                                y1: 0
                                x2: 0
                                y2: 36
                                GradientStop {
                                    position: 0.0
                                    color: Qt.rgba(AetherBridge.accentAt(6).r, AetherBridge.accentAt(6).g, AetherBridge.accentAt(6).b, 0.34)
                                }
                                GradientStop {
                                    position: 1.0
                                    color: Qt.rgba(AetherBridge.accentAt(7).r, AetherBridge.accentAt(7).g, AetherBridge.accentAt(7).b, 0.0)
                                }
                            }

                            PathPolyline {
                                path: netChartBox.sparklineAreaPoints
                            }
                        }

                        ShapePath {
                            fillColor: "transparent"
                            strokeColor: AetherBridge.tertiary
                            strokeWidth: 1.8
                            capStyle: ShapePath.RoundCap
                            joinStyle: ShapePath.RoundJoin

                            PathPolyline {
                                path: netChartBox.sparklinePoints
                            }
                        }
                    }
                }
            }
        }
    }
        }
    }

    Loader {
        id: visualizerLoader
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("audio_visualizer")
        z: slotItem ? slotItem.z : 5
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: visualizerSlot
        widgetKind: "audio_visualizer"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: 268
        baseHeight: AetherBridge.resolvedVisualizerStyle === "minimal_line" ? 44 : 68
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        AetherGlassCard {
            id: visualizerCard
            visible: AetherBridge.resolvedVisualizerStyle !== "minimal_line"
            anchors.fill: parent
            padding: 10
            surfaceVariant: AetherBridge.resolvedWidgetStyle
            glowIntensity: AetherBridge.audioSpectrumActive ? AetherBridge.resolvedGlowLevel : "none"
            opacity: AetherBridge.audioSpectrumActive ? 1.0 : 0.56

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs }
            }

            Item {
                id: visualizerHost
                anchors.fill: parent

                Shape {
                    anchors.fill: parent
                    visible: AetherBridge.resolvedVisualizerStyle === "liquid_wave"
                    preferredRendererType: Shape.CurveRenderer

                    ShapePath {
                        strokeWidth: 0
                        strokeColor: "transparent"
                        fillGradient: LinearGradient {
                            x1: 0
                            y1: 0
                            x2: visualizerHost.width
                            y2: visualizerHost.height
                            GradientStop {
                                position: 0.0
                                color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.40)
                            }
                            GradientStop {
                                position: 0.55
                                color: Qt.rgba(AetherBridge.secondary.r, AetherBridge.secondary.g, AetherBridge.secondary.b, 0.30)
                            }
                            GradientStop {
                                position: 1.0
                                color: Qt.rgba(AetherBridge.secondary.r, AetherBridge.secondary.g, AetherBridge.secondary.b, 0.0)
                            }
                        }

                        PathSvg {
                            path: widgetsWindow.buildAudioWaveSvg(visualizerHost.width, visualizerHost.height, true)
                        }
                    }

                    ShapePath {
                        fillColor: "transparent"
                        strokeColor: AetherBridge.secondary
                        strokeWidth: 2.0
                        capStyle: ShapePath.RoundCap
                        joinStyle: ShapePath.RoundJoin

                        PathSvg {
                            path: widgetsWindow.buildAudioWaveSvg(visualizerHost.width, visualizerHost.height, false)
                        }
                    }
                }

                Row {
                    anchors.fill: parent
                    anchors.topMargin: 4
                    anchors.bottomMargin: 2
                    visible: AetherBridge.resolvedVisualizerStyle === "harmonic_bars"
                    spacing: 4

                    Repeater {
                        model: 18

                        Item {
                            id: barSlot
                            required property int index
                            width: Math.max(4, Math.floor((visualizerHost.width - (17 * 4)) / 18))
                            height: parent.height

                            readonly property int bandVal: (AetherBridge.audioSpectrumActive
                                && Array.isArray(AetherBridge.audioSpectrumBands)
                                && barSlot.index < AetherBridge.audioSpectrumBands.length)
                                ? Math.max(0, Math.min(100, Number(AetherBridge.audioSpectrumBands[barSlot.index] || 0)))
                                : 0

                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.bottom: parent.bottom
                                width: parent.width
                                height: Math.max(3, Math.round((barSlot.bandVal / 100.0) * (barSlot.height - 2)))
                                radius: Math.max(2, Math.floor(width / 2))
                                opacity: AetherBridge.audioSpectrumActive ? 0.90 : 0.34
                                gradient: Gradient {
                                    GradientStop {
                                        position: 0.0
                                        color: AetherBridge.spectrumStopColor(Math.min(1.0, (barSlot.index + 1) / 17.0))
                                    }
                                    GradientStop {
                                        position: 1.0
                                        color: AetherBridge.spectrumStopColor(barSlot.index / 17.0)
                                    }
                                }

                                Behavior on height {
                                    enabled: AetherBridge.audioSpectrumActive && !widgetsWindow.desktopCovered && AetherBridge.effectiveMotionMs > 0
                                    NumberAnimation { duration: 68; easing.type: Easing.OutQuad }
                                }
                            }
                        }
                    }
                }
            }
        }

        Item {
            id: minimalVisualizerHost
            visible: AetherBridge.resolvedVisualizerStyle === "minimal_line"
            anchors.fill: parent
            opacity: AetherBridge.audioSpectrumActive ? 0.95 : 0.42

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs }
            }

            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer

                ShapePath {
                    fillColor: "transparent"
                    strokeColor: AetherBridge.secondary
                    strokeWidth: 1.8
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin

                    PathSvg {
                        path: widgetsWindow.buildAudioWaveSvg(minimalVisualizerHost.width, minimalVisualizerHost.height, false)
                    }
                }
            }
        }
    }
        }
    }

    Loader {
        id: clockLoader
        opacity: widgetsWindow.overviewOpacity
        Behavior on opacity { NumberAnimation { duration: widgetsWindow.overviewFadeMs; easing.type: Easing.OutCubic } }
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("clock")
        z: slotItem ? slotItem.z : 5
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: clockSlot
        widgetKind: "clock"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: Math.max(
            296,
            Math.ceil(clockWidget.implicitWidth + clockSilhouette.contentInsetX * 2)
        )
        baseHeight: Math.max(
            114,
            Math.ceil(clockWidget.implicitHeight + clockSilhouette.contentInsetY * 2)
        )
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        property string lastMinuteDisplayed: ""
        readonly property string effectiveClockSilhouette: AetherBridge.clockWidgetSilhouette === "auto"
            ? AetherBridge.resolvedClockSilhouette
            : AetherBridge.clockWidgetSilhouette
        readonly property string displayedMinuteText: widgetsWindow.formattedClockMinute()
        onDisplayedMinuteTextChanged: {
            if (clockSlot.lastMinuteDisplayed.length > 0 && clockSlot.lastMinuteDisplayed !== clockSlot.displayedMinuteText) {
                clockSilhouette.pulse()
            }
            clockSlot.lastMinuteDisplayed = clockSlot.displayedMinuteText
        }

        AetherClockSilhouette {
            id: clockSilhouette
            anchors.fill: parent
            silhouetteStyle: clockSlot.effectiveClockSilhouette
        }

        Rectangle {
            visible: !clockSilhouette.isVisibleSilhouette
            anchors.fill: parent
            radius: AetherBridge.geometryRounding
            color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.42)
            border.width: 1
            border.color: AetherBridge.outline
        }

        HoverHandler {
            onHoveredChanged: {
                if (hovered) {
                    clockSilhouette.pulse()
                }
            }
        }

        ColumnLayout {
            id: clockWidget
            anchors.centerIn: parent
            spacing: 4

            RowLayout {
                Layout.alignment: clockSilhouette.isVisibleSilhouette ? Qt.AlignHCenter : Qt.AlignRight
                spacing: 2

                Text {
                    text: widgetsWindow.formattedClockHour()
                    color: AetherBridge.accentAt(10)
                    font.pixelSize: Math.round(62 * (AetherBridge.clockWidgetScale / 100.0))
                    font.weight: Font.Bold
                    font.features: ({ "tnum": 1 })
                    style: Text.Raised
                    styleColor: "#cc000000"
                }

                Text {
                    text: ":"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: Math.round(58 * (AetherBridge.clockWidgetScale / 100.0))
                    font.weight: Font.Bold
                    style: Text.Raised
                    styleColor: "#cc000000"
                }

                Text {
                    text: widgetsWindow.formattedClockMinute()
                    color: AetherBridge.accentAt(11)
                    font.pixelSize: Math.round(62 * (AetherBridge.clockWidgetScale / 100.0))
                    font.weight: Font.Bold
                    font.features: ({ "tnum": 1 })
                    style: Text.Raised
                    styleColor: "#cc000000"
                }

                Text {
                    visible: widgetsWindow.formattedClockMeridiem().length > 0
                    text: " " + widgetsWindow.formattedClockMeridiem()
                    color: AetherBridge.accentAt(11)
                    font.pixelSize: Math.round(20 * (AetherBridge.clockWidgetScale / 100.0))
                    font.weight: Font.DemiBold
                    Layout.alignment: Qt.AlignBottom
                    Layout.bottomMargin: 10
                    style: Text.Raised
                    styleColor: "#cc000000"
                }
            }

            Text {
                Layout.alignment: clockSilhouette.isVisibleSilhouette ? Qt.AlignHCenter : Qt.AlignRight
                text: widgetsWindow.formattedClockDate()
                color: AetherBridge.onSurface
                font.pixelSize: Math.round(13 * (AetherBridge.clockWidgetScale / 100.0))
                font.weight: Font.DemiBold
                style: Text.Raised
                styleColor: "#cc000000"
            }

            Rectangle {
                Layout.alignment: clockSilhouette.isVisibleSilhouette ? Qt.AlignHCenter : Qt.AlignRight
                implicitWidth: 64
                implicitHeight: 2
                radius: 1
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: AetherBridge.accentAt(10) }
                    GradientStop { position: 1.0; color: AetherBridge.accentAt(11) }
                }
            }

            Text {
                visible: AetherBridge.clockWidgetQuote.length > 0
                Layout.alignment: clockSilhouette.isVisibleSilhouette ? Qt.AlignHCenter : Qt.AlignRight
                text: AetherBridge.clockWidgetQuote
                color: AetherBridge.onSurface
                font.pixelSize: 12
                font.italic: true
                style: Text.Raised
                styleColor: "#cc000000"
            }
        }
    }
        }
    }

    Loader {
        id: weatherLoader
        opacity: widgetsWindow.overviewOpacity
        Behavior on opacity { NumberAnimation { duration: widgetsWindow.overviewFadeMs; easing.type: Easing.OutCubic } }
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("weather")
        z: slotItem ? slotItem.z : 5
        onItemChanged: Qt.callLater(widgetsWindow.syncInteractiveMask)
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: weatherSlot
        widgetKind: "weather"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: 276
        baseHeight: Math.max(104, weatherCol.implicitHeight + 24)
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        AetherGlassCard {
            id: weatherWidget
            anchors.fill: parent
            cardRadius: AetherBridge.geometryRounding
            surfaceVariant: AetherBridge.resolvedWidgetStyle
            glowIntensity: AetherBridge.resolvedGlowLevel
            padding: 12
            interactive: !AetherBridge.widgetEditModeActive
            onClicked: AetherBridge.openWidgetPopover("weather", {})

            ColumnLayout {
                id: weatherCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 8

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Text {
                        text: AetherBridge.weatherStatus === "unavailable"
                            ? "\uf071"
                            : widgetsWindow.weatherIconForCode(
                                AetherBridge.weatherData ? AetherBridge.weatherData.condition_code : 0
                            )
                        color: AetherBridge.weatherStatus === "unavailable"
                            ? AetherBridge.warningColor
                            : AetherBridge.accentAt(7)
                        font.pixelSize: 24
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1

                        Text {
                            text: {
                                if (AetherBridge.weatherStatus === "ready" && AetherBridge.weatherData) {
                                    return AetherBridge.formatTemp(AetherBridge.weatherData.temp_c, true) + " · " + String(AetherBridge.weatherData.condition || "")
                                }
                                if (AetherBridge.weatherStatus === "unavailable") {
                                    return AetherI18n.t("weather_unavailable")
                                }
                                return AetherI18n.t("weather_loading")
                            }
                            color: AetherBridge.onSurface
                            font.pixelSize: 13
                            font.bold: true
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }

                        Text {
                            text: {
                                if (AetherBridge.weatherStatus === "ready" && AetherBridge.weatherData && AetherBridge.weatherData.location) {
                                    return String(AetherBridge.weatherData.location)
                                }
                                if (AetherBridge.weatherLocation.length > 0) {
                                    return AetherBridge.weatherLocation
                                }
                                return AetherI18n.t("weather_auto_location")
                            }
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }

                    Rectangle {
                        implicitWidth: AetherBridge.weatherStatus === "unavailable"
                            ? (retryText.implicitWidth + 14)
                            : 24
                        implicitHeight: 24
                        radius: 8
                        color: weatherRefreshMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"
                        border.width: AetherBridge.weatherStatus === "unavailable" ? 1 : 0
                        border.color: AetherBridge.primary

                        Text {
                            id: retryText
                            anchors.centerIn: parent
                            text: AetherBridge.weatherStatus === "unavailable"
                                ? AetherI18n.t("weather_retry")
                                : "\uf021"
                            color: AetherBridge.tertiary
                            font.pixelSize: AetherBridge.weatherStatus === "unavailable" ? 10 : 11
                            font.bold: AetherBridge.weatherStatus === "unavailable"
                        }

                        MouseArea {
                            id: weatherRefreshMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: AetherBridge.requestRefreshWeather()
                        }
                    }
                }

                RowLayout {
                    visible: AetherBridge.weatherData
                        && Array.isArray(AetherBridge.weatherData.forecast)
                        && AetherBridge.weatherData.forecast.length > 0
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: AetherBridge.weatherData && Array.isArray(AetherBridge.weatherData.forecast)
                            ? AetherBridge.weatherData.forecast
                            : []

                        Rectangle {
                            id: dayChip
                            required property var modelData
                            Layout.fillWidth: true
                            implicitHeight: 40
                            radius: 8
                            color: AetherBridge.glassPillBg
                            border.width: 1
                            border.color: AetherBridge.outline

                            ColumnLayout {
                                anchors.centerIn: parent
                                spacing: 1
                                Text {
                                    Layout.alignment: Qt.AlignHCenter
                                    text: String(dayChip.modelData.day_label || "").slice(5)
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 9
                                }
                                Text {
                                    Layout.alignment: Qt.AlignHCenter
                                    text: dayChip.modelData.min_c + "° / " + dayChip.modelData.max_c + "°"
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 10
                                    font.bold: true
                                    font.features: ({ "tnum": 1 })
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

    Loader {
        id: notesLoader
        opacity: widgetsWindow.overviewOpacity
        Behavior on opacity { NumberAnimation { duration: widgetsWindow.overviewFadeMs; easing.type: Easing.OutCubic } }
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("quick_notes")
        z: slotItem ? slotItem.z : 5
        onItemChanged: Qt.callLater(widgetsWindow.syncInteractiveMask)
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: notesSlot
        widgetKind: "quick_notes"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: 276
        baseHeight: Math.max(92, notesCol.implicitHeight + 24)
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        AetherGlassCard {
            id: notesWidget
            property bool rawEditMode: false
            property string mdTaskDraft: ""
            property string mdRawDraft: AetherBridge.notesMarkdownRaw
            readonly property bool mdModeActive: AetherBridge.notesMarkdownPath.length > 0

            anchors.fill: parent
            cardRadius: AetherBridge.geometryRounding
            surfaceVariant: AetherBridge.resolvedWidgetStyle
            glowIntensity: AetherBridge.resolvedGlowLevel
            padding: 12

            Connections {
                target: AetherBridge
                function onNotesMarkdownRawChanged() {
                    if (!notesWidget.rawEditMode) {
                        notesWidget.mdRawDraft = AetherBridge.notesMarkdownRaw
                    }
                }
            }

            ColumnLayout {
                id: notesCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 7

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    AetherIconLabel {
                        icon: "\uf249"
                        text: AetherI18n.t("notes_widget_title")
                        iconColor: AetherBridge.accentAt(11)
                        textColor: AetherBridge.accentTextAt(11)
                        iconSize: 12
                        fontSize: 11
                        bold: true
                        gap: 7
                    }

                    Item { Layout.fillWidth: true }

                    AetherButton {
                        visible: notesWidget.mdModeActive
                        text: notesWidget.rawEditMode
                            ? AetherI18n.t("notes_md_tasks_btn")
                            : AetherI18n.t("notes_md_raw_btn")
                        variant: notesWidget.rawEditMode ? "primary" : "ghost"
                        implicitHeight: 22
                        fontSize: 9
                        horizontalPadding: 6
                        onClicked: {
                            notesWidget.rawEditMode = !notesWidget.rawEditMode
                            if (notesWidget.rawEditMode) {
                                notesWidget.mdRawDraft = AetherBridge.notesMarkdownRaw
                            }
                        }
                    }

                    AetherButton {
                        visible: !notesWidget.mdModeActive
                        icon: "\uf067"
                        variant: "ghost"
                        implicitHeight: 22
                        horizontalPadding: 6
                        onClicked: AetherBridge.openWidgetPopover("quick_notes", {})
                    }
                }

                ColumnLayout {
                    visible: notesWidget.mdModeActive && !notesWidget.rawEditMode
                    Layout.fillWidth: true
                    spacing: 5

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 4

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 26
                            radius: 6
                            color: AetherBridge.glassPillBg
                            border.width: 1
                            border.color: mdTaskInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                            TextInput {
                                id: mdTaskInput
                                anchors.fill: parent
                                anchors.leftMargin: 7
                                anchors.rightMargin: 7
                                verticalAlignment: Text.AlignVCenter
                                color: AetherBridge.onSurface
                                font.pixelSize: 10
                                clip: true
                                text: notesWidget.mdTaskDraft
                                onTextEdited: notesWidget.mdTaskDraft = text
                                onAccepted: {
                                    AetherBridge.requestAddQuickNoteTask(notesWidget.mdTaskDraft)
                                    notesWidget.mdTaskDraft = ""
                                }

                                Text {
                                    anchors.fill: parent
                                    verticalAlignment: Text.AlignVCenter
                                    visible: mdTaskInput.text.length === 0
                                    text: AetherI18n.t("notes_md_add_ph")
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 10
                                    elide: Text.ElideRight
                                }
                            }
                        }

                        AetherButton {
                            icon: "\uf067"
                            variant: "primary"
                            implicitHeight: 26
                            horizontalPadding: 6
                            onClicked: {
                                AetherBridge.requestAddQuickNoteTask(notesWidget.mdTaskDraft)
                                notesWidget.mdTaskDraft = ""
                            }
                        }
                    }

                    Text {
                        visible: !Array.isArray(AetherBridge.notesMarkdownTasks) || AetherBridge.notesMarkdownTasks.length === 0
                        text: AetherBridge.notesMarkdownError.length > 0
                            ? AetherBridge.notesMarkdownError
                            : AetherI18n.t("notes_empty")
                        color: AetherBridge.notesMarkdownError.length > 0 ? AetherBridge.dangerColor : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }

                    Repeater {
                        model: Array.isArray(AetherBridge.notesMarkdownTasks)
                            ? AetherBridge.notesMarkdownTasks.slice(0, 8)
                            : []

                        Rectangle {
                            id: mdTaskRow
                            required property var modelData
                            readonly property bool isDone: Boolean(mdTaskRow.modelData.checked)
                            readonly property int indentPx: Math.min(24, String(mdTaskRow.modelData.indent || "").length * 6)
                            Layout.fillWidth: true
                            implicitHeight: 24
                            radius: 6
                            color: mdTaskHover.containsMouse ? AetherBridge.primarySubtle : "transparent"

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 4 + mdTaskRow.indentPx
                                anchors.rightMargin: 4
                                spacing: 7

                                Text {
                                    text: mdTaskRow.isDone ? "\uf14a" : "\uf096"
                                    color: mdTaskRow.isDone ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                    font.pixelSize: 12
                                }

                                Text {
                                    text: String(mdTaskRow.modelData.text || "")
                                    color: mdTaskRow.isDone ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                                    font.pixelSize: 11
                                    font.strikeout: mdTaskRow.isDone
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }

                            MouseArea {
                                id: mdTaskHover
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: AetherBridge.requestToggleQuickNoteTask(mdTaskRow.modelData.line_index)
                            }
                        }
                    }
                }

                ColumnLayout {
                    visible: notesWidget.mdModeActive && notesWidget.rawEditMode
                    Layout.fillWidth: true
                    spacing: 6

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 120
                        radius: 6
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: mdRawEdit.activeFocus ? AetherBridge.primary : AetherBridge.outline
                        clip: true

                        Flickable {
                            anchors.fill: parent
                            anchors.margins: 6
                            contentWidth: width
                            contentHeight: mdRawEdit.contentHeight
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds

                            TextEdit {
                                id: mdRawEdit
                                width: parent.width
                                color: AetherBridge.onSurface
                                font.pixelSize: 10
                                wrapMode: TextEdit.Wrap
                                text: notesWidget.mdRawDraft
                                onTextChanged: notesWidget.mdRawDraft = text
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true

                        Item { Layout.fillWidth: true }

                        AetherButton {
                            text: AetherI18n.t("notes_md_save_btn")
                            variant: "primary"
                            implicitHeight: 24
                            fontSize: 10
                            horizontalPadding: 10
                            onClicked: {
                                AetherBridge.requestSaveQuickNotesMarkdownRaw(notesWidget.mdRawDraft)
                                notesWidget.rawEditMode = false
                            }
                        }
                    }
                }

                Text {
                    visible: !notesWidget.mdModeActive && (!Array.isArray(AetherBridge.quickNotes) || AetherBridge.quickNotes.length === 0)
                    text: AetherI18n.t("notes_empty")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                Repeater {
                    model: notesWidget.mdModeActive
                        ? []
                        : (Array.isArray(AetherBridge.quickNotes) ? AetherBridge.quickNotes.slice(0, 5) : [])

                    Rectangle {
                        id: noteRow
                        required property var modelData
                        readonly property bool isDone: String(noteRow.modelData.state) === "completed"
                        Layout.fillWidth: true
                        implicitHeight: 24
                        radius: 6
                        color: noteTextHover.containsMouse || checkHover.containsMouse
                            ? AetherBridge.primarySubtle
                            : "transparent"

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 4
                            anchors.rightMargin: 4
                            spacing: 7

                            Item {
                                implicitWidth: 18
                                implicitHeight: 20

                                Text {
                                    anchors.centerIn: parent
                                    text: noteRow.isDone ? "\uf14a" : "\uf096"
                                    color: noteRow.isDone ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                    font.pixelSize: 12
                                }

                                MouseArea {
                                    id: checkHover
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: AetherBridge.requestToggleQuickNote(noteRow.modelData.id)
                                }
                            }

                            Item {
                                Layout.fillWidth: true
                                implicitHeight: 20

                                RowLayout {
                                    anchors.fill: parent
                                    spacing: 4

                                    Text {
                                        visible: Boolean(noteRow.modelData.pinned)
                                        font.pixelSize: 9
                                        color: AetherBridge.tertiary
                                        text: "\uf08d"
                                    }

                                    Text {
                                        text: String(noteRow.modelData.text || "")
                                        color: noteRow.isDone ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                                        font.pixelSize: 11
                                        font.strikeout: noteRow.isDone
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }
                                }

                                MouseArea {
                                    id: noteTextHover
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: AetherBridge.openWidgetPopover("quick_notes", noteRow.modelData)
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

    Loader {
        id: calendarLoader
        opacity: widgetsWindow.overviewOpacity
        Behavior on opacity { NumberAnimation { duration: widgetsWindow.overviewFadeMs; easing.type: Easing.OutCubic } }
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("calendar")
        z: slotItem ? slotItem.z : 5
        onItemChanged: Qt.callLater(widgetsWindow.syncInteractiveMask)
        onActiveChanged: {
            if (!active) {
                widgetsWindow.calendarWantsKeyboardFocus = false
            }
        }
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: calendarSlot
        widgetKind: "calendar"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: Math.max(264, calendarWidget.preferredWidth)
        baseHeight: Math.max(220, calendarWidget.implicitHeight)
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        CalendarDesktopWidget {
            id: calendarWidget
            anchors.fill: parent
            currentDate: desktopClock.date
            onWantsKeyboardFocusChanged: widgetsWindow.calendarWantsKeyboardFocus = wantsKeyboardFocus
            Component.onDestruction: widgetsWindow.calendarWantsKeyboardFocus = false
        }
    }
        }
    }

    Loader {
        id: focusTimerLoader
        opacity: widgetsWindow.overviewOpacity
        Behavior on opacity { NumberAnimation { duration: widgetsWindow.overviewFadeMs; easing.type: Easing.OutCubic } }
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("focus_timer")
        z: slotItem ? slotItem.z : 5
        onItemChanged: Qt.callLater(widgetsWindow.syncInteractiveMask)
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: focusTimerSlot
        widgetKind: "focus_timer"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: 264
        baseHeight: Math.max(148, focusTimerWidget.implicitHeight)
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        FocusTimerDesktopWidget {
            id: focusTimerWidget
            anchors.fill: parent
        }
    }
        }
    }

    Loader {
        id: devHudLoader
        opacity: widgetsWindow.overviewOpacity
        Behavior on opacity { NumberAnimation { duration: widgetsWindow.overviewFadeMs; easing.type: Easing.OutCubic } }
        readonly property Item slotItem: item as Item
        active: AetherBridge.isWidgetVisible("dev_hud")
        z: slotItem ? slotItem.z : 5
        onItemChanged: Qt.callLater(widgetsWindow.syncInteractiveMask)
        sourceComponent: Component {
    DraggableWidgetSlot {
        id: devHudSlot
        widgetKind: "dev_hud"
        safeLeft: widgetsWindow.safeLeftInset
        safeTop: widgetsWindow.safeTopInset
        safeWidth: widgetsWindow.safeWidth
        safeHeight: widgetsWindow.safeHeight
        baseWidth: 288
        baseHeight: Math.max(176, devHudWidget.implicitHeight)
        onGeometrySettled: widgetsWindow.syncInteractiveMask()

        DevHudDesktopWidget {
            id: devHudWidget
            anchors.fill: parent
            manageWatch: widgetsWindow.isPrimaryMonitor
        }
    }
        }
    }

    Loader {
        id: petLoader
        opacity: widgetsWindow.overviewOpacity
        Behavior on opacity { NumberAnimation { duration: widgetsWindow.overviewFadeMs; easing.type: Easing.OutCubic } }
        active: widgetsWindow.petEnabledOnMonitor
        z: AetherBridge.widgetEditModeActive ? 25 : 8
        sourceComponent: Component {
    Item {
        id: petContainer
        property real petNormX: 0.5
        property bool petFacingLeft: false
        property real reactionOffsetY: 0.0
        property real microHopY: 0.0
        property real microGlowOpacity: 0.0
        width: widgetsWindow.petBasePx
        height: widgetsWindow.petBasePx

        readonly property bool bypassMicroHop: AetherBridge.ecoMode
            || String(AetherBridge.motionPreference || "") === "reduce"
            || AetherBridge.effectiveMotionMs <= 0
            || !petContainer.visible

        function triggerLocalMicroHop() {
            petMicroHopAnim.stop()
            if (petContainer.bypassMicroHop) {
                petContainer.microHopY = 0.0
                petContainer.microGlowOpacity = 0.0
                return
            }
            petMicroHopAnim.restart()
        }

        ParallelAnimation {
            id: petMicroHopAnim
            loops: 1

            SequentialAnimation {
                NumberAnimation {
                    target: petContainer
                    property: "microHopY"
                    from: 0.0
                    to: -8.0
                    duration: 130
                    easing.type: Easing.OutQuad
                }
                NumberAnimation {
                    target: petContainer
                    property: "microHopY"
                    from: -8.0
                    to: 0.0
                    duration: 150
                    easing.type: Easing.InOutQuad
                }
            }

            SequentialAnimation {
                NumberAnimation {
                    target: petContainer
                    property: "microGlowOpacity"
                    from: 0.0
                    to: 0.42
                    duration: 120
                    easing.type: Easing.OutQuad
                }
                NumberAnimation {
                    target: petContainer
                    property: "microGlowOpacity"
                    from: 0.42
                    to: 0.0
                    duration: 160
                    easing.type: Easing.InQuad
                }
            }
        }

        function reactionBadgeText() {
            const r = AetherBridge.petReaction
            if (r === "ssh_alert") return AetherI18n.t("pet_react_ssh")
            if (r === "eco_sleep") return AetherI18n.t("pet_react_eco")
            if (r === "poke") return AetherI18n.t("pet_react_poke")
            if (r === "build_success") return AetherI18n.t("pet_react_build")
            if (r === "music_bounce") return AetherI18n.t("pet_react_music")
            return ""
        }

        function reloadPetSprite() {
            petAnimatedImage.source = ""
            const targetUrl = widgetsWindow.resolvedPetUrl
            if (targetUrl.length > 0) {
                Qt.callLater(function() {
                    if (widgetsWindow.resolvedPetUrl === targetUrl) {
                        petAnimatedImage.source = targetUrl
                    }
                })
            }
        }

        Connections {
            target: AetherBridge
            function onResolvedPetAssetChanged() {
                petContainer.reloadPetSprite()
            }
            function onPetReactionChanged() {
                const r = AetherBridge.petReaction
                if (r !== "idle" && r !== "eco_sleep" && widgetsWindow.shouldAnimatePet) {
                    petReactionBounceAnim.restart()
                } else {
                    petReactionBounceAnim.stop()
                    petContainer.reactionOffsetY = 0.0
                }
            }
            function onActiveThemeChanged() {
                petContainer.triggerLocalMicroHop()
            }
            function onLauncherVisibleChanged() {
                if (AetherBridge.launcherVisible) {
                    petContainer.triggerLocalMicroHop()
                }
            }
            function onSettingsHubVisibleChanged() {
                if (AetherBridge.settingsHubVisible) {
                    petContainer.triggerLocalMicroHop()
                }
            }
            function onFilesVisibleChanged() {
                if (AetherBridge.filesVisible) {
                    petContainer.triggerLocalMicroHop()
                }
            }
        }

        Component.onCompleted: petContainer.reloadPetSprite()
        Component.onDestruction: {
            petPatrolAnim.stop()
            petReactionBounceAnim.stop()
            petMicroHopAnim.stop()
            petAnimatedImage.playing = false
            petAnimatedImage.source = ""
        }

        x: {
            const patrolLayout = AetherBridge.petMotionMode === "patrol_bottom"
                || AetherBridge.petMotionMode === "patrol_wallpaper"
            const rawX = patrolLayout
                ? Math.round(widgetsWindow.petLaneMinX + (widgetsWindow.petLaneSpan * petContainer.petNormX))
                : widgetsWindow.computeAnchorX(AetherBridge.petAnchor, width)
            return Math.max(
                widgetsWindow.safeLeftInset,
                Math.min(widgetsWindow.width - widgetsWindow.safeRightInset - width, rawX)
            )
        }
        y: {
            const bottomMargin = (widgetsWindow.useRightDockCorridor || AetherBridge.dockMode !== "always")
                ? 10
                : widgetsWindow.safeBottomInset
            const safeFloorY = Math.max(
                widgetsWindow.safeTopInset,
                widgetsWindow.height - height - bottomMargin
            )
            if (AetherBridge.petMotionMode === "patrol_bottom") {
                return safeFloorY
            }
            if (AetherBridge.petMotionMode === "patrol_wallpaper") {
                const desired = Math.round(widgetsWindow.height * 0.72) - Math.round(height / 2)
                return Math.max(widgetsWindow.safeTopInset + 16, Math.min(safeFloorY, desired))
            }
            return widgetsWindow.computeAnchorY(AetherBridge.petAnchor, height)
        }

        Shape {
            id: petRadialAura
            visible: !widgetsWindow.desktopCovered && AetherBridge.resolvedGlowLevel !== "none"
            width: Math.round(petContainer.width * 1.24)
            height: Math.round(petContainer.height * 0.62)
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: -4
            preferredRendererType: Shape.CurveRenderer

            ShapePath {
                strokeWidth: 0
                strokeColor: "transparent"
                fillGradient: RadialGradient {
                    centerX: petRadialAura.width * 0.5
                    centerY: petRadialAura.height * 0.5
                    centerRadius: petRadialAura.width * 0.5
                    focalX: centerX
                    focalY: centerY

                    GradientStop {
                        position: 0.0
                        color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.12)
                    }
                    GradientStop {
                        position: 0.55
                        color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.04)
                    }
                    GradientStop {
                        position: 1.0
                        color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.0)
                    }
                }

                PathAngleArc {
                    centerX: petRadialAura.width * 0.5
                    centerY: petRadialAura.height * 0.5
                    radiusX: petRadialAura.width * 0.5
                    radiusY: petRadialAura.height * 0.5
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }

        Rectangle {
            visible: petContainer.microGlowOpacity > 0.01
            anchors.fill: parent
            radius: Math.round(parent.width * 0.5)
            color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, petContainer.microGlowOpacity * 0.35)
            border.width: 2
            border.color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, petContainer.microGlowOpacity)
        }

        Item {
            id: petSpriteHost
            anchors.fill: parent
            anchors.topMargin: Math.round(petContainer.reactionOffsetY + petContainer.microHopY)
            anchors.bottomMargin: -Math.round(petContainer.reactionOffsetY + petContainer.microHopY)

            AnimatedImage {
                id: petAnimatedImage
                anchors.fill: parent
                visible: widgetsWindow.resolvedPetUrl.length > 0 && status !== Image.Error
                playing: widgetsWindow.shouldAnimatePet && petContainer.visible && status === Image.Ready && String(source).length > 0
                asynchronous: true
                cache: true
                smooth: true
                sourceSize.width: Math.max(1, Math.ceil(widgetsWindow.petBasePx * widgetsWindow.pixelRatio))
                sourceSize.height: Math.max(1, Math.ceil(widgetsWindow.petBasePx * widgetsWindow.pixelRatio))
                fillMode: Image.PreserveAspectFit
                verticalAlignment: Image.AlignBottom
                mirror: petContainer.petFacingLeft
            }

            Item {
                id: builtinMascot
                anchors.fill: parent
                visible: !petAnimatedImage.visible

            transform: Scale {
                origin.x: builtinMascot.width / 2
                origin.y: builtinMascot.height / 2
                xScale: petContainer.petFacingLeft ? -1 : 1
            }

            Rectangle {
                anchors.centerIn: parent
                width: Math.round(parent.width * 0.72)
                height: Math.round(parent.height * 0.62)
                radius: Math.round(height * 0.48)
                color: Qt.rgba(AetherBridge.surfaceContainer.r, AetherBridge.surfaceContainer.g, AetherBridge.surfaceContainer.b, 0.88)
                border.width: 2
                border.color: AetherBridge.primary

                Rectangle {
                    width: Math.round(parent.width * 0.24)
                    height: Math.round(parent.width * 0.24)
                    radius: 4
                    rotation: 45
                    color: AetherBridge.primary
                    anchors.left: parent.left
                    anchors.leftMargin: Math.round(parent.width * 0.14)
                    anchors.top: parent.top
                    anchors.topMargin: -Math.round(height * 0.32)
                }

                Rectangle {
                    width: Math.round(parent.width * 0.24)
                    height: Math.round(parent.width * 0.24)
                    radius: 4
                    rotation: 45
                    color: AetherBridge.primary
                    anchors.right: parent.right
                    anchors.rightMargin: Math.round(parent.width * 0.14)
                    anchors.top: parent.top
                    anchors.topMargin: -Math.round(height * 0.32)
                }

                Rectangle {
                    width: Math.round(parent.width * 0.56)
                    height: Math.round(parent.height * 0.34)
                    radius: Math.round(height / 2)
                    anchors.right: parent.right
                    anchors.rightMargin: Math.round(parent.width * 0.12)
                    anchors.verticalCenter: parent.verticalCenter
                    color: Qt.rgba(0, 0, 0, 0.55)

                    Row {
                        anchors.centerIn: parent
                        spacing: Math.max(4, Math.round(parent.width * 0.18))
                        Rectangle {
                            width: Math.max(4, Math.round(builtinMascot.width * 0.08))
                            height: width
                            radius: width / 2
                            color: AetherBridge.primary
                        }
                        Rectangle {
                            width: Math.max(4, Math.round(builtinMascot.width * 0.08))
                            height: width
                            radius: width / 2
                            color: AetherBridge.primary
                        }
                    }
                }
            }
            }
        }

        Rectangle {
            visible: AetherBridge.petReaction !== "idle" && !AetherBridge.widgetEditModeActive
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.top
            anchors.bottomMargin: 4
            implicitWidth: petReactionLabel.implicitWidth + 14
            implicitHeight: 22
            radius: 11
            z: 32
            color: AetherBridge.glassPopoverTop
            border.width: 1
            border.color: AetherBridge.petReaction === "ssh_alert"
                ? AetherBridge.dangerColor
                : AetherBridge.primary

            Text {
                id: petReactionLabel
                anchors.centerIn: parent
                text: petContainer.reactionBadgeText()
                color: AetherBridge.petReaction === "ssh_alert"
                    ? AetherBridge.dangerColor
                    : AetherBridge.onSurface
                font.pixelSize: 10
                font.bold: true
            }
        }

        MouseArea {
            anchors.fill: parent
            enabled: !AetherBridge.widgetEditModeActive
            cursorShape: Qt.PointingHandCursor
            onClicked: AetherBridge.requestTriggerPetReaction("poke")
        }

        SequentialAnimation {
            id: petReactionBounceAnim
            running: false
            loops: 1

            NumberAnimation {
                target: petContainer
                property: "reactionOffsetY"
                from: 0.0
                to: -14.0
                duration: 160
                easing.type: Easing.OutQuad
            }
            NumberAnimation {
                target: petContainer
                property: "reactionOffsetY"
                from: -14.0
                to: 0.0
                duration: 200
                easing.type: Easing.InOutQuad
            }
        }

        Rectangle {
            visible: AetherBridge.widgetEditModeActive
            anchors.fill: parent
            anchors.margins: -3
            radius: 10
            color: "transparent"
            border.width: 1.5
            border.color: AetherBridge.primary
            z: 30
        }

        Rectangle {
            visible: AetherBridge.widgetEditModeActive
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.top
            anchors.bottomMargin: 5
            implicitWidth: petEditRow.implicitWidth + 12
            implicitHeight: 24
            radius: 12
            z: 36
            color: AetherBridge.glassPopoverTop
            border.width: 1
            border.color: AetherBridge.primary

            RowLayout {
                id: petEditRow
                anchors.centerIn: parent
                spacing: 6

                Text {
                    text: AetherBridge.petScale + "%"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.bold: true
                }

                Rectangle {
                    implicitWidth: 18; implicitHeight: 18; radius: 9
                    color: petMinusMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"
                    Text { anchors.centerIn: parent; text: "−"; color: AetherBridge.onSurface; font.pixelSize: 12; font.bold: true }
                    MouseArea {
                        id: petMinusMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_scale: Math.max(50, AetherBridge.petScale - 15) })
                    }
                }

                Rectangle {
                    implicitWidth: 18; implicitHeight: 18; radius: 9
                    color: petPlusMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"
                    Text { anchors.centerIn: parent; text: "+"; color: AetherBridge.onSurface; font.pixelSize: 12; font.bold: true }
                    MouseArea {
                        id: petPlusMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_scale: Math.min(250, AetherBridge.petScale + 15) })
                    }
                }

                Rectangle {
                    implicitWidth: 18; implicitHeight: 18; radius: 9
                    color: petRmMouse.containsMouse ? Qt.rgba(0.94, 0.27, 0.27, 0.28) : "transparent"
                    Text { anchors.centerIn: parent; text: "×"; color: AetherBridge.dangerColor; font.pixelSize: 13; font.bold: true }
                    MouseArea {
                        id: petRmMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.requestRemoveDesktopWidget("theme_pet")
                    }
                }
            }
        }

        SequentialAnimation {
            id: petPatrolAnim
            running: widgetsWindow.isPatrolling
            loops: Animation.Infinite

            ScriptAction { script: petContainer.petFacingLeft = false }
            NumberAnimation {
                target: petContainer
                property: "petNormX"
                from: 0.02
                to: 0.98
                duration: widgetsWindow.patrolDurationMs
                easing.type: Easing.Linear
            }
            ScriptAction { script: petContainer.petFacingLeft = true }
            NumberAnimation {
                target: petContainer
                property: "petNormX"
                from: 0.98
                to: 0.02
                duration: widgetsWindow.patrolDurationMs
                easing.type: Easing.Linear
            }
        }
    }
        }
    }
}
