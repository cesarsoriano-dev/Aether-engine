pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../bridge"

AetherGlassCard {
    id: notesWidget

    property bool rawEditMode: false
    property string mdTaskDraft: ""
    property string mdRawDraft: AetherBridge.notesMarkdownRaw
    readonly property bool mdModeActive: AetherBridge.quickNotesExternalPath.length > 0
    readonly property string externalFileName: {
        const raw = AetherBridge.quickNotesExternalPath
        const idx = raw.lastIndexOf("/")
        return idx >= 0 ? raw.slice(idx + 1) : raw
    }
    readonly property int checkFadeMs: (AetherBridge.ecoMode || AetherBridge.edition.isCrispInstantMotion) ? 0 : 120
    readonly property int contentImplicitHeight: notesCol.implicitHeight

    cardRadius: AetherBridge.geometryRounding
    surfaceVariant: AetherBridge.resolvedWidgetStyle
    glowIntensity: AetherBridge.resolvedGlowLevel
    padding: 12

    Connections {
        target: AetherBridge
        function onNotesMarkdownRawChanged() {
            if (!notesWidget.rawEditMode) {
                notesWidget.mdRawDraft = AetherBridge.notesMarkdownRaw
            }
        }
    }

    ColumnLayout {
        id: notesCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 7

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            AetherIconLabel {
                icon: "\uf249"
                text: AetherI18n.t("notes_widget_title")
                iconColor: AetherBridge.accentAt(11)
                textColor: AetherBridge.accentTextAt(11)
                iconSize: 12
                fontSize: 11
                bold: true
                gap: 7
            }

            Rectangle {
                id: syncBadge
                visible: notesWidget.mdModeActive
                implicitWidth: 16
                implicitHeight: 16
                radius: 8
                color: AetherBridge.quickNotesSynced ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                border.width: 1
                border.color: AetherBridge.quickNotesError.length > 0
                    ? AetherBridge.dangerColor
                    : (AetherBridge.quickNotesSynced ? AetherBridge.primary : AetherBridge.outline)

                Text {
                    anchors.centerIn: parent
                    text: "\uf021"
                    color: AetherBridge.quickNotesError.length > 0
                        ? AetherBridge.dangerColor
                        : (AetherBridge.quickNotesSynced ? AetherBridge.primary : AetherBridge.onSurfaceMuted)
                    font.pixelSize: 8
                }

                MouseArea {
                    id: syncHover
                    anchors.fill: parent
                    hoverEnabled: true
                }

                ToolTip.visible: syncHover.containsMouse
                ToolTip.text: notesWidget.externalFileName
            }

            Item { Layout.fillWidth: true }

            AetherButton {
                visible: notesWidget.mdModeActive
                text: notesWidget.rawEditMode
                    ? AetherI18n.t("notes_md_tasks_btn")
                    : AetherI18n.t("notes_md_raw_btn")
                variant: notesWidget.rawEditMode ? "primary" : "ghost"
                implicitHeight: 22
                fontSize: 9
                horizontalPadding: 6
                onClicked: {
                    notesWidget.rawEditMode = !notesWidget.rawEditMode
                    if (notesWidget.rawEditMode) {
                        notesWidget.mdRawDraft = AetherBridge.notesMarkdownRaw
                    }
                }
            }

            AetherButton {
                visible: !notesWidget.mdModeActive
                icon: "\uf067"
                variant: "ghost"
                implicitHeight: 22
                horizontalPadding: 6
                onClicked: AetherBridge.openWidgetPopover("quick_notes", {})
            }
        }

        ColumnLayout {
            visible: notesWidget.mdModeActive && !notesWidget.rawEditMode
            Layout.fillWidth: true
            spacing: 5

            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 26
                    radius: 6
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: mdTaskInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                    TextInput {
                        id: mdTaskInput
                        anchors.fill: parent
                        anchors.leftMargin: 7
                        anchors.rightMargin: 7
                        verticalAlignment: Text.AlignVCenter
                        color: AetherBridge.onSurface
                        font.pixelSize: 10
                        clip: true
                        text: notesWidget.mdTaskDraft
                        onTextEdited: notesWidget.mdTaskDraft = text
                        onAccepted: {
                            AetherBridge.addQuickNoteTask(notesWidget.mdTaskDraft)
                            notesWidget.mdTaskDraft = ""
                        }

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            visible: mdTaskInput.text.length === 0
                            text: AetherI18n.t("notes_md_add_ph")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            elide: Text.ElideRight
                        }
                    }
                }

                AetherButton {
                    icon: "\uf067"
                    variant: "primary"
                    implicitHeight: 26
                    horizontalPadding: 6
                    onClicked: {
                        AetherBridge.addQuickNoteTask(notesWidget.mdTaskDraft)
                        notesWidget.mdTaskDraft = ""
                    }
                }
            }

            Text {
                visible: !Array.isArray(AetherBridge.quickNotesTasks) || AetherBridge.quickNotesTasks.length === 0
                text: AetherBridge.quickNotesError.length > 0
                    ? AetherBridge.quickNotesError
                    : AetherI18n.t("notes_empty")
                color: AetherBridge.quickNotesError.length > 0 ? AetherBridge.dangerColor : AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }

            Repeater {
                model: Array.isArray(AetherBridge.quickNotesTasks)
                    ? AetherBridge.quickNotesTasks.slice(0, 8)
                    : []

                Rectangle {
                    id: mdTaskRow
                    required property var modelData
                    readonly property bool isDone: Boolean(mdTaskRow.modelData.checked)
                    readonly property int indentPx: Math.min(24, (
                        mdTaskRow.modelData.indent_spaces !== undefined
                            ? Number(mdTaskRow.modelData.indent_spaces)
                            : String(mdTaskRow.modelData.indent || "").length
                    ) * 6)
                    Layout.fillWidth: true
                    implicitHeight: 24
                    radius: 6
                    color: mdTaskHover.containsMouse ? AetherBridge.primarySubtle : "transparent"

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 4 + mdTaskRow.indentPx
                        anchors.rightMargin: 4
                        spacing: 7

                        Text {
                            text: mdTaskRow.isDone ? "\uf14a" : "\uf096"
                            color: mdTaskRow.isDone ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                            opacity: mdTaskRow.isDone ? 0.92 : 1.0

                            Behavior on opacity {
                                enabled: notesWidget.checkFadeMs > 0
                                NumberAnimation { duration: notesWidget.checkFadeMs }
                            }
                        }

                        Text {
                            text: String(mdTaskRow.modelData.text || "")
                            color: mdTaskRow.isDone ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                            font.pixelSize: 11
                            font.strikeout: mdTaskRow.isDone
                            opacity: mdTaskRow.isDone ? 0.68 : 1.0
                            elide: Text.ElideRight
                            Layout.fillWidth: true

                            Behavior on opacity {
                                enabled: notesWidget.checkFadeMs > 0
                                NumberAnimation { duration: notesWidget.checkFadeMs }
                            }
                        }
                    }

                    MouseArea {
                        id: mdTaskHover
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.toggleQuickNoteTask(mdTaskRow.modelData.line_index)
                    }
                }
            }
        }

        ColumnLayout {
            visible: notesWidget.mdModeActive && notesWidget.rawEditMode
            Layout.fillWidth: true
            spacing: 6

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 120
                radius: 6
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: mdRawEdit.activeFocus ? AetherBridge.primary : AetherBridge.outline
                clip: true

                Flickable {
                    anchors.fill: parent
                    anchors.margins: 6
                    contentWidth: width
                    contentHeight: mdRawEdit.contentHeight
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds

                    TextEdit {
                        id: mdRawEdit
                        width: parent.width
                        color: AetherBridge.onSurface
                        font.pixelSize: 10
                        wrapMode: TextEdit.Wrap
                        text: notesWidget.mdRawDraft
                        onTextChanged: notesWidget.mdRawDraft = text
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true

                Item { Layout.fillWidth: true }

                AetherButton {
                    text: AetherI18n.t("notes_md_save_btn")
                    variant: "primary"
                    implicitHeight: 24
                    fontSize: 10
                    horizontalPadding: 10
                    onClicked: {
                        AetherBridge.requestSaveQuickNotesMarkdownRaw(notesWidget.mdRawDraft)
                        notesWidget.rawEditMode = false
                    }
                }
            }
        }

        Text {
            visible: !notesWidget.mdModeActive && (!Array.isArray(AetherBridge.quickNotes) || AetherBridge.quickNotes.length === 0)
            text: AetherI18n.t("notes_empty")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 11
        }

        Repeater {
            model: notesWidget.mdModeActive
                ? []
                : (Array.isArray(AetherBridge.quickNotes) ? AetherBridge.quickNotes.slice(0, 5) : [])

            Rectangle {
                id: noteRow
                required property var modelData
                readonly property bool isDone: String(noteRow.modelData.state) === "completed"
                Layout.fillWidth: true
                implicitHeight: 24
                radius: 6
                color: noteTextHover.containsMouse || checkHover.containsMouse
                    ? AetherBridge.primarySubtle
                    : "transparent"

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 4
                    anchors.rightMargin: 4
                    spacing: 7

                    Item {
                        implicitWidth: 18
                        implicitHeight: 20

                        Text {
                            anchors.centerIn: parent
                            text: noteRow.isDone ? "\uf14a" : "\uf096"
                            color: noteRow.isDone ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                            opacity: noteRow.isDone ? 0.92 : 1.0

                            Behavior on opacity {
                                enabled: notesWidget.checkFadeMs > 0
                                NumberAnimation { duration: notesWidget.checkFadeMs }
                            }
                        }

                        MouseArea {
                            id: checkHover
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: AetherBridge.requestToggleQuickNote(noteRow.modelData.id)
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        implicitHeight: 20

                        RowLayout {
                            anchors.fill: parent
                            spacing: 4

                            Text {
                                visible: Boolean(noteRow.modelData.pinned)
                                font.pixelSize: 9
                                color: AetherBridge.tertiary
                                text: "\uf08d"
                            }

                            Text {
                                text: String(noteRow.modelData.text || "")
                                color: noteRow.isDone ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                                font.pixelSize: 11
                                font.strikeout: noteRow.isDone
                                opacity: noteRow.isDone ? 0.68 : 1.0
                                elide: Text.ElideRight
                                Layout.fillWidth: true

                                Behavior on opacity {
                                    enabled: notesWidget.checkFadeMs > 0
                                    NumberAnimation { duration: notesWidget.checkFadeMs }
                                }
                            }
                        }

                        MouseArea {
                            id: noteTextHover
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: AetherBridge.openWidgetPopover("quick_notes", noteRow.modelData)
                        }
                    }
                }
            }
        }
    }
}
