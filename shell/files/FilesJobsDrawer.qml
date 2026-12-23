pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

AetherGlassCard {
    id: jobsDrawer

    property var jobs: []
    property color safeAccent: AetherBridge.accentLabel
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

    signal pauseJob(int jobId)
    signal resumeJob(int jobId)
    signal cancelJob(int jobId)
    signal dismissAll()

    function formatBytes(val) {
        const n = Math.max(0, Number(val || 0))
        if (n < 1024) return String(Math.round(n)) + " B"
        if (n < 1048576) return (n / 1024).toFixed(1) + " KiB"
        if (n < 1073741824) return (n / 1048576).toFixed(1) + " MiB"
        return (n / 1073741824).toFixed(2) + " GiB"
    }

    function stateLabel(st) {
        if (st === "queued") return AetherI18n.t("files_job_queued")
        if (st === "running") return AetherI18n.t("files_job_running")
        if (st === "paused") return AetherI18n.t("files_job_paused")
        if (st === "conflict") return AetherI18n.t("files_job_conflict")
        if (st === "completed") return AetherI18n.t("files_job_completed")
        if (st === "cancelled") return AetherI18n.t("files_job_cancelled")
        return AetherI18n.t("files_job_failed")
    }

    visible: Array.isArray(jobsDrawer.jobs) && jobsDrawer.jobs.length > 0
    Layout.fillWidth: true
    implicitHeight: Math.min(138, jobsCol.implicitHeight + 16)
    cardRadius: jobsDrawer.rowRadius
    padding: 8
    popoverSurface: true

    ColumnLayout {
        id: jobsCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            AetherIconLabel {
                icon: "\uf0ae"
                text: AetherI18n.t("files_jobs_title") + " (" + String(jobsDrawer.jobs.length) + ")"
                iconColor: jobsDrawer.safeAccent
                textColor: AetherBridge.onSurface
                iconSize: 11
                fontSize: 10
                bold: true
                Layout.fillWidth: true
            }

            AetherButton {
                implicitHeight: 22
                horizontalPadding: 8
                fontSize: 10
                variant: "ghost"
                icon: "\uf00d"
                text: AetherI18n.t("files_jobs_dismiss")
                onClicked: jobsDrawer.dismissAll()
            }
        }

        Repeater {
            model: jobsDrawer.jobs.slice(0, 3)

            Rectangle {
                id: jobRow
                required property var modelData
                readonly property string st: String(jobRow.modelData.state || "")
                readonly property bool isActive: st === "running" || st === "queued" || st === "paused"
                readonly property real ratio: Number(jobRow.modelData.bytes_total || 0) > 0
                    ? Math.max(0.0, Math.min(1.0, Number(jobRow.modelData.bytes_done || 0) / Number(jobRow.modelData.bytes_total)))
                    : (st === "completed" ? 1.0 : 0.0)
                Layout.fillWidth: true
                implicitHeight: 34
                radius: AetherBridge.isPixelArtTheme ? 2 : 6
                color: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.05)
                border.width: 1
                border.color: st === "failed" ? AetherBridge.dangerColor : AetherBridge.outline

                ColumnLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 6
                    anchors.topMargin: 4
                    anchors.bottomMargin: 4
                    spacing: 3

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: String(jobRow.modelData.label || "") + " · " + jobsDrawer.stateLabel(jobRow.st)
                                + (jobRow.modelData.error ? (" · " + String(jobRow.modelData.error)) : "")
                            color: jobRow.st === "failed" ? AetherBridge.dangerColor : AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: true
                        }

                        Text {
                            text: jobsDrawer.formatBytes(jobRow.modelData.bytes_done)
                                + (Number(jobRow.modelData.bytes_total || 0) > 0
                                    ? (" / " + jobsDrawer.formatBytes(jobRow.modelData.bytes_total))
                                    : "")
                                + (Number(jobRow.modelData.speed_bytes_per_sec || 0) > 0
                                    ? (" · " + jobsDrawer.formatBytes(jobRow.modelData.speed_bytes_per_sec) + "/s")
                                    : "")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            font.features: ({ "tnum": 1 })
                        }

                        AetherButton {
                            visible: jobRow.st === "running"
                            implicitWidth: 22; implicitHeight: 20; horizontalPadding: 3; fontSize: 9; variant: "ghost"
                            icon: "\uf04c"
                            onClicked: jobsDrawer.pauseJob(Number(jobRow.modelData.id))
                        }
                        AetherButton {
                            visible: jobRow.st === "paused"
                            implicitWidth: 22; implicitHeight: 20; horizontalPadding: 3; fontSize: 9; variant: "ghost"
                            icon: "\uf04b"
                            onClicked: jobsDrawer.resumeJob(Number(jobRow.modelData.id))
                        }
                        AetherButton {
                            visible: jobRow.isActive || jobRow.st === "conflict"
                            implicitWidth: 22; implicitHeight: 20; horizontalPadding: 3; fontSize: 9; variant: "danger"
                            icon: "\uf00d"
                            onClicked: jobsDrawer.cancelJob(Number(jobRow.modelData.id))
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 3
                        radius: AetherBridge.isPixelArtTheme ? 0 : 2
                        color: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.14)

                        Rectangle {
                            width: parent.width * jobRow.ratio
                            height: parent.height
                            radius: parent.radius
                            color: jobRow.st === "failed" ? AetherBridge.dangerColor : jobsDrawer.safeAccent
                        }
                    }
                }
            }
        }
    }
}
