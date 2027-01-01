pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import "../../bridge"
import "../../components"

AetherGlassCard {
    id: weatherNotesCard

    property string weatherCityDraft: AetherBridge.weatherLocation
    property string newNoteDraft: ""
    property string notesMdPathDraft: AetherBridge.notesMarkdownPath

    function fileUrlToLocalPath(urlVal) {
        const raw = String(urlVal || "")
        if (raw.indexOf("file://") === 0) {
            return decodeURIComponent(raw.slice(7))
        }
        return raw
    }

    FileDialog {
        id: mdFileDialog
        title: AetherI18n.t("notes_md_path_label")
        nameFilters: ["Markdown files (*.md *.markdown)"]
        onAccepted: {
            const chosen = weatherNotesCard.fileUrlToLocalPath(mdFileDialog.selectedFile)
            if (chosen.length > 0) {
                weatherNotesCard.notesMdPathDraft = chosen
                AetherBridge.setQuickNotesFilePath(chosen)
            }
        }
    }

    Connections {
        target: AetherBridge
        function onNotesMarkdownPathChanged() {
            weatherNotesCard.notesMdPathDraft = AetherBridge.notesMarkdownPath
        }
    }

    Layout.fillWidth: true
    implicitHeight: weatherNotesCol.implicitHeight + 28

    ColumnLayout {
        id: weatherNotesCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 10

        AetherIconLabel {
            icon: "\uf0c2"
            text: AetherI18n.t("weather_widget_title")
            iconColor: AetherBridge.primary
            textColor: AetherBridge.primary
            iconSize: 13
            fontSize: 12
            bold: true
            gap: 7
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 34
                radius: 8
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: weatherCityInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                TextInput {
                    id: weatherCityInput
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: Text.AlignVCenter
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    clip: true
                    text: weatherNotesCard.weatherCityDraft
                    onTextEdited: weatherNotesCard.weatherCityDraft = text
                    onAccepted: AetherBridge.requestSetWeatherLocation(weatherNotesCard.weatherCityDraft)

                    Text {
                        anchors.fill: parent
                        verticalAlignment: Text.AlignVCenter
                        visible: weatherCityInput.text.length === 0
                        text: AetherI18n.t("weather_city_ph")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }
            }

            AetherButton {
                text: AetherI18n.t("apply")
                variant: "primary"
                implicitHeight: 34
                onClicked: AetherBridge.requestSetWeatherLocation(weatherNotesCard.weatherCityDraft)
            }

            AetherButton {
                icon: "\uf021"
                text: ""
                variant: "ghost"
                implicitHeight: 34
                onClicked: AetherBridge.requestRefreshWeather()
            }

            AetherButton {
                text: AetherI18n.t("weather_clear")
                variant: "ghost"
                implicitHeight: 34
                enabledState: AetherBridge.weatherLocation.length > 0
                onClicked: {
                    weatherNotesCard.weatherCityDraft = ""
                    AetherBridge.requestSetWeatherLocation("")
                }
            }
        }

        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: AetherBridge.outline }

        AetherIconLabel {
            icon: "\uf249"
            text: AetherI18n.t("notes_widget_title") + " (" + AetherBridge.quickNotes.length + "/12)"
            iconColor: AetherBridge.primary
            textColor: AetherBridge.primary
            iconSize: 13
            fontSize: 12
            bold: true
            gap: 7
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 34
                radius: 8
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: newNoteInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                TextInput {
                    id: newNoteInput
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: Text.AlignVCenter
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    clip: true
                    text: weatherNotesCard.newNoteDraft
                    onTextEdited: weatherNotesCard.newNoteDraft = text
                    onAccepted: {
                        AetherBridge.requestAddQuickNote(weatherNotesCard.newNoteDraft)
                        weatherNotesCard.newNoteDraft = ""
                    }

                    Text {
                        anchors.fill: parent
                        verticalAlignment: Text.AlignVCenter
                        visible: newNoteInput.text.length === 0
                        text: AetherI18n.t("notes_add_ph")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }
            }

            AetherButton {
                icon: "\uf067"
                text: AetherI18n.t("notes_add_btn")
                variant: "primary"
                implicitHeight: 34
                onClicked: {
                    AetherBridge.requestAddQuickNote(weatherNotesCard.newNoteDraft)
                    weatherNotesCard.newNoteDraft = ""
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 4

            Repeater {
                model: AetherBridge.quickNotes

                RowLayout {
                    id: hubNoteItem
                    required property var modelData
                    readonly property bool isDone: String(hubNoteItem.modelData.state) === "completed"
                    Layout.fillWidth: true
                    spacing: 8

                    AetherButton {
                        icon: hubNoteItem.isDone ? "\uf14a" : "\uf096"
                        variant: "ghost"
                        implicitHeight: 26
                        horizontalPadding: 6
                        onClicked: AetherBridge.requestToggleQuickNote(hubNoteItem.modelData.id)
                    }

                    Text {
                        text: String(hubNoteItem.modelData.text || "")
                        color: hubNoteItem.isDone ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                        font.pixelSize: 11
                        font.strikeout: hubNoteItem.isDone
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    AetherButton {
                        icon: "\uf1f8"
                        variant: "ghost"
                        implicitHeight: 26
                        horizontalPadding: 6
                        onClicked: AetherBridge.requestRemoveQuickNote(hubNoteItem.modelData.id)
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: AetherBridge.outline }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: AetherI18n.t("notes_md_path_label")
                color: AetherBridge.onSurface
                font.pixelSize: 11
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }

            Rectangle {
                implicitWidth: mdSyncBadgeText.implicitWidth + 14
                implicitHeight: 20
                radius: 10
                color: AetherBridge.notesMarkdownSynced ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                border.width: 1
                border.color: AetherBridge.notesMarkdownError.length > 0
                    ? AetherBridge.dangerColor
                    : (AetherBridge.notesMarkdownSynced ? AetherBridge.primary : AetherBridge.outline)

                Text {
                    id: mdSyncBadgeText
                    anchors.centerIn: parent
                    text: AetherBridge.notesMarkdownSynced
                        ? AetherI18n.t("notes_md_synced")
                        : AetherI18n.t("notes_md_unsynced")
                    color: AetherBridge.notesMarkdownSynced ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                    font.weight: Font.DemiBold
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 34
                radius: 8
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: notesMdPathInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                TextInput {
                    id: notesMdPathInput
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: Text.AlignVCenter
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    clip: true
                    text: weatherNotesCard.notesMdPathDraft
                    onTextEdited: weatherNotesCard.notesMdPathDraft = text
                    onAccepted: AetherBridge.requestSetQuickNotesFilePath(weatherNotesCard.notesMdPathDraft)

                    Text {
                        anchors.fill: parent
                        verticalAlignment: Text.AlignVCenter
                        visible: notesMdPathInput.text.length === 0
                        text: AetherI18n.t("notes_md_path_ph")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }
            }

            AetherButton {
                text: AetherI18n.t("notes_md_browse")
                variant: "ghost"
                implicitHeight: 34
                onClicked: mdFileDialog.open()
            }

            AetherButton {
                text: AetherI18n.t("apply")
                variant: "primary"
                implicitHeight: 34
                onClicked: AetherBridge.setQuickNotesFilePath(weatherNotesCard.notesMdPathDraft)
            }

            AetherButton {
                text: AetherI18n.t("notes_md_clear")
                variant: "ghost"
                implicitHeight: 34
                enabledState: AetherBridge.notesMarkdownPath.length > 0 || weatherNotesCard.notesMdPathDraft.length > 0
                onClicked: {
                    weatherNotesCard.notesMdPathDraft = ""
                    AetherBridge.requestSetQuickNotesFilePath("")
                }
            }
        }

        Text {
            visible: AetherBridge.notesMarkdownError.length > 0
            text: AetherBridge.notesMarkdownError
            color: AetherBridge.dangerColor
            font.pixelSize: 10
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
    }
}
