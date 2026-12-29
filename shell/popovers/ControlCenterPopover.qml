pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import "../bridge"
import "../components"

AetherPopoverHost {
    id: controlPopup

    panelShaderEnabled: true
    property bool focusAudioSection: false
    property real audioVolume: AetherBridge.audioMasterHydrated
        ? Math.max(0, Math.min(100, AetherBridge.audioMasterVolume))
        : 65
    property real screenBrightness: 80
    property var expandedNotifGroups: ({})
    property bool notifRulesExpanded: false
    property string notifRuleKeyword: ""
    property string notifRuleApp: ""
    property string notifRuleAction: "store_silently"
    property int copiedDevPort: 0
    readonly property string normalizedProfileKey: {
        const raw = String(AetherBridge.performanceProfile || "").trim().toLowerCase()
        if (raw === "power_saver" || raw === "power-saver" || raw === "eco" || AetherBridge.ecoMode) {
            return "power_saver"
        }
        if (raw === "performance") {
            return "performance"
        }
        return "balanced"
    }
    readonly property var quickVpnTarget: {
        const ts = AetherBridge.tailscaleState
        if (ts && ts.available) {
            return {
                id: "tailscale",
                label: AetherI18n.t("net_vpn_tailscale"),
                active: Boolean(ts.active)
            }
        }
        const vpns = AetherBridge.vpnProfiles
        if (Array.isArray(vpns) && vpns.length > 0 && vpns[0] && vpns[0].id) {
            return {
                id: String(vpns[0].id),
                label: String(vpns[0].name || AetherI18n.t("cc_vpn_label")),
                active: Boolean(vpns[0].active)
            }
        }
        return null
    }
    readonly property bool notifSnoozeActive: Number(AetherBridge.notificationSnoozeUntilUnix || 0) > Math.floor(Date.now() / 1000)
    readonly property var quickWifiNetworks: {
        const list = AetherBridge.wifiNetworks
        if (!Array.isArray(list) || list.length === 0) {
            return []
        }
        const activeSsid = String(AetherBridge.wifiActiveSsid || "")
        const bySsid = {}
        const order = []
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (!item) continue
            const ssid = String(item.ssid || "")
            if (ssid.length === 0) continue
            const inUse = Boolean(item.in_use) || (activeSsid.length > 0 && ssid === activeSsid)
            const sig = Number(item.signal || 0)
            const existing = bySsid[ssid]
            if (!existing || (inUse && !existing.in_use) || (inUse === existing.in_use && sig > existing.signal)) {
                if (!existing) {
                    order.push(ssid)
                }
                bySsid[ssid] = {
                    ssid: ssid,
                    signal: sig,
                    in_use: inUse,
                    saved: Boolean(item.saved) || inUse,
                    secured: Boolean(item.secured)
                }
            }
        }
        const deduped = order.map(function (k) { return bySsid[k] })
        deduped.sort(function (a, b) {
            if (a.in_use !== b.in_use) return a.in_use ? -1 : 1
            if (b.signal !== a.signal) return b.signal - a.signal
            return a.ssid.toLowerCase().localeCompare(b.ssid.toLowerCase())
        })
        return deduped.slice(0, 5)
    }
    readonly property var pairedBtDevices: {
        const list = AetherBridge.btDevices
        if (!Array.isArray(list) || list.length === 0) {
            return []
        }
        const paired = []
        for (let i = 0; i < list.length; i++) {
            const dev = list[i]
            if (dev && dev.paired) {
                paired.push(dev)
            }
        }
        paired.sort(function (a, b) {
            if (Boolean(a.connected) !== Boolean(b.connected)) {
                return a.connected ? -1 : 1
            }
            return String(a.name || "").toLowerCase().localeCompare(String(b.name || "").toLowerCase())
        })
        return paired.slice(0, 5)
    }

    function localizedPerformanceProfile() {
        const raw = String(AetherBridge.performanceProfile || "").trim().toLowerCase()
        if (raw === "power_saver" || raw === "power-saver" || raw === "eco" || AetherBridge.ecoMode) {
            return AetherI18n.t("profile_eco")
        }
        if (raw === "performance") {
            return AetherI18n.t("profile_performance")
        }
        return AetherI18n.t("profile_balanced")
    }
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
        if (AetherBridge.wifiScanning) {
            return
        }
        AetherBridge.requestNetworkState(true)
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
        AetherBridge.requestNetworkState(false)
        AetherBridge.requestBluetoothState()
        AetherBridge.requestAudioMixerState()
        AetherBridge.requestGetLocalDevPorts([])
        brightnessReadProc.running = true
        AetherBridge.requestGetDdcDisplays()
    }

    function refreshDevPowerCard() {
        controlPopup.copiedDevPort = 0
        AetherBridge.requestGetLocalDevPorts([])
        AetherBridge.requestNetworkState(false)
    }

    function copyDevPortUrl(portNum) {
        const p = Number(portNum || 0)
        if (!(p > 0)) {
            return
        }
        devPortClipHelper.text = "http://localhost:" + p
        devPortClipHelper.selectAll()
        devPortClipHelper.copy()
        controlPopup.copiedDevPort = p
    }

    onCloseRequested: AetherBridge.requestCancelNetworkScan()

    Component.onDestruction: AetherBridge.requestCancelNetworkScan()

    Connections {
        target: AetherBridge
        function onAudioMasterVolumeChanged() {
            controlPopup.audioVolume = Math.max(0, Math.min(100, AetherBridge.audioMasterVolume))
        }
        function onAudioMasterHydratedChanged() {
            if (AetherBridge.audioMasterHydrated) {
                controlPopup.audioVolume = Math.max(0, Math.min(100, AetherBridge.audioMasterVolume))
            }
        }
    }

    function handleWifiQuickClick(item) {
        if (!item) {
            return
        }
        const ssid = String(item.ssid || "")
        if (ssid.length === 0) {
            return
        }
        if (item.in_use) {
            AetherBridge.requestWifiDisconnect(ssid)
            return
        }
        if (item.saved || !item.secured) {
            AetherBridge.requestWifiConnect(ssid, "")
            return
        }
        if (controlPopup.parentBar && controlPopup.parentBar.togglePopover) {
            controlPopup.parentBar.togglePopover("network")
        }
    }

    function toggleBluetoothDevice(mac, currentlyConnected) {
        if (currentlyConnected) {
            AetherBridge.requestBluetoothDisconnect(mac)
        } else {
            AetherBridge.requestBluetoothConnect(mac)
        }
    }

    function toggleBluetoothPower(enable) {
        AetherBridge.requestToggleBluetoothPower(enable)
    }

    Process { id: brightnessProc; running: false; command: ["true"] }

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
                    statusText: controlPopup.localizedPerformanceProfile()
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
                id: devPowerCard
                Layout.fillWidth: true
                implicitHeight: devPowerCol.implicitHeight + 18
                cardRadius: 12
                padding: 9

                TextInput {
                    id: devPortClipHelper
                    visible: false
                    readOnly: false
                }

                ColumnLayout {
                    id: devPowerCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("cc_dev_power_title")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                        }

                        AetherButton {
                            visible: controlPopup.quickVpnTarget !== null
                            text: controlPopup.quickVpnTarget
                                ? (controlPopup.quickVpnTarget.label + " · " + (controlPopup.quickVpnTarget.active ? AetherI18n.t("net_vpn_active") : AetherI18n.t("net_vpn_inactive")))
                                : ""
                            variant: (controlPopup.quickVpnTarget && controlPopup.quickVpnTarget.active) ? "primary" : "ghost"
                            implicitHeight: 22
                            fontSize: 9
                            horizontalPadding: 8
                            enabled: AetherBridge.vpnBusyId.length === 0
                            onClicked: {
                                if (controlPopup.quickVpnTarget) {
                                    AetherBridge.requestToggleVpn(controlPopup.quickVpnTarget.id)
                                }
                            }
                        }

                        AetherButton {
                            icon: "\uf021"
                            variant: "ghost"
                            implicitHeight: 22
                            horizontalPadding: 6
                            onClicked: controlPopup.refreshDevPowerCard()
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Repeater {
                            model: [
                                { key: "power_saver", label: AetherI18n.t("profile_eco") },
                                { key: "balanced", label: AetherI18n.t("profile_balanced") },
                                { key: "performance", label: AetherI18n.t("profile_performance") }
                            ]

                            AetherButton {
                                id: profileBtn
                                required property var modelData
                                Layout.fillWidth: true
                                text: profileBtn.modelData.label
                                variant: controlPopup.normalizedProfileKey === profileBtn.modelData.key ? "primary" : "ghost"
                                implicitHeight: 24
                                fontSize: 10
                                horizontalPadding: 6
                                onClicked: AetherBridge.requestSetPerformanceProfile(profileBtn.modelData.key)
                            }
                        }
                    }

                    Flow {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            text: AetherI18n.t("cc_dev_ports_label") + ":"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            height: 22
                            verticalAlignment: Text.AlignVCenter
                        }

                        Text {
                            visible: !Array.isArray(AetherBridge.localDevPorts) || AetherBridge.localDevPorts.length === 0
                            text: AetherI18n.t("dev_hud_ports_empty")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            height: 22
                            verticalAlignment: Text.AlignVCenter
                        }

                        Repeater {
                            model: Array.isArray(AetherBridge.localDevPorts) ? AetherBridge.localDevPorts : []

                            AetherButton {
                                id: portChip
                                required property var modelData
                                readonly property int portValue: Number(portChip.modelData.port || 0)
                                readonly property bool isCopied: controlPopup.copiedDevPort === portChip.portValue
                                text: portChip.isCopied
                                    ? (":" + portChip.portValue + " " + AetherI18n.t("cc_port_copied"))
                                    : (":" + portChip.portValue)
                                variant: portChip.isCopied ? "primary" : "ghost"
                                implicitHeight: 22
                                fontSize: 10
                                horizontalPadding: 7
                                onClicked: controlPopup.copyDevPortUrl(portChip.portValue)
                            }
                        }
                    }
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
                                readonly property bool enforcedRule: AetherBridge.streamerMode && ruleChip.enabledRule
                                implicitWidth: ruleLabel.implicitWidth + 14
                                implicitHeight: 22
                                radius: 7
                                opacity: AetherBridge.streamerMode ? 1.0 : (ruleChip.enabledRule ? 0.56 : 0.40)
                                color: ruleChip.enforcedRule ? AetherBridge.primarySubtle : AetherBridge.surfaceContainer
                                border.width: 1
                                border.color: ruleChip.enforcedRule ? AetherBridge.safeAccent : AetherBridge.outline

                                Text {
                                    id: ruleLabel
                                    anchors.centerIn: parent
                                    text: AetherI18n.t(ruleChip.modelData.label)
                                    color: ruleChip.enforcedRule ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                    font.pixelSize: 9
                                    font.bold: ruleChip.enforcedRule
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
                        readonly property int ddcIdx: ddcRow.modelData ? Number(ddcRow.modelData.display_index || 1) : 1
                        property real ddcLevel: (ddcRow.modelData && ddcRow.modelData.brightness !== null && ddcRow.modelData.brightness !== undefined)
                            ? Number(ddcRow.modelData.brightness)
                            : 50
                        onModelDataChanged: {
                            if (ddcRow.modelData && ddcRow.modelData.brightness !== null && ddcRow.modelData.brightness !== undefined) {
                                ddcRow.ddcLevel = Number(ddcRow.modelData.brightness)
                            }
                        }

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
                    enabledState: AetherBridge.netAvailable && AetherBridge.wifiEnabled && !AetherBridge.wifiScanning
                    onClicked: controlPopup.refreshWifiScan()
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6

                AetherGlassCard {
                    visible: AetherBridge.wifiScanning && controlPopup.quickWifiNetworks.length === 0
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
                    visible: !AetherBridge.wifiScanning && controlPopup.quickWifiNetworks.length === 0
                    Layout.fillWidth: true
                    implicitHeight: 34
                    cardRadius: 10
                    padding: 8

                    AetherIconLabel {
                        anchors.verticalCenter: parent.verticalCenter
                        icon: "\uf1eb"
                        text: AetherBridge.wifiEnabled ? AetherI18n.t("wifi_empty") : AetherI18n.t("net_wifi_off")
                        iconColor: AetherBridge.onSurfaceMuted
                        textColor: AetherBridge.onSurfaceMuted
                        iconSize: 11
                        fontSize: 11
                        tabularNumbers: false
                        gap: 8
                    }
                }

                Repeater {
                    model: AetherBridge.wifiEnabled ? controlPopup.quickWifiNetworks : []

                    AetherGlassCard {
                        id: wifiItem
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 36
                        cardRadius: 10
                        interactive: true
                        active: Boolean(wifiItem.modelData && wifiItem.modelData.in_use)
                        padding: 8
                        onClicked: controlPopup.handleWifiQuickClick(wifiItem.modelData)

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 4
                            anchors.rightMargin: 4

                            AetherIconLabel {
                                icon: (wifiItem.modelData && wifiItem.modelData.in_use) ? "\uf00c" : "\uf1eb"
                                text: wifiItem.modelData ? String(wifiItem.modelData.ssid || "") : ""
                                iconColor: (wifiItem.modelData && wifiItem.modelData.in_use) ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                textColor: AetherBridge.onSurface
                                iconSize: 11
                                fontSize: 11
                                tabularNumbers: false
                                fillText: true
                                Layout.fillWidth: true
                            }

                            Text {
                                text: (wifiItem.modelData ? String(wifiItem.modelData.signal || 0) : "0") + "%"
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
                    enabledState: AetherBridge.btAvailable && !AetherBridge.btLoading
                    checked: AetherBridge.btPowered
                    onToggled: function (checked) { controlPopup.toggleBluetoothPower(checked) }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    visible: !AetherBridge.btPowered || controlPopup.pairedBtDevices.length === 0
                    text: AetherBridge.btPowered ? AetherI18n.t("bt_empty") : AetherI18n.t("bt_status_off")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.leftMargin: 4
                }

                Repeater {
                    model: AetherBridge.btPowered ? controlPopup.pairedBtDevices : []

                    AetherGlassCard {
                        id: btItem
                        required property var modelData
                        readonly property string devMac: btItem.modelData ? String(btItem.modelData.mac || "") : ""
                        readonly property bool devConnected: Boolean(btItem.modelData && btItem.modelData.connected)
                        Layout.fillWidth: true
                        implicitHeight: 34
                        cardRadius: 10
                        interactive: true
                        active: btItem.devConnected
                        padding: 8
                        onClicked: controlPopup.toggleBluetoothDevice(btItem.devMac, btItem.devConnected)

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 4
                            anchors.rightMargin: 4
                            spacing: 6

                            Text {
                                Layout.fillWidth: true
                                text: btItem.modelData ? String(btItem.modelData.name || btItem.devMac) : ""
                                color: AetherBridge.onSurface
                                font.pixelSize: 11
                                font.weight: btItem.devConnected ? Font.DemiBold : Font.Normal
                                elide: Text.ElideRight
                            }

                            Text {
                                visible: btItem.devConnected
                                text: AetherI18n.t("bt_connected")
                                color: AetherBridge.safeAccent
                                font.pixelSize: 10
                                font.bold: true
                            }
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
