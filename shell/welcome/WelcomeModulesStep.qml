pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: modStep

    property bool enableDevHud: false
    property string devRepoPath: ""
    property color safeAccent: AetherBridge.accentLabel
    property color safeAccentSubtle: Qt.rgba(AetherBridge.accentLabel.r, AetherBridge.accentLabel.g, AetherBridge.accentLabel.b, 0.14)
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

    signal devHudToggled(bool enabled)
    signal devRepoPathEdited(string val)
    signal inputFocusChanged(bool focused)

    readonly property var capabilityItems: (AetherBridge.welcomeCapabilities && AetherBridge.welcomeCapabilities.capabilities)
        ? AetherBridge.welcomeCapabilities.capabilities
        : []

    function categoryLabel(cat) {
        const key = String(cat || "")
        if (key === "notifications") return AetherI18n.t("welcome.cap_notifications")
        if (key === "network_bt") return AetherI18n.t("welcome.cap_network_bt")
        if (key === "audio") return AetherI18n.t("welcome.cap_audio")
        return AetherI18n.t("welcome.cap_files_dev")
    }

    function statusLabel(st) {
        const key = String(st || "")
        if (key === "ready") return AetherI18n.t("welcome.status_ready")
        if (key === "attention") return AetherI18n.t("welcome.status_attention")
        return AetherI18n.t("welcome.status_optional")
    }

    function statusColor(st) {
        const key = String(st || "")
        if (key === "ready") return modStep.safeAccent
        if (key === "attention") return AetherBridge.dangerColor
        return AetherBridge.onSurfaceMuted
    }

    spacing: 12

    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            Text {
                text: AetherI18n.t("welcome.modules_heading")
                font.pixelSize: 17
                font.bold: true
                color: AetherBridge.onSurface
            }

            Text {
                text: AetherI18n.t("welcome.modules_subtitle")
                font.pixelSize: 12
                color: AetherBridge.onSurfaceMuted
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }

        AetherButton {
            implicitHeight: 28
            fontSize: 10
            variant: "ghost"
            icon: "\uf021"
            text: AetherI18n.t("welcome.probe_refresh")
            onClicked: AetherBridge.requestGetWelcomeCapabilities()
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 8
        rowSpacing: 8

        Repeater {
            model: modStep.capabilityItems

            delegate: AetherGlassCard {
                id: capCard
                required property var modelData
                readonly property string st: String(modelData && modelData.status ? modelData.status : "optional_missing")
                readonly property color stColor: modStep.statusColor(st)

                Layout.fillWidth: true
                implicitHeight: capCol.implicitHeight + 20
                cardRadius: modStep.rowRadius
                padding: 10

                ColumnLayout {
                    id: capCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            text: modStep.categoryLabel(capCard.modelData.category)
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                            font.bold: true
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            implicitHeight: 19
                            implicitWidth: badgeLbl.implicitWidth + 10
                            radius: Math.max(2, modStep.rowRadius - 3)
                            color: Qt.rgba(capCard.stColor.r, capCard.stColor.g, capCard.stColor.b, 0.16)
                            border.width: 1
                            border.color: Qt.rgba(capCard.stColor.r, capCard.stColor.g, capCard.stColor.b, 0.48)

                            Text {
                                id: badgeLbl
                                anchors.centerIn: parent
                                text: modStep.statusLabel(capCard.st)
                                color: capCard.stColor
                                font.pixelSize: 9
                                font.bold: true
                            }
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: String(capCard.modelData.detail || "")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        visible: Boolean(capCard.modelData.hint)
                        Layout.fillWidth: true
                        text: capCard.modelData.hint ? String(capCard.modelData.hint) : ""
                        color: capCard.stColor
                        font.pixelSize: 9
                        wrapMode: Text.WordWrap
                    }
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: devCol.implicitHeight + 22
        cardRadius: modStep.rowRadius
        padding: 12

        ColumnLayout {
            id: devCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf121"
                    text: AetherI18n.t("welcome.dev_hud_toggle")
                    iconColor: modStep.safeAccent
                    textColor: AetherBridge.onSurface
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    fillText: true
                    Layout.fillWidth: true
                }

                AetherButton {
                    implicitHeight: 26
                    fontSize: 10
                    active: modStep.enableDevHud
                    text: modStep.enableDevHud ? AetherI18n.t("welcome.status_ready") : AetherI18n.t("welcome.dock_disabled")
                    onClicked: modStep.devHudToggled(!modStep.enableDevHud)
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: AetherI18n.t("welcome.dev_repo_label")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 28
                    radius: modStep.rowRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: repoField.activeFocus ? modStep.safeAccent : AetherBridge.outline

                    Controls.TextField {
                        id: repoField
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        text: modStep.devRepoPath
                        placeholderText: AetherI18n.t("welcome.dev_repo_ph")
                        color: AetherBridge.onSurface
                        placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        font.family: "monospace"
                        background: null
                        onTextEdited: modStep.devRepoPathEdited(text)
                        onActiveFocusChanged: modStep.inputFocusChanged(activeFocus)
                    }
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: barCol.implicitHeight + 18
            cardRadius: modStep.rowRadius
            padding: 10

            ColumnLayout {
                id: barCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 6

                Text {
                    text: AetherI18n.t("welcome.bar_position_label")
                    font.pixelSize: 11
                    font.bold: true
                    color: AetherBridge.onSurface
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    AetherButton {
                        Layout.fillWidth: true; implicitHeight: 26; fontSize: 10
                        text: AetherI18n.t("welcome.bar_top")
                        active: AetherBridge.barPosition === "top"
                        onClicked: AetherBridge.requestSetBarPosition("top")
                    }
                    AetherButton {
                        Layout.fillWidth: true; implicitHeight: 26; fontSize: 10
                        text: AetherI18n.t("welcome.bar_left")
                        active: AetherBridge.barPosition === "left"
                        onClicked: AetherBridge.requestSetBarPosition("left")
                    }
                    AetherButton {
                        Layout.fillWidth: true; implicitHeight: 26; fontSize: 10
                        text: AetherI18n.t("welcome.bar_right")
                        active: AetherBridge.barPosition === "right"
                        onClicked: AetherBridge.requestSetBarPosition("right")
                    }
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: dockCol.implicitHeight + 18
            cardRadius: modStep.rowRadius
            padding: 10

            ColumnLayout {
                id: dockCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 6

                Text {
                    text: AetherI18n.t("welcome.dock_mode_label")
                    font.pixelSize: 11
                    font.bold: true
                    color: AetherBridge.onSurface
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    AetherButton {
                        Layout.fillWidth: true; implicitHeight: 26; fontSize: 10
                        text: AetherI18n.t("welcome.dock_always")
                        active: AetherBridge.dockMode === "always_visible"
                        onClicked: AetherBridge.requestSetDockMode("always_visible")
                    }
                    AetherButton {
                        Layout.fillWidth: true; implicitHeight: 26; fontSize: 10
                        text: AetherI18n.t("welcome.dock_intellihide")
                        active: AetherBridge.dockMode === "intelli_hide"
                        onClicked: AetherBridge.requestSetDockMode("intelli_hide")
                    }
                    AetherButton {
                        Layout.fillWidth: true; implicitHeight: 26; fontSize: 10
                        text: AetherI18n.t("welcome.dock_disabled")
                        active: AetherBridge.dockMode === "disabled"
                        onClicked: AetherBridge.requestSetDockMode("disabled")
                    }
                }
            }
        }
    }
}
