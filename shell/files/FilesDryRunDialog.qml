pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"

Item {
    id: dryLayer

    property var simulation: null
    property var pendingSources: []
    property color safeAccent: AetherBridge.accentLabel
    property int cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(10, AetherBridge.effectiveRounding)
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 7

    signal cancelled()
    signal executeRequested(var sources, string destDir, bool isMove)

    function formatBytes(val) {
        const n = Math.max(0, Number(val || 0))
        if (n < 1024) return String(Math.round(n)) + " B"
        if (n < 1048576) return (n / 1024).toFixed(1) + " KiB"
        if (n < 1073741824) return (n / 1048576).toFixed(1) + " MiB"
        return (n / 1073741824).toFixed(2) + " GiB"
    }

    function copyCommand(cmd) {
        clipHelper.text = String(cmd || "")
        clipHelper.selectAll()
        clipHelper.copy()
    }

    visible: dryLayer.simulation !== null
    anchors.fill: parent
    z: 56
    focus: dryLayer.visible
    Keys.onEscapePressed: dryLayer.cancelled()

    TextInput { id: clipHelper; visible: false }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(
            AetherBridge.surfaceContainerColor.r,
            AetherBridge.surfaceContainerColor.g,
            AetherBridge.surfaceContainerColor.b,
            0.56
        )
        MouseArea {
            anchors.fill: parent
            onClicked: dryLayer.cancelled()
        }
    }

    AetherGlassCard {
        width: Math.min(560, Math.max(360, dryLayer.width - 48))
        implicitHeight: Math.min(dryLayer.height - 48, col.implicitHeight + 28)
        anchors.centerIn: parent
        cardRadius: dryLayer.cardRadius
        padding: 14
        popoverSurface: true
        showGlow: true

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: {}
        }

        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                AetherIconLabel {
                    icon: "\uf0e7"
                    text: AetherI18n.t("files_dryrun_title")
                    iconColor: dryLayer.safeAccent
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    fillText: true
                    Layout.fillWidth: true
                }
                AetherButton {
                    implicitWidth: 26; implicitHeight: 26; horizontalPadding: 3; variant: "ghost"
                    icon: "\uf00d"
                    onClicked: dryLayer.cancelled()
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: summaryGrid.implicitHeight + 16
                radius: dryLayer.rowRadius
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.outline

                GridLayout {
                    id: summaryGrid
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 8
                    columns: 2
                    columnSpacing: 12
                    rowSpacing: 4

                    Text { text: AetherI18n.t("files_dryrun_items"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                    Text {
                        text: dryLayer.simulation
                            ? (String(dryLayer.simulation.file_count || 0) + " / " + String(dryLayer.simulation.dir_count || 0)
                                + (dryLayer.simulation.truncated ? " (+)" : ""))
                            : ""
                        color: AetherBridge.onSurface; font.pixelSize: 10; font.bold: true
                        font.features: ({ "tnum": 1 })
                    }
                    Text { text: AetherI18n.t("files_dryrun_bytes"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                    Text {
                        text: dryLayer.simulation ? dryLayer.formatBytes(dryLayer.simulation.total_bytes) : ""
                        color: AetherBridge.onSurface; font.pixelSize: 10; font.bold: true
                        font.features: ({ "tnum": 1 })
                    }
                    Text { text: AetherI18n.t("files_dryrun_free"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                    Text {
                        text: dryLayer.simulation && dryLayer.simulation.free_bytes !== undefined && dryLayer.simulation.free_bytes !== null
                            ? dryLayer.formatBytes(dryLayer.simulation.free_bytes)
                            : "-"
                        color: dryLayer.simulation && !dryLayer.simulation.has_enough_space
                            ? AetherBridge.dangerColor
                            : AetherBridge.onSurface
                        font.pixelSize: 10; font.bold: true
                        font.features: ({ "tnum": 1 })
                    }
                }
            }

            ColumnLayout {
                visible: dryLayer.simulation && Array.isArray(dryLayer.simulation.collisions) && dryLayer.simulation.collisions.length > 0
                Layout.fillWidth: true
                spacing: 4

                Text {
                    text: AetherI18n.t("files_dryrun_collisions") + " (" + String(dryLayer.simulation ? dryLayer.simulation.collisions.length : 0) + ")"
                    color: AetherBridge.warningColor
                    font.pixelSize: 10
                    font.bold: true
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: dryLayer.simulation && Array.isArray(dryLayer.simulation.collisions)
                        ? dryLayer.simulation.collisions.slice(0, 8).join(", ")
                        : ""
                    color: AetherBridge.onSurface
                    font.pixelSize: 10
                }
            }

            Repeater {
                model: dryLayer.simulation && Array.isArray(dryLayer.simulation.warnings) ? dryLayer.simulation.warnings : []
                Text {
                    required property var modelData
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "⚠ " + String(modelData)
                    color: AetherBridge.dangerColor
                    font.pixelSize: 10
                    font.bold: true
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Text {
                    text: AetherI18n.t("files_term_equiv")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 30
                        radius: dryLayer.rowRadius
                        color: AetherBridge.surfaceContainer
                        border.width: 1
                        border.color: AetherBridge.outline
                        Controls.TextField {
                            anchors.fill: parent
                            anchors.leftMargin: 6
                            anchors.rightMargin: 6
                            readOnly: true
                            text: dryLayer.simulation ? String(dryLayer.simulation.equivalent_command || "") : ""
                            color: AetherBridge.onSurface
                            font.family: "monospace"
                            font.pixelSize: 10
                            background: null
                        }
                    }
                    AetherButton {
                        implicitHeight: 28; horizontalPadding: 8; fontSize: 10; variant: "ghost"
                        icon: "\uf0c5"; text: AetherI18n.t("files_copy")
                        onClicked: {
                            if (dryLayer.simulation) {
                                dryLayer.copyCommand(dryLayer.simulation.equivalent_command)
                            }
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Item { Layout.fillWidth: true }
                AetherButton {
                    implicitHeight: 30; fontSize: 11; variant: "ghost"
                    text: AetherI18n.t("files_cancel")
                    onClicked: dryLayer.cancelled()
                }
                AetherButton {
                    implicitHeight: 30; fontSize: 11; variant: "primary"
                    text: AetherI18n.t("files_dryrun_execute")
                    enabledState: Boolean(dryLayer.simulation && dryLayer.simulation.has_enough_space && dryLayer.pendingSources.length > 0)
                    onClicked: {
                        if (dryLayer.simulation) {
                            dryLayer.executeRequested(
                                dryLayer.pendingSources.slice(),
                                String(dryLayer.simulation.dest_dir || ""),
                                Boolean(dryLayer.simulation.is_move)
                            )
                        }
                    }
                }
            }
        }
    }
}
