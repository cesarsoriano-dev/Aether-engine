pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import "bridge"
import "components"

PanelWindow {
    id: osdWindow

    readonly property int revisionToken: AetherBridge.osdRevision
    readonly property bool isMuted: AetherBridge.osdKind === "volume" && (AetherBridge.osdMuted || AetherBridge.osdValue === 0)
    readonly property string iconGlyph: {
        if (AetherBridge.osdKind === "brightness" || AetherBridge.osdKind === "external_brightness") {
            return "\uf185"
        }
        if (osdWindow.isMuted) {
            return "\uf026"
        }
        if (AetherBridge.osdValue <= 33) {
            return "\uf027"
        }
        return "\uf028"
    }
    readonly property string labelText: AetherBridge.osdKind === "external_brightness"
        ? AetherI18n.t("brightness_external")
        : (AetherBridge.osdKind === "brightness"
            ? AetherI18n.t("brightness")
            : (osdWindow.isMuted ? AetherI18n.t("audio_muted_badge") : AetherI18n.t("volume")))

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "aether:osd"
    BackgroundEffect.blurRegion: Region {
        item: osdPill
        radius: 22
    }
    exclusionMode: ExclusionMode.Ignore
    implicitWidth: 296
    implicitHeight: 102
    color: "transparent"

    anchors {
        bottom: true
    }

    onRevisionTokenChanged: {
        hideTimer.restart()
        if (AetherBridge.osdKind === "volume") {
            AetherBridge.requestPlaySound("volume_tick")
        }
    }

    Component.onDestruction: {
        osdWindow.releaseGpuResources()
    }

    function releaseGpuResources() {
        const win = osdPill.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    Timer {
        id: hideTimer
        interval: 1500
        repeat: false
        running: true
        onTriggered: {
            osdWindow.releaseGpuResources()
            AetherBridge.dismissOsd()
        }
    }

    AetherGlassCard {
        id: osdPill
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 56
        cardRadius: 24
        padding: 14
        popoverSurface: true
        showGlow: true

        RowLayout {
            anchors.fill: parent
            spacing: 12

            Text {
                text: osdWindow.iconGlyph
                color: AetherBridge.primary
                font.pixelSize: 16
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                RowLayout {
                    Layout.fillWidth: true

                    Text {
                        text: osdWindow.labelText
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.bold: true
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    Text {
                        text: AetherBridge.osdValue + "%"
                        color: AetherBridge.primary
                        font.pixelSize: 11
                        font.bold: true
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 6
                    radius: 3
                    color: Qt.rgba(255, 255, 255, 0.10)
                    clip: true

                    Rectangle {
                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        width: Math.round(parent.width * (Math.max(0, Math.min(100, AetherBridge.osdValue)) / 100.0))
                        radius: 3
                        gradient: AetherSpectrumGradient {
                            alphaScale: osdWindow.isMuted ? 0.35 : 1.0
                        }

                        Behavior on width {
                            NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
                        }
                    }
                }
            }
        }
    }
}
