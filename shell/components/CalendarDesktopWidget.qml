pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../bridge"
import "CalendarMath.js" as CalendarMath

AetherGlassCard {
    id: calCard

    required property date currentDate

    property int viewYear: CalendarMath.clampYear((currentDate || new Date()).getFullYear())
    property int viewMonth: ((currentDate || new Date()).getMonth() + 1)
    property string selectedDateIso: CalendarMath.dateObjToIso(currentDate)
    property string activeView: "month"
    property bool splitMode: false
    property bool yearPickerOpen: false
    property bool quickAddOpen: false
    property bool agendaInputFocused: false

    readonly property string todayIso: CalendarMath.dateObjToIso(currentDate)
    readonly property bool isViewingToday: {
        const d = currentDate || new Date()
        return calCard.viewYear === d.getFullYear()
            && calCard.viewMonth === (d.getMonth() + 1)
            && calCard.selectedDateIso === calCard.todayIso
    }
    readonly property bool sundayFirst: AetherBridge.effectiveWeekStart === "sunday"
    readonly property var weekdayLabels: {
        const raw = String(AetherI18n.t("cal_weekdays") || "L,M,X,J,V,S,D").split(",")
        if (raw.length === 7 && calCard.sundayFirst) {
            return [raw[6], raw[0], raw[1], raw[2], raw[3], raw[4], raw[5]]
        }
        return raw
    }

    readonly property var markersMap: CalendarMath.buildDateMarkersMap(
        AetherBridge.calendarEvents,
        AetherBridge.quickNotes,
        AetherBridge.icsCalendarEvents
    )

    readonly property var monthCells: CalendarMath.buildMonthCells(
        calCard.viewYear,
        calCard.viewMonth,
        calCard.sundayFirst,
        calCard.todayIso,
        calCard.selectedDateIso,
        calCard.markersMap
    )

    readonly property var decadeInfo: CalendarMath.decadeRange(calCard.viewYear)
    readonly property var selectedParts: CalendarMath.parseIsoDate(calCard.selectedDateIso)
    readonly property int selectedDayCount: {
        const m = calCard.markersMap[calCard.selectedDateIso]
        return m ? Number(m.count || 0) : 0
    }

    readonly property bool wantsKeyboardFocus: calCard.yearPickerOpen
        || yearInputField.activeFocus
        || calCard.agendaInputFocused

    readonly property int preferredWidth: {
        if (calCard.splitMode) {
            return calCard.activeView === "year" ? 616 : 552
        }
        return calCard.activeView === "year" ? 364 : 300
    }

    readonly property var viewTabs: [
        { key: "month", labelKey: "cal_view_month" },
        { key: "year", labelKey: "cal_view_year" },
        { key: "agenda", labelKey: "cal_view_agenda" }
    ]

    function stepMonth(delta) {
        const next = CalendarMath.shiftMonth(calCard.viewYear, calCard.viewMonth, delta)
        calCard.viewYear = next.year
        calCard.viewMonth = next.month
    }

    function setYearClamped(nextYear) {
        calCard.viewYear = CalendarMath.clampYear(nextYear)
    }

    function jumpToToday() {
        const d = calCard.currentDate || new Date()
        calCard.viewYear = CalendarMath.clampYear(d.getFullYear())
        calCard.viewMonth = d.getMonth() + 1
        calCard.selectedDateIso = CalendarMath.dateObjToIso(d)
        calCard.yearPickerOpen = false
    }

    function commitYearInput() {
        const parsed = parseInt(yearInputField.text.trim(), 10)
        if (!isNaN(parsed)) {
            calCard.setYearClamped(parsed)
        }
        calCard.yearPickerOpen = false
    }

    function selectDayCell(cell) {
        if (!cell || !cell.selectable || cell.isoDate.length === 0) {
            return
        }
        calCard.selectedDateIso = cell.isoDate
        if (!cell.inCurrentMonth) {
            calCard.viewYear = cell.year
            calCard.viewMonth = cell.month
        }
    }

    function openQuickAddForSelectedDay() {
        calCard.yearPickerOpen = false
        calCard.quickAddOpen = true
        if (!calCard.splitMode) {
            calCard.activeView = "agenda"
        }
    }

    function dotColorForTag(tag, isTodayCell) {
        if (isTodayCell) {
            return AetherBridge.safeAccentText
        }
        if (tag === "secondary") {
            return AetherBridge.secondary
        }
        if (tag === "tertiary") {
            return AetherBridge.tertiary
        }
        return AetherBridge.safeAccent
    }

    onYearPickerOpenChanged: {
        if (calCard.yearPickerOpen) {
            yearInputField.text = String(calCard.viewYear)
            Qt.callLater(function () {
                yearInputField.forceActiveFocus()
                yearInputField.selectAll()
            })
        }
    }

    implicitWidth: calCard.preferredWidth
    implicitHeight: calCol.implicitHeight + 24
    padding: 12
    surfaceVariant: AetherBridge.resolvedWidgetStyle
    glowIntensity: AetherBridge.resolvedGlowLevel

    ColumnLayout {
        id: calCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            Rectangle {
                implicitWidth: 20
                implicitHeight: 22
                radius: 6
                color: prevMonthHover.containsMouse ? AetherBridge.primarySubtle : "transparent"

                Text {
                    id: prevMonthIcon
                    anchors.centerIn: parent
                    font.pixelSize: 9
                    color: AetherBridge.onSurfaceMuted
                    text: "\uf053"
                    transform: Scale {
                        origin.x: prevMonthIcon.width / 2
                        xScale: AetherBridge.isRtl ? -1 : 1
                    }
                }

                MouseArea {
                    id: prevMonthHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (calCard.activeView === "year") {
                            calCard.setYearClamped(calCard.viewYear - 1)
                        } else {
                            calCard.stepMonth(-1)
                        }
                    }
                }
            }

            Text {
                text: AetherI18n.monthNameFull(calCard.viewMonth - 1)
                color: AetherBridge.onSurface
                font.pixelSize: 12
                font.bold: true
                elide: Text.ElideRight
                Layout.fillWidth: true

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: calCard.activeView = "month"
                }
            }

            Rectangle {
                implicitWidth: 20
                implicitHeight: 22
                radius: 6
                color: nextMonthHover.containsMouse ? AetherBridge.primarySubtle : "transparent"

                Text {
                    id: nextMonthIcon
                    anchors.centerIn: parent
                    font.pixelSize: 9
                    color: AetherBridge.onSurfaceMuted
                    text: "\uf054"
                    transform: Scale {
                        origin.x: nextMonthIcon.width / 2
                        xScale: AetherBridge.isRtl ? -1 : 1
                    }
                }

                MouseArea {
                    id: nextMonthHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (calCard.activeView === "year") {
                            calCard.setYearClamped(calCard.viewYear + 1)
                        } else {
                            calCard.stepMonth(1)
                        }
                    }
                }
            }

            Rectangle {
                implicitWidth: yearChipRow.implicitWidth + 6
                implicitHeight: 22
                radius: 6
                color: calCard.yearPickerOpen
                    ? AetherBridge.safeAccent
                    : AetherBridge.glassPillBg
                border.width: calCard.yearPickerOpen ? 0 : 1
                border.color: yearBtnHover.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                RowLayout {
                    id: yearChipRow
                    anchors.centerIn: parent
                    spacing: 2

                    Item {
                        implicitWidth: 14
                        implicitHeight: 18

                        Text {
                            id: prevYearGlyph
                            anchors.centerIn: parent
                            text: "\uf053"
                            color: calCard.yearPickerOpen
                                ? AetherBridge.safeAccentText
                                : (prevYearHover.containsMouse ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                            font.pixelSize: 8
                            transform: Scale {
                                origin.x: prevYearGlyph.width / 2
                                xScale: AetherBridge.isRtl ? -1 : 1
                            }
                        }

                        MouseArea {
                            id: prevYearHover
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: calCard.setYearClamped(calCard.viewYear - 1)
                        }
                    }

                    Item {
                        implicitWidth: yearNumText.implicitWidth + 4
                        implicitHeight: 18

                        Text {
                            id: yearNumText
                            anchors.centerIn: parent
                            text: String(calCard.viewYear)
                            color: calCard.yearPickerOpen ? AetherBridge.safeAccentText : AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: true
                            font.features: ({ "tnum": 1 })
                        }

                        MouseArea {
                            id: yearBtnHover
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: calCard.yearPickerOpen = !calCard.yearPickerOpen
                        }
                    }

                    Item {
                        implicitWidth: 14
                        implicitHeight: 18

                        Text {
                            id: nextYearGlyph
                            anchors.centerIn: parent
                            text: "\uf054"
                            color: calCard.yearPickerOpen
                                ? AetherBridge.safeAccentText
                                : (nextYearHover.containsMouse ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted)
                            font.pixelSize: 8
                            transform: Scale {
                                origin.x: nextYearGlyph.width / 2
                                xScale: AetherBridge.isRtl ? -1 : 1
                            }
                        }

                        MouseArea {
                            id: nextYearHover
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: calCard.setYearClamped(calCard.viewYear + 1)
                        }
                    }
                }
            }

            Rectangle {
                implicitWidth: todayLabel.implicitWidth + 10
                implicitHeight: 22
                radius: 6
                color: calCard.isViewingToday
                    ? "transparent"
                    : (todayHover.containsMouse ? AetherBridge.safeAccent : AetherBridge.primarySubtle)
                border.width: 1
                border.color: calCard.isViewingToday ? AetherBridge.outline : AetherBridge.safeAccent

                Text {
                    id: todayLabel
                    anchors.centerIn: parent
                    text: AetherI18n.t("cal_today")
                    color: calCard.isViewingToday
                        ? AetherBridge.onSurfaceMuted
                        : (todayHover.containsMouse ? AetherBridge.safeAccentText : AetherBridge.accentLabel)
                    font.pixelSize: 9
                    font.bold: true
                }

                MouseArea {
                    id: todayHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: calCard.jumpToToday()
                }
            }

            Rectangle {
                implicitWidth: 22
                implicitHeight: 22
                radius: 6
                color: quickAddHover.containsMouse ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                border.width: quickAddHover.containsMouse ? 0 : 1
                border.color: AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: "\uf067"
                    color: quickAddHover.containsMouse ? AetherBridge.safeAccentText : AetherBridge.onSurface
                    font.pixelSize: 9
                }

                MouseArea {
                    id: quickAddHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: calCard.openQuickAddForSelectedDay()
                }

                ToolTip.visible: quickAddHover.containsMouse
                ToolTip.delay: 350
                ToolTip.text: AetherI18n.t("cal_quick_add")
            }

            Rectangle {
                implicitWidth: 22
                implicitHeight: 22
                radius: 6
                color: calCard.splitMode
                    ? AetherBridge.primarySubtle
                    : (splitHover.containsMouse ? AetherBridge.primarySubtle : "transparent")
                border.width: calCard.splitMode ? 1 : 0
                border.color: AetherBridge.safeAccent

                Text {
                    anchors.centerIn: parent
                    text: calCard.splitMode ? "\uf0c9" : "\uf0db"
                    color: calCard.splitMode ? AetherBridge.accentLabel : AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                }

                MouseArea {
                    id: splitHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: calCard.splitMode = !calCard.splitMode
                }

                ToolTip.visible: splitHover.containsMouse
                ToolTip.delay: 350
                ToolTip.text: calCard.splitMode
                    ? AetherI18n.t("cal_collapse_compact")
                    : AetherI18n.t("cal_expand_split")
            }
        }

        Rectangle {
            visible: calCard.yearPickerOpen
            Layout.fillWidth: true
            implicitHeight: yearPickerCol.implicitHeight + 12
            radius: 10
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            ColumnLayout {
                id: yearPickerCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 6
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    Rectangle {
                        implicitWidth: 22
                        implicitHeight: 24
                        radius: 6
                        color: decPrevHover.containsMouse ? AetherBridge.primarySubtle : "transparent"
                        border.width: 1
                        border.color: AetherBridge.outline

                        Text {
                            id: decPrevGlyph
                            anchors.centerIn: parent
                            text: "\uf053"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            transform: Scale {
                                origin.x: decPrevGlyph.width / 2
                                xScale: AetherBridge.isRtl ? -1 : 1
                            }
                        }

                        MouseArea {
                            id: decPrevHover
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                calCard.setYearClamped(calCard.viewYear - 10)
                                yearInputField.text = String(calCard.viewYear)
                            }
                        }
                    }

                    Text {
                        text: String(calCard.decadeInfo.start) + "–" + String(calCard.decadeInfo.end)
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }

                    Rectangle {
                        implicitWidth: 22
                        implicitHeight: 24
                        radius: 6
                        color: decNextHover.containsMouse ? AetherBridge.primarySubtle : "transparent"
                        border.width: 1
                        border.color: AetherBridge.outline

                        Text {
                            id: decNextGlyph
                            anchors.centerIn: parent
                            text: "\uf054"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            transform: Scale {
                                origin.x: decNextGlyph.width / 2
                                xScale: AetherBridge.isRtl ? -1 : 1
                            }
                        }

                        MouseArea {
                            id: decNextHover
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                calCard.setYearClamped(calCard.viewYear + 10)
                                yearInputField.text = String(calCard.viewYear)
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    TextField {
                        id: yearInputField
                        Layout.preferredWidth: 74
                        implicitHeight: 24
                        maximumLength: 4
                        placeholderText: AetherI18n.t("cal_year_input_hint")
                        color: AetherBridge.onSurface
                        placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                        horizontalAlignment: Text.AlignHCenter
                        validator: IntValidator { bottom: 1900; top: 2100 }
                        background: Rectangle {
                            radius: 6
                            color: AetherBridge.surfaceColor
                            border.width: 1
                            border.color: yearInputField.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline
                        }
                        onAccepted: calCard.commitYearInput()
                        Keys.onEscapePressed: calCard.yearPickerOpen = false
                    }
                }

                GridLayout {
                    Layout.fillWidth: true
                    columns: 5
                    columnSpacing: 4
                    rowSpacing: 4

                    Repeater {
                        model: calCard.decadeInfo.years

                        Rectangle {
                            id: decYearCell
                            required property int modelData
                            readonly property bool isCurrent: decYearCell.modelData === calCard.viewYear

                            Layout.fillWidth: true
                            implicitHeight: 22
                            radius: 6
                            color: decYearCell.isCurrent
                                ? AetherBridge.safeAccent
                                : (decYearHover.containsMouse ? AetherBridge.primarySubtle : "transparent")
                            border.width: decYearCell.isCurrent ? 0 : 1
                            border.color: decYearHover.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                            Text {
                                anchors.centerIn: parent
                                text: String(decYearCell.modelData)
                                color: decYearCell.isCurrent
                                    ? AetherBridge.safeAccentText
                                    : AetherBridge.onSurface
                                font.pixelSize: 10
                                font.bold: decYearCell.isCurrent
                                font.features: ({ "tnum": 1 })
                            }

                            MouseArea {
                                id: decYearHover
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    calCard.setYearClamped(decYearCell.modelData)
                                    calCard.yearPickerOpen = false
                                }
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 26
            radius: 8
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            RowLayout {
                anchors.fill: parent
                anchors.margins: 2
                spacing: 2

                Repeater {
                    model: calCard.viewTabs

                    Rectangle {
                        id: segTab
                        required property var modelData
                        readonly property bool active: calCard.activeView === String(segTab.modelData.key)

                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 6
                        color: segTab.active
                            ? AetherBridge.safeAccent
                            : (segMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")

                        Text {
                            anchors.centerIn: parent
                            text: AetherI18n.t(String(segTab.modelData.labelKey))
                            color: segTab.active ? AetherBridge.safeAccentText : AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.bold: segTab.active
                        }

                        MouseArea {
                            id: segMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: calCard.activeView = String(segTab.modelData.key)
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                visible: calCard.activeView === "month" || (calCard.splitMode && calCard.activeView === "agenda")
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                spacing: 6

                Item {
                    Layout.fillWidth: true
                    implicitHeight: monthGrid.implicitHeight

                    WheelHandler {
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        onWheel: function (wheel) {
                            if (wheel.angleDelta.y > 0) {
                                calCard.stepMonth(-1)
                            } else if (wheel.angleDelta.y < 0) {
                                calCard.stepMonth(1)
                            }
                        }
                    }

                    GridLayout {
                        id: monthGrid
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        columns: 7
                        columnSpacing: 3
                        rowSpacing: 3

                        Repeater {
                            model: calCard.weekdayLabels

                            Text {
                                required property string modelData
                                Layout.fillWidth: true
                                horizontalAlignment: Text.AlignHCenter
                                text: modelData
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                                font.bold: true
                            }
                        }

                        Repeater {
                            model: calCard.monthCells

                            Rectangle {
                                id: dayCell
                                required property var modelData
                                readonly property bool isToday: Boolean(dayCell.modelData.isToday)
                                readonly property bool isSelected: Boolean(dayCell.modelData.isSelected)
                                readonly property bool inCur: Boolean(dayCell.modelData.inCurrentMonth)

                                Layout.fillWidth: true
                                implicitHeight: 28
                                radius: 7
                                color: {
                                    if (dayCell.isToday) {
                                        return AetherBridge.safeAccent
                                    }
                                    if (dayCell.isSelected) {
                                        return AetherBridge.primarySubtle
                                    }
                                    if (dayMouse.containsMouse && dayCell.modelData.selectable) {
                                        return AetherBridge.glassPillBg
                                    }
                                    return "transparent"
                                }
                                border.width: dayCell.isSelected ? (dayCell.isToday ? 2 : 1) : 0
                                border.color: dayCell.isToday ? AetherBridge.onSurface : AetherBridge.safeAccent

                                Text {
                                    anchors.centerIn: parent
                                    anchors.verticalCenterOffset: dayCell.modelData.count > 0 ? -3 : 0
                                    text: String(dayCell.modelData.day)
                                    color: {
                                        if (dayCell.isToday) {
                                            return AetherBridge.safeAccentText
                                        }
                                        if (dayCell.inCur) {
                                            return AetherBridge.onSurface
                                        }
                                        return Qt.rgba(
                                            AetherBridge.onSurface.r,
                                            AetherBridge.onSurface.g,
                                            AetherBridge.onSurface.b,
                                            0.34
                                        )
                                    }
                                    font.pixelSize: 10
                                    font.bold: dayCell.isToday || dayCell.isSelected
                                    font.features: ({ "tnum": 1 })
                                }

                                Row {
                                    visible: dayCell.modelData.count > 0
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    anchors.bottom: parent.bottom
                                    anchors.bottomMargin: 3
                                    spacing: 2

                                    Rectangle {
                                        visible: Boolean(dayCell.modelData.hasEvent)
                                        width: 4
                                        height: 4
                                        radius: 2
                                        color: calCard.dotColorForTag(dayCell.modelData.primaryTag, dayCell.isToday)
                                    }

                                    Rectangle {
                                        visible: Boolean(dayCell.modelData.hasIcs)
                                        width: 4
                                        height: 4
                                        radius: 2
                                        color: calCard.dotColorForTag("secondary", dayCell.isToday)
                                    }

                                    Rectangle {
                                        visible: Boolean(dayCell.modelData.hasNote)
                                        width: 4
                                        height: 4
                                        radius: 2
                                        color: calCard.dotColorForTag("tertiary", dayCell.isToday)
                                    }
                                }

                                MouseArea {
                                    id: dayMouse
                                    anchors.fill: parent
                                    enabled: Boolean(dayCell.modelData.selectable)
                                    hoverEnabled: true
                                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                    onClicked: calCard.selectDayCell(dayCell.modelData)
                                    onDoubleClicked: {
                                        calCard.selectDayCell(dayCell.modelData)
                                        if (!calCard.splitMode) {
                                            calCard.activeView = "agenda"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                Rectangle {
                    visible: !calCard.splitMode
                    Layout.fillWidth: true
                    implicitHeight: 26
                    radius: 7
                    color: footerHover.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                    border.width: 1
                    border.color: footerHover.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        spacing: 6

                        Text {
                            text: {
                                const p = calCard.selectedParts
                                return p
                                    ? AetherI18n.formatCompactDate(p.year, p.month, p.day)
                                    : calCard.selectedDateIso
                            }
                            color: AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: true
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            visible: calCard.selectedDayCount > 0
                            implicitWidth: Math.max(18, footerCountText.implicitWidth + 8)
                            implicitHeight: 16
                            radius: 8
                            color: AetherBridge.safeAccent

                            Text {
                                id: footerCountText
                                anchors.centerIn: parent
                                text: String(calCard.selectedDayCount)
                                color: AetherBridge.safeAccentText
                                font.pixelSize: 9
                                font.bold: true
                                font.features: ({ "tnum": 1 })
                            }
                        }

                        Text {
                            text: AetherI18n.t("cal_view_agenda")
                            color: AetherBridge.accentLabel
                            font.pixelSize: 9
                            font.bold: true
                        }
                    }

                    MouseArea {
                        id: footerHover
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: calCard.activeView = "agenda"
                    }
                }
            }

            Loader {
                id: yearLoader
                active: calCard.activeView === "year"
                visible: active
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                sourceComponent: Component {
                    CalendarYearView {
                        activeYear: calCard.viewYear
                        todayIso: calCard.todayIso
                        selectedIso: calCard.selectedDateIso
                        sundayFirst: calCard.sundayFirst
                        weekdayLabels: calCard.weekdayLabels
                        markersMap: calCard.markersMap
                        onYearSelected: function (y) {
                            calCard.setYearClamped(y)
                        }
                        onMonthSelected: function (y, m1) {
                            calCard.viewYear = y
                            calCard.viewMonth = m1
                            calCard.activeView = "month"
                        }
                        onDaySelected: function (y, m1, iso) {
                            calCard.viewYear = y
                            calCard.viewMonth = m1
                            calCard.selectedDateIso = iso
                            if (!calCard.splitMode) {
                                calCard.activeView = "month"
                            }
                        }
                    }
                }
            }

            Rectangle {
                visible: calCard.splitMode
                Layout.fillHeight: true
                implicitWidth: 1
                color: AetherBridge.outline
            }

            Loader {
                id: agendaLoader
                active: calCard.activeView === "agenda" || calCard.splitMode
                visible: active
                Layout.fillWidth: !calCard.splitMode
                Layout.preferredWidth: calCard.splitMode ? 240 : -1
                Layout.alignment: Qt.AlignTop
                onActiveChanged: {
                    if (!active) {
                        calCard.agendaInputFocused = false
                    }
                }
                sourceComponent: Component {
                    CalendarAgendaPanel {
                        selectedDateIso: calCard.selectedDateIso
                        todayIso: calCard.todayIso
                        calendarEvents: AetherBridge.calendarEvents
                        quickNotes: AetherBridge.quickNotes
                        icsCalendarEvents: AetherBridge.icsCalendarEvents
                        composerOpen: calCard.quickAddOpen
                        splitMode: calCard.splitMode
                        onInputFocusedChanged: calCard.agendaInputFocused = inputFocused
                        Component.onCompleted: calCard.agendaInputFocused = inputFocused
                        Component.onDestruction: calCard.agendaInputFocused = false
                        onComposerToggleRequested: calCard.quickAddOpen = !calCard.quickAddOpen
                        onOpenNoteEditor: function (noteObj) {
                            AetherBridge.openWidgetPopover("quick_notes", noteObj)
                        }
                    }
                }
            }
        }
    }
}
