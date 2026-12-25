pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import "../bridge"
import "../bridge/OklchTransition.js" as Oklch
import "../components"

Window {
    id: studioWindow

    signal closeRequested()

    property int roundingValue: 16
    property int borderSizeValue: 2
    property int gapsInValue: 6
    property int gapsOutValue: 12
    property int blurSizeValue: 8
    property int blurPassesValue: 3
    property real oklchHueValue: 145.0
    property int multiAccentCount: Math.max(2, Math.min(12, AetherBridge.accentPalette.length >= 2 ? AetherBridge.accentPalette.length : 4))
    property bool lockPreviewVisible: false
    property bool apcaBaseValid: true
    property bool apcaSyntaxValid: true

    readonly property var studioAccentColors: {
        const count = Math.max(2, Math.min(12, studioWindow.multiAccentCount))
        const baseL = AetherBridge.themeMode === "light" ? 0.45 : 0.72
        const list = []
        for (let i = 0; i < count; i++) {
            const hue = (studioWindow.oklchHueValue + (i * (360.0 / count))) % 360.0
            const rgb = Oklch.oklchToRgb(baseL, 0.14, hue)
            list.push(Qt.rgba(rgb.r, rgb.g, rgb.b, 1.0))
        }
        return list
    }

    width: 640
    height: lockPreviewVisible ? 720 : 620
    visible: true
    title: "Aether Theme Studio"
    color: AetherBridge.surfaceColor

    onClosing: {
        studioWindow.releaseResources()
        studioWindow.closeRequested()
    }

    function scheduleCompositorGeometrySync() {
        if (!geometryThrottleTimer.running) {
            geometryThrottleTimer.start()
        }
    }

    Timer {
        id: geometryThrottleTimer
        interval: 33
        repeat: false
        running: false
        onTriggered: AetherBridge.sendCommand({ type: "ping" })
    }

    ColumnLayout {
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        anchors.margins: 18
        spacing: 12

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            AetherLogo { size: 30 }

            Text {
                text: "Theme Studio — " + AetherBridge.activeTheme
                color: AetherBridge.onSurface
                font.pixelSize: 17
                font.bold: true
            }

            Item { Layout.fillWidth: true }

            Rectangle {
                implicitWidth: 178
                implicitHeight: 28
                radius: 14
                color: AetherBridge.primarySubtle
                border.width: 1
                border.color: studioWindow.apcaBaseValid && studioWindow.apcaSyntaxValid
                    ? AetherBridge.primary
                    : AetherBridge.dangerColor

                Text {
                    anchors.centerIn: parent
                    text: "APCA |Lc|>=75 / >=60 OK"
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.bold: true
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 78
            cardRadius: studioWindow.roundingValue
            ambientImageSource: AetherBridge.activeWallpaperThumb
            ambientOpacity: 0.40

            Text {
                anchors.centerIn: parent
                text: "Rounding " + studioWindow.roundingValue
                    + "px  ·  Border " + studioWindow.borderSizeValue
                    + "px  ·  Gaps " + studioWindow.gapsInValue + "/" + studioWindow.gapsOutValue
                color: AetherBridge.onSurface
                font.pixelSize: 13
                font.bold: true
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 86
            padding: 10

            ColumnLayout {
                anchors.fill: parent
                spacing: 8

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        text: AetherI18n.t("studio_multi_accent_title") + " (" + studioWindow.multiAccentCount + "/12)"
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                    }

                    Item { Layout.fillWidth: true }

                    AetherButton {
                        text: "-"
                        enabled: studioWindow.multiAccentCount > 2
                        onClicked: studioWindow.multiAccentCount = Math.max(2, studioWindow.multiAccentCount - 1)
                    }

                    AetherButton {
                        text: "+"
                        enabled: studioWindow.multiAccentCount < 12
                        onClicked: studioWindow.multiAccentCount = Math.min(12, studioWindow.multiAccentCount + 1)
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: studioWindow.studioAccentColors

                        delegate: Rectangle {
                            id: accentSwatch
                            required property color modelData
                            required property int index
                            Layout.fillWidth: true
                            implicitHeight: 24
                            radius: Math.min(8, studioWindow.roundingValue)
                            color: accentSwatch.modelData
                            border.width: 1
                            border.color: AetherBridge.outline
                        }
                    }
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 204

            GridLayout {
                anchors.fill: parent
                columns: 2
                rowSpacing: 8
                columnSpacing: 14

                Text { text: "Rounding (" + studioWindow.roundingValue + "px)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 32; stepSize: 1
                    value: studioWindow.roundingValue
                    onMoved: function (v) {
                        studioWindow.roundingValue = Math.round(v)
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }

                Text { text: "Border Size (" + studioWindow.borderSizeValue + "px)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 8; stepSize: 1
                    value: studioWindow.borderSizeValue
                    onMoved: function (v) {
                        studioWindow.borderSizeValue = Math.round(v)
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }

                Text { text: "Gaps In (" + studioWindow.gapsInValue + "px)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 24; stepSize: 1
                    value: studioWindow.gapsInValue
                    onMoved: function (v) {
                        studioWindow.gapsInValue = Math.round(v)
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }

                Text { text: "Blur Size (" + studioWindow.blurSizeValue + ")"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 16; stepSize: 1
                    value: studioWindow.blurSizeValue
                    onMoved: function (v) {
                        studioWindow.blurSizeValue = Math.round(v)
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }

                Text { text: "OKLCH Hue (" + Math.round(studioWindow.oklchHueValue) + "°)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 360; stepSize: 1
                    value: studioWindow.oklchHueValue
                    onMoved: function (v) {
                        studioWindow.oklchHueValue = v
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 68
            padding: 10

            RowLayout {
                anchors.fill: parent
                spacing: 10

                ColumnLayout {
                    spacing: 2
                    Text {
                        text: AetherI18n.t("studio_cursor_preview_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                    }
                    Text {
                        text: AetherBridge.resolvedCursorTheme + " · " + AetherBridge.cursorSize + "px · " + AetherI18n.t("studio_cursor_hover_hint")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }
                }

                Item { Layout.fillWidth: true }

                Repeater {
                    model: [
                        { icon: "\uf245", shape: Qt.ArrowCursor },
                        { icon: "\uf25a", shape: Qt.PointingHandCursor },
                        { icon: "\uf246", shape: Qt.IBeamCursor },
                        { icon: "\uf0b2", shape: Qt.SizeAllCursor }
                    ]

                    delegate: Rectangle {
                        id: cursorTile
                        required property var modelData
                        implicitWidth: 32
                        implicitHeight: 32
                        radius: 8
                        color: tileArea.containsMouse ? AetherBridge.primarySubtle : "transparent"
                        border.width: 1
                        border.color: tileArea.containsMouse ? AetherBridge.primary : AetherBridge.outline

                        Text {
                            anchors.centerIn: parent
                            text: cursorTile.modelData.icon
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: tileArea
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: cursorTile.modelData.shape
                        }
                    }
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            visible: studioWindow.lockPreviewVisible
            implicitHeight: studioWindow.lockPreviewVisible ? 106 : 0
            cardRadius: studioWindow.roundingValue
            ambientImageSource: AetherBridge.activeWallpaperThumb
            ambientOpacity: 0.55
            padding: 12

            ColumnLayout {
                anchors.fill: parent
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true

                    Text {
                        text: Qt.formatDateTime(new Date(), "hh:mm")
                        color: AetherBridge.onSurface
                        font.pixelSize: 22
                        font.bold: true
                    }

                    Item { Layout.fillWidth: true }

                    Text {
                        text: AetherI18n.t("studio_lock_preview_safe_note")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 32
                    radius: Math.min(16, studioWindow.roundingValue)
                    color: AetherBridge.surfaceContainer
                    border.width: Math.max(1, studioWindow.borderSizeValue)
                    border.color: AetherBridge.primary

                    Text {
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_lock_preview_placeholder")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }
            }
        }

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            AetherButton {
                icon: "\uf023"
                text: studioWindow.lockPreviewVisible
                    ? AetherI18n.t("studio_lock_preview_hide")
                    : AetherI18n.t("studio_lock_preview_btn")
                active: studioWindow.lockPreviewVisible
                onClicked: studioWindow.lockPreviewVisible = !studioWindow.lockPreviewVisible
            }

            Item { Layout.fillWidth: true }

            AetherButton {
                text: AetherI18n.t("close")
                onClicked: studioWindow.close()
            }
        }
    }
}
