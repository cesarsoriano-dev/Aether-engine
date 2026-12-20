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

// Adaptive Glassmorphism Bar supporting 3 visual styles (floating_islands, full_glass, minimal_pill)
// x 3 edge positions (top, left, right — bottom reserved for AetherDock).
// Zero-Idle: 0 FPS at rest, real-time compositor workspaces, and edge-aware lazy popovers.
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
    readonly property real barBorderOpacity: AetherBridge.resolvedGlowLevel === "vivid"
        ? 0.68
        : (AetherBridge.resolvedGlowLevel === "none" ? 0.22 : 0.42)
    readonly property color barCrystalHighlight: AetherBridge.themeMode === "light"
        ? Qt.rgba(1.0, 1.0, 1.0, 0.34)
        : Qt.rgba(1.0, 1.0, 1.0, AetherBridge.resolvedGlowLevel === "vivid" ? 0.18 : 0.14)
    readonly property bool hasBattery: UPower.displayDevice.ready && UPower.displayDevice.isLaptopBattery
    readonly property int batteryPercent: Math.round(UPower.displayDevice.percentage * 100)
    readonly property bool batteryCharging: UPower.displayDevice.state === UPowerDeviceState.Charging

    readonly property var workspaceRange: {
        let maxWs = Math.max(5, AetherBridge.activeWorkspace)
        if (Array.isArray(AetherBridge.occupiedWorkspaces)) {
            for (let i = 0; i < AetherBridge.occupiedWorkspaces.length; i++) {
                maxWs = Math.max(maxWs, Number(AetherBridge.occupiedWorkspaces[i] || 1))
            }
        }
        maxWs = Math.min(9, maxWs)
        const list = []
        for (let ws = 1; ws <= maxWs; ws++) {
            list.push(ws)
        }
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

    function togglePopover(name) {
        if (barWindow.activePopover === name) {
            barWindow.activePopover = ""
        } else {
            barWindow.activePopover = name
        }
    }

    function closeAllPopovers() {
        barWindow.activePopover = ""
    }

    function triggerScreenshot(mode) {
        barWindow.closeAllPopovers()
        AetherBridge.requestStartScreenshot(
            mode === "region" ? "region_editor" : "full_screen_preview"
        )
    }

    // Compact theme-coupled 2-button screenshot capsule (Full Screen + Region).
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
                    color: fullShotMouse.containsMouse ? AetherBridge.primary : AetherBridge.onSurface
                    font.pixelSize: shotPill.compact ? 10 : 11
                }

                MouseArea {
                    id: fullShotMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: barWindow.triggerScreenshot("full")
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
                    color: regionShotMouse.containsMouse ? AetherBridge.primary : AetherBridge.onSurface
                    font.pixelSize: shotPill.compact ? 10 : 11
                }

                MouseArea {
                    id: regionShotMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: barWindow.triggerScreenshot("region")
                }

                Controls.ToolTip.visible: regionShotMouse.containsMouse
                Controls.ToolTip.delay: 350
                Controls.ToolTip.text: AetherI18n.t("screenshot_region_tooltip")
            }
        }
    }

    function stepWorkspace(delta) {
        const next = Math.max(1, Math.min(9, AetherBridge.activeWorkspace + delta))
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

        // =========================================================================
        // HORIZONTAL MODE (Top): FloatingIslands | FullGlass | MinimalPill
        // =========================================================================
        Rectangle {
            id: horizontalFullBg
            visible: !barWindow.isVertical && barWindow.isFullGlass
            anchors.fill: parent
            color: AetherBridge.glassBarBg

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                opacity: barWindow.barBorderOpacity
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: AetherBridge.primary }
                    GradientStop { position: 1.0; color: AetherBridge.secondary }
                }
            }
        }

        // MinimalPill centered horizontal capsule with zero-RAM diagonal multicolor gradient border.
        Rectangle {
            id: minimalHorizontalPill
            visible: !barWindow.isVertical && barWindow.isMinimalPill
            anchors.centerIn: parent
            implicitWidth: Math.min(parent.width - 24, minimalHRow.implicitWidth + 24)
            height: 36
            radius: 18
            color: "transparent"

            Rectangle {
                anchors.fill: parent
                radius: 18
                opacity: barWindow.barBorderOpacity
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: AetherBridge.primary }
                    GradientStop { position: 1.0; color: AetherBridge.secondary }
                }
                Rectangle {
                    anchors.fill: parent
                    radius: 18
                    opacity: 0.50
                    gradient: Gradient {
                        orientation: Gradient.Vertical
                        GradientStop { position: 0.0; color: AetherBridge.primary }
                        GradientStop { position: 1.0; color: AetherBridge.secondary }
                    }
                }
            }

            Rectangle {
                anchors.fill: parent
                anchors.margins: 1
                radius: 17
                color: AetherBridge.glassBarBg
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.leftMargin: 16
                anchors.rightMargin: 16
                anchors.topMargin: 1
                height: 1
                color: barWindow.barCrystalHighlight
            }

            RowLayout {
                id: minimalHRow
                anchors.centerIn: parent
                spacing: 10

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

                Rectangle { implicitWidth: 1; implicitHeight: 16; color: AetherBridge.outline }

                RowLayout {
                    spacing: 4

                    Repeater {
                        model: barWindow.workspaceRange
                        Rectangle {
                            id: minWsPill
                            required property int modelData
                            readonly property bool isActive: minWsPill.modelData === AetherBridge.activeWorkspace
                            readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(minWsPill.modelData)
                            implicitWidth: minWsPill.isActive ? 24 : 18
                            implicitHeight: 18
                            radius: 9
                            color: minWsPill.isActive
                                ? AetherBridge.primary
                                : (minWsPill.isOccupied ? AetherBridge.primarySubtle : "transparent")
                            Behavior on implicitWidth { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                            Text {
                                anchors.centerIn: parent
                                text: String(minWsPill.modelData)
                                color: minWsPill.isActive ? AetherBridge.surfaceColor : AetherBridge.onSurface
                                font.pixelSize: 10
                                font.bold: minWsPill.isActive
                            }
                            MouseArea {
                                anchors.fill: parent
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

                Rectangle { implicitWidth: 1; implicitHeight: 16; color: AetherBridge.outline }

                AetherIconLabel {
                    icon: "\uf017"
                    text: Qt.formatDateTime(minuteClock.date, "HH:mm")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 12
                    fontSize: 12
                    bold: true
                    gap: 6
                }

                Rectangle { implicitWidth: 1; implicitHeight: 16; color: AetherBridge.outline }

                Text {
                    text: "\uf013"
                    color: AetherBridge.settingsHubVisible ? AetherBridge.primary : AetherBridge.onSurface
                    font.pixelSize: 12
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: { barWindow.closeAllPopovers(); AetherBridge.requestToggleSettingsHub() }
                    }
                }

                Rectangle {
                    visible: AetherBridge.unreadNotifications > 0
                    implicitWidth: minBellLabel.implicitWidth + 10
                    implicitHeight: 20
                    radius: 10
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.primary

                    AetherIconLabel {
                        id: minBellLabel
                        anchors.centerIn: parent
                        icon: "\uf0f3"
                        text: String(AetherBridge.unreadNotifications)
                        iconColor: AetherBridge.primary
                        textColor: AetherBridge.primary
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

                Text {
                    text: "\uf1de"
                    color: barWindow.activePopover === "control" ? AetherBridge.primary : AetherBridge.onSurface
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

        // Standard Horizontal Row (FloatingIslands & FullGlass).
        RowLayout {
            id: barRow
            visible: !barWindow.isVertical && !barWindow.isMinimalPill
            anchors.fill: parent
            anchors.leftMargin: barWindow.isFullGlass ? 10 : barWindow.barGap
            anchors.rightMargin: barWindow.isFullGlass ? 10 : barWindow.barGap
            anchors.topMargin: barWindow.isFullGlass ? 3 : Math.round(barWindow.barGap / 2)
            anchors.bottomMargin: barWindow.isFullGlass ? 4 : Math.round(barWindow.barGap / 2)
            spacing: 10

            // ISLAND 1 (Left)
            Rectangle {
                id: leftIsland
                Layout.fillHeight: true
                implicitWidth: leftRow.implicitWidth + (barWindow.isFullGlass ? 10 : 18)
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: "transparent"

                Rectangle {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    radius: barWindow.islandRadius
                    opacity: barWindow.barBorderOpacity
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: AetherBridge.primary }
                        GradientStop { position: 1.0; color: AetherBridge.secondary }
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: barWindow.islandRadius
                        opacity: 0.50
                        gradient: Gradient {
                            orientation: Gradient.Vertical
                            GradientStop { position: 0.0; color: AetherBridge.primary }
                            GradientStop { position: 1.0; color: AetherBridge.secondary }
                        }
                    }
                }

                Rectangle {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: Math.max(0, barWindow.islandRadius - 1)
                    color: AetherBridge.glassBarBg
                }

                Rectangle {
                    visible: !barWindow.isFullGlass
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    anchors.topMargin: 1
                    height: 1
                    color: barWindow.barCrystalHighlight
                }

                RowLayout {
                    id: leftRow
                    anchors.centerIn: parent
                    spacing: 8

                    Item {
                        implicitWidth: 26
                        implicitHeight: 26
                        AetherLogo { anchors.centerIn: parent; size: 25 }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { barWindow.closeAllPopovers(); AetherBridge.toggleLauncher() }
                        }
                    }

                    Rectangle {
                        implicitWidth: themeChipRow.implicitWidth + 14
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
                                text: AetherBridge.activeTheme
                                color: barWindow.activePopover === "theme" ? AetherBridge.primary : AetherBridge.onSurface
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
                                color: AetherBridge.primary
                                font.pixelSize: 11
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: AetherBridge.requestNextWallpaper(barWindow.monitorName)
                                }
                            }

                            Text {
                                text: "\uf03e"
                                color: barWindow.activePopover === "wallpaper" ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: barWindow.togglePopover("wallpaper")
                                }
                            }
                        }
                    }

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
                            spacing: 5

                            Repeater {
                                model: barWindow.workspaceRange

                                Rectangle {
                                    id: wsPill
                                    required property int modelData
                                    readonly property bool isActive: wsPill.modelData === AetherBridge.activeWorkspace
                                    readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(wsPill.modelData)

                                    implicitWidth: wsPill.isActive ? 28 : 20
                                    implicitHeight: 18
                                    radius: 9
                                    color: wsPill.isActive
                                        ? AetherBridge.primary
                                        : (wsPill.isOccupied ? AetherBridge.primarySubtle : "transparent")
                                    border.width: wsPill.isOccupied && !wsPill.isActive ? 1 : 0
                                    border.color: AetherBridge.outline

                                    Behavior on implicitWidth { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                                    Behavior on color { ColorAnimation { duration: AetherBridge.effectiveMotionMs } }

                                    Text {
                                        anchors.centerIn: parent
                                        text: String(wsPill.modelData)
                                        color: wsPill.isActive
                                            ? AetherBridge.surfaceColor
                                            : (wsPill.isOccupied ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                                        font.pixelSize: 10
                                        font.bold: wsPill.isActive || wsPill.isOccupied
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: function (mouse) {
                                            if (mouse.modifiers & Qt.ShiftModifier) {
                                                AetherBridge.requestMoveWindowToWorkspace(wsPill.modelData)
                                            } else {
                                                AetherBridge.requestSwitchWorkspace(wsPill.modelData)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Rectangle {
                        visible: AetherBridge.activeWindowClass.length > 0
                        implicitWidth: Math.min(148, activeAppRow.implicitWidth + 14)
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
                                text: AetherBridge.activeWindowClass
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                    }

                    Rectangle {
                        visible: AetherBridge.activeBuild !== null
                        implicitWidth: buildPill.implicitWidth + 20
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
                            iconColor: AetherBridge.primary
                            textColor: AetherBridge.primary
                            iconSize: 11
                            fontSize: 11
                            bold: true
                        }
                    }
                }
            }

            Item { Layout.fillWidth: true }

            // ISLAND 2 (Center): Clock + MPRIS
            Rectangle {
                id: centerIsland
                Layout.fillHeight: true
                implicitWidth: centerRow.implicitWidth + (barWindow.isFullGlass ? 12 : 24)
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: "transparent"

                Rectangle {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    radius: barWindow.islandRadius
                    opacity: barWindow.barBorderOpacity
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: AetherBridge.primary }
                        GradientStop { position: 1.0; color: AetherBridge.secondary }
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: barWindow.islandRadius
                        opacity: 0.50
                        gradient: Gradient {
                            orientation: Gradient.Vertical
                            GradientStop { position: 0.0; color: AetherBridge.primary }
                            GradientStop { position: 1.0; color: AetherBridge.secondary }
                        }
                    }
                }

                Rectangle {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: Math.max(0, barWindow.islandRadius - 1)
                    color: AetherBridge.glassBarBg
                }

                Rectangle {
                    visible: !barWindow.isFullGlass
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    anchors.topMargin: 1
                    height: 1
                    color: barWindow.barCrystalHighlight
                }

                RowLayout {
                    id: centerRow
                    anchors.centerIn: parent
                    spacing: 12

                    AetherIconLabel {
                        icon: "\uf017"
                        text: AetherI18n.formatBarDateTime(minuteClock.date)
                        iconColor: AetherBridge.primary
                        textColor: AetherBridge.onSurface
                        iconSize: 12
                        fontSize: 12
                        bold: true
                        gap: 7
                    }

                    Rectangle {
                        id: mprisPill
                        visible: barWindow.activePlayer !== null
                        implicitWidth: mprisHover.hovered
                            ? Math.min(340, Math.max(210, mprisRow.implicitWidth + 18))
                            : (mprisRow.implicitWidth + 14)
                        implicitHeight: mprisHover.hovered ? 32 : 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: mprisHover.hovered ? AetherBridge.primary : AetherBridge.outline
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

                        // Zero-Idle: ticks ONLY while hovered and actively playing.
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

                            // Rounded album art thumbnail (only visible when expanded)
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
                                    color: AetherBridge.primary
                                    font.pixelSize: 10
                                }

                                Image {
                                    id: artImg
                                    anchors.fill: parent
                                    asynchronous: true
                                    cache: false
                                    fillMode: Image.PreserveAspectCrop
                                    source: (mprisHover.hovered && barWindow.activePlayer && barWindow.activePlayer.trackArtUrl)
                                        ? String(barWindow.activePlayer.trackArtUrl)
                                        : ""
                                }
                            }

                            Text {
                                text: "\uf048"
                                color: AetherBridge.primary
                                font.pixelSize: 11
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: { if (barWindow.activePlayer) barWindow.activePlayer.previous() }
                                }
                            }

                            ColumnLayout {
                                spacing: 0
                                Layout.maximumWidth: mprisHover.hovered ? 210 : 155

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
                                color: AetherBridge.primary
                                font.pixelSize: 11
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: { if (barWindow.activePlayer) barWindow.activePlayer.next() }
                                }
                            }
                        }

                        // Hybrid primary -> secondary progress bar along the bottom edge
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

            Item { Layout.fillWidth: true }

            // ISLAND 3 (Right): Telemetry + Battery + Serial + Settings + Control + Power
            Rectangle {
                id: rightIsland
                Layout.fillHeight: true
                implicitWidth: rightRow.implicitWidth + (barWindow.isFullGlass ? 10 : 18)
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: "transparent"

                Rectangle {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    radius: barWindow.islandRadius
                    opacity: barWindow.barBorderOpacity
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: AetherBridge.primary }
                        GradientStop { position: 1.0; color: AetherBridge.secondary }
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: barWindow.islandRadius
                        opacity: 0.50
                        gradient: Gradient {
                            orientation: Gradient.Vertical
                            GradientStop { position: 0.0; color: AetherBridge.primary }
                            GradientStop { position: 1.0; color: AetherBridge.secondary }
                        }
                    }
                }

                Rectangle {
                    visible: !barWindow.isFullGlass
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: Math.max(0, barWindow.islandRadius - 1)
                    color: AetherBridge.glassBarBg
                }

                Rectangle {
                    visible: !barWindow.isFullGlass
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    anchors.topMargin: 1
                    height: 1
                    color: barWindow.barCrystalHighlight
                }

                RowLayout {
                    id: rightRow
                    anchors.centerIn: parent
                    spacing: 8

                    Rectangle {
                        implicitWidth: hwRow.implicitWidth + 24
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        RowLayout {
                            id: hwRow
                            anchors.centerIn: parent
                            spacing: 12

                            AetherIconLabel {
                                icon: "\uf2db"
                                text: AetherBridge.cpuPercent + "%"
                                    + (AetherBridge.cpuTempC >= 0 ? " " + AetherBridge.cpuTempC + "°" : "")
                                iconColor: AetherBridge.cpuTempC >= 88
                                    ? AetherBridge.dangerColor
                                    : (AetherBridge.cpuTempC >= 75 ? AetherBridge.warningColor : AetherBridge.primary)
                                textColor: AetherBridge.cpuTempC >= 88
                                    ? AetherBridge.dangerColor
                                    : (AetherBridge.cpuTempC >= 75 ? AetherBridge.warningColor : AetherBridge.onSurface)
                                iconSize: 12
                                fontSize: 11
                                bold: AetherBridge.cpuTempC >= 75
                            }

                            AetherIconLabel {
                                icon: "\uf538"
                                text: AetherBridge.ramPercent + "%"
                                iconColor: AetherBridge.ramPercent >= 85 ? AetherBridge.warningColor : AetherBridge.secondary
                                textColor: AetherBridge.ramPercent >= 85 ? AetherBridge.warningColor : AetherBridge.onSurface
                                iconSize: 12
                                fontSize: 11
                            }

                            AetherIconLabel {
                                visible: AetherBridge.gpuTempC >= 0
                                icon: "\uf2c9"
                                text: AetherBridge.gpuTempC + "°"
                                iconColor: AetherBridge.gpuTempC >= 85
                                    ? AetherBridge.dangerColor
                                    : (AetherBridge.gpuTempC >= 75 ? AetherBridge.warningColor : AetherBridge.primary)
                                textColor: AetherBridge.gpuTempC >= 85
                                    ? AetherBridge.dangerColor
                                    : (AetherBridge.gpuTempC >= 75 ? AetherBridge.warningColor : AetherBridge.primary)
                                iconSize: 12
                                fontSize: 11
                                bold: true
                            }

                            AetherIconLabel {
                                visible: AetherBridge.diskPercent >= 0
                                icon: "\uf0a0"
                                text: AetherBridge.diskPercent + "%"
                                iconColor: AetherBridge.diskPercent >= 90 ? AetherBridge.dangerColor : AetherBridge.primary
                                textColor: AetherBridge.diskPercent >= 90 ? AetherBridge.dangerColor : AetherBridge.onSurface
                                iconSize: 12
                                fontSize: 11
                            }
                        }
                    }

                    Rectangle {
                        visible: barWindow.hasBattery
                        implicitWidth: batteryLabel.implicitWidth + 22
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        AetherIconLabel {
                            id: batteryLabel
                            anchors.centerIn: parent
                            icon: barWindow.batteryCharging ? "\uf0e7" : "\uf240"
                            text: barWindow.batteryPercent + "%"
                            iconColor: barWindow.batteryCharging
                                ? AetherBridge.primary
                                : (barWindow.batteryPercent <= 10
                                    ? AetherBridge.dangerColor
                                    : (barWindow.batteryPercent <= 20 ? AetherBridge.warningColor : AetherBridge.primary))
                            textColor: barWindow.batteryCharging
                                ? AetherBridge.primary
                                : (barWindow.batteryPercent <= 10
                                    ? AetherBridge.dangerColor
                                    : (barWindow.batteryPercent <= 20 ? AetherBridge.warningColor : AetherBridge.onSurface))
                            iconSize: 12
                            fontSize: 11
                            bold: true
                        }
                    }

                    Rectangle {
                        visible: AetherBridge.serialPorts.length > 0
                        implicitWidth: serialLabel.implicitWidth + 20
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
                            iconColor: AetherBridge.primary
                            textColor: AetherBridge.primary
                            iconSize: 11
                            fontSize: 11
                            bold: true
                        }
                    }

                    Rectangle {
                        implicitWidth: 28
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.settingsHubVisible ? AetherBridge.primary : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        Text {
                            anchors.centerIn: parent
                            text: "\uf013"
                            color: AetherBridge.settingsHubVisible ? AetherBridge.surfaceColor : AetherBridge.onSurface
                            font.pixelSize: 12
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { barWindow.closeAllPopovers(); AetherBridge.requestToggleSettingsHub() }
                        }
                    }

                    // Discrete unread notification bell badge (hidden when 0 unread).
                    Rectangle {
                        visible: AetherBridge.unreadNotifications > 0
                        implicitWidth: notifBellLabel.implicitWidth + 16
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: AetherBridge.primarySubtle
                        border.width: 1
                        border.color: AetherBridge.primary

                        AetherIconLabel {
                            id: notifBellLabel
                            anchors.centerIn: parent
                            icon: "\uf0f3"
                            text: String(AetherBridge.unreadNotifications)
                            iconColor: AetherBridge.primary
                            textColor: AetherBridge.primary
                            iconSize: 11
                            fontSize: 11
                            bold: true
                            gap: 5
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

                    Rectangle {
                        implicitWidth: controlLabel.implicitWidth + 20
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: barWindow.activePopover === "control" ? AetherBridge.primary : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: barWindow.activePopover === "control" ? AetherBridge.primary : AetherBridge.outline

                        AetherIconLabel {
                            id: controlLabel
                            anchors.centerIn: parent
                            icon: "\uf1de"
                            text: AetherBridge.ecoMode ? "Eco" : ""
                            iconColor: barWindow.activePopover === "control" ? AetherBridge.surfaceColor : AetherBridge.onSurface
                            textColor: barWindow.activePopover === "control" ? AetherBridge.surfaceColor : AetherBridge.onSurface
                            iconSize: 12
                            fontSize: 11
                            bold: true
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: barWindow.togglePopover("control")
                        }
                    }

                    Rectangle {
                        implicitWidth: 28
                        implicitHeight: 26
                        radius: Math.max(6, barWindow.islandRadius - 5)
                        color: barWindow.activePopover === "power" ? AetherBridge.dangerColor : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: barWindow.activePopover === "power" ? AetherBridge.dangerColor : AetherBridge.outline

                        Text {
                            anchors.centerIn: parent
                            text: "\uf011"
                            color: barWindow.activePopover === "power" ? "#ffffff" : AetherBridge.onSurface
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

        // =========================================================================
        // VERTICAL MODE (Left / Right Rail): FullGlass | FloatingIslands | MinimalPill
        // =========================================================================
        Rectangle {
            id: verticalRailBg
            visible: barWindow.isVertical && barWindow.isFullGlass
            anchors.fill: parent
            color: AetherBridge.glassBarBg

            Rectangle {
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.right: AetherBridge.barPosition === "left" ? parent.right : undefined
                anchors.left: AetherBridge.barPosition === "right" ? parent.left : undefined
                width: 1
                color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.45)
            }
        }

        Rectangle {
            id: verticalMinimalPill
            visible: barWindow.isVertical && barWindow.isMinimalPill
            anchors.centerIn: parent
            width: 42
            implicitHeight: Math.min(parent.height - 24, vMinimalCol.implicitHeight + 24)
            radius: 21
            color: AetherBridge.glassBarBg
            border.width: 1
            border.color: AetherBridge.outlineHover

            ColumnLayout {
                id: vMinimalCol
                anchors.centerIn: parent
                spacing: 10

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

                Rectangle { Layout.alignment: Qt.AlignHCenter; implicitWidth: 22; implicitHeight: 1; color: AetherBridge.outline }

                Repeater {
                    model: barWindow.workspaceRange
                    Rectangle {
                        id: vMinWs
                        required property int modelData
                        readonly property bool isActive: vMinWs.modelData === AetherBridge.activeWorkspace
                        readonly property bool isOccupied: AetherBridge.isWorkspaceOccupied(vMinWs.modelData)
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 24
                        implicitHeight: vMinWs.isActive ? 26 : 18
                        radius: 9
                        color: vMinWs.isActive
                            ? AetherBridge.primary
                            : (vMinWs.isOccupied ? AetherBridge.primarySubtle : "transparent")
                        Text {
                            anchors.centerIn: parent
                            text: String(vMinWs.modelData)
                            color: vMinWs.isActive ? AetherBridge.surfaceColor : AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: vMinWs.isActive
                        }
                        MouseArea {
                            anchors.fill: parent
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

                Rectangle { Layout.alignment: Qt.AlignHCenter; implicitWidth: 22; implicitHeight: 1; color: AetherBridge.outline }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    horizontalAlignment: Text.AlignHCenter
                    text: Qt.formatDateTime(minuteClock.date, "HH\nmm")
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.bold: true
                    font.features: ({ "tnum": 1 })
                }

                Rectangle { Layout.alignment: Qt.AlignHCenter; implicitWidth: 22; implicitHeight: 1; color: AetherBridge.outline }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: "\uf013"
                    color: AetherBridge.settingsHubVisible ? AetherBridge.primary : AetherBridge.onSurface
                    font.pixelSize: 13
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: { barWindow.closeAllPopovers(); AetherBridge.requestToggleSettingsHub() }
                    }
                }

                ScreenshotPill {
                    Layout.alignment: Qt.AlignHCenter
                    vertical: true
                    compact: true
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: "\uf1de"
                    color: barWindow.activePopover === "control" ? AetherBridge.primary : AetherBridge.onSurface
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

        ColumnLayout {
            id: verticalBarCol
            visible: barWindow.isVertical && !barWindow.isMinimalPill
            anchors.fill: parent
            anchors.topMargin: barWindow.isFullGlass ? 10 : barWindow.barGap
            anchors.bottomMargin: barWindow.isFullGlass ? 10 : barWindow.barGap
            anchors.leftMargin: barWindow.isFullGlass ? 4 : Math.round(barWindow.barGap / 2)
            anchors.rightMargin: barWindow.isFullGlass ? 4 : Math.round(barWindow.barGap / 2)
            spacing: 10

            // Top vertical island: Logo + Theme + Wallpaper + Workspaces
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: vTopCol.implicitHeight + 16
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: barWindow.isFullGlass ? "transparent" : AetherBridge.glassBarBg
                border.width: barWindow.isFullGlass ? 0 : 1
                border.color: AetherBridge.outline

                ColumnLayout {
                    id: vTopCol
                    anchors.centerIn: parent
                    spacing: 8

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
                            color: barWindow.activePopover === "theme" ? AetherBridge.primary : AetherBridge.onSurface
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
                            color: barWindow.activePopover === "wallpaper" ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: barWindow.togglePopover("wallpaper")
                        }
                    }

                    Rectangle { Layout.alignment: Qt.AlignHCenter; implicitWidth: 24; implicitHeight: 1; color: AetherBridge.outline }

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
                                implicitWidth: 26
                                implicitHeight: vWsPill.isActive ? 28 : 20
                                radius: 9
                                color: vWsPill.isActive
                                    ? AetherBridge.primary
                                    : (vWsPill.isOccupied ? AetherBridge.primarySubtle : "transparent")
                                border.width: vWsPill.isOccupied && !vWsPill.isActive ? 1 : 0
                                border.color: AetherBridge.outline
                                Behavior on implicitHeight { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
                                Text {
                                    anchors.centerIn: parent
                                    text: String(vWsPill.modelData)
                                    color: vWsPill.isActive ? AetherBridge.surfaceColor : AetherBridge.onSurface
                                    font.pixelSize: 10
                                    font.bold: vWsPill.isActive || vWsPill.isOccupied
                                }
                                MouseArea {
                                    anchors.fill: parent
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
                }
            }

            Item { Layout.fillHeight: true }

            // Center vertical island: Stacked Clock + Media indicator
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: vMidCol.implicitHeight + 16
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: barWindow.isFullGlass ? "transparent" : AetherBridge.glassBarBg
                border.width: barWindow.isFullGlass ? 0 : 1
                border.color: AetherBridge.outline

                ColumnLayout {
                    id: vMidCol
                    anchors.centerIn: parent
                    spacing: 4

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        horizontalAlignment: Text.AlignHCenter
                        text: Qt.formatDateTime(minuteClock.date, "HH\nmm")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }

                    Text {
                        visible: barWindow.activePlayer !== null
                        Layout.alignment: Qt.AlignHCenter
                        text: barWindow.activePlayer && barWindow.activePlayer.isPlaying ? "\uf04c" : "\uf04b"
                        color: AetherBridge.primary
                        font.pixelSize: 11
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { if (barWindow.activePlayer) barWindow.activePlayer.togglePlaying() }
                        }
                    }
                }
            }

            Item { Layout.fillHeight: true }

            // Bottom vertical island: Compact Telemetry + Settings + Control + Power
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: vBotCol.implicitHeight + 16
                radius: barWindow.isFullGlass ? 0 : barWindow.islandRadius
                color: barWindow.isFullGlass ? "transparent" : AetherBridge.glassBarBg
                border.width: barWindow.isFullGlass ? 0 : 1
                border.color: AetherBridge.outline

                ColumnLayout {
                    id: vBotCol
                    anchors.centerIn: parent
                    spacing: 7

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: AetherBridge.cpuPercent + "%"
                        color: AetherBridge.cpuTempC >= 80 ? AetherBridge.warningColor : AetherBridge.primary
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
                        visible: barWindow.hasBattery
                        Layout.alignment: Qt.AlignHCenter
                        text: barWindow.batteryPercent + "%"
                        color: barWindow.batteryCharging ? AetherBridge.primary : AetherBridge.onSurface
                        font.pixelSize: 9
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }

                    Rectangle { Layout.alignment: Qt.AlignHCenter; implicitWidth: 24; implicitHeight: 1; color: AetherBridge.outline }

                    Rectangle {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 30
                        implicitHeight: 28
                        radius: 8
                        color: AetherBridge.settingsHubVisible ? AetherBridge.primary : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline
                        Text {
                            anchors.centerIn: parent
                            text: "\uf013"
                            color: AetherBridge.settingsHubVisible ? AetherBridge.surfaceColor : AetherBridge.onSurface
                            font.pixelSize: 12
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { barWindow.closeAllPopovers(); AetherBridge.requestToggleSettingsHub() }
                        }
                    }

                    Rectangle {
                        visible: AetherBridge.unreadNotifications > 0
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 30
                        implicitHeight: 28
                        radius: 8
                        color: AetherBridge.primarySubtle
                        border.width: 1
                        border.color: AetherBridge.primary
                        Text {
                            anchors.centerIn: parent
                            text: "\uf0f3"
                            color: AetherBridge.primary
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

                    Rectangle {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 30
                        implicitHeight: 28
                        radius: 8
                        color: barWindow.activePopover === "control" ? AetherBridge.primary : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline
                        Text {
                            anchors.centerIn: parent
                            text: "\uf1de"
                            color: barWindow.activePopover === "control" ? AetherBridge.surfaceColor : AetherBridge.onSurface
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
                        border.color: AetherBridge.outline
                        Text {
                            anchors.centerIn: parent
                            text: "\uf011"
                            color: barWindow.activePopover === "power" ? "#ffffff" : AetherBridge.onSurface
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

    // Lazy Edge-Aware Popovers (0 MB when closed).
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
}
