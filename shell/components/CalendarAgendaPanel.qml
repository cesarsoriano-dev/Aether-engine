pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../bridge"
import "CalendarMath.js" as CalendarMath

Item {
    id: agendaPanel

    required property string selectedDateIso
    required property string todayIso
    required property var calendarEvents
    required property var quickNotes
    required property var icsCalendarEvents
    property bool composerOpen: false
    property bool splitMode: false

    property string activeFilter: "all"
    property string draftKind: "event"
    property string draftAccent: "primary"

    readonly property bool inputFocused: agendaPanel.composerOpen
        || titleInput.activeFocus
        || timeInput.activeFocus

    signal composerToggleRequested()
    signal openNoteEditor(var noteObj)

    readonly property var selectedParts: CalendarMath.parseIsoDate(agendaPanel.selectedDateIso)
    readonly property string formattedDateTitle: {
        const p = agendaPanel.selectedParts
        if (!p) {
            return agendaPanel.selectedDateIso
        }
        return AetherI18n.formatCompactDate(p.year, p.month, p.day)
    }

    readonly property var agendaData: CalendarMath.buildDayAgenda(
        agendaPanel.selectedDateIso,
        agendaPanel.calendarEvents,
        agendaPanel.quickNotes,
        agendaPanel.icsCalendarEvents,
        agendaPanel.activeFilter
    )

    onSelectedDateIsoChanged: {
        agendaPanel.activeFilter = "all"
    }

    onComposerOpenChanged: {
        if (agendaPanel.composerOpen) {
            Qt.callLater(function () {
                titleInput.forceActiveFocus()
            })
        }
    }

    function accentColorFor(tag) {
        if (tag === "secondary") {
            return AetherBridge.secondary
        }
        if (tag === "tertiary") {
            return AetherBridge.tertiary
        }
        return AetherBridge.safeAccent
    }

    function chipLabel(chip) {
        if (!chip) {
            return ""
        }
        if (chip.kind === "hashtag") {
            return String(chip.key)
        }
        if (chip.key === "event") {
            return AetherI18n.t("cal_type_event")
        }
        if (chip.key === "task") {
            return AetherI18n.t("cal_type_task")
        }
        if (chip.key === "ics") {
            return AetherI18n.t("cal_type_ics")
        }
        return AetherI18n.t("cal_filter_all")
    }

    function submitDraft() {
        const title = titleInput.text.trim()
        if (title.length === 0) {
            return
        }
        if (agendaPanel.draftKind === "event") {
            AetherBridge.requestSaveCalendarEvent(
                0,
                agendaPanel.selectedDateIso,
                timeInput.text.trim(),
                title,
                agendaPanel.draftAccent
            )
        } else {
            AetherBridge.requestSaveQuickNote(
                0,
                title,
                "",
                "task",
                agendaPanel.selectedDateIso,
                false
            )
        }
        titleInput.text = ""
        timeInput.text = ""
    }

    implicitWidth: agendaPanel.splitMode ? 236 : 276
    implicitHeight: agendaCol.implicitHeight

    ColumnLayout {
        id: agendaCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Text {
                    text: agendaPanel.formattedDateTitle
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.bold: true
                    font.letterSpacing: 0.4
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                Text {
                    visible: agendaPanel.selectedDateIso === agendaPanel.todayIso
                    text: AetherI18n.t("cal_today")
                    color: AetherBridge.accentLabel
                    font.pixelSize: 9
                    font.bold: true
                }
            }

            Rectangle {
                visible: agendaPanel.agendaData.totalCount > 0
                implicitWidth: Math.max(20, countText.implicitWidth + 10)
                implicitHeight: 18
                radius: 9
                color: AetherBridge.primarySubtle
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    id: countText
                    anchors.centerIn: parent
                    text: String(agendaPanel.agendaData.totalCount)
                    color: AetherBridge.accentLabel
                    font.pixelSize: 9
                    font.bold: true
                    font.features: ({ "tnum": 1 })
                }
            }

            Rectangle {
                implicitWidth: 22
                implicitHeight: 22
                radius: 6
                color: syncIcsHover.containsMouse ? AetherBridge.primarySubtle : "transparent"
                border.width: syncIcsHover.containsMouse ? 1 : 0
                border.color: AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: "\uf021"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                }

                MouseArea {
                    id: syncIcsHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: AetherBridge.requestRefreshLocalCalendars()
                }

                ToolTip.visible: syncIcsHover.containsMouse
                ToolTip.delay: 350
                ToolTip.text: AetherI18n.t("cal_refresh_ics")
            }

            Rectangle {
                implicitWidth: 22
                implicitHeight: 22
                radius: 6
                color: agendaPanel.composerOpen
                    ? AetherBridge.safeAccent
                    : (addToggleHover.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg)
                border.width: agendaPanel.composerOpen ? 0 : 1
                border.color: addToggleHover.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: agendaPanel.composerOpen ? "\uf00d" : "\uf067"
                    color: agendaPanel.composerOpen ? AetherBridge.safeAccentText : AetherBridge.onSurface
                    font.pixelSize: 9
                }

                MouseArea {
                    id: addToggleHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: agendaPanel.composerToggleRequested()
                }
            }
        }

        Flow {
            visible: agendaPanel.agendaData.chips.length > 1
            Layout.fillWidth: true
            spacing: 4

            Repeater {
                model: agendaPanel.agendaData.chips

                Rectangle {
                    id: filterChip
                    required property var modelData
                    readonly property bool selected: agendaPanel.activeFilter === String(filterChip.modelData.key)

                    implicitWidth: chipLabelText.implicitWidth + 12
                    implicitHeight: 20
                    radius: 10
                    color: filterChip.selected
                        ? AetherBridge.safeAccent
                        : (chipMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg)
                    border.width: filterChip.selected ? 0 : 1
                    border.color: chipMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                    Text {
                        id: chipLabelText
                        anchors.centerIn: parent
                        text: agendaPanel.chipLabel(filterChip.modelData)
                        color: filterChip.selected ? AetherBridge.safeAccentText : AetherBridge.onSurfaceMuted
                        font.pixelSize: 9
                        font.bold: filterChip.selected
                    }

                    MouseArea {
                        id: chipMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: agendaPanel.activeFilter = String(filterChip.modelData.key)
                    }
                }
            }
        }

        Rectangle {
            visible: agendaPanel.composerOpen
            Layout.fillWidth: true
            implicitHeight: composerCol.implicitHeight + 14
            radius: 10
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            ColumnLayout {
                id: composerCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 7
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 22
                        radius: 6
                        color: agendaPanel.draftKind === "event"
                            ? AetherBridge.safeAccent
                            : (evKindMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")
                        border.width: agendaPanel.draftKind === "event" ? 0 : 1
                        border.color: AetherBridge.outline

                        Text {
                            anchors.centerIn: parent
                            text: AetherI18n.t("cal_type_event")
                            color: agendaPanel.draftKind === "event"
                                ? AetherBridge.safeAccentText
                                : AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            font.bold: agendaPanel.draftKind === "event"
                        }

                        MouseArea {
                            id: evKindMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: agendaPanel.draftKind = "event"
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 22
                        radius: 6
                        color: agendaPanel.draftKind === "task"
                            ? AetherBridge.safeAccent
                            : (taskKindMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")
                        border.width: agendaPanel.draftKind === "task" ? 0 : 1
                        border.color: AetherBridge.outline

                        Text {
                            anchors.centerIn: parent
                            text: AetherI18n.t("cal_type_task")
                            color: agendaPanel.draftKind === "task"
                                ? AetherBridge.safeAccentText
                                : AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            font.bold: agendaPanel.draftKind === "task"
                        }

                        MouseArea {
                            id: taskKindMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: agendaPanel.draftKind = "task"
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    TextField {
                        id: timeInput
                        visible: agendaPanel.draftKind === "event"
                        Layout.preferredWidth: 54
                        implicitHeight: 26
                        maximumLength: 5
                        placeholderText: AetherI18n.t("cal_placeholder_time")
                        color: AetherBridge.onSurface
                        placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.features: ({ "tnum": 1 })
                        horizontalAlignment: Text.AlignHCenter
                        leftPadding: 4
                        rightPadding: 4
                        background: Rectangle {
                            radius: 6
                            color: AetherBridge.surfaceColor
                            border.width: 1
                            border.color: timeInput.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline
                        }
                        Keys.onReturnPressed: titleInput.forceActiveFocus()
                    }

                    TextField {
                        id: titleInput
                        Layout.fillWidth: true
                        implicitHeight: 26
                        maximumLength: 140
                        placeholderText: AetherI18n.t("cal_placeholder_title")
                        color: AetherBridge.onSurface
                        placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        leftPadding: 8
                        rightPadding: 8
                        background: Rectangle {
                            radius: 6
                            color: AetherBridge.surfaceColor
                            border.width: 1
                            border.color: titleInput.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline
                        }
                        onAccepted: agendaPanel.submitDraft()
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Row {
                        visible: agendaPanel.draftKind === "event"
                        spacing: 5

                        Repeater {
                            model: ["primary", "secondary", "tertiary"]

                            Rectangle {
                                id: accentDot
                                required property string modelData
                                width: 12
                                height: 12
                                radius: 6
                                color: agendaPanel.accentColorFor(accentDot.modelData)
                                border.width: agendaPanel.draftAccent === accentDot.modelData ? 2 : 0
                                border.color: AetherBridge.onSurface

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: agendaPanel.draftAccent = accentDot.modelData
                                }
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    Rectangle {
                        implicitWidth: saveLabel.implicitWidth + 14
                        implicitHeight: 22
                        radius: 6
                        color: titleInput.text.trim().length > 0
                            ? AetherBridge.safeAccent
                            : AetherBridge.primarySubtle
                        opacity: titleInput.text.trim().length > 0 ? 1.0 : 0.6

                        Text {
                            id: saveLabel
                            anchors.centerIn: parent
                            text: AetherI18n.t("cal_quick_add")
                            color: titleInput.text.trim().length > 0
                                ? AetherBridge.safeAccentText
                                : AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            font.bold: true
                        }

                        MouseArea {
                            anchors.fill: parent
                            enabled: titleInput.text.trim().length > 0
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: agendaPanel.submitDraft()
                        }
                    }
                }
            }
        }

        Flickable {
            id: agendaFlick
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(204, Math.max(44, listContent.implicitHeight))
            contentWidth: width
            contentHeight: listContent.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            ColumnLayout {
                id: listContent
                width: agendaFlick.width
                spacing: 6

                Rectangle {
                    visible: agendaPanel.agendaData.visibleCount === 0
                    Layout.fillWidth: true
                    implicitHeight: 44
                    radius: 8
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        anchors.centerIn: parent
                        width: parent.width - 16
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        text: AetherI18n.t("cal_empty_day")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }
                }

                Text {
                    visible: agendaPanel.agendaData.events.length > 0
                    text: AetherI18n.t("cal_section_events")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                    font.bold: true
                    font.letterSpacing: 0.4
                }

                Repeater {
                    model: agendaPanel.agendaData.events

                    Rectangle {
                        id: eventRow
                        required property var modelData
                        readonly property color rowAccent: agendaPanel.accentColorFor(eventRow.modelData.accentTag)

                        Layout.fillWidth: true
                        implicitHeight: 28
                        radius: 7
                        color: evRowHover.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: Qt.rgba(
                            eventRow.rowAccent.r,
                            eventRow.rowAccent.g,
                            eventRow.rowAccent.b,
                            0.32
                        )

                        MouseArea {
                            id: evRowHover
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.NoButton
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 6
                            anchors.rightMargin: 6
                            spacing: 6

                            Rectangle {
                                implicitWidth: 14
                                implicitHeight: 14
                                radius: 4
                                color: eventRow.modelData.done ? eventRow.rowAccent : "transparent"
                                border.width: 1.5
                                border.color: eventRow.rowAccent
                                opacity: eventRow.modelData.editable ? 1.0 : 0.7

                                Text {
                                    anchors.centerIn: parent
                                    visible: eventRow.modelData.done
                                    text: "\uf00c"
                                    font.pixelSize: 8
                                    color: AetherBridge.safeAccentText
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    enabled: eventRow.modelData.editable
                                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                    onClicked: AetherBridge.requestToggleCalendarEvent(eventRow.modelData.id)
                                }
                            }

                            Rectangle {
                                visible: eventRow.modelData.time.length > 0 || !eventRow.modelData.editable
                                implicitWidth: badgeLabel.implicitWidth + 8
                                implicitHeight: 16
                                radius: 4
                                color: Qt.rgba(eventRow.rowAccent.r, eventRow.rowAccent.g, eventRow.rowAccent.b, 0.16)

                                Text {
                                    id: badgeLabel
                                    anchors.centerIn: parent
                                    text: eventRow.modelData.time.length > 0
                                        ? eventRow.modelData.time
                                        : AetherI18n.t("cal_type_ics")
                                    color: AetherBridge.accentLabel
                                    font.pixelSize: 8
                                    font.bold: true
                                    font.features: ({ "tnum": 1 })
                                }
                            }

                            Text {
                                Layout.fillWidth: true
                                text: eventRow.modelData.title
                                color: eventRow.modelData.done ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                                font.pixelSize: 10
                                font.strikeout: eventRow.modelData.done
                                elide: Text.ElideRight
                            }

                            Item {
                                visible: eventRow.modelData.editable
                                implicitWidth: 16
                                implicitHeight: 16

                                Text {
                                    anchors.centerIn: parent
                                    text: "\uf1f8"
                                    font.pixelSize: 9
                                    color: evDelHover.containsMouse
                                        ? AetherBridge.dangerColor
                                        : AetherBridge.onSurfaceMuted
                                }

                                MouseArea {
                                    id: evDelHover
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: AetherBridge.requestRemoveCalendarEvent(eventRow.modelData.id)
                                }
                            }
                        }
                    }
                }

                Text {
                    visible: agendaPanel.agendaData.tasks.length > 0
                    text: AetherI18n.t("cal_section_tasks")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                    font.bold: true
                    font.letterSpacing: 0.4
                }

                Repeater {
                    model: agendaPanel.agendaData.tasks

                    Rectangle {
                        id: taskRow
                        required property var modelData

                        Layout.fillWidth: true
                        implicitHeight: 26
                        radius: 7
                        color: taskTextHover.containsMouse || taskCheckHover.containsMouse
                            ? AetherBridge.primarySubtle
                            : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 6
                            anchors.rightMargin: 6
                            spacing: 6

                            Item {
                                implicitWidth: 16
                                implicitHeight: 18

                                Text {
                                    anchors.centerIn: parent
                                    text: taskRow.modelData.done ? "\uf14a" : "\uf096"
                                    color: taskRow.modelData.done ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                    font.pixelSize: 11
                                }

                                MouseArea {
                                    id: taskCheckHover
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: AetherBridge.requestToggleQuickNote(taskRow.modelData.id)
                                }
                            }

                            Item {
                                Layout.fillWidth: true
                                implicitHeight: 18

                                RowLayout {
                                    anchors.fill: parent
                                    spacing: 4

                                    Text {
                                        visible: taskRow.modelData.pinned
                                        text: "\uf08d"
                                        font.pixelSize: 8
                                        color: AetherBridge.tertiary
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: taskRow.modelData.title
                                        color: taskRow.modelData.done ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                                        font.pixelSize: 10
                                        font.strikeout: taskRow.modelData.done
                                        elide: Text.ElideRight
                                    }
                                }

                                MouseArea {
                                    id: taskTextHover
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        if (taskRow.modelData.rawNote) {
                                            agendaPanel.openNoteEditor(taskRow.modelData.rawNote)
                                        }
                                    }
                                }
                            }

                            Item {
                                implicitWidth: 16
                                implicitHeight: 16

                                Text {
                                    anchors.centerIn: parent
                                    text: "\uf1f8"
                                    font.pixelSize: 9
                                    color: taskDelHover.containsMouse
                                        ? AetherBridge.dangerColor
                                        : AetherBridge.onSurfaceMuted
                                }

                                MouseArea {
                                    id: taskDelHover
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: AetherBridge.requestRemoveQuickNote(taskRow.modelData.id)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
