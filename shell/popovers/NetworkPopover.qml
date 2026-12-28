pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

AetherPopoverHost {
    id: netPopup

    property string expandedSsid: ""
    property string passwordDraft: ""
    property bool showPassword: false
    property bool qrExpanded: false
    readonly property var availableWifiNetworks: {
        const list = AetherBridge.wifiNetworks
        if (!Array.isArray(list) || list.length === 0) {
            return []
        }
        const activeSsid = String(AetherBridge.wifiActiveSsid || "")
        const seen = {}
        const filtered = []
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (!item) continue
            const ssid = String(item.ssid || "")
            if (ssid.length === 0) continue
            if (Boolean(item.in_use) || (activeSsid.length > 0 && ssid === activeSsid)) {
                continue
            }
            if (seen[ssid]) continue
            seen[ssid] = true
            filtered.push(item)
        }
        return filtered
    }

    horizontalAlign: "end"
    verticalAlign: "end"
    cardWidth: 396
    cardHeight: Math.min(640, Math.max(270, netCol.implicitHeight + 36))
    cardPadding: 16
    cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(16, Math.min(22, AetherBridge.geometryRounding))

    function clearInlinePassword() {
        netPopup.passwordDraft = ""
        netPopup.showPassword = false
        netPopup.expandedSsid = ""
        netPopup.qrExpanded = false
        AetherBridge.clearWifiAuthError()
        AetherBridge.clearWifiQr()
    }

    function signalLevel(sig) {
        const s = Number(sig || 0)
        if (s >= 75) return 4
        if (s >= 50) return 3
        if (s >= 25) return 2
        if (s > 0) return 1
        return 0
    }

    component SignalBars: Row {
        id: barsRoot
        property int strength: 0
        property bool highlighted: false
        readonly property int litBars: netPopup.signalLevel(barsRoot.strength)

        spacing: 2
        height: 14

        Repeater {
            model: 4

            Rectangle {
                required property int index
                readonly property bool isLit: index < barsRoot.litBars
                width: 3
                height: 4 + index * 3
                anchors.bottom: parent ? parent.bottom : undefined
                radius: AetherBridge.isPixelArtTheme ? 0 : 1
                color: isLit
                    ? (barsRoot.highlighted ? AetherBridge.primary : AetherBridge.onSurface)
                    : AetherBridge.outline
                opacity: isLit ? 1.0 : 0.45
            }
        }
    }

    Component.onCompleted: {
        AetherBridge.requestNetworkState(true)
    }

    onCloseRequested: {
        netPopup.clearInlinePassword()
        AetherBridge.requestCancelNetworkScan()
    }

    Component.onDestruction: {
        netPopup.clearInlinePassword()
        AetherBridge.requestCancelNetworkScan()
    }

    Connections {
        target: AetherBridge
        function onWifiActionRevisionChanged() {
            if (AetherBridge.wifiLastActionOk) {
                netPopup.clearInlinePassword()
            }
        }
    }

    ColumnLayout {
        id: netCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 12

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                implicitWidth: 30
                implicitHeight: 30
                radius: AetherBridge.isPixelArtTheme ? 3 : 9
                color: (AetherBridge.wifiEnabled || AetherBridge.ethernetConnected)
                    ? AetherBridge.primarySubtle
                    : AetherBridge.glassPillBg
                border.width: 1
                border.color: (AetherBridge.wifiEnabled || AetherBridge.ethernetConnected)
                    ? AetherBridge.primary
                    : AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: AetherBridge.ethernetConnected && AetherBridge.wifiActiveSsid.length === 0 ? "\uf796" : "\uf1eb"
                    color: (AetherBridge.wifiEnabled || AetherBridge.ethernetConnected)
                        ? AetherBridge.primary
                        : AetherBridge.onSurfaceMuted
                    font.pixelSize: 13
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("net_title")
                    color: AetherBridge.onSurface
                    font.pixelSize: 14
                    font.weight: Font.Bold
                    elide: Text.ElideRight
                }

                Text {
                    Layout.fillWidth: true
                    text: !AetherBridge.netAvailable
                        ? AetherI18n.t("net_unavailable")
                        : (AetherBridge.wifiActiveSsid.length > 0
                            ? AetherBridge.wifiActiveSsid
                            : (AetherBridge.ethernetConnected
                                ? AetherI18n.t("net_ethernet_connected")
                                : (AetherBridge.wifiEnabled ? AetherI18n.t("net_disconnected") : AetherI18n.t("net_wifi_off"))))
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    elide: Text.ElideRight
                }
            }

            AetherSwitch {
                enabledState: AetherBridge.netAvailable && !AetherBridge.wifiPowerBusy
                checked: AetherBridge.wifiEnabled
                onToggled: function (checked) {
                    netPopup.clearInlinePassword()
                    AetherBridge.requestToggleWifiPower(checked)
                }
            }

            AetherButton {
                icon: "\uf00d"
                variant: "ghost"
                implicitHeight: 28
                horizontalPadding: 8
                onClicked: netPopup.closeRequested()
            }
        }

        AetherGlassCard {
            visible: !AetherBridge.netAvailable || AetherBridge.netError.length > 0
            Layout.fillWidth: true
            implicitHeight: netErrRow.implicitHeight + 18
            cardRadius: 10
            padding: 9
            customBorderColor: AetherBridge.dangerColor

            RowLayout {
                id: netErrRow
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 8

                Text {
                    text: "\uf071"
                    color: AetherBridge.dangerColor
                    font.pixelSize: 12
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherBridge.netError.length > 0 ? AetherBridge.netError : AetherI18n.t("net_unavailable")
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }
        }

        AetherGlassCard {
            visible: AetherBridge.netAvailable
            Layout.fillWidth: true
            implicitHeight: statusRow.implicitHeight + 20
            cardRadius: 11
            padding: 10
            active: AetherBridge.wifiActiveSsid.length > 0 || AetherBridge.ethernetConnected

            RowLayout {
                id: statusRow
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 10

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        SignalBars {
                            visible: AetherBridge.wifiActiveSsid.length > 0 && AetherBridge.wifiActiveSignal >= 0
                            strength: AetherBridge.wifiActiveSignal
                            highlighted: true
                        }

                        Text {
                            Layout.fillWidth: true
                            text: AetherBridge.wifiActiveSsid.length > 0
                                ? AetherBridge.wifiActiveSsid
                                : (AetherBridge.ethernetConnected
                                    ? AetherI18n.t("net_ethernet_connected")
                                    : AetherI18n.t("net_disconnected"))
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                            font.weight: Font.Bold
                            elide: Text.ElideRight
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        LayoutMirroring.enabled: false
                        horizontalAlignment: AetherBridge.isRtl ? Text.AlignRight : Text.AlignLeft
                        text: {
                            const parts = []
                            if (AetherBridge.netActiveIface.length > 0) {
                                parts.push("\u2066" + AetherBridge.netActiveIface + "\u2069")
                            }
                            if (AetherBridge.netIpv4.length > 0) {
                                const hideIp = Boolean(AetherBridge.streamerMode && AetherBridge.streamerPrivacy && AetherBridge.streamerPrivacy.mask_ips)
                                parts.push("\u2066" + (hideIp ? "•••.•••.•••.•••" : AetherBridge.netIpv4) + "\u2069")
                            }
                            if (AetherBridge.wifiActiveSignal >= 0) {
                                parts.push("\u2066" + AetherBridge.wifiActiveSignal + "%\u2069")
                            }
                            return parts.length > 0 ? parts.join(" · ") : AetherI18n.t("net_no_ip")
                        }
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.features: ({ "tnum": 1 })
                        elide: Text.ElideRight
                    }
                }

                AetherButton {
                    visible: AetherBridge.wifiActiveSsid.length > 0 && !(AetherBridge.streamerMode && AetherBridge.streamerPrivacy && AetherBridge.streamerPrivacy.mask_ips)
                    icon: "\uf029"
                    text: netPopup.qrExpanded ? AetherI18n.t("net_qr_hide") : AetherI18n.t("net_qr_button")
                    implicitHeight: 26
                    fontSize: 10
                    horizontalPadding: 8
                    active: netPopup.qrExpanded
                    onClicked: {
                        if (netPopup.qrExpanded) {
                            netPopup.qrExpanded = false
                            AetherBridge.clearWifiQr()
                        } else {
                            netPopup.qrExpanded = true
                            AetherBridge.requestWifiQr(AetherBridge.wifiActiveSsid)
                        }
                    }
                }

                AetherButton {
                    visible: AetherBridge.wifiActiveSsid.length > 0
                    text: AetherI18n.t("net_disconnect")
                    implicitHeight: 26
                    fontSize: 10
                    horizontalPadding: 9
                    enabledState: AetherBridge.wifiConnectingSsid.length === 0
                    onClicked: {
                        netPopup.qrExpanded = false
                        AetherBridge.clearWifiQr()
                        AetherBridge.requestWifiDisconnect(AetherBridge.wifiActiveSsid)
                    }
                }
            }
        }

        AetherGlassCard {
            visible: netPopup.qrExpanded && AetherBridge.wifiActiveSsid.length > 0
            Layout.fillWidth: true
            implicitHeight: qrCol.implicitHeight + 22
            cardRadius: 11
            padding: 11
            active: true

            ColumnLayout {
                id: qrCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: AetherI18n.t("net_qr_title") + " · " + AetherBridge.wifiActiveSsid
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.weight: Font.Bold
                    elide: Text.ElideRight
                }

                Rectangle {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.preferredWidth: 176
                    Layout.preferredHeight: 176
                    radius: AetherBridge.isPixelArtTheme ? 2 : 10
                    color: "#ffffff"
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        visible: AetherBridge.wifiQrLoading
                        anchors.centerIn: parent
                        text: AetherI18n.t("net_qr_loading")
                        color: "#333333"
                        font.pixelSize: 11
                    }

                    Text {
                        visible: !AetherBridge.wifiQrLoading && AetherBridge.wifiQrError.length > 0
                        anchors.centerIn: parent
                        width: parent.width - 20
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        text: AetherBridge.wifiQrError.length > 0 ? AetherBridge.wifiQrError : AetherI18n.t("net_qr_error")
                        color: "#991b1b"
                        font.pixelSize: 10
                    }

                    Image {
                        visible: !AetherBridge.wifiQrLoading && AetherBridge.wifiQrSvgUri.length > 0
                        anchors.fill: parent
                        anchors.margins: 8
                        source: AetherBridge.wifiQrSvgUri
                        fillMode: Image.PreserveAspectFit
                        smooth: false
                        cache: false
                        asynchronous: true
                    }
                }
            }
        }

        AetherGlassCard {
            readonly property bool hasTailscale: Boolean(AetherBridge.tailscaleState && AetherBridge.tailscaleState.available)
            readonly property bool hasWireGuard: Array.isArray(AetherBridge.vpnProfiles) && AetherBridge.vpnProfiles.length > 0
            visible: hasTailscale || hasWireGuard
            Layout.fillWidth: true
            implicitHeight: vpnCol.implicitHeight + 18
            cardRadius: 11
            padding: 9

            ColumnLayout {
                id: vpnCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 6

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("net_vpn_section")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.weight: Font.Bold
                }

                RowLayout {
                    visible: Boolean(AetherBridge.tailscaleState && AetherBridge.tailscaleState.available)
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        text: "\uf3ed"
                        color: (AetherBridge.tailscaleState && AetherBridge.tailscaleState.active) ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("net_vpn_tailscale")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                        }

                        Text {
                            Layout.fillWidth: true
                            text: (AetherBridge.tailscaleState && AetherBridge.tailscaleState.active)
                                ? ((AetherBridge.streamerMode && AetherBridge.streamerPrivacy && AetherBridge.streamerPrivacy.mask_ips)
                                    ? "•••.•••.•••.•••"
                                    : (AetherBridge.tailscaleState.self_ip || AetherI18n.t("net_vpn_active")))
                                : AetherI18n.t("net_vpn_inactive")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            elide: Text.ElideRight
                        }
                    }

                    AetherSwitch {
                        enabledState: AetherBridge.vpnBusyId.length === 0
                        checked: Boolean(AetherBridge.tailscaleState && AetherBridge.tailscaleState.active)
                        onToggled: function (checked) {
                            AetherBridge.requestSetTailscaleActive(checked)
                        }
                    }
                }

                Repeater {
                    model: AetherBridge.vpnProfiles

                    RowLayout {
                        id: vpnRow
                        required property var modelData
                        readonly property string profileId: String(vpnRow.modelData.id || "")
                        readonly property bool profileActive: Boolean(vpnRow.modelData.active)
                        Layout.fillWidth: true
                        spacing: 8

                        Text {
                            text: "\uf023"
                            color: vpnRow.profileActive ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0

                            Text {
                                Layout.fillWidth: true
                                text: String(vpnRow.modelData.name || vpnRow.profileId)
                                color: AetherBridge.onSurface
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                            }

                            Text {
                                Layout.fillWidth: true
                                text: vpnRow.profileActive
                                    ? (vpnRow.modelData.iface ? String(vpnRow.modelData.iface) : AetherI18n.t("net_vpn_active"))
                                    : AetherI18n.t("net_vpn_inactive")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                                elide: Text.ElideRight
                            }
                        }

                        AetherSwitch {
                            enabledState: AetherBridge.vpnBusyId.length === 0
                            checked: vpnRow.profileActive
                            onToggled: function (checked) {
                                AetherBridge.requestToggleVpnProfile(vpnRow.profileId, checked)
                            }
                        }
                    }
                }
            }
        }

        Flickable {
            visible: AetherBridge.netAvailable && AetherBridge.wifiEnabled
            Layout.fillWidth: true
            implicitHeight: Math.min(312, Math.max(56, wifiListCol.implicitHeight + 8))
            clip: true
            bottomMargin: 8
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick
            contentWidth: width
            contentHeight: wifiListCol.implicitHeight

            ColumnLayout {
                id: wifiListCol
                width: parent.width
                spacing: 6

                AetherGlassCard {
                    visible: netPopup.availableWifiNetworks.length === 0
                        && (AetherBridge.wifiActiveSsid.length === 0 || AetherBridge.wifiScanning || AetherBridge.wifiLoading)
                    Layout.fillWidth: true
                    implicitHeight: 46
                    cardRadius: 10
                    padding: 10

                    Text {
                        anchors.centerIn: parent
                        text: (AetherBridge.wifiScanning || AetherBridge.wifiLoading)
                            ? AetherI18n.t("wifi_scanning")
                            : AetherI18n.t("wifi_empty")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }

                Repeater {
                    model: netPopup.availableWifiNetworks

                    AetherGlassCard {
                        id: netCard
                        required property var modelData
                        readonly property string ssid: netCard.modelData ? String(netCard.modelData.ssid || "") : ""
                        readonly property bool inUse: Boolean(netCard.modelData && netCard.modelData.in_use)
                        readonly property bool saved: Boolean(netCard.modelData && netCard.modelData.saved)
                        readonly property bool secured: Boolean(netCard.modelData && netCard.modelData.secured)
                        readonly property int signal: netCard.modelData ? Number(netCard.modelData.signal || 0) : 0
                        readonly property bool isExpanded: netPopup.expandedSsid === netCard.ssid
                        readonly property bool isConnecting: AetherBridge.wifiConnectingSsid === netCard.ssid
                        readonly property bool hasRowError: AetherBridge.wifiAuthErrorSsid === netCard.ssid
                            && AetherBridge.wifiAuthErrorMessage.length > 0

                        Layout.fillWidth: true
                        implicitHeight: rowCol.implicitHeight + 16
                        cardRadius: 10
                        padding: 8
                        active: netCard.inUse || netCard.isExpanded

                        ColumnLayout {
                            id: rowCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            spacing: 8

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8

                                SignalBars {
                                    strength: netCard.signal
                                    highlighted: netCard.inUse
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 1

                                    Text {
                                        Layout.fillWidth: true
                                        text: netCard.ssid
                                        color: AetherBridge.onSurface
                                        font.pixelSize: 12
                                        font.weight: netCard.inUse ? Font.Bold : Font.DemiBold
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        text: {
                                            const parts = []
                                            if (netCard.isConnecting) {
                                                parts.push(AetherI18n.t("net_connecting"))
                                            } else if (netCard.inUse) {
                                                parts.push(AetherI18n.t("net_connected_badge"))
                                            } else if (netCard.saved) {
                                                parts.push(AetherI18n.t("net_saved_badge"))
                                            }
                                            if (netCard.secured) {
                                                const secLabel = netCard.modelData && String(netCard.modelData.security || "").length > 0
                                                    ? String(netCard.modelData.security)
                                                    : "WPA"
                                                parts.push("\uf023 " + secLabel)
                                            } else {
                                                parts.push(AetherI18n.t("net_open_badge"))
                                            }
                                            return parts.join(" · ")
                                        }
                                        color: netCard.inUse ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                        font.pixelSize: 10
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }
                                }

                                Text {
                                    text: netCard.signal + "%"
                                    color: AetherBridge.primary
                                    font.pixelSize: 10
                                    font.bold: true
                                    font.features: ({ "tnum": 1 })
                                }

                                AetherButton {
                                    implicitHeight: 26
                                    fontSize: 10
                                    horizontalPadding: 9
                                    enabledState: !netCard.isConnecting
                                    active: !netCard.inUse && (netCard.saved || !netCard.secured)
                                    text: netCard.inUse
                                        ? AetherI18n.t("net_disconnect")
                                        : AetherI18n.t("net_connect")
                                    onClicked: {
                                        if (netCard.inUse) {
                                            netPopup.clearInlinePassword()
                                            AetherBridge.requestWifiDisconnect(netCard.ssid)
                                        } else if (netCard.saved || !netCard.secured) {
                                            netPopup.clearInlinePassword()
                                            AetherBridge.requestWifiConnect(netCard.ssid, "")
                                        } else if (netCard.isExpanded) {
                                            netPopup.clearInlinePassword()
                                        } else {
                                            netPopup.passwordDraft = ""
                                            netPopup.showPassword = false
                                            AetherBridge.clearWifiAuthError()
                                            netPopup.expandedSsid = netCard.ssid
                                            pwField.forceActiveFocus()
                                        }
                                    }
                                }
                            }

                            ColumnLayout {
                                visible: netCard.isExpanded
                                Layout.fillWidth: true
                                spacing: 6

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 6

                                    Rectangle {
                                        Layout.fillWidth: true
                                        implicitHeight: 30
                                        radius: AetherBridge.isPixelArtTheme ? 3 : 8
                                        color: AetherBridge.glassPillBg
                                        border.width: 1
                                        border.color: pwField.activeFocus ? AetherBridge.primary : AetherBridge.outline

                                        RowLayout {
                                            anchors.fill: parent
                                            anchors.leftMargin: 8
                                            anchors.rightMargin: 6
                                            spacing: 6

                                            TextInput {
                                                id: pwField
                                                Layout.fillWidth: true
                                                color: AetherBridge.onSurface
                                                selectionColor: AetherBridge.primarySubtle
                                                selectedTextColor: AetherBridge.onSurface
                                                font.pixelSize: 11
                                                clip: true
                                                echoMode: netPopup.showPassword ? TextInput.Normal : TextInput.Password
                                                text: netPopup.passwordDraft
                                                onTextEdited: netPopup.passwordDraft = text

                                                Keys.onReturnPressed: function (event) {
                                                    event.accepted = true
                                                    if (netPopup.passwordDraft.length > 0 && !netCard.isConnecting) {
                                                        AetherBridge.requestWifiConnect(netCard.ssid, netPopup.passwordDraft)
                                                    }
                                                }
                                                Keys.onEnterPressed: function (event) {
                                                    event.accepted = true
                                                    if (netPopup.passwordDraft.length > 0 && !netCard.isConnecting) {
                                                        AetherBridge.requestWifiConnect(netCard.ssid, netPopup.passwordDraft)
                                                    }
                                                }
                                                Keys.onEscapePressed: function (event) {
                                                    event.accepted = true
                                                    netPopup.clearInlinePassword()
                                                }

                                                Text {
                                                    visible: pwField.text.length === 0
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: AetherI18n.t("net_password_ph")
                                                    color: AetherBridge.onSurfaceMuted
                                                    font.pixelSize: 11
                                                }
                                            }

                                            Text {
                                                text: netPopup.showPassword ? "\uf070" : "\uf06e"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11

                                                MouseArea {
                                                    anchors.fill: parent
                                                    anchors.margins: -4
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: netPopup.showPassword = !netPopup.showPassword
                                                }
                                            }
                                        }
                                    }

                                    AetherButton {
                                        text: AetherI18n.t("net_connect")
                                        active: true
                                        implicitHeight: 30
                                        fontSize: 10
                                        horizontalPadding: 10
                                        enabledState: netPopup.passwordDraft.length > 0 && !netCard.isConnecting
                                        onClicked: AetherBridge.requestWifiConnect(netCard.ssid, netPopup.passwordDraft)
                                    }

                                    AetherButton {
                                        icon: "\uf00d"
                                        variant: "ghost"
                                        implicitHeight: 30
                                        horizontalPadding: 7
                                        onClicked: netPopup.clearInlinePassword()
                                    }
                                }
                            }

                            Text {
                                visible: netCard.hasRowError
                                Layout.fillWidth: true
                                text: AetherBridge.wifiAuthErrorMessage
                                color: AetherBridge.dangerColor
                                font.pixelSize: 10
                                wrapMode: Text.WordWrap
                            }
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

            AetherButton {
                Layout.fillWidth: true
                enabledState: AetherBridge.netAvailable && AetherBridge.wifiEnabled && !AetherBridge.wifiScanning && !AetherBridge.wifiPowerBusy
                icon: "\uf021"
                text: AetherBridge.wifiScanning ? AetherI18n.t("wifi_scanning") : AetherI18n.t("wifi_refresh")
                implicitHeight: 30
                fontSize: 11
                onClicked: AetherBridge.requestNetworkState(true)
            }

            AetherButton {
                icon: "\uf085"
                text: AetherI18n.t("net_bt_advanced")
                variant: "ghost"
                implicitHeight: 30
                fontSize: 11
                onClicked: {
                    netPopup.clearInlinePassword()
                    AetherBridge.requestOpenExternalManager("network")
                    netPopup.closeRequested()
                }
            }
        }
    }
}
