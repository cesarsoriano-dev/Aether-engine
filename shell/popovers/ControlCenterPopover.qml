pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import "../bridge"
import "../components"

AetherPopoverHost {
    id: controlPopup

    property var wifiNetworks: []
    property bool wifiScanning: false
    property var btDevices: []
    property bool bluetoothPowered: false
    property bool focusAudioSection: false
    property real audioVolume: AetherBridge.audioMasterHydrated
        ? Math.min(100, AetherBridge.audioMasterVolume)
        : 65
    property real screenBrightness: 80
    property var expandedNotifGroups: ({})
    property bool notifRulesExpanded: false
    property string notifRuleKeyword: ""
    property string notifRuleApp: ""
    property string notifRuleAction: "store_silently"
    readonly property bool notifSnoozeActive: Number(AetherBridge.notificationSnoozeUntilUnix || 0) > Math.floor(Date.now() / 1000)
    readonly property var groupedNotifications: {
        const list = AetherBridge.notificationHistory
        if (!Array.isArray(list) || list.length === 0) {
            return []
        }
        const map = {}
        const order = []
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (!item) continue
            const app = String(item.app_name || "System")
            const key = app.toLowerCase()
            if (!map[key]) {
                map[key] = { key: key, app_name: app, items: [], latest_unix: Number(item.timestamp_unix || 0) }
                order.push(key)
            }
            map[key].items.push(item)
            const ts = Number(item.timestamp_unix || 0)
            if (ts > map[key].latest_unix) {
                map[key].latest_unix = ts
            }
        }
        const groups = order.map(function (k) { return map[k] })
        groups.sort(function (a, b) { return b.latest_unix - a.latest_unix })
        return groups
    }

    function toggleNotifGroup(groupKey) {
        const next = Object.assign({}, controlPopup.expandedNotifGroups)
        next[groupKey] = !Boolean(next[groupKey])
        controlPopup.expandedNotifGroups = next
    }

    horizontalAlign: "end"
    verticalAlign: "end"
    cardWidth: 404
    cardHeight: Math.min(640, Math.max(400, mainLayout.implicitHeight + 36))
    cardPadding: 16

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
        AetherBridge.requestFullSnapshot()
        AetherBridge.requestGetNotificationRules()
        if (AetherBridge.unreadNotifications > 0) {
            AetherBridge.requestMarkNotificationsRead()
        }
        controlPopup.refreshWifiScan()
        btDevicesProc.running = true
        btPowerReadProc.running = true
        AetherBridge.requestAudioMixerState()
        audioReadProc.running = true
        brightnessReadProc.running = true
        AetherBridge.requestGetDdcDisplays()
    }

    Connections {
        target: AetherBridge
        function onAudioMasterVolumeChanged() {
            controlPopup.audioVolume = Math.max(0, Math.min(100, AetherBridge.audioMasterVolume))
        }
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

    component QuickTile: AetherGlassCard {
        id: tileRoot
        property string iconGlyph: ""
        property string labelText: ""
        property string statusText: ""

        Layout.fillWidth: true
        implicitHeight: 54
        cardRadius: 12
        interactive: true
        padding: 10

        RowLayout {
            anchors.fill: parent
            spacing: 10

            Rectangle {
                implicitWidth: 30
                implicitHeight: 30
                radius: 15
                color: tileRoot.active ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                border.width: 1
                border.color: tileRoot.active ? AetherBridge.safeAccent : AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: tileRoot.iconGlyph
                    color: tileRoot.active ? AetherBridge.safeAccentText : AetherBridge.safeAccent
                    font.pixelSize: 12
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Text {
                    Layout.fillWidth: true
                    text: tileRoot.labelText
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }

                Text {
                    Layout.fillWidth: true
                    visible: tileRoot.statusText.length > 0
                    text: tileRoot.statusText
                    color: tileRoot.active ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    elide: Text.ElideRight
                }
            }
        }
    }

    Flickable {
        anchors.fill: parent
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: Flickable.VerticalFlick
        contentWidth: width
        contentHeight: mainLayout.implicitHeight + 6

        ColumnLayout {
            id: mainLayout
            width: parent.width
            spacing: 12

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    implicitWidth: 28
                    implicitHeight: 28
                    radius: 9
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        anchors.centerIn: parent
                        text: "\uf1de"
                        color: AetherBridge.safeAccent
                        font.pixelSize: 13
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("control_center")
                    color: AetherBridge.onSurface
                    font.pixelSize: 14
                    font.weight: Font.Bold
                    elide: Text.ElideRight
                }

                AetherButton {
                    icon: "\uf00d"
                    variant: "ghost"
                    implicitHeight: 28
                    horizontalPadding: 8
                    onClicked: controlPopup.closeRequested()
                }
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 8
                rowSpacing: 8

                QuickTile {
                    iconGlyph: "\uf06c"
                    labelText: AetherI18n.t("eco_mode")
                    statusText: AetherBridge.performanceProfile
                    active: AetherBridge.ecoMode
                    onClicked: AetherBridge.requestSetEcoMode(!AetherBridge.ecoMode)
                }

                QuickTile {
                    iconGlyph: AetherBridge.doNotDisturb ? "\uf1f6" : "\uf0f3"
                    labelText: AetherI18n.t("dnd")
                    statusText: AetherBridge.doNotDisturb ? AetherI18n.t("dnd_on") : AetherI18n.t("dnd_off")
                    active: AetherBridge.doNotDisturb
                    onClicked: AetherBridge.requestSetNotificationMode(!AetherBridge.doNotDisturb)
                }

                QuickTile {
                    iconGlyph: "\uf186"
                    labelText: AetherI18n.t("night_light")
                    statusText: AetherBridge.nightLightEnabled
                        ? (AetherBridge.nightLightKelvin + "K")
                        : AetherI18n.t("night_light_off")
                    active: AetherBridge.nightLightEnabled
                    onClicked: AetherBridge.requestSetNightLight(
                        !AetherBridge.nightLightEnabled,
                        AetherBridge.nightLightKelvin
                    )
                }

                QuickTile {
                    iconGlyph: "\uf0f4"
                    labelText: AetherI18n.t("caffeine")
                    statusText: AetherBridge.caffeineActive ? AetherI18n.t("caffeine_on") : AetherI18n.t("caffeine_off")
                    active: AetherBridge.caffeineActive
                    onClicked: AetherBridge.requestSetCaffeineMode(!AetherBridge.caffeineActive)
                }
            }

            AetherGlassCard {
                id: streamerCard
                Layout.fillWidth: true
                implicitHeight: streamerCol.implicitHeight + 18
                cardRadius: 12
                padding: 9
                active: AetherBridge.streamerMode

                function togglePrivacyField(fieldName) {
                    const cur = AetherBridge.streamerPrivacy || {}
                    const next = {
                        mask_ips: Boolean(cur.mask_ips),
                        silence_notifications: Boolean(cur.silence_notifications),
                        hide_clipboard: Boolean(cur.hide_clipboard),
                        guard_ssh_docker: Boolean(cur.guard_ssh_docker)
                    }
                    next[fieldName] = !next[fieldName]
                    AetherBridge.requestUpdateStreamerPrivacy(next)
                }

                ColumnLayout {
                    id: streamerCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Rectangle {
                            implicitWidth: 28
                            implicitHeight: 28
                            radius: 14
                            color: AetherBridge.streamerMode ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: AetherBridge.streamerMode ? AetherBridge.safeAccent : AetherBridge.outline

                            Text {
                                anchors.centerIn: parent
                                text: "\uf070"
                                color: AetherBridge.streamerMode ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                font.pixelSize: 12
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1

                            Text {
                                Layout.fillWidth: true
                                text: AetherI18n.t("streamer_mode_title")
                                color: AetherBridge.onSurface
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                            }

                            Text {
                                Layout.fillWidth: true
                                text: AetherBridge.streamerMode
                                    ? AetherI18n.t("streamer_mode_on")
                                    : AetherI18n.t("streamer_mode_off")
                                color: AetherBridge.streamerMode ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                elide: Text.ElideRight
                            }
                        }

                        AetherSwitch {
                            checked: AetherBridge.streamerMode
                            onToggled: function (checked) {
                                AetherBridge.requestSetStreamerMode(checked)
                            }
                        }
                    }

                    Flow {
                        Layout.fillWidth: true
                        spacing: 6

                        Repeater {
                            model: [
                                { key: "mask_ips", label: "streamer_rule_ips" },
                                { key: "silence_notifications", label: "streamer_rule_notifs" },
                                { key: "hide_clipboard", label: "streamer_rule_clipboard" },
                                { key: "guard_ssh_docker", label: "streamer_rule_ssh" }
                            ]

                            Rectangle {
                                id: ruleChip
                                required property var modelData
                                readonly property bool enabledRule: Boolean(AetherBridge.streamerPrivacy && AetherBridge.streamerPrivacy[ruleChip.modelData.key])
                                implicitWidth: ruleLabel.implicitWidth + 14
                                implicitHeight: 22
                                radius: 7
                                color: ruleChip.enabledRule ? AetherBridge.primarySubtle : AetherBridge.surfaceContainer
                                border.width: 1
                                border.color: ruleChip.enabledRule ? AetherBridge.safeAccent : AetherBridge.outline

                                Text {
                                    id: ruleLabel
                                    anchors.centerIn: parent
                                    text: AetherI18n.t(ruleChip.modelData.label)
                                    color: ruleChip.enabledRule ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                    font.pixelSize: 9
                                    font.bold: ruleChip.enabledRule
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: streamerCard.togglePrivacyField(ruleChip.modelData.key)
                                }
                            }
                        }
                    }
                }
            }

            AetherGlassCard {
                Layout.fillWidth: true
                implicitHeight: slidersGrid.implicitHeight + 24
                cardRadius: 12
                padding: 12
                active: controlPopup.focusAudioSection

                GridLayout {
                    id: slidersGrid
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    columns: 3
                    columnSpacing: 10
                    rowSpacing: 10

                    AetherButton {
                        icon: (AetherBridge.audioMasterMuted || controlPopup.audioVolume <= 0)
                            ? "\uf6a9"
                            : (controlPopup.audioVolume <= 33
                                ? "\uf026"
                                : (controlPopup.audioVolume <= 66 ? "\uf027" : "\uf028"))
                        variant: "ghost"
                        implicitHeight: 24
                        horizontalPadding: 4
                        Layout.preferredWidth: 26
                        onClicked: {
                            if (controlPopup.parentBar && controlPopup.parentBar.togglePopover) {
                                controlPopup.parentBar.togglePopover("audio")
                            }
                        }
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
                            AetherBridge.requestSetDefaultAudioVolume(rounded)
                        }
                    }

                    Text {
                        text: Math.round(controlPopup.audioVolume) + "%"
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        font.features: ({ "tnum": 1 })
                        Layout.preferredWidth: 36
                        horizontalAlignment: Text.AlignRight
                    }

                    Text {
                        text: "\uf185"
                        color: AetherBridge.safeAccent
                        font.pixelSize: 13
                        Layout.preferredWidth: 18
                        horizontalAlignment: Text.AlignHCenter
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

                    Text {
                        text: Math.round(controlPopup.screenBrightness) + "%"
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        font.features: ({ "tnum": 1 })
                        Layout.preferredWidth: 36
                        horizontalAlignment: Text.AlignRight
                    }
                }

                Repeater {
                    model: AetherBridge.ddcDisplays

                    delegate: RowLayout {
                        id: ddcRow
                        required property var modelData
                        readonly property int ddcIdx: Number(ddcRow.modelData.display_index || 1)
                        property real ddcLevel: ddcRow.modelData.brightness !== null && ddcRow.modelData.brightness !== undefined
                            ? Number(ddcRow.modelData.brightness)
                            : 50

                        Layout.fillWidth: true
                        spacing: 8

                        Text {
                            text: "\uf108"
                            color: AetherBridge.safeAccent
                            font.pixelSize: 12
                            Layout.preferredWidth: 18
                            horizontalAlignment: Text.AlignHCenter
                        }

                        Text {
                            text: "\u2066" + String(ddcRow.modelData.model || ("Display " + ddcRow.ddcIdx)) + "\u2069"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            elide: Text.ElideRight
                            Layout.maximumWidth: 96
                        }

                        AetherSlider {
                            Layout.fillWidth: true
                            from: 0
                            to: 100
                            stepSize: 5
                            value: ddcRow.ddcLevel
                            onMoved: function (newValue) {
                                ddcRow.ddcLevel = newValue
                                const rounded = Math.round(newValue)
                                AetherBridge.requestSetDdcBrightness(ddcRow.ddcIdx, rounded)
                                AetherBridge.triggerOsd("external_brightness", rounded)
                            }
                        }

                        Text {
                            text: Math.round(ddcRow.ddcLevel) + "%"
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            font.features: ({ "tnum": 1 })
                            Layout.preferredWidth: 36
                            horizontalAlignment: Text.AlignRight
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf1eb"
                    text: AetherI18n.t("wifi_networks")
                    iconColor: AetherBridge.safeAccent
                    textColor: AetherBridge.safeAccent
                    iconSize: 12
                    fontSize: 11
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
                spacing: 6

                AetherGlassCard {
                    visible: controlPopup.wifiScanning
                    Layout.fillWidth: true
                    implicitHeight: 34
                    cardRadius: 10
                    padding: 8

                    AetherIconLabel {
                        anchors.verticalCenter: parent.verticalCenter
                        icon: "\uf110"
                        text: AetherI18n.t("wifi_scanning")
                        iconColor: AetherBridge.safeAccent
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
                    cardRadius: 10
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
                        implicitHeight: 36
                        cardRadius: 10
                        interactive: true
                        active: Boolean(wifiItem.modelData.active)
                        padding: 8
                        onClicked: controlPopup.connectWifi(String(wifiItem.modelData.ssid))

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 4
                            anchors.rightMargin: 4

                            AetherIconLabel {
                                icon: wifiItem.modelData.active ? "\uf00c" : "\uf1eb"
                                text: String(wifiItem.modelData.ssid)
                                iconColor: wifiItem.modelData.active ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                textColor: AetherBridge.onSurface
                                iconSize: 11
                                fontSize: 11
                                tabularNumbers: false
                                fillText: true
                                Layout.fillWidth: true
                            }

                            Text {
                                text: String(wifiItem.modelData.signal) + "%"
                                color: AetherBridge.safeAccent
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                font.features: ({ "tnum": 1 })
                            }
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf293"
                    text: AetherI18n.t("bluetooth_paired")
                    iconColor: AetherBridge.safeAccent
                    textColor: AetherBridge.safeAccent
                    iconSize: 12
                    fontSize: 11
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
                spacing: 6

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
                        implicitHeight: 34
                        cardRadius: 10
                        interactive: true
                        padding: 8
                        onClicked: controlPopup.toggleBluetoothDevice(
                            String(btItem.modelData.mac),
                            Boolean(btItem.modelData.connected)
                        )

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.leftMargin: 4
                            anchors.right: parent.right
                            text: String(btItem.modelData.name)
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }
                    }
                }
            }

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
                    iconColor: AetherBridge.safeAccent
                    textColor: AetherBridge.safeAccent
                    iconSize: 12
                    fontSize: 11
                    bold: true
                    gap: 8
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    icon: "\uf0b0"
                    variant: "ghost"
                    active: controlPopup.notifRulesExpanded
                    implicitHeight: 24
                    horizontalPadding: 7
                    onClicked: controlPopup.notifRulesExpanded = !controlPopup.notifRulesExpanded
                }

                AetherButton {
                    visible: AetherBridge.notificationHistory.length > 0
                    text: AetherI18n.t("notifications_clear_all")
                    variant: "ghost"
                    implicitHeight: 24
                    horizontalPadding: 8
                    onClicked: AetherBridge.requestClearNotificationHistory()
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    text: controlPopup.notifSnoozeActive
                        ? AetherI18n.t("notif_snooze_active")
                        : AetherI18n.t("notif_snooze_label")
                    color: controlPopup.notifSnoozeActive ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.bold: controlPopup.notifSnoozeActive
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                }

                AetherButton {
                    visible: !controlPopup.notifSnoozeActive
                    text: "15m"
                    implicitHeight: 22
                    fontSize: 9
                    horizontalPadding: 7
                    onClicked: AetherBridge.requestSetNotificationSnooze(15)
                }

                AetherButton {
                    visible: !controlPopup.notifSnoozeActive
                    text: "30m"
                    implicitHeight: 22
                    fontSize: 9
                    horizontalPadding: 7
                    onClicked: AetherBridge.requestSetNotificationSnooze(30)
                }

                AetherButton {
                    visible: !controlPopup.notifSnoozeActive
                    text: "1h"
                    implicitHeight: 22
                    fontSize: 9
                    horizontalPadding: 7
                    onClicked: AetherBridge.requestSetNotificationSnooze(60)
                }

                AetherButton {
                    visible: controlPopup.notifSnoozeActive
                    text: AetherI18n.t("notif_snooze_cancel")
                    implicitHeight: 22
                    fontSize: 9
                    horizontalPadding: 8
                    active: true
                    onClicked: AetherBridge.requestSetNotificationSnooze(0)
                }
            }

            AetherGlassCard {
                visible: controlPopup.notifRulesExpanded
                Layout.fillWidth: true
                implicitHeight: rulesCol.implicitHeight + 16
                cardRadius: 10
                padding: 8

                ColumnLayout {
                    id: rulesCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 6

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("notif_rules_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 10
                        font.weight: Font.Bold
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        AetherSearchField {
                            Layout.fillWidth: true
                            placeholderText: AetherI18n.t("notif_rule_keyword_ph")
                            text: controlPopup.notifRuleKeyword
                            onTextChanged: controlPopup.notifRuleKeyword = text
                        }

                        AetherButton {
                            text: controlPopup.notifRuleAction === "drop"
                                ? AetherI18n.t("notif_rule_drop")
                                : AetherI18n.t("notif_rule_mute")
                            implicitHeight: 28
                            fontSize: 9
                            horizontalPadding: 7
                            onClicked: controlPopup.notifRuleAction = controlPopup.notifRuleAction === "drop"
                                ? "store_silently"
                                : "drop"
                        }

                        AetherButton {
                            icon: "\uf067"
                            implicitHeight: 28
                            horizontalPadding: 8
                            active: true
                            enabledState: controlPopup.notifRuleKeyword.trim().length > 0
                            onClicked: {
                                AetherBridge.requestUpsertNotificationRule(
                                    controlPopup.notifRuleApp,
                                    controlPopup.notifRuleKeyword,
                                    controlPopup.notifRuleAction
                                )
                                controlPopup.notifRuleKeyword = ""
                                controlPopup.notifRuleApp = ""
                            }
                        }
                    }

                    AetherSearchField {
                        Layout.fillWidth: true
                        placeholderText: AetherI18n.t("notif_rule_app_ph")
                        text: controlPopup.notifRuleApp
                        onTextChanged: controlPopup.notifRuleApp = text
                    }

                    Repeater {
                        model: AetherBridge.notificationRules

                        RowLayout {
                            id: ruleRow
                            required property var modelData
                            Layout.fillWidth: true
                            spacing: 6

                            Text {
                                Layout.fillWidth: true
                                text: (ruleRow.modelData.app_filter ? (String(ruleRow.modelData.app_filter) + " · ") : "")
                                    + "\"" + String(ruleRow.modelData.keyword || "") + "\""
                                    + " (" + (String(ruleRow.modelData.action) === "drop"
                                        ? AetherI18n.t("notif_rule_drop")
                                        : AetherI18n.t("notif_rule_mute")) + ")"
                                color: ruleRow.modelData.enabled ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                elide: Text.ElideRight
                            }

                            AetherSwitch {
                                checked: Boolean(ruleRow.modelData.enabled)
                                onToggled: function (checked) {
                                    AetherBridge.requestSetNotificationRuleEnabled(ruleRow.modelData.id, checked)
                                }
                            }

                            AetherButton {
                                icon: "\uf1f8"
                                variant: "ghost"
                                implicitHeight: 22
                                horizontalPadding: 5
                                onClicked: AetherBridge.requestRemoveNotificationRule(ruleRow.modelData.id)
                            }
                        }
                    }
                }
            }

            Text {
                visible: controlPopup.groupedNotifications.length === 0
                text: AetherI18n.t("notifications_empty")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                Layout.leftMargin: 4
            }

            Flickable {
                visible: controlPopup.groupedNotifications.length > 0
                Layout.fillWidth: true
                implicitHeight: Math.min(200, notifHistoryCol.implicitHeight)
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
                        model: controlPopup.groupedNotifications

                        AetherGlassCard {
                            id: groupCard
                            required property var modelData
                            readonly property string gKey: String(groupCard.modelData.key || "")
                            readonly property string gApp: String(groupCard.modelData.app_name || "System")
                            readonly property var gItems: Array.isArray(groupCard.modelData.items) ? groupCard.modelData.items : []
                            readonly property bool isExpanded: Boolean(controlPopup.expandedNotifGroups[groupCard.gKey])
                            readonly property var visibleItems: groupCard.isExpanded ? groupCard.gItems : groupCard.gItems.slice(0, 1)

                            Layout.fillWidth: true
                            implicitHeight: groupCol.implicitHeight + 16
                            cardRadius: 11
                            padding: 8

                            ColumnLayout {
                                id: groupCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                spacing: 4

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 6

                                    Text {
                                        text: groupCard.gApp + (groupCard.gItems.length > 1 ? " (" + groupCard.gItems.length + ")" : "")
                                        color: AetherBridge.safeAccent
                                        font.pixelSize: 10
                                        font.bold: true
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }

                                    AetherButton {
                                        visible: groupCard.gItems.length > 1
                                        text: groupCard.isExpanded
                                            ? AetherI18n.t("notif_group_collapse")
                                            : ("+" + (groupCard.gItems.length - 1))
                                        variant: "ghost"
                                        implicitHeight: 20
                                        fontSize: 9
                                        horizontalPadding: 6
                                        onClicked: controlPopup.toggleNotifGroup(groupCard.gKey)
                                    }

                                    AetherButton {
                                        icon: "\uf00d"
                                        variant: "ghost"
                                        implicitHeight: 20
                                        horizontalPadding: 5
                                        onClicked: AetherBridge.requestDismissNotificationGroup(groupCard.gApp)
                                    }
                                }

                                Repeater {
                                    model: groupCard.visibleItems

                                    ColumnLayout {
                                        id: notifItemCol
                                        required property var modelData
                                        Layout.fillWidth: true
                                        spacing: 1

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6

                                            Text {
                                                visible: String(notifItemCol.modelData.summary || "").length > 0
                                                text: String(notifItemCol.modelData.summary || "")
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 11
                                                font.weight: Font.DemiBold
                                                elide: Text.ElideRight
                                                Layout.fillWidth: true
                                            }

                                            Text {
                                                text: controlPopup.formatNotifTime(notifItemCol.modelData.timestamp_unix)
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 9
                                                font.features: ({ "tnum": 1 })
                                            }
                                        }

                                        Text {
                                            visible: String(notifItemCol.modelData.body || "").length > 0
                                            text: String(notifItemCol.modelData.body || "")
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
}
