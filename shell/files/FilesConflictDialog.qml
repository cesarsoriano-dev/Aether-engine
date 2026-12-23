pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

Item {
    id: conflictLayer

    property var activeJob: null
    property bool applyToAll: false
    property color safeAccent: AetherBridge.accentLabel
    readonly property real primaryLum: 0.2126 * AetherBridge.primary.r + 0.7152 * AetherBridge.primary.g + 0.0722 * AetherBridge.primary.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property real textLum: 0.2126 * AetherBridge.onSurface.r + 0.7152 * AetherBridge.onSurface.g + 0.0722 * AetherBridge.onSurface.b
    readonly property color checkBg: Math.abs(conflictLayer.primaryLum - conflictLayer.surfaceLum) < 0.24 ? AetherBridge.onSurface : AetherBridge.primary
    readonly property real checkBgLum: 0.2126 * conflictLayer.checkBg.r + 0.7152 * conflictLayer.checkBg.g + 0.0722 * conflictLayer.checkBg.b
    readonly property color checkFg: Math.abs(conflictLayer.checkBgLum - conflictLayer.textLum) >= Math.abs(conflictLayer.checkBgLum - conflictLayer.surfaceLum) ? AetherBridge.onSurface : AetherBridge.surfaceColor
    property int cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(10, AetherBridge.effectiveRounding)

    signal resolved(int jobId, string resolution, bool applyAll)
    signal cancelled(int jobId)

    readonly property var promptData: activeJob && activeJob.conflict ? activeJob.conflict : null

    function formatBytes(val) {
        const n = Math.max(0, Number(val || 0))
        if (n < 1024) return String(Math.round(n)) + " B"
        if (n < 1048576) return (n / 1024).toFixed(1) + " KiB"
        return (n / 1048576).toFixed(1) + " MiB"
    }

    function formatTs(unix) {
        const s = Number(unix || 0)
        if (s <= 0) return "-"
        const dt = new Date(s * 1000)
        return Qt.formatDate(dt, "yyyy-MM-dd") + " " + AetherBridge.formatClockShort(dt)
    }

    visible: conflictLayer.promptData !== null
    anchors.fill: parent
    z: 55
    focus: conflictLayer.visible
    Keys.onEscapePressed: {
        if (conflictLayer.activeJob) {
            conflictLayer.cancelled(Number(conflictLayer.activeJob.id))
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(
            AetherBridge.surfaceContainerColor.r,
            AetherBridge.surfaceContainerColor.g,
            AetherBridge.surfaceContainerColor.b,
            0.56
        )
    }

    AetherGlassCard {
        width: Math.min(500, Math.max(320, conflictLayer.width - 48))
        implicitHeight: conflictCol.implicitHeight + 28
        anchors.centerIn: parent
        cardRadius: conflictLayer.cardRadius
        padding: 14
        popoverSurface: true
        showGlow: true
        customBorderColor: AetherBridge.warningColor

        ColumnLayout {
            id: conflictCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherIconLabel {
                icon: "\uf071"
                text: AetherI18n.t("files_conflict_title")
                iconColor: AetherBridge.warningColor
                textColor: AetherBridge.onSurface
                iconSize: 15
                fontSize: 13
                bold: true
            }

            Text {
                Layout.fillWidth: true
                elide: Text.ElideMiddle
                text: conflictLayer.promptData ? String(conflictLayer.promptData.name || "") : ""
                color: AetherBridge.onSurface
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 54
                    radius: AetherBridge.isPixelArtTheme ? 2 : 6
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 2
                        Text { text: AetherI18n.t("files_conflict_source"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                        Text {
                            text: conflictLayer.promptData
                                ? (conflictLayer.formatBytes(conflictLayer.promptData.source_size) + " · " + conflictLayer.formatTs(conflictLayer.promptData.source_modified_unix))
                                : ""
                            color: AetherBridge.onSurface
                            font.pixelSize: 10
                            font.features: ({ "tnum": 1 })
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 54
                    radius: AetherBridge.isPixelArtTheme ? 2 : 6
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 2
                        Text { text: AetherI18n.t("files_conflict_dest"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                        Text {
                            text: conflictLayer.promptData
                                ? (conflictLayer.formatBytes(conflictLayer.promptData.dest_size) + " · " + conflictLayer.formatTs(conflictLayer.promptData.dest_modified_unix))
                                : ""
                            color: AetherBridge.onSurface
                            font.pixelSize: 10
                            font.features: ({ "tnum": 1 })
                        }
                    }
                }
            }

            Item {
                implicitWidth: applyAllRow.implicitWidth + 6
                implicitHeight: 26

                RowLayout {
                    id: applyAllRow
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    Rectangle {
                        implicitWidth: 15
                        implicitHeight: 15
                        radius: AetherBridge.isPixelArtTheme ? 2 : 4
                        color: conflictLayer.applyToAll ? conflictLayer.checkBg : Qt.rgba(0, 0, 0, 0)
                        border.width: 1
                        border.color: conflictLayer.applyToAll
                            ? conflictLayer.checkBg
                            : Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.55)

                        Text {
                            anchors.centerIn: parent
                            visible: conflictLayer.applyToAll
                            text: "\uf00c"
                            font.family: "Symbols Nerd Font"
                            font.pixelSize: 9
                            color: conflictLayer.checkFg
                        }
                    }

                    Text {
                        text: AetherI18n.t("files_conflict_apply_all")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: conflictLayer.applyToAll = !conflictLayer.applyToAll
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                AetherButton {
                    Layout.fillWidth: true
                    implicitHeight: 30
                    fontSize: 11
                    variant: "danger"
                    text: AetherI18n.t("files_conflict_replace")
                    onClicked: {
                        if (conflictLayer.activeJob) {
                            const jid = Number(conflictLayer.activeJob.id)
                            const all = conflictLayer.applyToAll
                            conflictLayer.applyToAll = false
                            conflictLayer.resolved(jid, "replace", all)
                        }
                    }
                }

                AetherButton {
                    Layout.fillWidth: true
                    implicitHeight: 30
                    fontSize: 11
                    variant: "ghost"
                    text: AetherI18n.t("files_conflict_skip")
                    onClicked: {
                        if (conflictLayer.activeJob) {
                            const jid = Number(conflictLayer.activeJob.id)
                            const all = conflictLayer.applyToAll
                            conflictLayer.applyToAll = false
                            conflictLayer.resolved(jid, "skip", all)
                        }
                    }
                }

                AetherButton {
                    Layout.fillWidth: true
                    implicitHeight: 30
                    fontSize: 11
                    variant: "primary"
                    text: AetherI18n.t("files_conflict_keep_both")
                    onClicked: {
                        if (conflictLayer.activeJob) {
                            const jid = Number(conflictLayer.activeJob.id)
                            const all = conflictLayer.applyToAll
                            conflictLayer.applyToAll = false
                            conflictLayer.resolved(jid, "keep_both", all)
                        }
                    }
                }
            }
        }
    }
}
