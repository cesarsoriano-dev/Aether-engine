pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

AetherPopoverHost {
    id: btPopup

    horizontalAlign: "end"
    verticalAlign: "end"
    cardWidth: 384
    cardHeight: Math.min(540, Math.max(190, rootCol.implicitHeight + 36))
    cardPadding: 16
    cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(16, Math.min(22, AetherBridge.geometryRounding))

    function stopScanIfActive() {
        if (AetherBridge.btScanning) {
            AetherBridge.requestBluetoothScan(false)
        }
    }

    function iconForKind(kind) {
        const k = String(kind || "unknown")
        if (k === "headphones") return "\uf025"
        if (k === "speaker") return "\uf028"
        if (k === "keyboard") return "\uf11c"
        if (k === "mouse") return "\uf245"
        if (k === "gamepad") return "\uf11b"
        if (k === "phone") return "\uf3cd"
        if (k === "computer") return "\uf109"
        return "\uf293"
    }

    Component.onCompleted: {
        AetherBridge.requestBluetoothState()
    }

    onCloseRequested: btPopup.stopScanIfActive()

    Component.onDestruction: {
        btPopup.stopScanIfActive()
    }

    ColumnLayout {
        id: rootCol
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
                color: AetherBridge.btPowered ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                border.width: 1
                border.color: AetherBridge.btPowered ? AetherBridge.primary : AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: "\uf293"
                    color: AetherBridge.btPowered ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                    font.pixelSize: 13
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("bt_title")
                    color: AetherBridge.onSurface
                    font.pixelSize: 14
                    font.weight: Font.Bold
                    elide: Text.ElideRight
                }

                Text {
                    Layout.fillWidth: true
                    text: !AetherBridge.btAvailable
                        ? AetherI18n.t("bt_unavailable")
                        : (AetherBridge.btPowered
                            ? (AetherBridge.btAdapterName.length > 0 ? AetherBridge.btAdapterName : AetherI18n.t("bt_status_on"))
                            : AetherI18n.t("bt_status_off"))
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    elide: Text.ElideRight
                }
            }

            AetherSwitch {
                enabledState: AetherBridge.btAvailable && !AetherBridge.btLoading
                checked: AetherBridge.btPowered
                onToggled: function (checked) {
                    AetherBridge.requestToggleBluetoothPower(checked)
                }
            }

            AetherButton {
                icon: "\uf00d"
                variant: "ghost"
                implicitHeight: 28
                horizontalPadding: 8
                onClicked: btPopup.closeRequested()
            }
        }

        AetherGlassCard {
            visible: !AetherBridge.btAvailable || AetherBridge.btError.length > 0
            Layout.fillWidth: true
            implicitHeight: errRow.implicitHeight + 18
            cardRadius: 10
            padding: 9
            customBorderColor: AetherBridge.dangerColor

            RowLayout {
                id: errRow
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
                    text: AetherBridge.btError.length > 0 ? AetherBridge.btError : AetherI18n.t("bt_unavailable")
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }
        }

        AetherGlassCard {
            visible: AetherBridge.btAvailable && !AetherBridge.btPowered
            Layout.fillWidth: true
            implicitHeight: offCol.implicitHeight + 28
            cardRadius: 12
            padding: 14

            ColumnLayout {
                id: offCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 10

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: "\uf293"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 22
                }

                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: AetherI18n.t("bt_disabled_desc")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                AetherButton {
                    Layout.alignment: Qt.AlignHCenter
                    icon: "\uf011"
                    text: AetherI18n.t("bt_enable")
                    active: true
                    implicitHeight: 30
                    onClicked: AetherBridge.requestToggleBluetoothPower(true)
                }
            }
        }

        Flickable {
            visible: AetherBridge.btAvailable && AetherBridge.btPowered
            Layout.fillWidth: true
            implicitHeight: Math.min(310, Math.max(56, devicesCol.implicitHeight))
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick
            contentWidth: width
            contentHeight: devicesCol.implicitHeight

            ColumnLayout {
                id: devicesCol
                width: parent.width
                spacing: 7

                AetherGlassCard {
                    visible: AetherBridge.btDevices.length === 0
                    Layout.fillWidth: true
                    implicitHeight: 46
                    cardRadius: 10
                    padding: 10

                    Text {
                        anchors.centerIn: parent
                        text: AetherBridge.btScanning ? AetherI18n.t("bt_scanning") : AetherI18n.t("bt_empty")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }

                Repeater {
                    model: AetherBridge.btDevices

                    AetherGlassCard {
                        id: devCard
                        required property var modelData
                        readonly property string devMac: devCard.modelData ? String(devCard.modelData.mac || "") : ""
                        readonly property string devName: devCard.modelData ? String(devCard.modelData.name || devCard.devMac) : ""
                        readonly property bool isConnected: Boolean(devCard.modelData && devCard.modelData.connected)
                        readonly property bool isPaired: Boolean(devCard.modelData && devCard.modelData.paired)
                        readonly property bool hasBattery: devCard.modelData !== null
                            && devCard.modelData !== undefined
                            && devCard.modelData.battery_percent !== undefined
                            && devCard.modelData.battery_percent !== null
                        readonly property bool isBusy: AetherBridge.btBusyMac === devCard.devMac
                        readonly property bool hasError: AetherBridge.btDeviceErrorMac === devCard.devMac
                            && AetherBridge.btDeviceErrorMessage.length > 0

                        Layout.fillWidth: true
                        implicitHeight: devCol.implicitHeight + 18
                        cardRadius: 11
                        padding: 9
                        active: devCard.isConnected

                        ColumnLayout {
                            id: devCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            spacing: 6

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8

                                Rectangle {
                                    implicitWidth: 30
                                    implicitHeight: 30
                                    radius: AetherBridge.isPixelArtTheme ? 3 : 9
                                    color: devCard.isConnected ? AetherBridge.primary : AetherBridge.glassPillBg
                                    border.width: 1
                                    border.color: devCard.isConnected ? AetherBridge.primary : AetherBridge.outline

                                    Text {
                                        anchors.centerIn: parent
                                        text: btPopup.iconForKind(devCard.modelData.kind)
                                        color: devCard.isConnected ? AetherBridge.surfaceColor : AetherBridge.primary
                                        font.pixelSize: 12
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 1

                                    Text {
                                        Layout.fillWidth: true
                                        text: devCard.devName
                                        color: AetherBridge.onSurface
                                        font.pixelSize: 12
                                        font.weight: devCard.isConnected ? Font.Bold : Font.DemiBold
                                        elide: Text.ElideRight
                                    }

                                    RowLayout {
                                        spacing: 6

                                        Text {
                                            text: devCard.isBusy
                                                ? AetherI18n.t("bt_connecting")
                                                : (devCard.isConnected
                                                    ? AetherI18n.t("bt_connected")
                                                    : (devCard.isPaired ? AetherI18n.t("bt_paired_badge") : AetherI18n.t("bt_available_badge")))
                                            color: devCard.isConnected ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                            font.pixelSize: 10
                                        }

                                        Text {
                                            visible: devCard.hasBattery
                                            text: "\uf240 " + String(devCard.modelData.battery_percent) + "%"
                                            color: AetherBridge.primary
                                            font.pixelSize: 10
                                            font.bold: true
                                            font.features: ({ "tnum": 1 })
                                        }
                                    }
                                }

                                AetherButton {
                                    implicitHeight: 26
                                    fontSize: 10
                                    horizontalPadding: 9
                                    enabledState: !devCard.isBusy
                                    active: !devCard.isConnected && devCard.isPaired
                                    text: devCard.isConnected
                                        ? AetherI18n.t("bt_disconnect")
                                        : (devCard.isPaired ? AetherI18n.t("bt_connect") : AetherI18n.t("bt_pair"))
                                    onClicked: {
                                        if (devCard.isConnected) {
                                            AetherBridge.requestBluetoothDisconnect(devCard.devMac)
                                        } else if (devCard.isPaired) {
                                            AetherBridge.requestBluetoothConnect(devCard.devMac)
                                        } else {
                                            AetherBridge.requestBluetoothPair(devCard.devMac)
                                        }
                                    }
                                }

                                AetherButton {
                                    visible: devCard.isPaired
                                    icon: "\uf1f8"
                                    variant: "ghost"
                                    implicitHeight: 26
                                    horizontalPadding: 6
                                    enabledState: !devCard.isBusy
                                    onClicked: AetherBridge.requestBluetoothRemove(devCard.devMac)
                                }
                            }

                            Text {
                                visible: devCard.hasError
                                Layout.fillWidth: true
                                text: AetherBridge.btDeviceErrorMessage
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
            visible: Array.isArray(AetherBridge.btPeripherals) && AetherBridge.btPeripherals.length > 0
            Layout.fillWidth: true
            implicitHeight: 1
            color: AetherBridge.outline
        }

        ColumnLayout {
            visible: Array.isArray(AetherBridge.btPeripherals) && AetherBridge.btPeripherals.length > 0
            Layout.fillWidth: true
            spacing: 6

            Text {
                Layout.fillWidth: true
                text: AetherI18n.t("bt_peripherals_section")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.weight: Font.Bold
            }

            Repeater {
                model: AetherBridge.btPeripherals

                AetherGlassCard {
                    id: periphCard
                    required property var modelData
                    readonly property bool isCharging: Boolean(periphCard.modelData && periphCard.modelData.charging)
                    Layout.fillWidth: true
                    implicitHeight: periphRow.implicitHeight + 14
                    cardRadius: 10
                    padding: 7

                    RowLayout {
                        id: periphRow
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        spacing: 8

                        Text {
                            text: btPopup.iconForKind(periphCard.modelData.kind)
                            color: AetherBridge.primary
                            font.pixelSize: 11
                        }

                        Text {
                            Layout.fillWidth: true
                            text: String(periphCard.modelData.model || periphCard.modelData.kind || "")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }

                        Text {
                            text: (periphCard.isCharging ? "\uf0e7 " : "\uf240 ") + String(periphCard.modelData.percent || 0) + "%"
                                + (periphCard.isCharging ? " · " + AetherI18n.t("bt_charging") : "")
                            color: AetherBridge.primary
                            font.pixelSize: 10
                            font.bold: true
                            font.features: ({ "tnum": 1 })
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
                enabledState: AetherBridge.btAvailable && AetherBridge.btPowered
                active: AetherBridge.btScanning
                icon: AetherBridge.btScanning ? "\uf04d" : "\uf002"
                text: AetherBridge.btScanning ? AetherI18n.t("bt_stop_scan") : AetherI18n.t("bt_scan")
                implicitHeight: 30
                fontSize: 11
                onClicked: AetherBridge.requestBluetoothScan(!AetherBridge.btScanning)
            }

            AetherButton {
                icon: "\uf085"
                text: AetherI18n.t("net_bt_advanced")
                variant: "ghost"
                implicitHeight: 30
                fontSize: 11
                onClicked: {
                    btPopup.stopScanIfActive()
                    AetherBridge.requestOpenExternalManager("bluetooth")
                    btPopup.closeRequested()
                }
            }
        }
    }
}
