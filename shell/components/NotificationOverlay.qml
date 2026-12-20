pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Wayland
import "../bridge"

// Reactive Freedesktop notification bridge & toast overlay (0 FPS and invisible when empty).
// Forwards every incoming Desktop Notification into aetherd's bounded NotificationHistory
// (even under Do Not Disturb) and renders transient glass toasts only in Normal mode.
PanelWindow {
    id: notificationWindow

    function urgencyToken(level) {
        if (level === NotificationUrgency.Low) {
            return "low"
        }
        if (level === NotificationUrgency.Critical) {
            return "critical"
        }
        return "normal"
    }

    visible: !AetherBridge.doNotDisturb && AetherBridge.activeToasts.length > 0
    implicitWidth: 356
    implicitHeight: Math.min(480, Math.max(1, toastColumn.implicitHeight + 56))
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "aether:notifications"
    BackgroundEffect.blurRegion: Region {
        item: toastColumn
        radius: AetherBridge.geometryRounding
    }
    color: "transparent"

    anchors {
        top: true
        right: true
    }

    // Native Desktop Notifications Specification listener forwarding into aetherd history.
    NotificationServer {
        id: notifServer
        bodySupported: true
        persistenceSupported: true
        keepOnReload: false
        onNotification: function (notif) {
            AetherBridge.requestRecordNotification(
                notif.appName,
                notif.summary,
                notif.body,
                notificationWindow.urgencyToken(notif.urgency)
            )
            notif.tracked = false
        }
    }

    // Auto-dismiss oldest transient toast after 5s; runs ONLY while toasts are visible (0 FPS idle).
    Timer {
        interval: 5000
        repeat: true
        running: !AetherBridge.doNotDisturb && AetherBridge.activeToasts.length > 0
        onTriggered: {
            const list = AetherBridge.activeToasts
            if (list.length > 0) {
                AetherBridge.dismissActiveToast(list[list.length - 1].id)
            }
        }
    }

    ColumnLayout {
        id: toastColumn
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: AetherBridge.barPosition === "top" ? 56 : 16
        anchors.rightMargin: AetherBridge.barPosition === "right" ? 64 : 14
        spacing: 8

        Repeater {
            model: AetherBridge.activeToasts

            AetherGlassCard {
                id: toastCard
                required property var modelData
                readonly property bool isCritical: String(toastCard.modelData.urgency || "") === "critical"

                Layout.fillWidth: true
                implicitHeight: toastInner.implicitHeight + 22
                cardRadius: Math.max(10, AetherBridge.geometryRounding - 2)
                popoverSurface: true
                active: toastCard.isCritical
                padding: 11

                ColumnLayout {
                    id: toastInner
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 3

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Rectangle {
                            implicitWidth: 6
                            implicitHeight: 6
                            radius: 3
                            color: toastCard.isCritical ? AetherBridge.dangerColor : AetherBridge.primary
                        }

                        Text {
                            text: String(toastCard.modelData.app_name || "System")
                            color: toastCard.isCritical ? AetherBridge.dangerColor : AetherBridge.primary
                            font.pixelSize: 10
                            font.bold: true
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }

                        AetherButton {
                            icon: "\uf00d"
                            variant: "ghost"
                            implicitHeight: 20
                            horizontalPadding: 5
                            onClicked: AetherBridge.dismissActiveToast(toastCard.modelData.id)
                        }
                    }

                    Text {
                        visible: String(toastCard.modelData.summary || "").length > 0
                        text: String(toastCard.modelData.summary || "")
                        color: AetherBridge.onSurface
                        font.bold: true
                        font.pixelSize: 12
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    Text {
                        visible: String(toastCard.modelData.body || "").length > 0
                        text: String(toastCard.modelData.body || "")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                        maximumLineCount: 3
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                }
            }
        }
    }
}
