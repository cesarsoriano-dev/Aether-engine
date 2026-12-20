pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "../bridge"
import "../components"

// Lazy-loaded Luminous Glassmorphism Control Center (Wi-Fi, Bluetooth, Audio, Brightness, Eco).
// One-shot Process calls run ONLY while open — 0% CPU and 0 MB RAM when closed.
PopupWindow {
    id: controlPopup

    signal closeRequested()

    property var parentBar: null
    property var wifiNetworks: []
    property bool wifiScanning: false
    property var btDevices: []
    property bool bluetoothPowered: false
    property real audioVolume: 65
    property real screenBrightness: 80
    property bool entered: false

    anchor.window: parentBar
    anchor.rect.x: {
        const gap = Math.max(8, AetherBridge.geometryGapsOut)
        if (!parentBar) return gap
        if (AetherBridge.barPosition === "left") return parentBar.width + 6
        if (AetherBridge.barPosition === "right") return -implicitWidth - 6
        return Math.max(gap, parentBar.width - implicitWidth - gap)
    }
    anchor.rect.y: {
        const gap = Math.max(8, AetherBridge.geometryGapsOut)
        if (!parentBar) return 48
        if (AetherBridge.barPosition === "top") return parentBar.height + 6
        return Math.max(gap, parentBar.height - implicitHeight - gap)
    }
    implicitWidth: 394
    implicitHeight: Math.min(620, Math.max(360, mainLayout.implicitHeight + 36))
    visible: parentBar !== null
    color: "transparent"

    BackgroundEffect.blurRegion: Region {
        item: cardRoot
        radius: AetherBridge.geometryRounding
    }

    function refreshWifiScan() {
        if (wifiScanProc.running) {
            return
        }
        controlPopup.wifiScanning = true
        wifiScanProc.running = true
    }

    function formatNotifTime(tsUnix) {
        const secs = Number(tsUnix || 0)
        if (!(secs > 0)) {
            return ""
        }
        return Qt.formatDateTime(new Date(secs * 1000), "HH:mm")
    }

    Component.onCompleted: {
        controlPopup.entered = true
        AetherBridge.requestFullSnapshot()
        if (AetherBridge.unreadNotifications > 0) {
            AetherBridge.requestMarkNotificationsRead()
        }
        controlPopup.refreshWifiScan()
        btDevicesProc.running = true
        btPowerReadProc.running = true
        audioReadProc.running = true
        brightnessReadProc.running = true
    }

    function connectWifi(ssid) {
        wifiConnectProc.command = ["nmcli", "dev", "wifi", "connect", ssid]
        wifiConnectProc.running = true
    }

    function toggleBluetoothDevice(mac, currentlyConnected) {
        const action = currentlyConnected ? "disconnect" : "connect"
        btActionProc.command = ["bluetoothctl", action, mac]
        btActionProc.running = true
    }

    function toggleBluetoothPower(enable) {
        btActionProc.command = ["bluetoothctl", "power", enable ? "on" : "off"]
        btActionProc.running = true
        controlPopup.bluetoothPowered = enable
    }

    Process {
        id: wifiScanProc
        running: false
        command: ["nmcli", "-t", "-f", "IN-USE,SSID,SIGNAL", "dev", "wifi", "list"]
        onExited: function (_exitCode, _exitStatus) {
            controlPopup.wifiScanning = false
        }
        stdout: StdioCollector {
            onStreamFinished: {
                const lines = text.trim().split("\n")
                const parsed = []
                for (let i = 0; i < lines.length && parsed.length < 5; i++) {
                    const parts = lines[i].split(":")
                    if (parts.length >= 3 && parts[1].length > 0) {
                        parsed.push({
                            active: parts[0] === "*",
                            ssid: parts[1],
                            signal: parts[2]
                        })
                    }
                }
                controlPopup.wifiNetworks = parsed
                controlPopup.wifiScanning = false
            }
        }
    }

    Process { id: wifiConnectProc; running: false; command: ["true"] }

    Process {
        id: btDevicesProc
        running: false
        command: ["bluetoothctl", "devices", "Paired"]
        stdout: StdioCollector {
            onStreamFinished: {
                const lines = text.trim().split("\n")
                const parsed = []
                for (let i = 0; i < lines.length && parsed.length < 5; i++) {
                    const match = lines[i].match(/^Device\s+([0-9A-Fa-f:]+)\s+(.+)$/)
                    if (match) {
                        parsed.push({
                            mac: match[1],
                            name: match[2],
                            connected: false
                        })
                    }
                }
                controlPopup.btDevices = parsed
            }
        }
    }

    Process { id: btActionProc; running: false; command: ["true"] }
    Process { id: audioProc; running: false; command: ["true"] }
    Process { id: brightnessProc; running: false; command: ["true"] }

    // One-shot live state readers run ONLY on open (Zero-Idle when closed).
    Process {
        id: audioReadProc
        running: false
        command: ["wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"]
        stdout: StdioCollector {
            onStreamFinished: {
                const m = text.match(/Volume:\s*([0-9]+(?:\.[0-9]+)?)/)
                if (m) {
                    const pct = Math.max(0, Math.min(100, Math.round(parseFloat(m[1]) * 100)))
                    controlPopup.audioVolume = pct
                }
            }
        }
    }

    Process {
        id: brightnessReadProc
        running: false
        command: ["brightnessctl", "-m"]
        stdout: StdioCollector {
            onStreamFinished: {
                const m = text.match(/,([0-9]+)%,/)
                if (m) {
                    const pct = Math.max(10, Math.min(100, parseInt(m[1], 10)))
                    controlPopup.screenBrightness = pct
                }
            }
        }
    }

    Process {
        id: btPowerReadProc
        running: false
        command: ["bluetoothctl", "show"]
        stdout: StdioCollector {
            onStreamFinished: {
                controlPopup.bluetoothPowered = /Powered:\s*yes/i.test(text)
            }
        }
    }

    AetherGlassCard {
        id: cardRoot
        anchors.fill: parent
        cardRadius: AetherBridge.geometryRounding
        popoverSurface: true
        padding: 16
        opacity: controlPopup.entered ? 1.0 : 0.0
        scale: controlPopup.entered ? 1.0 : 0.96

        Behavior on opacity {
            NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
        }
        Behavior on scale {
            NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
        }

        Flickable {
            anchors.fill: parent
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick
            contentWidth: width
            contentHeight: mainLayout.implicitHeight + 8

            ColumnLayout {
                id: mainLayout
                width: parent.width
                spacing: 12

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf1de"
                    text: AetherI18n.t("control_center")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 15
                    fontSize: 15
                    bold: true
                    gap: 8
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    icon: "\uf00d"
                    variant: "ghost"
                    implicitHeight: 28
                    horizontalPadding: 8
                    onClicked: controlPopup.closeRequested()
                }
            }

            // Eco Mode toggle.
            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf06c"
                    text: AetherI18n.t("eco_mode")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 13
                    fontSize: 12
                    gap: 8
                }

                Item { Layout.fillWidth: true }

                AetherSwitch {
                    checked: AetherBridge.ecoMode
                    onToggled: function (checked) { AetherBridge.requestSetEcoMode(checked) }
                }
            }

            // Audio & Brightness Glass Sliders with dedicated Nerd Font spacing + VolumeTick audio cue.
            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 12
                rowSpacing: 8

                AetherIconLabel {
                    icon: controlPopup.audioVolume <= 0 ? "\uf026" : "\uf028"
                    text: Math.round(controlPopup.audioVolume) + "%"
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 13
                    fontSize: 12
                    gap: 8
                }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0
                    to: 100
                    stepSize: 5
                    value: controlPopup.audioVolume
                    onMoved: function (newValue) {
                        controlPopup.audioVolume = newValue
                        const rounded = Math.round(newValue)
                        audioProc.command = ["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", rounded + "%"]
                        audioProc.running = true
                        AetherBridge.triggerOsd("volume", rounded)
                        AetherBridge.requestPlaySound("volume_tick")
                    }
                }

                AetherIconLabel {
                    icon: "\uf185"
                    text: Math.round(controlPopup.screenBrightness) + "%"
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 13
                    fontSize: 12
                    gap: 8
                }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 10
                    to: 100
                    stepSize: 5
                    value: controlPopup.screenBrightness
                    onMoved: function (newValue) {
                        controlPopup.screenBrightness = newValue
                        const rounded = Math.round(newValue)
                        brightnessProc.command = ["brightnessctl", "set", rounded + "%"]
                        brightnessProc.running = true
                        AetherBridge.triggerOsd("brightness", rounded)
                    }
                }
            }

            // Wi-Fi section with scanning/empty states and Refresh button.
            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf1eb"
                    text: AetherI18n.t("wifi_networks")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.primary
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 8
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    icon: "\uf021"
                    variant: "ghost"
                    implicitHeight: 26
                    horizontalPadding: 8
                    enabledState: !controlPopup.wifiScanning
                    onClicked: controlPopup.refreshWifiScan()
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 5

                AetherGlassCard {
                    visible: controlPopup.wifiScanning
                    Layout.fillWidth: true
                    implicitHeight: 34
                    padding: 8

                    AetherIconLabel {
                        anchors.verticalCenter: parent.verticalCenter
                        icon: "\uf110"
                        text: AetherI18n.t("wifi_scanning")
                        iconColor: AetherBridge.primary
                        textColor: AetherBridge.onSurfaceMuted
                        iconSize: 11
                        fontSize: 11
                        tabularNumbers: false
                        gap: 8
                    }
                }

                AetherGlassCard {
                    visible: !controlPopup.wifiScanning && controlPopup.wifiNetworks.length === 0
                    Layout.fillWidth: true
                    implicitHeight: 34
                    padding: 8

                    AetherIconLabel {
                        anchors.verticalCenter: parent.verticalCenter
                        icon: "\uf1eb"
                        text: AetherI18n.t("wifi_empty")
                        iconColor: AetherBridge.onSurfaceMuted
                        textColor: AetherBridge.onSurfaceMuted
                        iconSize: 11
                        fontSize: 11
                        tabularNumbers: false
                        gap: 8
                    }
                }

                Repeater {
                    model: controlPopup.wifiScanning ? [] : controlPopup.wifiNetworks

                    AetherGlassCard {
                        id: wifiItem
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 34
                        interactive: true
                        active: Boolean(wifiItem.modelData.active)
                        padding: 6
                        onClicked: controlPopup.connectWifi(String(wifiItem.modelData.ssid))

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 4
                            anchors.rightMargin: 4

                            AetherIconLabel {
                                icon: wifiItem.modelData.active ? "\uf00c" : "\uf1eb"
                                text: String(wifiItem.modelData.ssid)
                                iconColor: wifiItem.modelData.active ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                textColor: AetherBridge.onSurface
                                iconSize: 11
                                fontSize: 11
                                tabularNumbers: false
                                fillText: true
                                Layout.fillWidth: true
                            }

                            Text {
                                text: String(wifiItem.modelData.signal) + "%"
                                color: AetherBridge.primary
                                font.pixelSize: 11
                                font.bold: true
                            }
                        }
                    }
                }
            }

            // Bluetooth section.
            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf293"
                    text: AetherI18n.t("bluetooth_paired")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.primary
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 8
                }

                Item { Layout.fillWidth: true }

                AetherSwitch {
                    checked: controlPopup.bluetoothPowered
                    onToggled: function (checked) { controlPopup.toggleBluetoothPower(checked) }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 5

                Text {
                    visible: controlPopup.btDevices.length === 0
                    text: AetherI18n.t("bt_empty")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.leftMargin: 4
                }

                Repeater {
                    model: controlPopup.btDevices

                    AetherGlassCard {
                        id: btItem
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 32
                        interactive: true
                        padding: 6
                        onClicked: controlPopup.toggleBluetoothDevice(
                            String(btItem.modelData.mac),
                            Boolean(btItem.modelData.connected)
                        )

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.leftMargin: 4
                            text: String(btItem.modelData.name)
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                        }
                    }
                }
            }

            // Persistent Notification History Tray (DND-aware, max 30 entries in aetherd RAM).
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 1
                color: AetherBridge.outline
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf0f3"
                    text: AetherI18n.t("notifications_recent")
                        + (AetherBridge.notificationHistory.length > 0
                            ? " (" + AetherBridge.notificationHistory.length + ")"
                            : "")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.primary
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 8
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    visible: AetherBridge.notificationHistory.length > 0
                    text: AetherI18n.t("notifications_clear_all")
                    variant: "ghost"
                    implicitHeight: 24
                    horizontalPadding: 8
                    onClicked: AetherBridge.requestClearNotificationHistory()
                }
            }

            Text {
                visible: !Array.isArray(AetherBridge.notificationHistory)
                    || AetherBridge.notificationHistory.length === 0
                text: AetherI18n.t("notifications_empty")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                Layout.leftMargin: 4
            }

            Flickable {
                visible: Array.isArray(AetherBridge.notificationHistory)
                    && AetherBridge.notificationHistory.length > 0
                Layout.fillWidth: true
                implicitHeight: Math.min(184, notifHistoryCol.implicitHeight)
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                flickableDirection: Flickable.VerticalFlick
                contentWidth: width
                contentHeight: notifHistoryCol.implicitHeight

                ColumnLayout {
                    id: notifHistoryCol
                    width: parent.width
                    spacing: 6

                    Repeater {
                        model: AetherBridge.notificationHistory

                        AetherGlassCard {
                            id: notifCard
                            required property var modelData
                            readonly property bool isCritical: String(notifCard.modelData.urgency || "") === "critical"

                            Layout.fillWidth: true
                            implicitHeight: notifCardCol.implicitHeight + 16
                            active: notifCard.isCritical
                            padding: 8

                            ColumnLayout {
                                id: notifCardCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                spacing: 2

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 6

                                    Text {
                                        text: String(notifCard.modelData.app_name || "System")
                                        color: notifCard.isCritical ? AetherBridge.dangerColor : AetherBridge.primary
                                        font.pixelSize: 10
                                        font.bold: true
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }

                                    Text {
                                        text: controlPopup.formatNotifTime(notifCard.modelData.timestamp_unix)
                                        color: AetherBridge.onSurfaceMuted
                                        font.pixelSize: 9
                                        font.features: ({ "tnum": 1 })
                                    }

                                    AetherButton {
                                        icon: "\uf00d"
                                        variant: "ghost"
                                        implicitHeight: 20
                                        horizontalPadding: 5
                                        onClicked: AetherBridge.requestDismissNotificationHistoryItem(
                                            notifCard.modelData.id
                                        )
                                    }
                                }

                                Text {
                                    visible: String(notifCard.modelData.summary || "").length > 0
                                    text: String(notifCard.modelData.summary || "")
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 11
                                    font.bold: true
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }

                                Text {
                                    visible: String(notifCard.modelData.body || "").length > 0
                                    text: String(notifCard.modelData.body || "")
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 10
                                    elide: Text.ElideRight
                                    maximumLineCount: 2
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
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
