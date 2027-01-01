pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

AetherGlassCard {
    id: card

    required property string normalizedProfileKey
    property int copiedDevPort: 0

    readonly property var vpnList: Array.isArray(AetherBridge.devPowerVpnConnections)
        ? AetherBridge.devPowerVpnConnections
        : []
    readonly property var primaryVpn: card.vpnList.length > 0 ? card.vpnList[0] : null
    readonly property var portList: (Array.isArray(AetherBridge.devPowerActivePorts) && AetherBridge.devPowerActivePorts.length > 0)
        ? AetherBridge.devPowerActivePorts
        : (Array.isArray(AetherBridge.localDevPorts) ? AetherBridge.localDevPorts : [])
    readonly property int chipRadius: AetherBridge.edition.prefersFlatSurface
        ? 3
        : (AetherBridge.isPixelArtTheme ? 3 : 6)

    Layout.fillWidth: true
    implicitHeight: contentCol.implicitHeight + 18
    cardRadius: AetherBridge.edition.prefersFlatSurface ? 4 : 12
    padding: 9

    function refreshAll() {
        card.copiedDevPort = 0
        AetherBridge.requestDevPowerSnapshot()
    }

    function copyPortUrl(portNum) {
        const p = Number(portNum || 0)
        if (!(p > 0)) {
            return
        }
        clipHelper.text = "http://127.0.0.1:" + p
        clipHelper.selectAll()
        clipHelper.copy()
        card.copiedDevPort = p
    }

    TextInput {
        id: clipHelper
        visible: false
        readOnly: false
    }

    ColumnLayout {
        id: contentCol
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
                icon: "\uf021"
                variant: "ghost"
                implicitHeight: 22
                horizontalPadding: 6
                onClicked: card.refreshAll()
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
                    variant: card.normalizedProfileKey === profileBtn.modelData.key ? "primary" : "ghost"
                    implicitHeight: 24
                    fontSize: 10
                    horizontalPadding: 6
                    onClicked: AetherBridge.requestSetPerformanceProfile(profileBtn.modelData.key)
                }
            }
        }

        Rectangle {
            visible: card.primaryVpn !== null
            Layout.fillWidth: true
            implicitHeight: 28
            radius: card.chipRadius
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: (card.primaryVpn && card.primaryVpn.active) ? AetherBridge.safeAccent : AetherBridge.outline

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 8
                anchors.rightMargin: 6
                spacing: 6

                Rectangle {
                    implicitWidth: 7
                    implicitHeight: 7
                    radius: 4
                    color: (card.primaryVpn && card.primaryVpn.active) ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                }

                Text {
                    Layout.fillWidth: true
                    text: card.primaryVpn ? String(card.primaryVpn.name || card.primaryVpn.id || "") : ""
                    color: AetherBridge.onSurface
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }

                AetherButton {
                    text: (card.primaryVpn && card.primaryVpn.active)
                        ? AetherI18n.t("net_vpn_active")
                        : AetherI18n.t("net_vpn_inactive")
                    variant: (card.primaryVpn && card.primaryVpn.active) ? "primary" : "ghost"
                    implicitHeight: 20
                    fontSize: 9
                    horizontalPadding: 8
                    enabled: !AetherBridge.devPowerVpnBusy
                    onClicked: {
                        if (!card.primaryVpn) {
                            return
                        }
                        AetherBridge.requestToggleVpnWithBackend(
                            String(card.primaryVpn.backend || "network_manager"),
                            String(card.primaryVpn.id || card.primaryVpn.name || ""),
                            !Boolean(card.primaryVpn.active)
                        )
                    }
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
                visible: card.portList.length === 0
                text: AetherI18n.t("cc_dev_ports_none")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                height: 22
                verticalAlignment: Text.AlignVCenter
            }

            Repeater {
                model: card.portList

                AetherButton {
                    id: portChip
                    required property var modelData
                    readonly property int portValue: Number(portChip.modelData.port || 0)
                    readonly property string procName: portChip.modelData.process_name
                        ? String(portChip.modelData.process_name)
                        : ""
                    readonly property bool isCopied: card.copiedDevPort === portChip.portValue
                    text: portChip.isCopied
                        ? (":" + portChip.portValue + " " + AetherI18n.t("cc_port_copied"))
                        : (portChip.procName.length > 0
                            ? (":" + portChip.portValue + " " + portChip.procName)
                            : (":" + portChip.portValue))
                    variant: portChip.isCopied ? "primary" : "ghost"
                    implicitHeight: 22
                    fontSize: 10
                    horizontalPadding: 7
                    onClicked: card.copyPortUrl(portChip.portValue)
                }
            }
        }
    }
}
