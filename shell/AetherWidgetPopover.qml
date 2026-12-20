pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "bridge"
import "components"

// Interactive Wayland Overlay Popover for Desktop Widget Mini-Apps.
// Mounted strictly under Loader { active: AetherBridge.activeWidgetPopoverKind.length > 0 }
// -> 0 MB RAM and 0 FPS when closed; receives exclusive keyboard focus while open.
PanelWindow {
    id: popoverWindow

    signal closeRequested()

    readonly property string kind: AetherBridge.activeWidgetPopoverKind
    readonly property var payload: AetherBridge.activeWidgetPopoverData || ({})

    // Quick Notes editor state
    property int editNoteId: 0
    property string editNoteKind: "note"
    property bool editNotePinned: false

    // Calendar agenda state
    property string selectedDateIso: ""
    property string selectedEventAccent: "primary"

    // Focus timer config state
    property int draftFocusMins: AetherBridge.focusDurationMinutes
    property int draftBreakMins: AetherBridge.focusBreakMinutes

    // Clipboard copy feedback
    property bool ipCopied: false

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:widget-popover"
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    function todayIsoString() {
        const d = new Date()
        const y = d.getFullYear()
        const m = String(d.getMonth() + 1).padStart(2, "0")
        const day = String(d.getDate()).padStart(2, "0")
        return y + "-" + m + "-" + day
    }

    function syncFromPayload() {
        const p = popoverWindow.payload || ({})
        if (popoverWindow.kind === "quick_notes") {
            popoverWindow.editNoteId = Number(p.id || 0)
            popoverWindow.editNoteKind = String(p.kind || "note")
            popoverWindow.editNotePinned = Boolean(p.pinned)
            noteTitleField.text = String(p.title || p.text || "")
            noteBodyArea.text = String(p.body || "")
            noteDateField.text = String(p.date || "")
            noteTitleField.forceActiveFocus()
        } else if (popoverWindow.kind === "calendar") {
            popoverWindow.selectedDateIso = String(p.date || todayIsoString())
            popoverWindow.selectedEventAccent = "primary"
            eventTimeField.text = ""
            eventTitleField.text = ""
            eventTitleField.forceActiveFocus()
        } else if (popoverWindow.kind === "focus_timer") {
            popoverWindow.draftFocusMins = AetherBridge.focusDurationMinutes
            popoverWindow.draftBreakMins = AetherBridge.focusBreakMinutes
            focusLabelField.text = AetherBridge.focusSessionLabel
            focusCustomMinsField.text = String(AetherBridge.focusDurationMinutes)
            focusLabelField.forceActiveFocus()
        } else if (popoverWindow.kind === "weather") {
            weatherCityField.text = AetherBridge.weatherLocation
            weatherCityField.forceActiveFocus()
        }
    }

    function saveCurrentNote() {
        const title = noteTitleField.text.trim()
        if (title.length === 0) {
            return
        }
        AetherBridge.requestSaveQuickNote(
            popoverWindow.editNoteId,
            title,
            noteBodyArea.text,
            popoverWindow.editNoteKind,
            noteDateField.text.trim(),
            popoverWindow.editNotePinned
        )
        popoverWindow.closeRequested()
    }

    function addCalendarEvent() {
        const title = eventTitleField.text.trim()
        if (title.length === 0) {
            return
        }
        AetherBridge.requestSaveCalendarEvent(
            0,
            popoverWindow.selectedDateIso,
            eventTimeField.text.trim(),
            title,
            popoverWindow.selectedEventAccent
        )
        eventTimeField.text = ""
        eventTitleField.text = ""
    }

    function accentForTag(tag) {
        if (tag === "secondary") {
            return AetherBridge.secondary
        }
        if (tag === "tertiary") {
            return AetherBridge.tertiary
        }
        return AetherBridge.primary
    }

    function dayAgendaItems() {
        const target = popoverWindow.selectedDateIso
        const items = []
        const events = Array.isArray(AetherBridge.calendarEvents) ? AetherBridge.calendarEvents : []
        for (let i = 0; i < events.length; i++) {
            const ev = events[i]
            if (ev && String(ev.date || "") === target) {
                items.push({
                    source: "event",
                    id: Number(ev.id || 0),
                    time: String(ev.time || ""),
                    title: String(ev.title || ""),
                    done: Boolean(ev.done),
                    tag: String(ev.accent_tag || "primary")
                })
            }
        }
        const notes = Array.isArray(AetherBridge.quickNotes) ? AetherBridge.quickNotes : []
        for (let j = 0; j < notes.length; j++) {
            const n = notes[j]
            if (n && String(n.date || "") === target) {
                items.push({
                    source: "note",
                    id: Number(n.id || 0),
                    time: n.kind === "task" ? "Tarea" : "Nota",
                    title: String(n.text || ""),
                    done: String(n.state || "open") === "completed",
                    tag: "tertiary"
                })
            }
        }
        return items
    }

    Component.onCompleted: {
        syncFromPayload()
        rootScope.forceActiveFocus()
    }

    onKindChanged: syncFromPayload()

    Process {
        id: btopLauncher
        command: [
            "sh", "-c",
            "if command -v ghostty >/dev/null 2>&1; then exec ghostty -e btop; " +
            "elif command -v kitty >/dev/null 2>&1; then exec kitty -e btop; " +
            "elif command -v alacritty >/dev/null 2>&1; then exec alacritty -e btop; " +
            "else exec foot -e btop; fi"
        ]
    }

    Process {
        id: clipboardCopyProc
    }

    Timer {
        id: copiedResetTimer
        interval: 1600
        onTriggered: popoverWindow.ipCopied = false
    }

    FocusScope {
        id: rootScope
        anchors.fill: parent
        focus: true

        Keys.onEscapePressed: function (event) {
            event.accepted = true
            popoverWindow.closeRequested()
        }

        // Outside-click backdrop scrim
        Rectangle {
            anchors.fill: parent
            color: Qt.rgba(0, 0, 0, 0.36)

            MouseArea {
                anchors.fill: parent
                onClicked: popoverWindow.closeRequested()
            }
        }

        AetherGlassCard {
            id: cardContainer
            anchors.centerIn: parent
            width: Math.min(parent.width - 48, popoverWindow.kind === "calendar" || popoverWindow.kind === "quick_notes" ? 470 : 430)
            implicitHeight: contentColumn.implicitHeight + 36
            popoverSurface: true
            showGlow: true
            cardRadius: 18
            padding: 18

            // Eat clicks inside the card so they don't dismiss the backdrop
            MouseArea {
                anchors.fill: parent
                z: -1
                onClicked: function (mouse) {
                    mouse.accepted = true
                }
            }

            ColumnLayout {
                id: contentColumn
                width: parent.width
                spacing: 12

                // Header bar
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Rectangle {
                        implicitWidth: 28
                        implicitHeight: 28
                        radius: 8
                        color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.16)
                        border.width: 1
                        border.color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.38)

                        Text {
                            anchors.centerIn: parent
                            font.pixelSize: 13
                            color: AetherBridge.primary
                            text: {
                                if (popoverWindow.kind === "quick_notes") return "\uf249"
                                if (popoverWindow.kind === "calendar") return "\uf073"
                                if (popoverWindow.kind === "focus_timer") return "\uf017"
                                if (popoverWindow.kind === "weather") return "\uf0c2"
                                if (popoverWindow.kind === "system_hardware") return "\uf2db"
                                return "\uf1eb"
                            }
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1

                        Text {
                            font.pixelSize: 14
                            font.weight: Font.DemiBold
                            color: AetherBridge.onSurface
                            text: {
                                if (popoverWindow.kind === "quick_notes") {
                                    return popoverWindow.editNoteId > 0 ? "Editar Nota / Tarea" : "Nueva Nota o Tarea"
                                }
                                if (popoverWindow.kind === "calendar") return "Agenda del Día · " + popoverWindow.selectedDateIso
                                if (popoverWindow.kind === "focus_timer") return "Configurar Temporizador Focus"
                                if (popoverWindow.kind === "weather") return "Pronóstico y Ubicación"
                                if (popoverWindow.kind === "system_hardware") return "Procesos del Sistema (Top 5)"
                                return "Detalles de Red"
                            }
                        }

                        Text {
                            font.pixelSize: 10
                            color: AetherBridge.onSurfaceMuted
                            text: "Esc para cerrar"
                        }
                    }

                    AetherButton {
                        icon: "\uf00d"
                        variant: "ghost"
                        implicitHeight: 28
                        horizontalPadding: 8
                        onClicked: popoverWindow.closeRequested()
                    }
                }

                // -----------------------------------------------------------------
                // 1. QUICK NOTES & PLANNER MINI-APP
                // -----------------------------------------------------------------
                ColumnLayout {
                    visible: popoverWindow.kind === "quick_notes"
                    Layout.fillWidth: true
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        AetherButton {
                            Layout.fillWidth: true
                            text: "Nota libre"
                            icon: "\uf249"
                            variant: popoverWindow.editNoteKind === "note" ? "primary" : "secondary"
                            active: popoverWindow.editNoteKind === "note"
                            implicitHeight: 32
                            onClicked: popoverWindow.editNoteKind = "note"
                        }

                        AetherButton {
                            Layout.fillWidth: true
                            text: "Tarea del día"
                            icon: "\uf046"
                            variant: popoverWindow.editNoteKind === "task" ? "primary" : "secondary"
                            active: popoverWindow.editNoteKind === "task"
                            implicitHeight: 32
                            onClicked: {
                                popoverWindow.editNoteKind = "task"
                                if (noteDateField.text.trim().length === 0) {
                                    noteDateField.text = popoverWindow.todayIsoString()
                                }
                            }
                        }

                        AetherButton {
                            icon: "\uf08d"
                            text: popoverWindow.editNotePinned ? "Fijada" : "Fijar"
                            variant: popoverWindow.editNotePinned ? "primary" : "ghost"
                            active: popoverWindow.editNotePinned
                            implicitHeight: 32
                            onClicked: popoverWindow.editNotePinned = !popoverWindow.editNotePinned
                        }
                    }

                    TextField {
                        id: noteTitleField
                        Layout.fillWidth: true
                        implicitHeight: 36
                        placeholderText: "Título de la nota o tarea..."
                        color: AetherBridge.onSurface
                        placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 13
                        leftPadding: 12
                        rightPadding: 12
                        background: Rectangle {
                            radius: 10
                            color: AetherBridge.glassPillBg
                            border.width: 1
                            border.color: noteTitleField.activeFocus ? AetherBridge.primary : AetherBridge.outline
                        }
                        Keys.onReturnPressed: function (event) {
                            if (event.modifiers & Qt.ControlModifier) {
                                event.accepted = true
                                popoverWindow.saveCurrentNote()
                            } else {
                                noteBodyArea.forceActiveFocus()
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 112
                        radius: 10
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: noteBodyArea.activeFocus ? AetherBridge.primary : AetherBridge.outline

                        ScrollView {
                            anchors.fill: parent
                            anchors.margins: 6
                            clip: true

                            TextArea {
                                id: noteBodyArea
                                placeholderText: "Detalles, subtareas o apuntes rápidos..."
                                color: AetherBridge.onSurface
                                placeholderTextColor: AetherBridge.onSurfaceMuted
                                font.pixelSize: 12
                                wrapMode: TextEdit.Wrap
                                background: Item {}
                                Keys.onPressed: function (event) {
                                    if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                                        && (event.modifiers & Qt.ControlModifier)) {
                                        event.accepted = true
                                        popoverWindow.saveCurrentNote()
                                    }
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Text {
                            font.pixelSize: 11
                            color: AetherBridge.onSurfaceMuted
                            text: "Fecha:"
                        }

                        TextField {
                            id: noteDateField
                            Layout.fillWidth: true
                            implicitHeight: 32
                            placeholderText: "YYYY-MM-DD (opcional)"
                            color: AetherBridge.onSurface
                            placeholderTextColor: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                            leftPadding: 10
                            rightPadding: 10
                            background: Rectangle {
                                radius: 8
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: noteDateField.activeFocus ? AetherBridge.primary : AetherBridge.outline
                            }
                        }

                        AetherButton {
                            text: "Hoy"
                            variant: "secondary"
                            implicitHeight: 32
                            horizontalPadding: 10
                            onClicked: noteDateField.text = popoverWindow.todayIsoString()
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        AetherButton {
                            visible: popoverWindow.editNoteId > 0
                            text: "Eliminar"
                            icon: "\uf1f8"
                            variant: "danger"
                            implicitHeight: 34
                            onClicked: {
                                AetherBridge.requestRemoveQuickNote(popoverWindow.editNoteId)
                                popoverWindow.closeRequested()
                            }
                        }

                        Item { Layout.fillWidth: true }

                        AetherButton {
                            text: "Cancelar"
                            variant: "ghost"
                            implicitHeight: 34
                            onClicked: popoverWindow.closeRequested()
                        }

                        AetherButton {
                            text: "Guardar (Ctrl+Enter)"
                            icon: "\uf00c"
                            variant: "primary"
                            implicitHeight: 34
                            onClicked: popoverWindow.saveCurrentNote()
                        }
                    }
                }

                // -----------------------------------------------------------------
                // 2. CALENDAR DAY AGENDA MINI-APP
                // -----------------------------------------------------------------
                ColumnLayout {
                    visible: popoverWindow.kind === "calendar"
                    Layout.fillWidth: true
                    spacing: 10

                    // Agenda items list
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Repeater {
                            model: popoverWindow.kind === "calendar" ? popoverWindow.dayAgendaItems() : []

                            delegate: Rectangle {
                                id: agendaRow
                                required property var modelData
                                Layout.fillWidth: true
                                implicitHeight: 38
                                radius: 10
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: Qt.rgba(
                                    popoverWindow.accentForTag(modelData.tag).r,
                                    popoverWindow.accentForTag(modelData.tag).g,
                                    popoverWindow.accentForTag(modelData.tag).b,
                                    0.32
                                )

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 8
                                    spacing: 8

                                    Rectangle {
                                        implicitWidth: 18
                                        implicitHeight: 18
                                        radius: 5
                                        color: agendaRow.modelData.done
                                            ? popoverWindow.accentForTag(agendaRow.modelData.tag)
                                            : "transparent"
                                        border.width: 1.5
                                        border.color: popoverWindow.accentForTag(agendaRow.modelData.tag)

                                        Text {
                                            anchors.centerIn: parent
                                            visible: agendaRow.modelData.done
                                                            font.pixelSize: 10
                                            color: AetherBridge.surfaceColor
                                            text: "\uf00c"
                                        }

                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                if (agendaRow.modelData.source === "event") {
                                                    AetherBridge.requestToggleCalendarEvent(agendaRow.modelData.id)
                                                } else {
                                                    AetherBridge.requestToggleQuickNote(agendaRow.modelData.id)
                                                }
                                            }
                                        }
                                    }

                                    Rectangle {
                                        visible: agendaRow.modelData.time.length > 0
                                        implicitWidth: timeBadgeText.implicitWidth + 10
                                        implicitHeight: 20
                                        radius: 6
                                        color: Qt.rgba(
                                            popoverWindow.accentForTag(agendaRow.modelData.tag).r,
                                            popoverWindow.accentForTag(agendaRow.modelData.tag).g,
                                            popoverWindow.accentForTag(agendaRow.modelData.tag).b,
                                            0.18
                                        )

                                        Text {
                                            id: timeBadgeText
                                            anchors.centerIn: parent
                                            font.pixelSize: 10
                                            font.weight: Font.DemiBold
                                            color: popoverWindow.accentForTag(agendaRow.modelData.tag)
                                            text: agendaRow.modelData.time
                                        }
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        font.pixelSize: 12
                                        font.strikeout: agendaRow.modelData.done
                                        color: agendaRow.modelData.done ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                                        elide: Text.ElideRight
                                        text: agendaRow.modelData.title
                                    }

                                    AetherButton {
                                        icon: "\uf1f8"
                                        variant: "ghost"
                                        implicitHeight: 26
                                        horizontalPadding: 6
                                        onClicked: {
                                            if (agendaRow.modelData.source === "event") {
                                                AetherBridge.requestRemoveCalendarEvent(agendaRow.modelData.id)
                                            } else {
                                                AetherBridge.requestRemoveQuickNote(agendaRow.modelData.id)
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        Text {
                            visible: popoverWindow.kind === "calendar" && popoverWindow.dayAgendaItems().length === 0
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignHCenter
                            padding: 12
                            font.pixelSize: 12
                            color: AetherBridge.onSurfaceMuted
                            text: "Sin eventos ni tareas programadas para este día."
                        }
                    }

                    // Quick-add row
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        TextField {
                            id: eventTimeField
                            Layout.preferredWidth: 72
                            implicitHeight: 34
                            placeholderText: "14:30"
                            color: AetherBridge.onSurface
                            placeholderTextColor: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                            horizontalAlignment: Text.AlignHCenter
                            background: Rectangle {
                                radius: 8
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: eventTimeField.activeFocus ? AetherBridge.primary : AetherBridge.outline
                            }
                        }

                        TextField {
                            id: eventTitleField
                            Layout.fillWidth: true
                            implicitHeight: 34
                            placeholderText: "Nuevo evento o recordatorio..."
                            color: AetherBridge.onSurface
                            placeholderTextColor: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                            leftPadding: 10
                            rightPadding: 10
                            background: Rectangle {
                                radius: 8
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: eventTitleField.activeFocus ? AetherBridge.primary : AetherBridge.outline
                            }
                            onAccepted: popoverWindow.addCalendarEvent()
                        }

                        // Accent color tag dots
                        Row {
                            spacing: 4
                            Repeater {
                                model: ["primary", "secondary", "tertiary"]
                                delegate: Rectangle {
                                    id: tagDot
                                    required property string modelData
                                    width: 14
                                    height: 14
                                    radius: 7
                                    color: popoverWindow.accentForTag(tagDot.modelData)
                                    border.width: popoverWindow.selectedEventAccent === tagDot.modelData ? 2 : 0
                                    border.color: AetherBridge.onSurface
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: popoverWindow.selectedEventAccent = tagDot.modelData
                                    }
                                }
                            }
                        }

                        AetherButton {
                            text: "Añadir"
                            icon: "\uf067"
                            variant: "primary"
                            implicitHeight: 34
                            onClicked: popoverWindow.addCalendarEvent()
                        }
                    }
                }

                // -----------------------------------------------------------------
                // 3. FOCUS TIMER MINI-APP
                // -----------------------------------------------------------------
                ColumnLayout {
                    visible: popoverWindow.kind === "focus_timer"
                    Layout.fillWidth: true
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            Layout.fillWidth: true
                            font.pixelSize: 12
                            color: AetherBridge.onSurfaceMuted
                            text: "Etiqueta de sesión"
                        }
                        Rectangle {
                            implicitWidth: completedText.implicitWidth + 14
                            implicitHeight: 22
                            radius: 11
                            color: Qt.rgba(AetherBridge.secondary.r, AetherBridge.secondary.g, AetherBridge.secondary.b, 0.16)
                            Text {
                                id: completedText
                                anchors.centerIn: parent
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                                color: AetherBridge.secondary
                                text: "Completadas hoy: " + AetherBridge.focusCompletedCount
                            }
                        }
                    }

                    TextField {
                        id: focusLabelField
                        Layout.fillWidth: true
                        implicitHeight: 36
                        placeholderText: "Ej. Estudiar Circuitos..."
                        color: AetherBridge.onSurface
                        placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 13
                        leftPadding: 12
                        rightPadding: 12
                        background: Rectangle {
                            radius: 10
                            color: AetherBridge.glassPillBg
                            border.width: 1
                            border.color: focusLabelField.activeFocus ? AetherBridge.primary : AetherBridge.outline
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Repeater {
                            model: [15, 25, 45, 50, 60]
                            delegate: AetherButton {
                                required property int modelData
                                text: modelData + "m"
                                variant: popoverWindow.draftFocusMins === modelData ? "primary" : "secondary"
                                active: popoverWindow.draftFocusMins === modelData
                                implicitHeight: 30
                                horizontalPadding: 10
                                onClicked: {
                                    popoverWindow.draftFocusMins = modelData
                                    focusCustomMinsField.text = String(modelData)
                                }
                            }
                        }

                        TextField {
                            id: focusCustomMinsField
                            Layout.fillWidth: true
                            implicitHeight: 30
                            placeholderText: "Min"
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                            horizontalAlignment: Text.AlignHCenter
                            validator: IntValidator { bottom: 1; top: 180 }
                            background: Rectangle {
                                radius: 8
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: focusCustomMinsField.activeFocus ? AetherBridge.primary : AetherBridge.outline
                            }
                            onTextChanged: {
                                const v = parseInt(text, 10)
                                if (!isNaN(v) && v >= 1 && v <= 180) {
                                    popoverWindow.draftFocusMins = v
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text {
                            font.pixelSize: 11
                            color: AetherBridge.onSurfaceMuted
                            text: "Descanso:"
                        }
                        Repeater {
                            model: [5, 10, 15]
                            delegate: AetherButton {
                                required property int modelData
                                text: modelData + "m"
                                variant: popoverWindow.draftBreakMins === modelData ? "primary" : "ghost"
                                active: popoverWindow.draftBreakMins === modelData
                                implicitHeight: 28
                                horizontalPadding: 10
                                onClicked: popoverWindow.draftBreakMins = modelData
                            }
                        }
                        Item { Layout.fillWidth: true }
                        AetherButton {
                            text: "Aplicar"
                            icon: "\uf00c"
                            variant: "primary"
                            implicitHeight: 32
                            onClicked: {
                                AetherBridge.focusSessionLabel = focusLabelField.text.trim().length > 0
                                    ? focusLabelField.text.trim()
                                    : "Sesión de enfoque"
                                AetherBridge.focusDurationMinutes = popoverWindow.draftFocusMins
                                AetherBridge.focusBreakMinutes = popoverWindow.draftBreakMins
                                AetherBridge.focusTimerConfigRevision = AetherBridge.focusTimerConfigRevision + 1
                                popoverWindow.closeRequested()
                            }
                        }
                    }
                }

                // -----------------------------------------------------------------
                // 4. WEATHER EXTENDED MINI-APP
                // -----------------------------------------------------------------
                ColumnLayout {
                    visible: popoverWindow.kind === "weather"
                    Layout.fillWidth: true
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 14

                        Text {
                            font.pixelSize: 32
                            font.weight: Font.Bold
                            color: AetherBridge.onSurface
                            text: AetherBridge.weatherData && AetherBridge.weatherData.temp_c !== undefined
                                ? AetherBridge.weatherData.temp_c + "°C"
                                : "--°C"
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text {
                                font.pixelSize: 13
                                font.weight: Font.DemiBold
                                color: AetherBridge.primary
                                text: AetherBridge.weatherData && AetherBridge.weatherData.location_label
                                    ? String(AetherBridge.weatherData.location_label)
                                    : "Sin ubicación"
                            }
                            Text {
                                font.pixelSize: 11
                                color: AetherBridge.onSurfaceMuted
                                text: {
                                    const w = AetherBridge.weatherData
                                    if (!w) return "Cargando datos meteorológicos..."
                                    const hum = w.humidity_percent !== undefined && w.humidity_percent !== null ? ("Humedad " + w.humidity_percent + "%") : ""
                                    const wind = w.wind_kmh !== undefined && w.wind_kmh !== null ? ("Viento " + w.wind_kmh + " km/h") : ""
                                    const app = w.apparent_temp_c !== undefined && w.apparent_temp_c !== null ? ("Sensación " + w.apparent_temp_c + "°C") : ""
                                    return [hum, wind, app].filter(Boolean).join(" · ") || String(w.condition_label || "")
                                }
                            }
                        }

                        AetherButton {
                            icon: "\uf021"
                            variant: "secondary"
                            implicitHeight: 32
                            horizontalPadding: 10
                            onClicked: AetherBridge.requestRefreshWeather()
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Repeater {
                            model: AetherBridge.weatherData && Array.isArray(AetherBridge.weatherData.forecast)
                                ? AetherBridge.weatherData.forecast
                                : []

                            delegate: Rectangle {
                                id: fcDay
                                required property var modelData
                                Layout.fillWidth: true
                                implicitHeight: 54
                                radius: 10
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: AetherBridge.outline

                                ColumnLayout {
                                    anchors.centerIn: parent
                                    spacing: 2
                                    Text {
                                        Layout.alignment: Qt.AlignHCenter
                                        font.pixelSize: 10
                                        color: AetherBridge.onSurfaceMuted
                                        text: String(fcDay.modelData.day_label || "")
                                    }
                                    Text {
                                        Layout.alignment: Qt.AlignHCenter
                                        font.pixelSize: 12
                                        font.weight: Font.DemiBold
                                        color: AetherBridge.onSurface
                                        text: fcDay.modelData.temp_min_c + "° / " + fcDay.modelData.temp_max_c + "°"
                                    }
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        TextField {
                            id: weatherCityField
                            Layout.fillWidth: true
                            implicitHeight: 34
                            placeholderText: "Cambiar ciudad (ej. Lima, Tokyo)..."
                            color: AetherBridge.onSurface
                            placeholderTextColor: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                            leftPadding: 10
                            rightPadding: 10
                            background: Rectangle {
                                radius: 8
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: weatherCityField.activeFocus ? AetherBridge.primary : AetherBridge.outline
                            }
                            onAccepted: AetherBridge.requestSetWeatherLocation(weatherCityField.text)
                        }

                        AetherButton {
                            text: "Aplicar"
                            variant: "primary"
                            implicitHeight: 34
                            onClicked: AetherBridge.requestSetWeatherLocation(weatherCityField.text)
                        }
                    }
                }

                // -----------------------------------------------------------------
                // 5. SYSTEM HARDWARE TOP 5 PROCESSES MINI-APP
                // -----------------------------------------------------------------
                ColumnLayout {
                    visible: popoverWindow.kind === "system_hardware"
                    Layout.fillWidth: true
                    spacing: 8

                    Repeater {
                        model: popoverWindow.kind === "system_hardware" ? AetherBridge.topProcesses : []

                        delegate: Rectangle {
                            id: procRow
                            required property var modelData
                            Layout.fillWidth: true
                            implicitHeight: 32
                            radius: 8
                            color: AetherBridge.glassPillBg
                            border.width: 1
                            border.color: AetherBridge.outline

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                spacing: 8

                                Text {
                                    Layout.preferredWidth: 46
                                    font.pixelSize: 10
                                    color: AetherBridge.onSurfaceMuted
                                    text: "#" + procRow.modelData.pid
                                }

                                Text {
                                    Layout.fillWidth: true
                                    font.pixelSize: 12
                                    font.weight: Font.Medium
                                    color: AetherBridge.onSurface
                                    elide: Text.ElideRight
                                    text: String(procRow.modelData.name || "")
                                }

                                Text {
                                    font.pixelSize: 11
                                    font.weight: Font.DemiBold
                                    color: AetherBridge.primary
                                    text: (Number(procRow.modelData.cpu_percent_tenths || 0) / 10).toFixed(1) + "% CPU"
                                }

                                Text {
                                    Layout.preferredWidth: 64
                                    horizontalAlignment: Text.AlignRight
                                    font.pixelSize: 11
                                    color: AetherBridge.secondary
                                    text: Number(procRow.modelData.mem_mib || 0) + " MiB"
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        AetherButton {
                            text: "Refrescar"
                            icon: "\uf021"
                            variant: "secondary"
                            implicitHeight: 32
                            onClicked: AetherBridge.requestSystemDetails()
                        }

                        Item { Layout.fillWidth: true }

                        AetherButton {
                            text: "Abrir btop en terminal"
                            icon: "\uf120"
                            variant: "primary"
                            implicitHeight: 32
                            onClicked: {
                                btopLauncher.running = true
                                popoverWindow.closeRequested()
                            }
                        }
                    }
                }

                // -----------------------------------------------------------------
                // 6. NETWORK DETAILS MINI-APP
                // -----------------------------------------------------------------
                ColumnLayout {
                    visible: popoverWindow.kind === "network_monitor"
                    Layout.fillWidth: true
                    spacing: 10

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: netInfoCol.implicitHeight + 20
                        radius: 12
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        ColumnLayout {
                            id: netInfoCol
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 6

                            RowLayout {
                                Layout.fillWidth: true
                                Text {
                                    font.pixelSize: 11
                                    color: AetherBridge.onSurfaceMuted
                                    text: "Interfaz / SSID:"
                                }
                                Item { Layout.fillWidth: true }
                                Text {
                                    font.pixelSize: 12
                                    font.weight: Font.DemiBold
                                    color: AetherBridge.onSurface
                                    text: {
                                        const nd = AetherBridge.networkDetails
                                        if (!nd) return "Consultando..."
                                        const iface = String(nd.interface_name || "--")
                                        const ssid = nd.ssid ? (" · " + nd.ssid) : ""
                                        return iface + ssid
                                    }
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                Text {
                                    font.pixelSize: 11
                                    color: AetherBridge.onSurfaceMuted
                                    text: "IPv4 Local:"
                                }
                                Item { Layout.fillWidth: true }
                                Text {
                                    font.pixelSize: 13
                                    font.weight: Font.Bold
                                    color: AetherBridge.primary
                                    text: AetherBridge.networkDetails && AetherBridge.networkDetails.ipv4
                                        ? String(AetherBridge.networkDetails.ipv4)
                                        : "--"
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                Text {
                                    font.pixelSize: 11
                                    color: AetherBridge.onSurfaceMuted
                                    text: "Tráfico actual:"
                                }
                                Item { Layout.fillWidth: true }
                                Text {
                                    font.pixelSize: 12
                                    color: AetherBridge.secondary
                                    text: "↓ " + AetherBridge.netRxKibS + " KiB/s   ↑ " + AetherBridge.netTxKibS + " KiB/s"
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        AetherButton {
                            text: "Refrescar"
                            icon: "\uf021"
                            variant: "secondary"
                            implicitHeight: 32
                            onClicked: AetherBridge.requestSystemDetails()
                        }

                        Item { Layout.fillWidth: true }

                        AetherButton {
                            text: popoverWindow.ipCopied ? "¡IP Copiada!" : "Copiar IP"
                            icon: popoverWindow.ipCopied ? "\uf00c" : "\uf0c5"
                            variant: "primary"
                            implicitHeight: 32
                            onClicked: {
                                const ip = AetherBridge.networkDetails && AetherBridge.networkDetails.ipv4
                                    ? String(AetherBridge.networkDetails.ipv4)
                                    : ""
                                if (ip.length > 0 && ip !== "--") {
                                    clipboardCopyProc.command = ["wl-copy", ip]
                                    clipboardCopyProc.running = true
                                    popoverWindow.ipCopied = true
                                    copiedResetTimer.restart()
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
