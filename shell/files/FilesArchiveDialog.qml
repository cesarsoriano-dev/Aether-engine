pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"

Item {
    id: archiveLayer

    property var targetPaths: []
    property var capabilities: ({ zip: true, tar: true, gzip: true, xz: true, zstd: true, seven_z: true })
    property string selectedFormat: "tar_zst"
    property color safeAccent: AetherBridge.accentLabel
    property int cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(10, AetherBridge.effectiveRounding)

    signal cancelled()
    signal createRequested(var sources, string archiveName, string format)

    readonly property var formatOptions: [
        { id: "zip", label: "ZIP (.zip)", ok: Boolean(archiveLayer.capabilities && archiveLayer.capabilities.zip) },
        { id: "tar_gz", label: "TAR.GZ", ok: Boolean(archiveLayer.capabilities && archiveLayer.capabilities.tar && archiveLayer.capabilities.gzip) },
        { id: "tar_xz", label: "TAR.XZ", ok: Boolean(archiveLayer.capabilities && archiveLayer.capabilities.tar && archiveLayer.capabilities.xz) },
        { id: "tar_zst", label: "TAR.ZST", ok: Boolean(archiveLayer.capabilities && archiveLayer.capabilities.tar && archiveLayer.capabilities.zstd) },
        { id: "seven_z", label: "7Z (.7z)", ok: Boolean(archiveLayer.capabilities && archiveLayer.capabilities.seven_z) }
    ]

    onTargetPathsChanged: {
        if (archiveLayer.targetPaths.length > 0) {
            const first = String(archiveLayer.targetPaths[0])
            const base = first.split("/").pop() || "archive"
            nameField.text = base
            nameField.forceActiveFocus()
            nameField.selectAll()
        }
    }

    visible: archiveLayer.targetPaths.length > 0
    anchors.fill: parent
    z: 53
    focus: archiveLayer.visible
    Keys.onEscapePressed: archiveLayer.cancelled()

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
            onClicked: archiveLayer.cancelled()
        }
    }

    AetherGlassCard {
        width: Math.min(440, Math.max(300, archiveLayer.width - 48))
        implicitHeight: arcCol.implicitHeight + 28
        anchors.centerIn: parent
        cardRadius: archiveLayer.cardRadius
        padding: 14
        popoverSurface: true
        showGlow: true

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: {}
        }

        ColumnLayout {
            id: arcCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherIconLabel {
                icon: "\uf1c6"
                text: AetherI18n.t("files_compress")
                iconColor: archiveLayer.safeAccent
                textColor: AetherBridge.onSurface
                fontSize: 13
                bold: true
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 30
                radius: AetherBridge.isPixelArtTheme ? 2 : 6
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: nameField.activeFocus ? archiveLayer.safeAccent : AetherBridge.outline

                Controls.TextField {
                    id: nameField
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    placeholderText: AetherI18n.t("files_archive_name_ph")
                    color: AetherBridge.onSurface
                    placeholderTextColor: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    background: null
                    onAccepted: {
                        const clean = text.trim()
                        if (clean.length > 0) {
                            archiveLayer.createRequested(archiveLayer.targetPaths.slice(), clean, archiveLayer.selectedFormat)
                        }
                    }
                }
            }

            Flow {
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: archiveLayer.formatOptions

                    AetherButton {
                        id: fmtBtn
                        required property var modelData
                        implicitHeight: 26
                        horizontalPadding: 10
                        fontSize: 10
                        enabledState: Boolean(fmtBtn.modelData.ok)
                        variant: archiveLayer.selectedFormat === fmtBtn.modelData.id ? "primary" : "ghost"
                        text: String(fmtBtn.modelData.label)
                        onClicked: archiveLayer.selectedFormat = String(fmtBtn.modelData.id)
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Item { Layout.fillWidth: true }

                AetherButton {
                    implicitHeight: 28; fontSize: 11; variant: "ghost"
                    text: AetherI18n.t("files_cancel")
                    onClicked: archiveLayer.cancelled()
                }
                AetherButton {
                    implicitHeight: 28; fontSize: 11; variant: "primary"
                    text: AetherI18n.t("files_compress")
                    onClicked: {
                        const clean = nameField.text.trim()
                        if (clean.length > 0) {
                            archiveLayer.createRequested(archiveLayer.targetPaths.slice(), clean, archiveLayer.selectedFormat)
                        }
                    }
                }
            }
        }
    }
}
