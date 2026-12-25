pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Wayland
import "../bridge"

PanelWindow {
    id: notificationWindow

    property var trackedNotifs: ({})

    function notifLookupKey(appName, summary) {
        return String(appName || "").trim().toLowerCase() + "\u001f" + String(summary || "").trim()
    }

    function nativeActionsFor(item) {
        if (!item) return []
        const key = notificationWindow.notifLookupKey(item.app_name, item.summary)
        const obj = notificationWindow.trackedNotifs[key]
        if (!obj || !obj.actions) return []
        const out = []
        const len = Math.min(3, obj.actions.length)
        for (let i = 0; i < len; i++) {
            const a = obj.actions[i]
            if (a && a.text) out.push(a)
        }
        return out
    }

    function releaseTrackedFor(item) {
        if (!item) return
        const key = notificationWindow.notifLookupKey(item.app_name, item.summary)
        const next = Object.assign({}, notificationWindow.trackedNotifs)
        if (next[key]) {
            try { next[key].tracked = false } catch (_err) {}
            delete next[key]
            notificationWindow.trackedNotifs = next
        }
    }

    function urgencyToken(level) {
        if (level === NotificationUrgency.Low) {
            return "low"
        }
        if (level === NotificationUrgency.Critical) {
            return "critical"
        }
        return "normal"
    }

    visible: (!AetherBridge.doNotDisturb && AetherBridge.activeToasts.length > 0) || AetherBridge.failedAuthAttempts > 0
    implicitWidth: 364
    implicitHeight: Math.min(500, Math.max(1, toastColumn.implicitHeight + 56))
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

    NotificationServer {
        id: notifServer
        bodySupported: true
        actionsSupported: true
        persistenceSupported: true
        keepOnReload: false
        onNotification: function (notif) {
            AetherBridge.requestRecordNotification(
                notif.appName,
                notif.summary,
                notif.body,
                notificationWindow.urgencyToken(notif.urgency)
            )
            if (notif.actions && notif.actions.length > 0 && !AetherBridge.doNotDisturb) {
                notif.tracked = true
                const key = notificationWindow.notifLookupKey(notif.appName, notif.summary)
                const next = Object.assign({}, notificationWindow.trackedNotifs)
                next[key] = notif
                const keys = Object.keys(next)
                if (keys.length > 6) {
                    const oldest = keys[0]
                    try { next[oldest].tracked = false } catch (_err) {}
                    delete next[oldest]
                }
                notificationWindow.trackedNotifs = next
            } else {
                notif.tracked = false
            }
        }
    }

    Timer {
        interval: 5000
        repeat: true
        running: !AetherBridge.doNotDisturb && AetherBridge.activeToasts.length > 0
        onTriggered: {
            const list = AetherBridge.activeToasts
            if (list.length > 0) {
                const doomed = list[list.length - 1]
                notificationWindow.releaseTrackedFor(doomed)
                AetherBridge.dismissActiveToast(doomed.id)
            }
        }
    }

    ColumnLayout {
        id: toastColumn
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: AetherBridge.barPosition === "top" ? 56 : 16
        anchors.rightMargin: AetherBridge.barPosition === "right" ? 64 : 14
        spacing: 10

        AetherGlassCard {
            visible: AetherBridge.failedAuthAttempts > 0
            Layout.fillWidth: true
            implicitHeight: authAlertRow.implicitHeight + 24
            cardRadius: Math.max(12, Math.min(18, AetherBridge.geometryRounding))
            popoverSurface: true
            customBorderColor: AetherBridge.dangerColor
            padding: 12

            RowLayout {
                id: authAlertRow
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 10

                Rectangle {
                    implicitWidth: 3
                    Layout.fillHeight: true
                    Layout.minimumHeight: 22
                    radius: 2
                    color: AetherBridge.dangerColor
                }

                Text {
                    text: "\uf071"
                    color: AetherBridge.dangerColor
                    font.pixelSize: 13
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherBridge.uiLanguage === "en"
                        ? (AetherBridge.failedAuthAttempts + " failed unlock attempt(s)")
                        : (AetherBridge.failedAuthAttempts + " intento(s) fallido(s) de desbloqueo")
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    wrapMode: Text.WordWrap
                }

                Rectangle {
                    implicitWidth: 24
                    implicitHeight: 24
                    radius: 12
                    color: dismissAuthMa.containsMouse
                        ? Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.22)
                        : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: "\uf00d"
                        color: dismissAuthMa.containsMouse ? AetherBridge.dangerColor : AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: dismissAuthMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.requestDismissFailedAuthTelemetry()
                    }
                }
            }
        }

        Repeater {
            model: AetherBridge.activeToasts

            AetherGlassCard {
                id: toastCard
                required property var modelData
                readonly property string urgencyStr: String(toastCard.modelData.urgency || "normal")
                readonly property bool isCritical: toastCard.urgencyStr === "critical"
                readonly property bool isLow: toastCard.urgencyStr === "low"
                readonly property color urgencyTint: toastCard.isCritical
                    ? AetherBridge.dangerColor
                    : (toastCard.isLow ? AetherBridge.onSurfaceMuted : AetherBridge.primary)

                Layout.fillWidth: true
                implicitHeight: toastOuter.implicitHeight + 24
                cardRadius: Math.max(12, Math.min(18, AetherBridge.geometryRounding))
                popoverSurface: true
                active: toastCard.isCritical
                customBorderColor: toastCard.isCritical ? AetherBridge.dangerColor : "transparent"
                padding: 12

                RowLayout {
                    id: toastOuter
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 10

                    Rectangle {
                        implicitWidth: 3
                        Layout.fillHeight: true
                        Layout.minimumHeight: 28
                        radius: 2
                        color: toastCard.urgencyTint
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 3

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            Rectangle {
                                implicitWidth: appPillText.implicitWidth + 10
                                implicitHeight: 17
                                radius: 8
                                color: Qt.rgba(toastCard.urgencyTint.r, toastCard.urgencyTint.g, toastCard.urgencyTint.b, 0.16)

                                Text {
                                    id: appPillText
                                    anchors.centerIn: parent
                                    text: String(toastCard.modelData.app_name || "System")
                                    color: toastCard.urgencyTint
                                    font.pixelSize: 10
                                    font.weight: Font.Bold
                                }
                            }

                            Item { Layout.fillWidth: true }

                            AetherButton {
                                icon: "\uf00d"
                                variant: "ghost"
                                implicitHeight: 22
                                horizontalPadding: 6
                                onClicked: {
                                    notificationWindow.releaseTrackedFor(toastCard.modelData)
                                    AetherBridge.dismissActiveToast(toastCard.modelData.id)
                                }
                            }
                        }

                        Text {
                            visible: String(toastCard.modelData.summary || "").length > 0
                            text: String(toastCard.modelData.summary || "")
                            color: AetherBridge.onSurface
                            font.weight: Font.DemiBold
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

                        RowLayout {
                            readonly property var toastActions: notificationWindow.nativeActionsFor(toastCard.modelData)
                            visible: toastActions.length > 0
                            Layout.fillWidth: true
                            Layout.topMargin: 4
                            spacing: 6

                            Repeater {
                                model: parent ? parent.toastActions : []

                                AetherButton {
                                    id: actionBtn
                                    required property var modelData
                                    text: String(actionBtn.modelData.text || "")
                                    implicitHeight: 24
                                    fontSize: 10
                                    horizontalPadding: 9
                                    active: true
                                    onClicked: {
                                        try { actionBtn.modelData.invoke() } catch (_err) {}
                                        notificationWindow.releaseTrackedFor(toastCard.modelData)
                                        AetherBridge.dismissActiveToast(toastCard.modelData.id)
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
