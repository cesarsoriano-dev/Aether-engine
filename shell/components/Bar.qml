pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Services.Mpris
import Quickshell.Services.UPower
import Quickshell.Wayland
import "../bridge"
import "../popovers"

PanelWindow {
    id: barWindow

    required property var targetScreen
    readonly property string monitorName: targetScreen ? targetScreen.name : "DP-1"
    readonly property int islandRadius: Math.min(18, Math.max(10, AetherBridge.geometryRounding))
    readonly property int barGap: Math.max(6, AetherBridge.geometryGapsOut)
    readonly property bool isVertical: AetherBridge.barPosition === "left" || AetherBridge.barPosition === "right"
    readonly property bool isFullGlass: AetherBridge.barStyle === "full_glass"
    readonly property bool isMinimalPill: AetherBridge.barStyle === "minimal_pill"
    readonly property bool isFloatingIslands: !isFullGlass && !isMinimalPill
    readonly property bool hasFullscreenToplevel: {
        const list = ToplevelManager.toplevels.values
        for (let i = 0; i < list.length; i++) {
            const tl = list[i]
            if (tl && tl.fullscreen) {
                return true
            }
        }
        return false
    }
    readonly property real barBorderOpacity: AetherBridge.resolvedGlowLevel === "vivid"
        ? 0.70
        : (AetherBridge.resolvedGlowLevel === "none" ? 0.26 : 0.46)
    readonly property color barCrystalHighlight: AetherBridge.themeMode === "light"
        ? Qt.rgba(1.0, 1.0, 1.0, 0.56)
        : Qt.rgba(1.0, 1.0, 1.0, AetherBridge.resolvedGlowLevel === "vivid" ? 0.24 : 0.18)
    readonly property bool hasBattery: UPower.displayDevice.ready && UPower.displayDevice.isLaptopBattery
    readonly property int batteryPercent: Math.round(UPower.displayDevice.percentage * 100)
    readonly property bool batteryCharging: UPower.displayDevice.state === UPowerDeviceState.Charging
    readonly property string batteryGlyph: {
        if (barWindow.batteryCharging) return "\uf0e7"
        if (barWindow.batteryPercent <= 15) return "\uf244"
        if (barWindow.batteryPercent <= 35) return "\uf243"
        if (barWindow.batteryPercent <= 60) return "\uf242"
        if (barWindow.batteryPercent <= 85) return "\uf241"
        return "\uf240"
    }

    readonly property var workspaceRange: {
        const seen = ({})
        const list = [1, 2, 3, 4, 5]
        for (let i = 0; i < list.length; i++) {
            seen[list[i]] = true
        }
        const addIfExtra = function (raw) {
            const id = Math.floor(Number(raw))
            if (Number.isFinite(id) && id > 5 && id <= 99 && !seen[id]) {
                seen[id] = true
                list.push(id)
            }
        }
        addIfExtra(AetherBridge.activeWorkspace)
        if (Array.isArray(AetherBridge.occupiedWorkspaces)) {
            for (let i = 0; i < AetherBridge.occupiedWorkspaces.length; i++) {
                addIfExtra(AetherBridge.occupiedWorkspaces[i])
            }
        }
        list.sort(function (a, b) { return a - b })
        return list
    }

    readonly property MprisPlayer activePlayer: {
        const players = Mpris.players.values
        for (let i = 0; i < players.length; i++) {
            if (players[i] && players[i].isPlaying) {
                return players[i]
            }
        }
        return players.length > 0 ? players[0] : null
    }

    property string activePopover: ""
    property bool controlCenterFocusAudio: false

    screen: targetScreen
    implicitHeight: barWindow.isVertical ? 0 : (barWindow.isFullGlass ? 40 : (40 + barWindow.barGap))
    implicitWidth: barWindow.isVertical ? (barWindow.isFullGlass ? 50 : (50 + barWindow.barGap)) : 0
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.namespace: "aether:bar"
    BackgroundEffect.blurRegion: Region {
        item: barRootItem
    }
    color: "transparent"

    anchors {
        top: true
        bottom: barWindow.isVertical
        left: AetherBridge.barPosition === "top" || AetherBridge.barPosition === "left"
        right: AetherBridge.barPosition === "top" || AetherBridge.barPosition === "right"
    }

    function stopBtScanIfNeeded() {
        if (AetherBridge.btScanning) {
            AetherBridge.requestBluetoothScan(false)
        }
    }

    function stopNetScanIfNeeded() {
        if (AetherBridge.wifiScanning) {
            AetherBridge.requestCancelNetworkScan()
        }
    }

    function togglePopover(name) {
        if (barWindow.activePopover === "bluetooth" && name !== "bluetooth") {
            barWindow.stopBtScanIfNeeded()
        }
        if ((barWindow.activePopover === "network" || barWindow.activePopover === "control") && name !== barWindow.activePopover) {
            barWindow.stopNetScanIfNeeded()
        }
        if (barWindow.activePopover === "audio" && name !== "audio") {
            AetherBridge.requestAudioMixerWatch(false)
        }
        if (barWindow.activePopover === name) {
            if (name === "bluetooth") {
                barWindow.stopBtScanIfNeeded()
            }
            if (name === "network" || name === "control") {
                barWindow.stopNetScanIfNeeded()
            }
            if (name === "audio") {
                AetherBridge.requestAudioMixerWatch(false)
            }
            barWindow.controlCenterFocusAudio = false
            barWindow.activePopover = ""
        } else {
            if (name !== "control") {
                barWindow.controlCenterFocusAudio = false
            }
            barWindow.activePopover = name
        }
    }

    function toggleControlCenterAudio() {
        if (barWindow.activePopover === "control") {
            barWindow.closeAllPopovers()
            return
        }
        barWindow.controlCenterFocusAudio = true
        barWindow.togglePopover("control")
    }

    function closeAllPopovers() {
        barWindow.stopBtScanIfNeeded()
        barWindow.stopNetScanIfNeeded()
        if (barWindow.activePopover === "audio") {
            AetherBridge.requestAudioMixerWatch(false)
        }
        barWindow.controlCenterFocusAudio = false
        barWindow.activePopover = ""
    }

    function friendlyWindowName(rawClass) {
        const clean = String(rawClass || "").trim()
        if (clean.length === 0) {
            return ""
        }
        const lower = clean.toLowerCase()
        if (lower === "org.quickshell" || lower === "quickshell") {
            return AetherBridge.settingsHubVisible ? AetherI18n.t("hub_title") : "Aether Shell"
        }
        return clean
    }

    function triggerScreenshot(mode, delaySecs) {
        barWindow.closeAllPopovers()
        const safeMode = mode === "region" ? "region_editor" : "full_screen_preview"
        AetherBridge.requestOpenScreenshotBar(safeMode, Number(delaySecs || 0))
    }

    component StreamerPill: Rectangle {
        id: streamerPillRoot
        property bool vertical: false
        property bool compact: false

        visible: AetherBridge.streamerMode
        implicitWidth: vertical ? 28 : (compact ? streamerPillLabel.implicitWidth + 14 : streamerPillLabel.implicitWidth + 18)
        implicitHeight: vertical ? 26 : (compact ? 20 : 24)
        radius: vertical ? 8 : Math.max(6, barWindow.islandRadius - 5)
        color: AetherBridge.primarySubtle
        border.width: 1
        border.color: AetherBridge.safeAccent

        AetherIconLabel {
            id: streamerPillLabel
            anchors.centerIn: parent
            icon: "\uf070"
            text: streamerPillRoot.vertical ? "" : AetherI18n.t("streamer_bar_badge")
            iconColor: AetherBridge.safeAccent
            textColor: AetherBridge.safeAccent
            iconSize: streamerPillRoot.compact ? 9 : 10
            fontSize: streamerPillRoot.compact ? 9 : 10
            bold: true
            gap: 5
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: barWindow.togglePopover("control")
        }
    }

    component RecorderPill: Rectangle {
        id: recorderPillRoot
        property bool vertical: false
        property bool compact: false

        visible: AetherBridge.recorderActive
        implicitWidth: vertical ? 28 : (compact ? recorderPillLabel.implicitWidth + 14 : recorderPillLabel.implicitWidth + 18)
        implicitHeight: vertical ? 26 : (compact ? 20 : 24)
        radius: vertical ? 8 : Math.max(6, barWindow.islandRadius - 5)
        color: AetherBridge.primarySubtle
        border.width: 1
        border.color: AetherBridge.safeAccent

        AetherIconLabel {
            id: recorderPillLabel
            anchors.centerIn: parent
            icon: "\uf111"
            text: recorderPillRoot.vertical ? "" : AetherI18n.t("recorder_bar_badge")
            iconColor: AetherBridge.safeAccent
            textColor: AetherBridge.safeAccent
            iconSize: recorderPillRoot.compact ? 8 : 9
            fontSize: recorderPillRoot.compact ? 9 : 10
            bold: true
            gap: 5
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: AetherBridge.requestStopRecording()
        }
    }

    component ScreenshotPill: Rectangle {
        id: shotPill
        property bool vertical: false
        property bool compact: false

        implicitWidth: vertical ? 30 : (compact ? 48 : 54)
        implicitHeight: vertical ? 50 : (compact ? 22 : 26)
        radius: vertical ? 8 : Math.max(6, barWindow.islandRadius - 5)
        color: compact ? "transparent" : AetherBridge.glassPillBg
        border.width: compact ? 0 : 1
        border.color: AetherBridge.outline

        GridLayout {
            anchors.fill: parent
            anchors.margins: 2
            columns: shotPill.vertical ? 1 : 3
            rows: shotPill.vertical ? 3 : 1
            columnSpacing: 1
            rowSpacing: 1

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 5
                color: fullShotMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"

                Text {
                    anchors.centerIn: parent
                    text: "\uf108"
                    color: fullShotMouse.containsMouse ? AetherBridge.safeAccent : AetherBridge.onSurface
                    font.pixelSize: shotPill.compact ? 10 : 11
                }

                MouseArea {
                    id: fullShotMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        barWindow.triggerScreenshot("full", mouse.button === Qt.RightButton ? 3 : 0)
                    }
                }

                Controls.ToolTip.visible: fullShotMouse.containsMouse
                Controls.ToolTip.delay: 350
                Controls.ToolTip.text: AetherI18n.t("screenshot_full_tooltip")
            }

            Rectangle {
                Layout.alignment: Qt.AlignCenter
                implicitWidth: shotPill.vertical ? 14 : 1
                implicitHeight: shotPill.vertical ? 1 : 12
                color: AetherBridge.outline
                opacity: 0.7
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 5
                color: regionShotMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"

                Text {
                    anchors.centerIn: parent
                    text: "\uf125"
                    color: regionShotMouse.containsMouse ? AetherBridge.safeAccent : AetherBridge.onSurface
                    font.pixelSize: shotPill.compact ? 10 : 11
                }

                MouseArea {
                    id: regionShotMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        barWindow.triggerScreenshot("region", mouse.button === Qt.RightButton ? 3 : 0)
                    }
                }

                Controls.ToolTip.visible: regionShotMouse.containsMouse
                Controls.ToolTip.delay: 350
                Controls.ToolTip.text: AetherI18n.t("screenshot_region_tooltip")
            }
        }
    }

    component NetBtPill: Rectangle {
        id: netBtPill
        property bool vertical: false
        property bool compact: false

        readonly property bool netOpen: barWindow.activePopover === "network"
        readonly property bool btOpen: barWindow.activePopover === "bluetooth"
        readonly property bool volOpen: (barWindow.activePopover === "control" && barWindow.controlCenterFocusAudio)
            || barWindow.activePopover === "audio"
        readonly property int volPercent: AetherBridge.audioMasterVolume
        readonly property bool volMuted: AetherBridge.audioMasterMuted || netBtPill.volPercent <= 0
        readonly property string volGlyph: {
            if (netBtPill.volMuted) {
                return "\uf6a9"
            }
            if (netBtPill.volPercent <= 33) {
                return "\uf026"
            }
            if (netBtPill.volPercent <= 66) {
                return "\uf027"
            }
            return "\uf028"
        }
        readonly property string volStatusText: {
            if (!AetherBridge.audioAvailable) {
                return AetherI18n.t("audio_unavailable")
            }
            const pctText = netBtPill.volMuted
                ? (AetherI18n.t("audio_muted_badge") + " (" + netBtPill.volPercent + "%)")
                : (netBtPill.volPercent + "%")
            if (AetherBridge.audioMasterSinkName.length > 0) {
                return pctText + " · " + AetherBridge.audioMasterSinkName
            }
            return pctText
        }
        readonly property bool netConnected: AetherBridge.wifiActiveSsid.length > 0 || AetherBridge.ethernetConnected
        readonly property string netStatusText: {
            if (!AetherBridge.netAvailable) return AetherI18n.t("net_unavailable")
            if (AetherBridge.wifiActiveSsid.length > 0) {
                return AetherBridge.wifiActiveSignal >= 0
                    ? (AetherBridge.wifiActiveSsid + " (" + AetherBridge.wifiActiveSignal + "%)")
                    : AetherBridge.wifiActiveSsid
            }
            if (AetherBridge.ethernetConnected) return AetherI18n.t("net_ethernet_connected")
            return AetherBridge.wifiEnabled ? AetherI18n.t("net_disconnected") : AetherI18n.t("net_wifi_off")
        }
        readonly property string btStatusText: {
            if (!AetherBridge.btAvailable) return AetherI18n.t("bt_unavailable")
            if (!AetherBridge.btPowered) return AetherI18n.t("bt_status_off")
            if (AetherBridge.btConnectedCount > 0) {
                return AetherI18n.t("bt_connected") + " (" + AetherBridge.btConnectedCount + ")"
            }
            return AetherI18n.t("bt_status_on")
        }

        implicitWidth: vertical ? 30 : (compact ? 72 : 82)
        implicitHeight: vertical ? 76 : (compact ? 22 : 26)
        radius: vertical ? 8 : Math.max(6, barWindow.islandRadius - 5)
        color: compact ? "transparent" : AetherBridge.glassPillBg
        border.width: compact ? 0 : 1
        border.color: (netBtPill.netOpen || netBtPill.btOpen || netBtPill.volOpen) ? AetherBridge.safeAccent : AetherBridge.outline

        GridLayout {
            anchors.fill: parent
            anchors.margins: 2
            columns: netBtPill.vertical ? 1 : 5
            rows: netBtPill.vertical ? 5 : 1
            columnSpacing: 1
            rowSpacing: 1

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 5
                color: netBtPill.netOpen
                    ? AetherBridge.safeAccent
                    : (netMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")

                Text {
                    anchors.centerIn: parent
                    text: (AetherBridge.ethernetConnected && AetherBridge.wifiActiveSsid.length === 0)
                        ? "\uf796"
                        : "\uf1eb"
                    color: netBtPill.netOpen
                        ? AetherBridge.safeAccentText
                        : (netBtPill.netConnected
                            ? AetherBridge.safeAccent
                            : (AetherBridge.wifiEnabled ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted))
                    opacity: (!AetherBridge.wifiEnabled && !AetherBridge.ethernetConnected && !netBtPill.netOpen) ? 0.52 : 1.0
                    font.pixelSize: netBtPill.compact ? 10 : 11
                }

                MouseArea {
                    id: netMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: barWindow.togglePopover("network")
                }

                Controls.ToolTip.visible: netMouse.containsMouse
                Controls.ToolTip.delay: 350
                Controls.ToolTip.text: AetherI18n.t("net_tooltip") + " · " + netBtPill.netStatusText
            }

            Rectangle {
                Layout.alignment: Qt.AlignCenter
                implicitWidth: netBtPill.vertical ? 14 : 1
                implicitHeight: netBtPill.vertical ? 1 : 12
                color: AetherBridge.outline
                opacity: 0.7
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 5
                color: netBtPill.btOpen
                    ? AetherBridge.safeAccent
                    : (btMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")

                Text {
                    anchors.centerIn: parent
                    text: "\uf293"
                    color: netBtPill.btOpen
                        ? AetherBridge.safeAccentText
                        : (AetherBridge.btConnectedCount > 0
                            ? AetherBridge.safeAccent
                            : (AetherBridge.btPowered ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted))
                    opacity: (!AetherBridge.btPowered && !netBtPill.btOpen) ? 0.52 : 1.0
                    font.pixelSize: netBtPill.compact ? 10 : 11
                }

                Rectangle {
                    visible: AetherBridge.btConnectedCount > 0 && !netBtPill.btOpen
                    width: 4
                    height: 4
                    radius: 2
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 2
                    color: AetherBridge.safeAccent
                }

                MouseArea {
                    id: btMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: barWindow.togglePopover("bluetooth")
                }

                Controls.ToolTip.visible: btMouse.containsMouse
                Controls.ToolTip.delay: 350
                Controls.ToolTip.text: AetherI18n.t("bt_tooltip") + " · " + netBtPill.btStatusText
            }

            Rectangle {
                Layout.alignment: Qt.AlignCenter
                implicitWidth: netBtPill.vertical ? 14 : 1
                implicitHeight: netBtPill.vertical ? 1 : 12
                color: AetherBridge.outline
                opacity: 0.7
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 5
                color: netBtPill.volOpen
                    ? AetherBridge.safeAccent
                    : (volMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")

                Text {
                    anchors.centerIn: parent
                    text: netBtPill.volGlyph
                    color: netBtPill.volOpen
                        ? AetherBridge.safeAccentText
                        : (netBtPill.volMuted
                            ? AetherBridge.onSurfaceMuted
                            : (volMouse.containsMouse ? AetherBridge.safeAccent : AetherBridge.onSurface))
                    opacity: (netBtPill.volMuted && !netBtPill.volOpen) ? 0.52 : 1.0
                    font.pixelSize: netBtPill.compact ? 10 : 11
                }

                MouseArea {
                    id: volMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        if (mouse.button === Qt.RightButton || mouse.button === Qt.MiddleButton) {
                            AetherBridge.requestToggleDefaultAudioMute()
                        } else {
                            barWindow.toggleControlCenterAudio()
                        }
                    }
                    onWheel: function (wheel) {
                        wheel.accepted = true
                        if (wheel.angleDelta.y > 0) {
                            AetherBridge.requestStepDefaultAudioVolume(5)
                        } else if (wheel.angleDelta.y < 0) {
                            AetherBridge.requestStepDefaultAudioVolume(-5)
                        }
                    }
                }

                Controls.ToolTip.visible: volMouse.containsMouse
                Controls.ToolTip.delay: 350
                Controls.ToolTip.text: AetherI18n.t("volume") + " · " + netBtPill.volStatusText + "\n" + AetherI18n.t("bar_volume_hint")
            }
        }
    }

    component ZoneDivider: Rectangle {
        property bool verticalBar: false
        Layout.alignment: Qt.AlignCenter
        implicitWidth: verticalBar ? 16 : 1
        implicitHeight: verticalBar ? 1 : 14
        color: AetherBridge.outline
        opacity: 0.42
    }

    component TelemetryPill: Rectangle {
        id: telemetryPill
        property bool compact: false

        implicitWidth: hwRow.implicitWidth + (compact ? 14 : 18)
        implicitHeight: compact ? 22 : 26
        radius: Math.max(6, barWindow.islandRadius - 5)
        color: compact ? "transparent" : AetherBridge.glassPillBg
        border.width: compact ? 0 : 1
        border.color: AetherBridge.outline

        RowLayout {
            id: hwRow
            anchors.centerIn: parent
            spacing: telemetryPill.compact ? 7 : 9

            AetherIconLabel {
                icon: "\uf2db"
                text: AetherBridge.cpuPercent + "%"
                    + (!telemetryPill.compact && AetherBridge.cpuTempC >= 0 ? " " + AetherBridge.formatTemp(AetherBridge.cpuTempC, false) : "")
                iconColor: AetherBridge.cpuTempC >= 88
                    ? AetherBridge.dangerColor
                    : (AetherBridge.cpuTempC >= 75 ? AetherBridge.warningColor : AetherBridge.safeAccent)
                textColor: AetherBridge.cpuTempC >= 88
                    ? AetherBridge.dangerColor
                    : (AetherBridge.cpuTempC >= 75 ? AetherBridge.warningColor : AetherBridge.onSurface)
                iconSize: telemetryPill.compact ? 10 : 11
                fontSize: telemetryPill.compact ? 10 : 11
                bold: AetherBridge.cpuTempC >= 75
            }

            AetherIconLabel {
                icon: "\uf538"
                text: AetherBridge.ramPercent + "%"
                iconColor: AetherBridge.ramPercent >= 85 ? AetherBridge.warningColor : AetherBridge.secondary
                textColor: AetherBridge.ramPercent >= 85 ? AetherBridge.warningColor : AetherBridge.onSurface
                iconSize: telemetryPill.compact ? 10 : 11
                fontSize: telemetryPill.compact ? 10 : 11
            }

            AetherIconLabel {
                visible: !telemetryPill.compact && AetherBridge.gpuTempC >= 0
                icon: "\uf2c9"
                text: AetherBridge.formatTemp(AetherBridge.gpuTempC, false)
                iconColor: AetherBridge.gpuTempC >= 85
                    ? AetherBridge.dangerColor
                    : (AetherBridge.gpuTempC >= 75 ? AetherBridge.warningColor : AetherBridge.safeAccent)
                textColor: AetherBridge.gpuTempC >= 85
                    ? AetherBridge.dangerColor
                    : (AetherBridge.gpuTempC >= 75 ? AetherBridge.warningColor : AetherBridge.safeAccent)
                iconSize: 11
                fontSize: 11
                bold: true
            }

            AetherIconLabel {
                visible: AetherBridge.diskPercent >= 0
                icon: "\uf0a0"
                text: AetherBridge.diskPercent + "%"
                iconColor: AetherBridge.diskPercent >= 90 ? AetherBridge.dangerColor : AetherBridge.safeAccent
                textColor: AetherBridge.diskPercent >= 90 ? AetherBridge.dangerColor : AetherBridge.onSurface
                iconSize: telemetryPill.compact ? 10 : 11
                fontSize: telemetryPill.compact ? 10 : 11
            }
        }
    }

    function stepWorkspace(delta) {
        const next = Math.max(1, Math.min(99, AetherBridge.activeWorkspace + delta))
        if (next !== AetherBridge.activeWorkspace) {
            AetherBridge.requestSwitchWorkspace(next)
        }
    }

    SystemClock {
        id: minuteClock
        precision: SystemClock.Minutes
    }

    Item {
        id: barRootItem
        anchors.fill: parent
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true

        readonly property int hOuterMargin: barWindow.isFullGlass ? 12 : barWindow.barGap
        readonly property int hCenterGap: 12
        readonly property int islandPadX: barWindow.isFullGlass ? 8 : 12
        readonly property int hIslandHeight: barWindow.isFullGlass
            ? Math.max(30, barRootItem.height - 6)
            : 36
        readonly property int hMaxSideWidth: Math.max(
            120,
            Math.floor((barRootItem.width - centerIsland.width) / 2) - barRootItem.hOuterMargin - barRootItem.hCenterGap
        )
        readonly property int hMaxSideInnerWidth: Math.max(80, barRootItem.hMaxSideWidth - barRootItem.islandPadX * 2)
        readonly property int vOuterMargin: barWindow.isFullGlass ? 10 : barWindow.barGap
        readonly property int vCenterGap: 10
        readonly property int vMaxSideHeight: Math.max(
            100,
            Math.floor((barRootItem.height - vMidIsland.height) / 2) - barRootItem.vOuterMargin - barRootItem.vCenterGap
        )

        Rectangle {
            id: horizontalFullBg
            visible: !barWindow.isVertical && barWindow.isFullGlass
            anchors.fill: parent
            color: "transparent"

            AetherSurfaceMaterial {
                anchors.fill: parent
                orientation: "horizontal"
                fullBleed: true
                fullEdge: "bottom"
                pauseAmbient: barWindow.hasFullscreenToplevel
            }

            Rectangle {
                visible: AetherBridge.audioSpectrumActive
                    && AetherBridge.audioEnergy > 0.01
                    && !AetherBridge.ecoMode
                    && !barWindow.hasFullscreenToplevel
                anchors.bottom: parent.bottom
                anchors.horizontalCenter: parent.horizontalCenter
                height: 2
                width: Math.max(48, Math.round(parent.width * Math.min(1.0, 0.25 + AetherBridge.audioEnergy * 0.75)))
                opacity: Math.min(0.85, 0.22 + AetherBridge.audioEnergy * 0.63)
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: "transparent" }
                    GradientStop { position: 0.25; color: AetherBridge.primary }
                    GradientStop { position: 0.75; color: AetherBridge.secondary }
                    GradientStop { position: 1.0; color: "transparent" }
                }
            }
        }

        Rectangle {
            id: minimalHorizontalPill
            visible: !barWindow.isVertical && barWindow.isMinimalPill
            anchors.centerIn: parent
            readonly property int minSideMax: Math.max(
                80,
                Math.floor((barRootItem.width - 24 - minCenterClock.implicitWidth) / 2) - 28
            )
            readonly property int minSideWidth: Math.min(
                minimalHorizontalPill.minSideMax,
                Math.max(minLeftRow.implicitWidth, minRightRow.implicitWidth)
            )
            width: Math.min(
                barRootItem.width - 24,
                minCenterClock.implicitWidth + (minimalHorizontalPill.minSideWidth + 14 + 12) * 2
            )
            height: 36
            radius: 18
            color: "transparent"
            clip: true

            AetherSurfaceMaterial {
                anchors.fill: parent
                surfaceRadius: 18
                orientation: "horizontal"
                compact: true
                pauseAmbient: barWindow.hasFullscreenToplevel
            }

            RowLayout {
                id: minLeftRow
                anchors.left: parent.left
                anchors.leftMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(minimalHorizontalPill.minSideWidth, implicitWidth)
                spacing: 8
                clip: true

                Item {
                    implicitWidth: 24
                    implicitHeight: 24
                    AetherLogo { anchors.centerIn: parent; size: 22 }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            barWindow.closeAllPopovers()
                            AetherBridge.toggleLauncher()
                        }
                    }
                }

                ZoneDivider {}

                RowLayout {
                    spacing: 4

                    Repeater {
                        model: barWindow.workspaceRange
                        Rectangle {
                            id: minWsPill
                            required property int modelData
                            readonly property bool isActive: minWsPill.modelData === AetherBridge.activeWorkspace
                            readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(minWsPill.modelData)
                            implicitWidth: Math.max(minWsPill.isActive ? 24 : 18, minWsText.implicitWidth + (minWsPill.isActive ? 12 : 8))
                            implicitHeight: 18
                            radius: 9
                            color: minWsPill.isActive
                                ? AetherBridge.safeAccent
                                : ((minWsPill.isOccupied || minWsMouse.containsMouse) ? AetherBridge.primarySubtle : "transparent")
                            border.width: !minWsPill.isActive && (minWsMouse.containsMouse || minWsPill.isOccupied) ? 1 : 0
                            border.color: minWsMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline
                            Behavior on implicitWidth { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                            Behavior on color { ColorAnimation { duration: AetherBridge.effectiveMotionMs } }
                            Text {
                                id: minWsText
                                anchors.centerIn: parent
                                text: String(minWsPill.modelData)
                                color: minWsPill.isActive
                                    ? AetherBridge.surfaceColor
                                    : ((minWsPill.isOccupied || minWsMouse.containsMouse) ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                                font.pixelSize: 10
                                font.bold: minWsPill.isActive || minWsPill.isOccupied
                            }
                            MouseArea {
                                id: minWsMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: function (mouse) {
                                    if (mouse.modifiers & Qt.ShiftModifier) {
                                        AetherBridge.requestMoveWindowToWorkspace(minWsPill.modelData)
                                    } else {
                                        AetherBridge.requestSwitchWorkspace(minWsPill.modelData)
                                    }
                                }
                                onWheel: function (wheel) {
                                    if (wheel.angleDelta.y > 0) barWindow.stepWorkspace(-1)
                                    else if (wheel.angleDelta.y < 0) barWindow.stepWorkspace(1)
                                }
                            }
                        }
                    }
                }

                ZoneDivider {}

                TelemetryPill {
                    compact: true
                }
            }

            AetherIconLabel {
                id: minCenterClock
                anchors.centerIn: parent
                icon: "\uf017"
                text: AetherBridge.formatClockShort(minuteClock.date)
                iconColor: AetherBridge.safeAccent
                textColor: AetherBridge.onSurface
                iconSize: 12
                fontSize: 12
                bold: true
                gap: 6
                forceLtr: true
            }

            RowLayout {
                id: minRightRow
                anchors.right: parent.right
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(minimalHorizontalPill.minSideWidth, implicitWidth)
                spacing: 7
                clip: true

                BarSystemTray {
                    parentWindow: barWindow
                    compact: true
                }

                StreamerPill {
                    compact: true
                }

                RecorderPill {
                    compact: true
                }

                NetBtPill {
                    compact: true
                }

                ZoneDivider {}

                Rectangle {
                    visible: AetherBridge.unreadNotifications > 0
                    implicitWidth: minBellLabel.implicitWidth + 10
                    implicitHeight: 20
                    radius: 10
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.safeAccent

                    AetherIconLabel {
                        id: minBellLabel
                        anchors.centerIn: parent
                        icon: "\uf0f3"
                        text: String(AetherBridge.unreadNotifications)
                        iconColor: AetherBridge.safeAccent
                        textColor: AetherBridge.safeAccent
                        iconSize: 10
                        fontSize: 10
                        bold: true
                        gap: 4
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            AetherBridge.requestMarkNotificationsRead()
                            barWindow.togglePopover("control")
                        }
                    }
                }

                ScreenshotPill {
                    compact: true
                }

                ZoneDivider {}

                Text {
                    text: "\uf013"
                    color: AetherBridge.settingsHubVisible ? AetherBridge.safeAccent : AetherBridge.onSurface
                    font.pixelSize: 12
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: { barWindow.closeAllPopovers(); AetherBridge.requestToggleSettingsHub() }
                    }
                }

                Text {
                    text: "\uf1de"
                    color: barWindow.activePopover === "control" ? AetherBridge.safeAccent : AetherBridge.onSurface
                    font.pixelSize: 12
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: barWindow.togglePopover("control")
                    }
                }

                Text {
                    text: "\uf011"
                    color: barWindow.activePopover === "power" ? AetherBridge.dangerColor : AetherBridge.onSurface
                    font.pixelSize: 12
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: barWindow.togglePopover("power")
                    }
                }
            }
        }

        Item {
            id: horizontalBarLayer
            visible: !barWindow.isVertical && !barWindow.isMinimalPill
            anchors.fill: parent
            anchors.leftMargin: barRootItem.hOuterMargin
            anchors.rightMargin: barRootItem.hOuterMargin

            Rectangle {
                id: leftIsland
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                height: barRootItem.hIslandHeight
                width: Math.min(barRootItem.hMaxSideWidth, leftRow.implicitWidth + barRootItem.islandPadX * 2)
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: "transparent"
                clip: true

                AetherSurfaceMaterial {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    surfaceRadius: barWindow.islandRadius
                    orientation: "horizontal"
                    pauseAmbient: barWindow.hasFullscreenToplevel
                }

                RowLayout {
                    id: leftRow
                    anchors.left: parent.left
                    anchors.leftMargin: barRootItem.islandPadX
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(barRootItem.hMaxSideInnerWidth, implicitWidth)
                    spacing: 8

                    Item {
                        implicitWidth: 26
                        implicitHeight: 26
                        AetherLogo { anchors.centerIn: parent; size: 24 }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { barWindow.closeAllPopovers(); AetherBridge.toggleLauncher() }
                        }
                    }

                    Rectangle {
                        implicitWidth: Math.min(180, themeChipRow.implicitWidth + 14)
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        RowLayout {
                            id: themeChipRow
                            anchors.centerIn: parent
                            spacing: 7

                            Text {
                                Layout.maximumWidth: 112
                                elide: Text.ElideRight
                                text: "\u2066" + AetherBridge.activeTheme + "\u2069"
                                color: barWindow.activePopover === "theme" ? AetherBridge.safeAccent : AetherBridge.onSurface
                                font.pixelSize: 11
                                font.bold: true
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: barWindow.togglePopover("theme")
                                }
                            }

                            Text {
                                text: "\uf074"
                                color: AetherBridge.safeAccent
                                font.pixelSize: 11
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: AetherBridge.requestNextWallpaper(barWindow.monitorName)
                                }
                            }

                            Text {
                                text: "\uf03e"
                                color: barWindow.activePopover === "wallpaper" ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: barWindow.togglePopover("wallpaper")
                                }
                            }
                        }
                    }

                    ZoneDivider {}

                    Rectangle {
                        implicitWidth: wsRow.implicitWidth + 12
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        MouseArea {
                            anchors.fill: parent
                            acceptedButtons: Qt.NoButton
                            onWheel: function (wheel) {
                                if (wheel.angleDelta.y > 0) barWindow.stepWorkspace(-1)
                                else if (wheel.angleDelta.y < 0) barWindow.stepWorkspace(1)
                            }
                        }

                        RowLayout {
                            id: wsRow
                            anchors.centerIn: parent
                            spacing: 4

                            Repeater {
                                model: barWindow.workspaceRange

                                Rectangle {
                                    id: wsPill
                                    required property int modelData
                                    readonly property bool isActive: wsPill.modelData === AetherBridge.activeWorkspace
                                    readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(wsPill.modelData)

                                    implicitWidth: Math.max(wsPill.isActive ? 26 : 19, wsPillText.implicitWidth + (wsPill.isActive ? 12 : 8))
                                    implicitHeight: 18
                                    radius: 9
                                    color: wsPill.isActive
                                        ? AetherBridge.safeAccent
                                        : ((wsPill.isOccupied || wsPillMouse.containsMouse) ? AetherBridge.primarySubtle : "transparent")
                                    border.width: !wsPill.isActive && (wsPillMouse.containsMouse || wsPill.isOccupied) ? 1 : 0
                                    border.color: wsPillMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                                    Behavior on implicitWidth { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                                    Behavior on color { ColorAnimation { duration: AetherBridge.effectiveMotionMs } }

                                    Text {
                                        id: wsPillText
                                        anchors.centerIn: parent
                                        text: String(wsPill.modelData)
                                        color: wsPill.isActive
                                            ? AetherBridge.surfaceColor
                                            : ((wsPill.isOccupied || wsPillMouse.containsMouse) ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                                        font.pixelSize: 10
                                        font.bold: wsPill.isActive || wsPill.isOccupied
                                    }

                                    MouseArea {
                                        id: wsPillMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: function (mouse) {
                                            if (mouse.modifiers & Qt.ShiftModifier) {
                                                AetherBridge.requestMoveWindowToWorkspace(wsPill.modelData)
                                            } else {
                                                AetherBridge.requestSwitchWorkspace(wsPill.modelData)
                                            }
                                        }
                                        onWheel: function (wheel) {
                                            if (wheel.angleDelta.y > 0) barWindow.stepWorkspace(-1)
                                            else if (wheel.angleDelta.y < 0) barWindow.stepWorkspace(1)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    ZoneDivider {}

                    TelemetryPill {
                        id: leftTelemetryPill
                    }

                    Rectangle {
                        id: activeAppChip
                        visible: AetherBridge.activeWindowClass.length > 0
                            && barRootItem.hMaxSideInnerWidth > 600
                        implicitWidth: Math.min(118, activeAppRow.implicitWidth + 14)
                        implicitHeight: 24
                        radius: Math.max(6, barWindow.islandRadius - 6)
                        color: AetherBridge.glassPillBg

                        RowLayout {
                            id: activeAppRow
                            anchors.fill: parent
                            anchors.leftMargin: 7
                            anchors.rightMargin: 7
                            spacing: 5
                            Text { text: "\uf2d0"; color: AetherBridge.tertiary; font.pixelSize: 10 }
                            Text {
                                text: barWindow.friendlyWindowName(AetherBridge.activeWindowClass)
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                    }

                    Rectangle {
                        visible: AetherBridge.activeBuild !== null
                        implicitWidth: buildPill.implicitWidth + 18
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 6)
                        color: AetherBridge.primarySubtle
                        border.width: 1
                        border.color: AetherBridge.outline

                        AetherIconLabel {
                            id: buildPill
                            anchors.centerIn: parent
                            icon: AetherBridge.activeBuild && AetherBridge.activeBuild.state === "running" ? "\uf085" : "\uf00c"
                            text: {
                                const b = AetherBridge.activeBuild
                                if (!b) return ""
                                return b.state === "running" ? String(b.command || "build") : ("exit " + String(b.exit_code))
                            }
                            iconColor: AetherBridge.safeAccent
                            textColor: AetherBridge.safeAccent
                            iconSize: 11
                            fontSize: 11
                            bold: true
                        }
                    }
                }
            }

            Rectangle {
                id: centerIsland
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.verticalCenter: parent.verticalCenter
                height: barRootItem.hIslandHeight
                width: Math.min(
                    Math.max(150, barRootItem.width - barRootItem.hOuterMargin * 2 - 280),
                    centerRow.implicitWidth + (barWindow.isFullGlass ? 20 : 28)
                )
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: "transparent"

                AetherSurfaceMaterial {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    surfaceRadius: barWindow.islandRadius
                    orientation: "horizontal"
                    pauseAmbient: barWindow.hasFullscreenToplevel
                }

                RowLayout {
                    id: centerRow
                    anchors.centerIn: parent
                    spacing: 10

                    AetherIconLabel {
                        icon: "\uf017"
                        text: AetherI18n.formatBarDateTime(minuteClock.date)
                        iconColor: AetherBridge.safeAccent
                        textColor: AetherBridge.onSurface
                        iconSize: 12
                        fontSize: 12
                        bold: true
                        gap: 7
                    }

                    ZoneDivider {
                        visible: barWindow.activePlayer !== null
                    }

                    Rectangle {
                        id: mprisPill
                        visible: barWindow.activePlayer !== null
                        implicitWidth: mprisHover.hovered
                            ? Math.min(280, Math.max(180, mprisRow.implicitWidth + 18))
                            : Math.min(180, mprisRow.implicitWidth + 14)
                        implicitHeight: mprisHover.hovered ? 30 : 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: mprisHover.hovered ? AetherBridge.safeAccent : AetherBridge.outline
                        clip: true

                        Behavior on implicitWidth {
                            NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
                        }
                        Behavior on implicitHeight {
                            NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
                        }

                        HoverHandler {
                            id: mprisHover
                        }

                        Timer {
                            interval: 1000
                            repeat: true
                            running: mprisHover.hovered
                                && barWindow.activePlayer !== null
                                && barWindow.activePlayer.isPlaying
                            onTriggered: {
                                if (barWindow.activePlayer) {
                                    barWindow.activePlayer.positionChanged()
                                }
                            }
                        }

                        RowLayout {
                            id: mprisRow
                            anchors.centerIn: parent
                            spacing: mprisHover.hovered ? 8 : 7

                            Rectangle {
                                visible: mprisHover.hovered
                                implicitWidth: 22
                                implicitHeight: 22
                                radius: 6
                                color: AetherBridge.primarySubtle
                                clip: true

                                Text {
                                    anchors.centerIn: parent
                                    visible: artImg.status !== Image.Ready
                                    text: "\uf001"
                                    color: AetherBridge.safeAccent
                                    font.pixelSize: 10
                                }

                                Image {
                                    id: artImg
                                    anchors.fill: parent
                                    asynchronous: true
                                    cache: false
                                    fillMode: Image.PreserveAspectCrop
                                    sourceSize.width: Math.max(1, Math.ceil(width * 2))
                                    sourceSize.height: Math.max(1, Math.ceil(height * 2))
                                    source: (mprisHover.hovered && barWindow.activePlayer && barWindow.activePlayer.trackArtUrl)
                                        ? String(barWindow.activePlayer.trackArtUrl)
                                        : ""
                                }
                            }

                            Text {
                                text: "\uf048"
                                color: AetherBridge.safeAccent
                                font.pixelSize: 11
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: { if (barWindow.activePlayer) barWindow.activePlayer.previous() }
                                }
                            }

                            ColumnLayout {
                                spacing: 0
                                Layout.maximumWidth: mprisHover.hovered ? 165 : 115

                                Text {
                                    text: barWindow.activePlayer && barWindow.activePlayer.trackTitle
                                        ? String(barWindow.activePlayer.trackTitle)
                                        : "Media"
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 11
                                    font.weight: mprisHover.hovered ? Font.DemiBold : Font.Normal
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: { if (barWindow.activePlayer) barWindow.activePlayer.togglePlaying() }
                                    }
                                }

                                Text {
                                    visible: mprisHover.hovered
                                        && barWindow.activePlayer !== null
                                        && String(barWindow.activePlayer.trackArtist || "").length > 0
                                    text: barWindow.activePlayer && barWindow.activePlayer.trackArtist
                                        ? String(barWindow.activePlayer.trackArtist)
                                        : ""
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 9
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }

                            Text {
                                visible: mprisHover.hovered
                                text: (barWindow.activePlayer && barWindow.activePlayer.isPlaying)
                                    ? "\uf04c"
                                    : "\uf04b"
                                color: AetherBridge.secondary
                                font.pixelSize: 11
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: { if (barWindow.activePlayer) barWindow.activePlayer.togglePlaying() }
                                }
                            }

                            Text {
                                text: "\uf051"
                                color: AetherBridge.safeAccent
                                font.pixelSize: 11
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: { if (barWindow.activePlayer) barWindow.activePlayer.next() }
                                }
                            }
                        }

                        Rectangle {
                            visible: mprisHover.hovered
                                && barWindow.activePlayer !== null
                                && barWindow.activePlayer.length > 0
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            height: 2
                            color: Qt.rgba(255, 255, 255, 0.08)

                            Rectangle {
                                anchors.left: parent.left
                                anchors.top: parent.top
                                anchors.bottom: parent.bottom
                                width: {
                                    const p = barWindow.activePlayer
                                    if (!p || !(p.length > 0)) return 0
                                    const ratio = Math.max(0.0, Math.min(1.0, p.position / p.length))
                                    return Math.round(parent.width * ratio)
                                }
                                gradient: AetherSpectrumGradient {}
                            }
                        }
                    }
                }
            }

            Rectangle {
                id: rightIsland
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                height: barRootItem.hIslandHeight
                width: Math.min(barRootItem.hMaxSideWidth, rightRow.implicitWidth + barRootItem.islandPadX * 2)
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: "transparent"
                clip: true

                AetherSurfaceMaterial {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    surfaceRadius: barWindow.islandRadius
                    orientation: "horizontal"
                    pauseAmbient: barWindow.hasFullscreenToplevel
                }

                RowLayout {
                    id: rightRow
                    anchors.right: parent.right
                    anchors.rightMargin: barRootItem.islandPadX
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(barRootItem.hMaxSideInnerWidth, implicitWidth)
                    spacing: 8

                    Rectangle {
                        visible: barWindow.hasBattery
                        implicitWidth: batteryLabel.implicitWidth + 18
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        AetherIconLabel {
                            id: batteryLabel
                            anchors.centerIn: parent
                            icon: barWindow.batteryGlyph
                            text: barWindow.batteryPercent + "%"
                            iconColor: barWindow.batteryCharging
                                ? AetherBridge.safeAccent
                                : (barWindow.batteryPercent <= 10
                                    ? AetherBridge.dangerColor
                                    : (barWindow.batteryPercent <= 20 ? AetherBridge.warningColor : AetherBridge.safeAccent))
                            textColor: barWindow.batteryCharging
                                ? AetherBridge.safeAccent
                                : (barWindow.batteryPercent <= 10
                                    ? AetherBridge.dangerColor
                                    : (barWindow.batteryPercent <= 20 ? AetherBridge.warningColor : AetherBridge.onSurface))
                            iconSize: 11
                            fontSize: 11
                            bold: true
                        }
                    }

                    Rectangle {
                        visible: AetherBridge.serialPorts.length > 0
                        implicitWidth: serialLabel.implicitWidth + 16
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.primarySubtle
                        border.width: 1
                        border.color: AetherBridge.outline

                        AetherIconLabel {
                            id: serialLabel
                            anchors.centerIn: parent
                            icon: "\uf287"
                            text: AetherBridge.serialPorts.length > 0
                                ? String(AetherBridge.serialPorts[0]).replace("/dev/", "")
                                : ""
                            iconColor: AetherBridge.safeAccent
                            textColor: AetherBridge.safeAccent
                            iconSize: 11
                            fontSize: 11
                            bold: true
                        }
                    }

                    ZoneDivider {
                        visible: barWindow.hasBattery || AetherBridge.serialPorts.length > 0
                    }

                    BarSystemTray {
                        parentWindow: barWindow
                    }

                    StreamerPill {}

                    RecorderPill {}

                    NetBtPill {}

                    ZoneDivider {}

                    Rectangle {
                        visible: AetherBridge.unreadNotifications > 0
                        implicitWidth: notifBellLabel.implicitWidth + 14
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.primarySubtle
                        border.width: 1
                        border.color: AetherBridge.safeAccent

                        AetherIconLabel {
                            id: notifBellLabel
                            anchors.centerIn: parent
                            icon: "\uf0f3"
                            text: String(AetherBridge.unreadNotifications)
                            iconColor: AetherBridge.safeAccent
                            textColor: AetherBridge.safeAccent
                            iconSize: 11
                            fontSize: 11
                            bold: true
                            gap: 4
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                AetherBridge.requestMarkNotificationsRead()
                                barWindow.togglePopover("control")
                            }
                        }
                    }

                    ScreenshotPill {}

                    ZoneDivider {}

                    RowLayout {
                        spacing: 5

                        Rectangle {
                            implicitWidth: 26
                            implicitHeight: 26
                            radius: Math.max(6, barWindow.islandRadius - 5)
                            color: AetherBridge.settingsHubVisible ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: AetherBridge.outline

                            Text {
                                anchors.centerIn: parent
                                text: "\uf013"
                                color: AetherBridge.settingsHubVisible ? AetherBridge.safeAccentText : AetherBridge.onSurface
                                font.pixelSize: 11
                            }

                            MouseArea {
                                id: settingsGearMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: { barWindow.closeAllPopovers(); AetherBridge.requestToggleSettingsHub() }
                            }

                            Controls.ToolTip.visible: settingsGearMouse.containsMouse
                            Controls.ToolTip.delay: 350
                            Controls.ToolTip.text: AetherI18n.t("hub_title")
                        }

                        Rectangle {
                            implicitWidth: AetherBridge.ecoMode ? (controlLabel.implicitWidth + 16) : 26
                            implicitHeight: 26
                            radius: Math.max(6, barWindow.islandRadius - 5)
                            color: barWindow.activePopover === "control" ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: barWindow.activePopover === "control" ? AetherBridge.safeAccent : AetherBridge.outline

                            AetherIconLabel {
                                id: controlLabel
                                anchors.centerIn: parent
                                icon: "\uf1de"
                                text: AetherBridge.ecoMode ? "Eco" : ""
                                iconColor: barWindow.activePopover === "control" ? AetherBridge.safeAccentText : AetherBridge.onSurface
                                textColor: barWindow.activePopover === "control" ? AetherBridge.safeAccentText : AetherBridge.onSurface
                                iconSize: 11
                                fontSize: 11
                                bold: true
                            }

                            MouseArea {
                                id: controlCenterMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: barWindow.togglePopover("control")
                            }

                            Controls.ToolTip.visible: controlCenterMouse.containsMouse
                            Controls.ToolTip.delay: 350
                            Controls.ToolTip.text: AetherI18n.t("control_center")
                        }

                        Rectangle {
                            implicitWidth: 26
                            implicitHeight: 26
                            radius: Math.max(6, barWindow.islandRadius - 5)
                            color: barWindow.activePopover === "power" ? AetherBridge.dangerColor : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: barWindow.activePopover === "power" ? AetherBridge.dangerColor : AetherBridge.outline

                            Text {
                                anchors.centerIn: parent
                                text: "\uf011"
                                color: barWindow.activePopover === "power" ? AetherBridge.safeAccentText : AetherBridge.onSurface
                                font.pixelSize: 11
                            }

                            MouseArea {
                                id: powerBtnMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: barWindow.togglePopover("power")
                            }

                            Controls.ToolTip.visible: powerBtnMouse.containsMouse
                            Controls.ToolTip.delay: 350
                            Controls.ToolTip.text: AetherI18n.t("session_title")
                        }
                    }
                }
            }
        }

        Rectangle {
            id: verticalRailBg
            visible: barWindow.isVertical && barWindow.isFullGlass
            anchors.fill: parent
            color: "transparent"

            AetherSurfaceMaterial {
                anchors.fill: parent
                orientation: "vertical"
                fullBleed: true
                fullEdge: AetherBridge.barPosition === "left" ? "right" : "left"
                pauseAmbient: barWindow.hasFullscreenToplevel
            }
        }

        Rectangle {
            id: verticalMinimalPill
            visible: barWindow.isVertical && barWindow.isMinimalPill
            anchors.centerIn: parent
            width: 42
            readonly property int vMinSideMax: Math.max(
                80,
                Math.floor((barRootItem.height - 24 - vMinClock.implicitHeight) / 2) - 24
            )
            readonly property int vMinSideHeight: Math.min(
                verticalMinimalPill.vMinSideMax,
                Math.max(vMinTopCol.implicitHeight, vMinBotCol.implicitHeight)
            )
            height: Math.min(
                barRootItem.height - 24,
                vMinClock.implicitHeight + (verticalMinimalPill.vMinSideHeight + 12 + 12) * 2
            )
            radius: 21
            color: "transparent"
            clip: true

            AetherSurfaceMaterial {
                anchors.fill: parent
                surfaceRadius: 21
                orientation: "vertical"
                compact: true
                pauseAmbient: barWindow.hasFullscreenToplevel
            }

            ColumnLayout {
                id: vMinTopCol
                anchors.top: parent.top
                anchors.topMargin: 12
                anchors.horizontalCenter: parent.horizontalCenter
                height: Math.min(verticalMinimalPill.vMinSideHeight, implicitHeight)
                spacing: 8
                clip: true

                Item {
                    Layout.alignment: Qt.AlignHCenter
                    implicitWidth: 26
                    implicitHeight: 26
                    AetherLogo { anchors.centerIn: parent; size: 24 }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: { barWindow.closeAllPopovers(); AetherBridge.toggleLauncher() }
                    }
                }

                ZoneDivider { verticalBar: true }

                Repeater {
                    model: barWindow.workspaceRange
                    Rectangle {
                        id: vMinWs
                        required property int modelData
                        readonly property bool isActive: vMinWs.modelData === AetherBridge.activeWorkspace
                        readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(vMinWs.modelData)
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: Math.max(24, vMinWsText.implicitWidth + 10)
                        implicitHeight: vMinWs.isActive ? 26 : 18
                        radius: 9
                        color: vMinWs.isActive
                            ? AetherBridge.safeAccent
                            : ((vMinWs.isOccupied || vMinWsMouse.containsMouse) ? AetherBridge.primarySubtle : "transparent")
                        border.width: !vMinWs.isActive && (vMinWsMouse.containsMouse || vMinWs.isOccupied) ? 1 : 0
                        border.color: vMinWsMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline
                        Behavior on color { ColorAnimation { duration: AetherBridge.effectiveMotionMs } }
                        Text {
                            id: vMinWsText
                            anchors.centerIn: parent
                            text: String(vMinWs.modelData)
                            color: vMinWs.isActive
                                ? AetherBridge.surfaceColor
                                : ((vMinWs.isOccupied || vMinWsMouse.containsMouse) ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                            font.pixelSize: 10
                            font.bold: vMinWs.isActive || vMinWs.isOccupied
                        }
                        MouseArea {
                            id: vMinWsMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: function (mouse) {
                                if (mouse.modifiers & Qt.ShiftModifier) {
                                    AetherBridge.requestMoveWindowToWorkspace(vMinWs.modelData)
                                } else {
                                    AetherBridge.requestSwitchWorkspace(vMinWs.modelData)
                                }
                            }
                            onWheel: function (wheel) {
                                if (wheel.angleDelta.y > 0) barWindow.stepWorkspace(-1)
                                else if (wheel.angleDelta.y < 0) barWindow.stepWorkspace(1)
                            }
                        }
                    }
                }
            }

            Text {
                id: vMinClock
                anchors.centerIn: parent
                horizontalAlignment: Text.AlignHCenter
                text: Qt.formatDateTime(minuteClock.date, AetherBridge.effectiveTimeFormat === "hour12" ? "hh\nmm" : "HH\nmm")
                color: AetherBridge.onSurface
                font.pixelSize: 11
                font.bold: true
                font.features: ({ "tnum": 1 })
            }

            ColumnLayout {
                id: vMinBotCol
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 12
                anchors.horizontalCenter: parent.horizontalCenter
                height: Math.min(verticalMinimalPill.vMinSideHeight, implicitHeight)
                spacing: 8
                clip: true

                BarSystemTray {
                    Layout.alignment: Qt.AlignHCenter
                    parentWindow: barWindow
                    vertical: true
                    compact: true
                }

                NetBtPill {
                    Layout.alignment: Qt.AlignHCenter
                    vertical: true
                    compact: true
                }

                ZoneDivider { verticalBar: true }

                ScreenshotPill {
                    Layout.alignment: Qt.AlignHCenter
                    vertical: true
                    compact: true
                }

                ZoneDivider { verticalBar: true }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: "\uf013"
                    color: AetherBridge.settingsHubVisible ? AetherBridge.safeAccent : AetherBridge.onSurface
                    font.pixelSize: 13
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: { barWindow.closeAllPopovers(); AetherBridge.requestToggleSettingsHub() }
                    }
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: "\uf1de"
                    color: barWindow.activePopover === "control" ? AetherBridge.safeAccent : AetherBridge.onSurface
                    font.pixelSize: 13
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: barWindow.togglePopover("control")
                    }
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: "\uf011"
                    color: barWindow.activePopover === "power" ? AetherBridge.dangerColor : AetherBridge.onSurface
                    font.pixelSize: 13
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: barWindow.togglePopover("power")
                    }
                }
            }
        }

        Item {
            id: verticalBarLayer
            visible: barWindow.isVertical && !barWindow.isMinimalPill
            anchors.fill: parent
            anchors.topMargin: barRootItem.vOuterMargin
            anchors.bottomMargin: barRootItem.vOuterMargin
            anchors.leftMargin: barWindow.isFullGlass ? 4 : Math.round(barWindow.barGap / 2)
            anchors.rightMargin: barWindow.isFullGlass ? 4 : Math.round(barWindow.barGap / 2)

            Rectangle {
                id: vTopIsland
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                height: Math.min(barRootItem.vMaxSideHeight, vTopCol.implicitHeight + 16)
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: "transparent"
                clip: true

                AetherSurfaceMaterial {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    surfaceRadius: barWindow.islandRadius
                    orientation: "vertical"
                    pauseAmbient: barWindow.hasFullscreenToplevel
                }

                ColumnLayout {
                    id: vTopCol
                    anchors.top: parent.top
                    anchors.topMargin: 8
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 7

                    Item {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 28
                        implicitHeight: 28
                        AetherLogo { anchors.centerIn: parent; size: 26 }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { barWindow.closeAllPopovers(); AetherBridge.toggleLauncher() }
                        }
                    }

                    Rectangle {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 30
                        implicitHeight: 26
                        radius: 8
                        color: barWindow.activePopover === "theme" ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline
                        Text {
                            anchors.centerIn: parent
                            text: "\uf53f"
                            color: barWindow.activePopover === "theme" ? AetherBridge.safeAccent : AetherBridge.onSurface
                            font.pixelSize: 12
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: barWindow.togglePopover("theme")
                        }
                    }

                    Rectangle {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 30
                        implicitHeight: 26
                        radius: 8
                        color: barWindow.activePopover === "wallpaper" ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline
                        Text {
                            anchors.centerIn: parent
                            text: "\uf03e"
                            color: barWindow.activePopover === "wallpaper" ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: barWindow.togglePopover("wallpaper")
                        }
                    }

                    ZoneDivider { verticalBar: true }

                    ColumnLayout {
                        Layout.alignment: Qt.AlignHCenter
                        spacing: 5
                        Repeater {
                            model: barWindow.workspaceRange
                            Rectangle {
                                id: vWsPill
                                required property int modelData
                                readonly property bool isActive: vWsPill.modelData === AetherBridge.activeWorkspace
                                readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(vWsPill.modelData)
                                Layout.alignment: Qt.AlignHCenter
                                implicitWidth: Math.max(26, vWsPillText.implicitWidth + 10)
                                implicitHeight: vWsPill.isActive ? 28 : 20
                                radius: 9
                                color: vWsPill.isActive
                                    ? AetherBridge.safeAccent
                                    : ((vWsPill.isOccupied || vWsPillMouse.containsMouse) ? AetherBridge.primarySubtle : "transparent")
                                border.width: !vWsPill.isActive && (vWsPillMouse.containsMouse || vWsPill.isOccupied) ? 1 : 0
                                border.color: vWsPillMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline
                                Behavior on implicitHeight { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                                Behavior on color { ColorAnimation { duration: AetherBridge.effectiveMotionMs } }
                                Text {
                                    id: vWsPillText
                                    anchors.centerIn: parent
                                    text: String(vWsPill.modelData)
                                    color: vWsPill.isActive
                                        ? AetherBridge.surfaceColor
                                        : ((vWsPill.isOccupied || vWsPillMouse.containsMouse) ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                                    font.pixelSize: 10
                                    font.bold: vWsPill.isActive || vWsPill.isOccupied
                                }
                                MouseArea {
                                    id: vWsPillMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: function (mouse) {
                                        if (mouse.modifiers & Qt.ShiftModifier) {
                                            AetherBridge.requestMoveWindowToWorkspace(vWsPill.modelData)
                                        } else {
                                            AetherBridge.requestSwitchWorkspace(vWsPill.modelData)
                                        }
                                    }
                                    onWheel: function (wheel) {
                                        if (wheel.angleDelta.y > 0) barWindow.stepWorkspace(-1)
                                        else if (wheel.angleDelta.y < 0) barWindow.stepWorkspace(1)
                                    }
                                }
                            }
                        }
                    }

                    ZoneDivider { verticalBar: true }

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: AetherBridge.cpuPercent + "%"
                        color: AetherBridge.cpuTempC >= 80 ? AetherBridge.warningColor : AetherBridge.safeAccent
                        font.pixelSize: 9
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: AetherBridge.ramPercent + "%"
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 9
                        font.features: ({ "tnum": 1 })
                    }

                    Text {
                        visible: AetherBridge.diskPercent >= 0
                        Layout.alignment: Qt.AlignHCenter
                        text: AetherBridge.diskPercent + "%"
                        color: AetherBridge.diskPercent >= 90 ? AetherBridge.dangerColor : AetherBridge.onSurfaceMuted
                        font.pixelSize: 9
                        font.features: ({ "tnum": 1 })
                    }
                }
            }

            Rectangle {
                id: vMidIsland
                anchors.centerIn: parent
                width: parent.width
                height: vMidCol.implicitHeight + 16
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: "transparent"

                AetherSurfaceMaterial {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    surfaceRadius: barWindow.islandRadius
                    orientation: "vertical"
                    pauseAmbient: barWindow.hasFullscreenToplevel
                }

                ColumnLayout {
                    id: vMidCol
                    anchors.centerIn: parent
                    spacing: 4

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        horizontalAlignment: Text.AlignHCenter
                        text: Qt.formatDateTime(minuteClock.date, AetherBridge.effectiveTimeFormat === "hour12" ? "hh\nmm" : "HH\nmm")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }

                    Text {
                        visible: barWindow.activePlayer !== null
                        Layout.alignment: Qt.AlignHCenter
                        text: barWindow.activePlayer && barWindow.activePlayer.isPlaying ? "\uf04c" : "\uf04b"
                        color: AetherBridge.safeAccent
                        font.pixelSize: 11
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { if (barWindow.activePlayer) barWindow.activePlayer.togglePlaying() }
                        }
                    }
                }
            }

            Rectangle {
                id: vBotIsland
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                anchors.right: parent.right
                height: Math.min(barRootItem.vMaxSideHeight, vBotCol.implicitHeight + 16)
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: "transparent"
                clip: true

                AetherSurfaceMaterial {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    surfaceRadius: barWindow.islandRadius
                    orientation: "vertical"
                    pauseAmbient: barWindow.hasFullscreenToplevel
                }

                ColumnLayout {
                    id: vBotCol
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 8
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 7

                    Text {
                        visible: barWindow.hasBattery
                        Layout.alignment: Qt.AlignHCenter
                        text: barWindow.batteryPercent + "%"
                        color: barWindow.batteryCharging ? AetherBridge.safeAccent : AetherBridge.onSurface
                        font.pixelSize: 9
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }

                    ZoneDivider {
                        visible: barWindow.hasBattery
                        verticalBar: true
                    }

                    BarSystemTray {
                        Layout.alignment: Qt.AlignHCenter
                        parentWindow: barWindow
                        vertical: true
                    }

                    NetBtPill {
                        Layout.alignment: Qt.AlignHCenter
                        vertical: true
                    }

                    ZoneDivider { verticalBar: true }

                    Rectangle {
                        visible: AetherBridge.unreadNotifications > 0
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 30
                        implicitHeight: 28
                        radius: 8
                        color: AetherBridge.primarySubtle
                        border.width: 1
                        border.color: AetherBridge.safeAccent
                        Text {
                            anchors.centerIn: parent
                            text: "\uf0f3"
                            color: AetherBridge.safeAccent
                            font.pixelSize: 11
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                AetherBridge.requestMarkNotificationsRead()
                                barWindow.togglePopover("control")
                            }
                        }
                    }

                    ScreenshotPill {
                        Layout.alignment: Qt.AlignHCenter
                        vertical: true
                    }

                    ZoneDivider { verticalBar: true }

                    Rectangle {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 30
                        implicitHeight: 28
                        radius: 8
                        color: AetherBridge.settingsHubVisible ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline
                        Text {
                            anchors.centerIn: parent
                            text: "\uf013"
                            color: AetherBridge.settingsHubVisible ? AetherBridge.safeAccentText : AetherBridge.onSurface
                            font.pixelSize: 12
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { barWindow.closeAllPopovers(); AetherBridge.requestToggleSettingsHub() }
                        }
                    }

                    Rectangle {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 30
                        implicitHeight: 28
                        radius: 8
                        color: barWindow.activePopover === "control" ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: barWindow.activePopover === "control" ? AetherBridge.safeAccent : AetherBridge.outline
                        Text {
                            anchors.centerIn: parent
                            text: "\uf1de"
                            color: barWindow.activePopover === "control" ? AetherBridge.safeAccentText : AetherBridge.onSurface
                            font.pixelSize: 12
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: barWindow.togglePopover("control")
                        }
                    }

                    Rectangle {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 30
                        implicitHeight: 28
                        radius: 8
                        color: barWindow.activePopover === "power" ? AetherBridge.dangerColor : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: barWindow.activePopover === "power" ? AetherBridge.dangerColor : AetherBridge.outline
                        Text {
                            anchors.centerIn: parent
                            text: "\uf011"
                            color: barWindow.activePopover === "power" ? AetherBridge.safeAccentText : AetherBridge.onSurface
                            font.pixelSize: 12
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: barWindow.togglePopover("power")
                        }
                    }
                }
            }
        }
    }

    Loader {
        id: themePickerLoader
        active: barWindow.activePopover === "theme"
        asynchronous: true
        sourceComponent: ThemePickerPopover {
            parentBar: barWindow
            onCloseRequested: barWindow.closeAllPopovers()
        }
    }

    Loader {
        id: wallpaperPickerLoader
        active: barWindow.activePopover === "wallpaper"
        asynchronous: true
        sourceComponent: WallpaperPickerPopover {
            parentBar: barWindow
            monitorName: barWindow.monitorName
            onCloseRequested: barWindow.closeAllPopovers()
        }
    }

    Loader {
        id: controlCenterLoader
        active: barWindow.activePopover === "control"
        asynchronous: true
        sourceComponent: ControlCenterPopover {
            parentBar: barWindow
            focusAudioSection: barWindow.controlCenterFocusAudio
            onCloseRequested: barWindow.closeAllPopovers()
        }
    }

    Loader {
        id: powerMenuLoader
        active: barWindow.activePopover === "power"
        asynchronous: true
        sourceComponent: PowerMenuPopover {
            parentBar: barWindow
            onCloseRequested: barWindow.closeAllPopovers()
        }
    }

    Loader {
        id: networkPopoverLoader
        active: barWindow.activePopover === "network"
        asynchronous: true
        sourceComponent: NetworkPopover {
            parentBar: barWindow
            onCloseRequested: barWindow.closeAllPopovers()
        }
    }

    Loader {
        id: bluetoothPopoverLoader
        active: barWindow.activePopover === "bluetooth"
        asynchronous: true
        sourceComponent: BluetoothPopover {
            parentBar: barWindow
            onCloseRequested: barWindow.closeAllPopovers()
        }
    }

    Loader {
        id: audioMixerPopoverLoader
        active: barWindow.activePopover === "audio"
        asynchronous: true
        sourceComponent: AudioMixerPopover {
            parentBar: barWindow
            onCloseRequested: barWindow.closeAllPopovers()
        }
    }
}
