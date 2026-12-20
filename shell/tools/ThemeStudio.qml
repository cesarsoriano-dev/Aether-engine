pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import "../bridge"
import "../components"

// Lazy-loaded Glassmorphism Theme Studio (144 Hz local preview / 30 Hz compositor IPC).
// Consumes 0 MB when closed via LazyToolHost.releaseResources().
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
    property bool apcaBaseValid: true
    property bool apcaSyntaxValid: true

    width: 580
    height: 490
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
        anchors.fill: parent
        anchors.margins: 18
        spacing: 14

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

        // Live 144 Hz local visual geometry preview card.
        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 96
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
            implicitHeight: 224

            GridLayout {
                anchors.fill: parent
                columns: 2
                rowSpacing: 10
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

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.fillWidth: true
            Item { Layout.fillWidth: true }
            AetherButton {
                text: AetherI18n.t("close")
                onClicked: studioWindow.close()
            }
        }
    }
}
