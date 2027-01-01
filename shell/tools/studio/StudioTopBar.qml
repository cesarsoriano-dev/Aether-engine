pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"

AetherGlassCard {
    id: topBar

    property string themeName: ""
    property string themeId: "custom-studio-theme"
    property string themeMode: "dark"
    property int apcaLcTenths: 820
    property bool apcaPasses: true
    property bool canPreview: false
    property bool livePreviewActive: false
    property int livePreviewSeconds: 0

    signal themeNameEdited(string nextName)
    signal modeSelected(string nextMode)
    signal autoFixRequested()
    signal livePreviewRequested()
    signal keepPreviewRequested()
    signal revertPreviewRequested()
    signal closeClicked()

    readonly property string formattedLc: (topBar.apcaLcTenths / 10.0).toFixed(1)

    Layout.fillWidth: true
    implicitHeight: topBarRow.implicitHeight + 24

    RowLayout {
        id: topBarRow
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: 10

        ColumnLayout {
            Layout.fillWidth: true
            Layout.minimumWidth: 220
            spacing: 4

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: AetherI18n.t("studio_title")
                    color: AetherBridge.onSurface
                    font.pixelSize: 15
                    font.bold: true
                }

                Rectangle {
                    implicitHeight: 20
                    implicitWidth: idBadgeText.implicitWidth + 14
                    radius: Math.min(10, AetherBridge.effectiveRounding)
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        id: idBadgeText
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_id_label") + ": " + topBar.themeId
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.family: "monospace"
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 32
                radius: Math.min(8, AetherBridge.effectiveRounding)
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: nameField.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline

                TextInput {
                    id: nameField
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: TextInput.AlignVCenter
                    text: topBar.themeName
                    color: AetherBridge.onSurface
                    selectionColor: AetherBridge.safeAccent
                    selectedTextColor: AetherBridge.accentLabel
                    font.pixelSize: 12
                    clip: true
                    onTextEdited: topBar.themeNameEdited(text)

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: nameField.text.length === 0
                        text: AetherI18n.t("studio_name_placeholder")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 12
                    }
                }
            }
        }

        Rectangle {
            implicitHeight: 34
            implicitWidth: modeRow.implicitWidth + 8
            radius: Math.min(10, AetherBridge.effectiveRounding)
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            RowLayout {
                id: modeRow
                anchors.centerIn: parent
                spacing: 4

                Repeater {
                    model: [
                        { id: "dark", labelKey: "studio_mode_dark" },
                        { id: "light", labelKey: "studio_mode_light" }
                    ]

                    delegate: Rectangle {
                        id: modeChip
                        required property var modelData
                        readonly property bool active: topBar.themeMode === modeChip.modelData.id
                        implicitHeight: 26
                        implicitWidth: modeLbl.implicitWidth + 18
                        radius: Math.min(7, AetherBridge.effectiveRounding)
                        color: modeChip.active ? AetherBridge.safeAccent : "transparent"

                        Text {
                            id: modeLbl
                            anchors.centerIn: parent
                            text: AetherI18n.t(modeChip.modelData.labelKey)
                            color: modeChip.active ? AetherBridge.accentLabel : AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: modeChip.active
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: topBar.modeSelected(modeChip.modelData.id)
                        }
                    }
                }
            }
        }

        Rectangle {
            implicitHeight: 34
            implicitWidth: apcaRow.implicitWidth + 16
            radius: Math.min(10, AetherBridge.effectiveRounding)
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: topBar.apcaPasses ? AetherBridge.safeAccent : AetherBridge.warningColor

            RowLayout {
                id: apcaRow
                anchors.centerIn: parent
                spacing: 6

                Rectangle {
                    implicitWidth: 9
                    implicitHeight: 9
                    radius: 5
                    color: topBar.apcaPasses ? AetherBridge.safeAccent : AetherBridge.warningColor
                }

                Text {
                    text: (topBar.apcaPasses ? AetherI18n.t("studio_apca_pass") : AetherI18n.t("studio_apca_warn"))
                        + " · Lc " + topBar.formattedLc
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.bold: true
                }

                Rectangle {
                    visible: !topBar.apcaPasses
                    implicitHeight: 22
                    implicitWidth: fixLbl.implicitWidth + 12
                    radius: Math.min(6, AetherBridge.effectiveRounding)
                    color: AetherBridge.warningColor

                    Text {
                        id: fixLbl
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_apca_autofix")
                        color: AetherBridge.accentLabel
                        font.pixelSize: 10
                        font.bold: true
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: topBar.autoFixRequested()
                    }
                }
            }
        }

        Rectangle {
            visible: !topBar.livePreviewActive
            implicitHeight: 34
            implicitWidth: previewBtnLbl.implicitWidth + 24
            radius: Math.min(10, AetherBridge.effectiveRounding)
            color: topBar.canPreview ? AetherBridge.safeAccent : AetherBridge.glassPillBg
            border.width: 1
            border.color: topBar.canPreview ? AetherBridge.safeAccent : AetherBridge.outline
            opacity: topBar.canPreview ? 1.0 : 0.55

            Text {
                id: previewBtnLbl
                anchors.centerIn: parent
                text: AetherI18n.t("studio_live_preview")
                color: topBar.canPreview ? AetherBridge.accentLabel : AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                font.bold: true
            }

            MouseArea {
                anchors.fill: parent
                enabled: topBar.canPreview
                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: topBar.livePreviewRequested()
            }
        }

        Rectangle {
            id: livePreviewPill
            visible: topBar.livePreviewActive
            implicitHeight: 34
            implicitWidth: livePillRow.implicitWidth + 16
            radius: Math.min(10, AetherBridge.effectiveRounding)
            color: AetherBridge.glassPillBg
            border.width: 2
            border.color: AetherBridge.safeAccent
            clip: true

            Rectangle {
                anchors.left: parent.left
                anchors.bottom: parent.bottom
                height: 2
                width: Math.round(parent.width * Math.max(0.0, Math.min(1.0, topBar.livePreviewSeconds / 15.0)))
                color: AetherBridge.safeAccent
            }

            RowLayout {
                id: livePillRow
                anchors.centerIn: parent
                spacing: 6

                Text {
                    text: AetherI18n.t("studio_live_preview_active") + " " + topBar.livePreviewSeconds + "s"
                    color: AetherBridge.safeAccent
                    font.pixelSize: 11
                    font.bold: true
                }

                Rectangle {
                    implicitHeight: 24
                    implicitWidth: keepLbl.implicitWidth + 14
                    radius: Math.min(6, AetherBridge.effectiveRounding)
                    color: AetherBridge.safeAccent

                    Text {
                        id: keepLbl
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_keep_preview")
                        color: AetherBridge.accentLabel
                        font.pixelSize: 10
                        font.bold: true
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: topBar.keepPreviewRequested()
                    }
                }

                Rectangle {
                    implicitHeight: 24
                    implicitWidth: revertLbl.implicitWidth + 14
                    radius: Math.min(6, AetherBridge.effectiveRounding)
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        id: revertLbl
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_revert_preview")
                        color: AetherBridge.onSurface
                        font.pixelSize: 10
                        font.bold: true
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: topBar.revertPreviewRequested()
                    }
                }
            }
        }

        Rectangle {
            implicitWidth: 30
            implicitHeight: 30
            radius: Math.min(8, AetherBridge.effectiveRounding)
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                anchors.centerIn: parent
                text: "✕"
                color: AetherBridge.onSurface
                font.pixelSize: 12
                font.bold: true
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: topBar.closeClicked()
            }
        }
    }
}
