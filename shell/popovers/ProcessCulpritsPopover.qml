pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

AetherPopoverHost {
    id: procPopup

    panelShaderEnabled: true
    horizontalAlign: "start"
    verticalAlign: "end"
    barClearance: 10
    cardWidth: 348
    cardHeight: Math.max(220, mainCol.implicitHeight + procPopup.cardPadding * 2 + 4)
    cardPadding: 14
    cardRadius: AetherBridge.edition.prefersFlatSurface
        ? 4
        : (AetherBridge.isPixelArtTheme ? 4 : Math.max(14, Math.min(20, AetherBridge.geometryRounding)))

    property int pendingKillPid: -1
    readonly property int animMs: AetherBridge.edition.isCrispInstantMotion ? 0 : AetherBridge.effectiveMotionMs
    readonly property int rowRadius: AetherBridge.edition.prefersFlatSurface
        ? 3
        : (AetherBridge.isPixelArtTheme ? 3 : 8)

    Timer {
        id: refreshTimer
        interval: 2000
        repeat: true
        running: procPopup.visible
        triggeredOnStart: true
        onTriggered: AetherBridge.requestTopProcesses(3)
    }

    function formatCpu(entry) {
        if (entry.cpu_percent !== undefined && entry.cpu_percent !== null) {
            return Number(entry.cpu_percent).toFixed(1) + "%"
        }
        return (Number(entry.cpu_percent_tenths || 0) / 10).toFixed(1) + "%"
    }

    function formatMem(entry) {
        if (entry.rss_mib !== undefined && entry.rss_mib !== null) {
            return Number(entry.rss_mib).toFixed(1) + " MiB"
        }
        return (Number(entry.rss_kib || 0) / 1024).toFixed(1) + " MiB"
    }

    function statusBannerText() {
        const st = AetherBridge.lastProcessSignalStatus
        if (st === "signaled") {
            return AetherI18n.t("procs_status_signaled")
        }
        if (st === "protected") {
            return AetherI18n.t("procs_status_protected")
        }
        if (st === "exited") {
            return AetherI18n.t("procs_status_exited")
        }
        return ""
    }

    component CulpritRow: Rectangle {
        id: rowItem
        required property var modelData
        required property bool memPrimary

        readonly property int rowPid: Number(rowItem.modelData.pid || 0)
        readonly property string rowName: String(rowItem.modelData.name || "unknown")
        readonly property bool isProtected: Boolean(rowItem.modelData.protected)
        readonly property bool confirmingKill: procPopup.pendingKillPid === rowItem.rowPid

        Layout.fillWidth: true
        implicitHeight: 34
        radius: procPopup.rowRadius
        color: AetherBridge.glassPillBg
        border.width: 1
        border.color: rowItem.confirmingKill ? AetherBridge.dangerColor : AetherBridge.outline

        Behavior on border.color {
            enabled: procPopup.animMs > 0
            ColorAnimation { duration: procPopup.animMs }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 8
            anchors.rightMargin: 6
            spacing: 6

            Text {
                visible: rowItem.isProtected
                text: "\uf3ed"
                color: AetherBridge.primary
                font.pixelSize: 11
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0

                Text {
                    Layout.fillWidth: true
                    text: rowItem.rowName
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }

                Text {
                    text: "PID " + rowItem.rowPid
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                    font.features: ({ "tnum": 1 })
                }
            }

            Text {
                text: rowItem.memPrimary ? procPopup.formatMem(rowItem.modelData) : procPopup.formatCpu(rowItem.modelData)
                color: rowItem.memPrimary ? AetherBridge.secondary : AetherBridge.safeAccent
                font.pixelSize: 11
                font.bold: true
                font.features: ({ "tnum": 1 })
            }

            Rectangle {
                visible: !rowItem.confirmingKill
                implicitWidth: stopLabel.implicitWidth + 10
                implicitHeight: 22
                radius: procPopup.rowRadius
                color: rowItem.isProtected
                    ? "transparent"
                    : (stopArea.containsMouse ? AetherBridge.warningColor : AetherBridge.surfaceContainer)
                border.width: 1
                border.color: rowItem.isProtected ? AetherBridge.outline : AetherBridge.warningColor
                opacity: rowItem.isProtected ? 0.45 : 1.0

                Text {
                    id: stopLabel
                    anchors.centerIn: parent
                    text: rowItem.isProtected ? AetherI18n.t("procs_protected_badge") : AetherI18n.t("procs_btn_stop")
                    color: rowItem.isProtected ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                    font.pixelSize: 9
                    font.weight: Font.DemiBold
                }

                MouseArea {
                    id: stopArea
                    anchors.fill: parent
                    enabled: !rowItem.isProtected
                    hoverEnabled: true
                    cursorShape: rowItem.isProtected ? Qt.ArrowCursor : Qt.PointingHandCursor
                    onClicked: AetherBridge.requestSignalProcess(rowItem.rowPid, false)
                }
            }

            Rectangle {
                visible: !rowItem.isProtected && !rowItem.confirmingKill
                implicitWidth: killLabel.implicitWidth + 10
                implicitHeight: 22
                radius: procPopup.rowRadius
                color: killArea.containsMouse ? AetherBridge.dangerColor : AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.dangerColor

                Text {
                    id: killLabel
                    anchors.centerIn: parent
                    text: AetherI18n.t("procs_btn_kill")
                    color: AetherBridge.onSurface
                    font.pixelSize: 9
                    font.weight: Font.DemiBold
                }

                MouseArea {
                    id: killArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: procPopup.pendingKillPid = rowItem.rowPid
                }
            }

            Rectangle {
                visible: rowItem.confirmingKill
                implicitWidth: confirmLabel.implicitWidth + 10
                implicitHeight: 22
                radius: procPopup.rowRadius
                color: Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.26)
                border.width: 1
                border.color: AetherBridge.dangerColor

                Text {
                    id: confirmLabel
                    anchors.centerIn: parent
                    text: AetherI18n.t("procs_btn_confirm_kill")
                    color: AetherBridge.onSurface
                    font.pixelSize: 9
                    font.bold: true
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        procPopup.pendingKillPid = -1
                        AetherBridge.requestSignalProcess(rowItem.rowPid, true)
                    }
                }
            }

            Rectangle {
                visible: rowItem.confirmingKill
                implicitWidth: cancelLabel.implicitWidth + 8
                implicitHeight: 22
                radius: procPopup.rowRadius
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    id: cancelLabel
                    anchors.centerIn: parent
                    text: AetherI18n.t("procs_btn_cancel")
                    color: AetherBridge.onSurface
                    font.pixelSize: 9
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: procPopup.pendingKillPid = -1
                }
            }
        }
    }

    ColumnLayout {
        id: mainCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 8

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("procs_popover_title")
            color: AetherBridge.onSurface
            font.pixelSize: 13
            font.bold: true
        }

        Rectangle {
            visible: procPopup.statusBannerText().length > 0
            Layout.fillWidth: true
            implicitHeight: statusText.implicitHeight + 8
            radius: procPopup.rowRadius
            color: AetherBridge.lastProcessSignalStatus === "signaled"
                ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                : Qt.rgba(AetherBridge.warningColor.r, AetherBridge.warningColor.g, AetherBridge.warningColor.b, 0.16)
            border.width: 1
            border.color: AetherBridge.lastProcessSignalStatus === "signaled"
                ? AetherBridge.safeAccent
                : AetherBridge.warningColor

            Text {
                id: statusText
                anchors.centerIn: parent
                text: procPopup.statusBannerText()
                color: AetherBridge.onSurface
                font.pixelSize: 10
                font.weight: Font.DemiBold
            }
        }

        Text {
            text: AetherI18n.t("procs_top_cpu")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
            font.weight: Font.Bold
        }

        Text {
            visible: AetherBridge.topCpuProcesses.length === 0
            text: AetherI18n.t("procs_empty")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
        }

        Repeater {
            model: AetherBridge.topCpuProcesses
            CulpritRow { memPrimary: false }
        }

        Text {
            Layout.topMargin: 4
            text: AetherI18n.t("procs_top_mem")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
            font.weight: Font.Bold
        }

        Text {
            visible: AetherBridge.topMemProcesses.length === 0
            text: AetherI18n.t("procs_empty")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
        }

        Repeater {
            model: AetherBridge.topMemProcesses
            CulpritRow { memPrimary: true }
        }
    }
}
