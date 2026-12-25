pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

AetherGlassCard {
    id: devHudCard

    property bool manageWatch: true
    property bool watchActive: false

    readonly property var snapshot: AetherBridge.devHudSnapshot
    readonly property var portsList: snapshot && Array.isArray(snapshot.listening_ports)
        ? snapshot.listening_ports.slice(0, 8)
        : []
    readonly property var containersList: snapshot && Array.isArray(snapshot.containers)
        ? snapshot.containers
        : []
    readonly property var gitInfo: snapshot && snapshot.git ? snapshot.git : null
    readonly property var buildInfo: AetherBridge.activeBuild
    readonly property bool shouldWatch: devHudCard.manageWatch && devHudCard.visible && AetherBridge.desktopWidgetsActive
    readonly property int chipRadius: AetherBridge.isPixelArtTheme ? 2 : 6

    function syncWatchState() {
        if (devHudCard.shouldWatch && !devHudCard.watchActive) {
            devHudCard.watchActive = true
            AetherBridge.requestSetDevHudWatch(true)
        } else if (!devHudCard.shouldWatch && devHudCard.watchActive) {
            devHudCard.watchActive = false
            AetherBridge.requestSetDevHudWatch(false)
        }
    }

    implicitWidth: 288
    implicitHeight: devHudCol.implicitHeight + 24
    padding: 12
    surfaceVariant: AetherBridge.resolvedWidgetStyle
    glowIntensity: devHudCard.buildInfo && devHudCard.buildInfo.state === "running"
        ? AetherBridge.resolvedGlowLevel
        : "none"

    onShouldWatchChanged: devHudCard.syncWatchState()
    Component.onCompleted: devHudCard.syncWatchState()
    Component.onDestruction: {
        if (devHudCard.watchActive) {
            devHudCard.watchActive = false
            AetherBridge.requestSetDevHudWatch(false)
        }
    }

    ColumnLayout {
        id: devHudCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            AetherIconLabel {
                icon: "\uf121"
                text: AetherI18n.t("wgt_name_dev_hud")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.onSurface
                iconSize: 12
                fontSize: 11
                bold: true
                gap: 6
                fillText: true
                Layout.fillWidth: true
            }

            AetherButton {
                implicitWidth: 26
                implicitHeight: 24
                horizontalPadding: 4
                fontSize: 10
                variant: "ghost"
                icon: "\uf021"
                onClicked: AetherBridge.requestGetDevHudSnapshot()
            }
        }

        Rectangle {
            visible: devHudCard.buildInfo !== null
            Layout.fillWidth: true
            implicitHeight: buildRow.implicitHeight + 10
            radius: devHudCard.chipRadius
            color: {
                if (!devHudCard.buildInfo) {
                    return "transparent"
                }
                if (devHudCard.buildInfo.state === "running") {
                    return AetherBridge.primarySubtle
                }
                return Number(devHudCard.buildInfo.exit_code || 0) === 0
                    ? Qt.rgba(0.16, 0.72, 0.42, 0.16)
                    : Qt.rgba(0.94, 0.27, 0.27, 0.18)
            }
            border.width: 1
            border.color: {
                if (!devHudCard.buildInfo) {
                    return "transparent"
                }
                if (devHudCard.buildInfo.state === "running") {
                    return AetherBridge.primary
                }
                return Number(devHudCard.buildInfo.exit_code || 0) === 0
                    ? Qt.rgba(0.16, 0.72, 0.42, 0.55)
                    : Qt.rgba(0.94, 0.27, 0.27, 0.60)
            }

            RowLayout {
                id: buildRow
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                anchors.leftMargin: 8
                anchors.rightMargin: 8
                spacing: 6

                Text {
                    text: !devHudCard.buildInfo
                        ? ""
                        : (devHudCard.buildInfo.state === "running"
                            ? "\uf085"
                            : (Number(devHudCard.buildInfo.exit_code || 0) === 0 ? "\uf00c" : "\uf00d"))
                    color: !devHudCard.buildInfo
                        ? AetherBridge.onSurfaceMuted
                        : (devHudCard.buildInfo.state === "running"
                            ? AetherBridge.primary
                            : (Number(devHudCard.buildInfo.exit_code || 0) === 0
                                ? "#4ade80"
                                : "#f87171"))
                    font.pixelSize: 11
                }

                Text {
                    Layout.fillWidth: true
                    LayoutMirroring.enabled: false
                    elide: Text.ElideRight
                    text: devHudCard.buildInfo ? ("\u2066" + String(devHudCard.buildInfo.command || "") + "\u2069") : ""
                    color: AetherBridge.onSurface
                    font.pixelSize: 10
                    font.bold: true
                }

                Text {
                    text: !devHudCard.buildInfo
                        ? ""
                        : (devHudCard.buildInfo.state === "running"
                            ? AetherI18n.t("dev_hud_build_running")
                            : ("exit " + String(Number(devHudCard.buildInfo.exit_code || 0))))
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                    font.features: ({ "tnum": 1 })
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3

            Text {
                text: AetherI18n.t("dev_hud_git_title")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 9
                font.bold: true
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 26
                radius: devHudCard.chipRadius
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.outline

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    spacing: 6

                    Text {
                        text: "\uf126"
                        color: devHudCard.gitInfo ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }

                    Text {
                        Layout.fillWidth: true
                        LayoutMirroring.enabled: false
                        elide: Text.ElideMiddle
                        text: devHudCard.gitInfo
                            ? ("\u2066" + String(devHudCard.gitInfo.repo_name) + " · " + String(devHudCard.gitInfo.branch) + "\u2069")
                            : AetherI18n.t("dev_hud_git_none")
                        color: devHudCard.gitInfo ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: devHudCard.gitInfo !== null
                    }

                    Text {
                        visible: devHudCard.gitInfo !== null
                        text: devHudCard.gitInfo && Number(devHudCard.gitInfo.dirty_count || 0) > 0
                            ? (String(Number(devHudCard.gitInfo.dirty_count)) + " Δ")
                            : AetherI18n.t("dev_hud_git_clean")
                        color: devHudCard.gitInfo && Number(devHudCard.gitInfo.dirty_count || 0) > 0
                            ? "#f59e0b"
                            : "#4ade80"
                        font.pixelSize: 9
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3

            Text {
                text: AetherI18n.t("dev_hud_containers_title")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 9
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: devHudCard.containersList

                    Rectangle {
                        id: runtimePill
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 24
                        radius: devHudCard.chipRadius
                        color: AetherBridge.surfaceContainer
                        border.width: 1
                        border.color: runtimePill.modelData.available
                            ? AetherBridge.primary
                            : AetherBridge.outline

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 7
                            anchors.rightMargin: 7
                            spacing: 4

                            Text {
                                text: String(runtimePill.modelData.runtime || "")
                                color: runtimePill.modelData.available
                                    ? AetherBridge.onSurface
                                    : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                font.bold: Boolean(runtimePill.modelData.available)
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                            }

                            Text {
                                text: runtimePill.modelData.available
                                    ? String(Number(runtimePill.modelData.running_count || 0))
                                    : AetherI18n.t("dev_hud_runtime_offline")
                                color: runtimePill.modelData.available
                                    ? AetherBridge.primary
                                    : AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                                font.bold: Boolean(runtimePill.modelData.available)
                                font.features: ({ "tnum": 1 })
                            }
                        }
                    }
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3

            RowLayout {
                Layout.fillWidth: true

                Text {
                    text: AetherI18n.t("dev_hud_ports_title")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                    font.bold: true
                    Layout.fillWidth: true
                }

                Text {
                    text: String(devHudCard.portsList.length)
                    color: AetherBridge.primary
                    font.pixelSize: 9
                    font.bold: true
                    font.features: ({ "tnum": 1 })
                }
            }

            Text {
                visible: devHudCard.portsList.length === 0
                text: AetherI18n.t("dev_hud_ports_empty")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
            }

            GridLayout {
                visible: devHudCard.portsList.length > 0
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 4
                rowSpacing: 4

                Repeater {
                    model: devHudCard.portsList

                    Rectangle {
                        id: portChip
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 20
                        radius: devHudCard.chipRadius
                        color: AetherBridge.surfaceContainer
                        border.width: 1
                        border.color: AetherBridge.outline

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 6
                            anchors.rightMargin: 6
                            spacing: 4

                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideLeft
                                text: String(portChip.modelData.bind_addr || "")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                            }

                            Text {
                                text: ":" + String(Number(portChip.modelData.port || 0))
                                color: AetherBridge.primary
                                font.pixelSize: 9
                                font.bold: true
                                font.features: ({ "tnum": 1 })
                            }
                        }
                    }
                }
            }
        }
    }
}
