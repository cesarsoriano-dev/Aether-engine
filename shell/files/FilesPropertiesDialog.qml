pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"

Item {
    id: propLayer

    property var properties: null
    property color safeAccent: AetherBridge.accentLabel
    property int modeBits: 420
    property int cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(10, AetherBridge.effectiveRounding)

    signal closed()
    signal applyPermissions(string path, string modeOctal)

    onPropertiesChanged: {
        if (propLayer.properties && propLayer.properties.permissions_octal) {
            const parsed = parseInt(String(propLayer.properties.permissions_octal), 8)
            if (!isNaN(parsed) && parsed >= 0 && parsed <= 511) {
                propLayer.modeBits = parsed
                octalInput.text = propLayer.formatOctal(parsed)
            }
        }
    }

    function formatOctal(bits) {
        let s = (bits & 511).toString(8)
        while (s.length < 4) {
            s = "0" + s
        }
        return s
    }

    function toggleBit(bitMask) {
        propLayer.modeBits = propLayer.modeBits ^ bitMask
        octalInput.text = propLayer.formatOctal(propLayer.modeBits)
    }

    function formatBytes(val) {
        const n = Math.max(0, Number(val || 0))
        if (n < 1024) return String(Math.round(n)) + " B"
        if (n < 1048576) return (n / 1024).toFixed(1) + " KiB"
        if (n < 1073741824) return (n / 1048576).toFixed(1) + " MiB"
        return (n / 1073741824).toFixed(2) + " GiB"
    }

    function formatTs(unix) {
        const s = Number(unix || 0)
        if (s <= 0) return "-"
        const dt = new Date(s * 1000)
        return Qt.formatDate(dt, "yyyy-MM-dd") + " " + AetherBridge.formatClockShort(dt)
    }

    visible: propLayer.properties !== null
    anchors.fill: parent
    z: 52
    focus: propLayer.visible
    Keys.onEscapePressed: propLayer.closed()

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(
            AetherBridge.surfaceContainerColor.r,
            AetherBridge.surfaceContainerColor.g,
            AetherBridge.surfaceContainerColor.b,
            0.55
        )
        MouseArea {
            anchors.fill: parent
            onClicked: propLayer.closed()
        }
    }

    AetherGlassCard {
        width: Math.min(480, Math.max(320, propLayer.width - 48))
        implicitHeight: propCol.implicitHeight + 28
        anchors.centerIn: parent
        cardRadius: propLayer.cardRadius
        padding: 14
        popoverSurface: true
        showGlow: true

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: {}
        }

        ColumnLayout {
            id: propCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf05a"
                    text: propLayer.properties
                        ? String(propLayer.properties.name || AetherI18n.t("files_properties"))
                        : AetherI18n.t("files_properties")
                    iconColor: propLayer.safeAccent
                    textColor: AetherBridge.onSurface
                    fontSize: 13
                    bold: true
                    fillText: true
                    Layout.fillWidth: true
                }

                AetherButton {
                    implicitWidth: 26; implicitHeight: 26; horizontalPadding: 4; variant: "ghost"
                    icon: "\uf00d"
                    onClicked: propLayer.closed()
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: infoGrid.implicitHeight + 16
                radius: AetherBridge.isPixelArtTheme ? 2 : 6
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.outline

                GridLayout {
                    id: infoGrid
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 8
                    columns: 2
                    columnSpacing: 12
                    rowSpacing: 4

                    Text { text: AetherI18n.t("files_prop_mime"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                    Text {
                        Layout.fillWidth: true; elide: Text.ElideRight
                        text: propLayer.properties ? String(propLayer.properties.mime_type || "") : ""
                        color: AetherBridge.onSurface; font.pixelSize: 10
                    }
                    Text { text: AetherI18n.t("files_prop_size"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                    Text {
                        text: propLayer.properties
                            ? (propLayer.formatBytes(propLayer.properties.size_bytes)
                                + (propLayer.properties.is_dir ? (" · " + String(propLayer.properties.item_count) + " " + AetherI18n.t("files_items_label")) : ""))
                            : ""
                        color: AetherBridge.onSurface; font.pixelSize: 10; font.features: ({ "tnum": 1 })
                    }
                    Text { text: AetherI18n.t("files_prop_owner"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                    Text {
                        text: propLayer.properties ? (String(propLayer.properties.owner) + ":" + String(propLayer.properties.group)) : ""
                        color: AetherBridge.onSurface; font.pixelSize: 10
                    }
                    Text { text: AetherI18n.t("files_prop_modified"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                    Text {
                        text: propLayer.properties ? propLayer.formatTs(propLayer.properties.modified_unix) : ""
                        color: AetherBridge.onSurface; font.pixelSize: 10; font.features: ({ "tnum": 1 })
                    }
                    Text {
                        visible: propLayer.properties && Boolean(propLayer.properties.symlink_target)
                        text: "Symlink"
                        color: AetherBridge.onSurfaceMuted; font.pixelSize: 10
                    }
                    Text {
                        visible: propLayer.properties && Boolean(propLayer.properties.symlink_target)
                        Layout.fillWidth: true; elide: Text.ElideMiddle
                        text: propLayer.properties && propLayer.properties.symlink_target ? String(propLayer.properties.symlink_target) : ""
                        color: AetherBridge.onSurface; font.pixelSize: 10
                    }
                }
            }

            ColumnLayout {
                id: volCol
                visible: propLayer.properties && Boolean(propLayer.properties.volume)
                Layout.fillWidth: true
                spacing: 4

                readonly property real usedRatio: {
                    if (!propLayer.properties || !propLayer.properties.volume) return 0.0
                    const total = Number(propLayer.properties.volume.total_bytes || 0)
                    const avail = Number(propLayer.properties.volume.avail_bytes || 0)
                    return total > 0 ? Math.max(0.0, Math.min(1.0, (total - avail) / total)) : 0.0
                }

                Text {
                    text: propLayer.properties && propLayer.properties.volume
                        ? (AetherI18n.t("files_prop_volume") + " " + String(propLayer.properties.volume.mount_point)
                            + " · " + propLayer.formatBytes(propLayer.properties.volume.avail_bytes)
                            + " / " + propLayer.formatBytes(propLayer.properties.volume.total_bytes))
                        : ""
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.features: ({ "tnum": 1 })
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 5
                    radius: AetherBridge.isPixelArtTheme ? 0 : 3
                    color: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.14)
                    Rectangle {
                        width: parent.width * volCol.usedRatio
                        height: parent.height
                        radius: parent.radius
                        color: propLayer.safeAccent
                    }
                }
            }

            Text {
                text: AetherI18n.t("files_prop_permissions")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: true
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 4
                columnSpacing: 6
                rowSpacing: 4

                Text { text: AetherI18n.t("files_perm_owner"); color: AetherBridge.onSurface; font.pixelSize: 10; Layout.fillWidth: true }
                AetherButton { implicitHeight: 24; fontSize: 10; text: "r"; variant: (propLayer.modeBits & 256) ? "primary" : "ghost"; onClicked: propLayer.toggleBit(256) }
                AetherButton { implicitHeight: 24; fontSize: 10; text: "w"; variant: (propLayer.modeBits & 128) ? "primary" : "ghost"; onClicked: propLayer.toggleBit(128) }
                AetherButton { implicitHeight: 24; fontSize: 10; text: "x"; variant: (propLayer.modeBits & 64) ? "primary" : "ghost"; onClicked: propLayer.toggleBit(64) }

                Text { text: AetherI18n.t("files_perm_group"); color: AetherBridge.onSurface; font.pixelSize: 10; Layout.fillWidth: true }
                AetherButton { implicitHeight: 24; fontSize: 10; text: "r"; variant: (propLayer.modeBits & 32) ? "primary" : "ghost"; onClicked: propLayer.toggleBit(32) }
                AetherButton { implicitHeight: 24; fontSize: 10; text: "w"; variant: (propLayer.modeBits & 16) ? "primary" : "ghost"; onClicked: propLayer.toggleBit(16) }
                AetherButton { implicitHeight: 24; fontSize: 10; text: "x"; variant: (propLayer.modeBits & 8) ? "primary" : "ghost"; onClicked: propLayer.toggleBit(8) }

                Text { text: AetherI18n.t("files_perm_other"); color: AetherBridge.onSurface; font.pixelSize: 10; Layout.fillWidth: true }
                AetherButton { implicitHeight: 24; fontSize: 10; text: "r"; variant: (propLayer.modeBits & 4) ? "primary" : "ghost"; onClicked: propLayer.toggleBit(4) }
                AetherButton { implicitHeight: 24; fontSize: 10; text: "w"; variant: (propLayer.modeBits & 2) ? "primary" : "ghost"; onClicked: propLayer.toggleBit(2) }
                AetherButton { implicitHeight: 24; fontSize: 10; text: "x"; variant: (propLayer.modeBits & 1) ? "primary" : "ghost"; onClicked: propLayer.toggleBit(1) }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.preferredWidth: 88
                    implicitHeight: 28
                    radius: AetherBridge.isPixelArtTheme ? 2 : 6
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: octalInput.activeFocus ? propLayer.safeAccent : AetherBridge.outline

                    Controls.TextField {
                        id: octalInput
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.family: "monospace"
                        background: null
                        onTextChanged: {
                            const cleaned = text.trim()
                            if (/^[0-7]{3,4}$/.test(cleaned)) {
                                const v = parseInt(cleaned, 8)
                                if (v >= 0 && v <= 511) {
                                    propLayer.modeBits = v
                                }
                            }
                        }
                    }
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    implicitHeight: 28; fontSize: 11; variant: "ghost"
                    text: AetherI18n.t("files_cancel")
                    onClicked: propLayer.closed()
                }
                AetherButton {
                    implicitHeight: 28; fontSize: 11; variant: "primary"
                    text: AetherI18n.t("files_apply")
                    onClicked: {
                        if (propLayer.properties && propLayer.properties.path) {
                            propLayer.applyPermissions(String(propLayer.properties.path), propLayer.formatOctal(propLayer.modeBits))
                        }
                    }
                }
            }
        }
    }
}
