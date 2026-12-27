pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "CalendarMath.js" as CalendarMath

Item {
    id: yearView

    required property int activeYear
    required property string todayIso
    required property string selectedIso
    required property bool sundayFirst
    required property var weekdayLabels
    required property var markersMap

    signal yearSelected(int year)
    signal monthSelected(int year, int month1)
    signal daySelected(int year, int month1, string isoDate)

    readonly property var decadeInfo: CalendarMath.decadeRange(yearView.activeYear)
    readonly property var quickYears: CalendarMath.quickYearStrip(yearView.activeYear)
    readonly property var monthIndices: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
    readonly property var todayParts: CalendarMath.parseIsoDate(yearView.todayIso)

    function stepDecade(delta) {
        yearView.yearSelected(CalendarMath.clampYear(yearView.activeYear + delta))
    }

    function monthHasEvents(month1) {
        const prefix = CalendarMath.pad4(yearView.activeYear) + "-" + CalendarMath.pad2(month1) + "-"
        const map = yearView.markersMap || ({})
        const keys = Object.keys(map)
        for (let i = 0; i < keys.length; i++) {
            if (keys[i].indexOf(prefix) === 0 && map[keys[i]] && map[keys[i]].count > 0) {
                return true
            }
        }
        return false
    }

    function markerColorForTag(tag) {
        if (tag === "secondary") {
            return AetherBridge.secondary
        }
        if (tag === "tertiary") {
            return AetherBridge.tertiary
        }
        return AetherBridge.safeAccent
    }

    implicitWidth: yearCol.implicitWidth
    implicitHeight: yearCol.implicitHeight

    ColumnLayout {
        id: yearCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            Rectangle {
                implicitWidth: 22
                implicitHeight: 22
                radius: 6
                color: prevDecadeHover.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                border.width: 1
                border.color: prevDecadeHover.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline
                opacity: yearView.activeYear > CalendarMath.MIN_YEAR ? 1.0 : 0.4

                Text {
                    id: prevDecadeIcon
                    anchors.centerIn: parent
                    text: "\uf053"
                    font.pixelSize: 9
                    color: AetherBridge.onSurfaceMuted
                    transform: Scale {
                        origin.x: prevDecadeIcon.width / 2
                        xScale: AetherBridge.isRtl ? -1 : 1
                    }
                }

                MouseArea {
                    id: prevDecadeHover
                    anchors.fill: parent
                    enabled: yearView.activeYear > CalendarMath.MIN_YEAR
                    hoverEnabled: true
                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: yearView.stepDecade(-10)
                }
            }

            Text {
                text: String(yearView.decadeInfo.start) + "–" + String(yearView.decadeInfo.end)
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: true
                font.features: ({ "tnum": 1 })
            }

            Rectangle {
                implicitWidth: 22
                implicitHeight: 22
                radius: 6
                color: nextDecadeHover.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                border.width: 1
                border.color: nextDecadeHover.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline
                opacity: yearView.activeYear < CalendarMath.MAX_YEAR ? 1.0 : 0.4

                Text {
                    id: nextDecadeIcon
                    anchors.centerIn: parent
                    text: "\uf054"
                    font.pixelSize: 9
                    color: AetherBridge.onSurfaceMuted
                    transform: Scale {
                        origin.x: nextDecadeIcon.width / 2
                        xScale: AetherBridge.isRtl ? -1 : 1
                    }
                }

                MouseArea {
                    id: nextDecadeHover
                    anchors.fill: parent
                    enabled: yearView.activeYear < CalendarMath.MAX_YEAR
                    hoverEnabled: true
                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: yearView.stepDecade(10)
                }
            }

            Item { Layout.fillWidth: true }

            Row {
                spacing: 3

                Repeater {
                    model: yearView.quickYears

                    Rectangle {
                        id: yearChip
                        required property int modelData
                        readonly property bool isCurrent: yearChip.modelData === yearView.activeYear

                        implicitWidth: yearChipText.implicitWidth + 10
                        implicitHeight: 22
                        radius: 6
                        color: yearChip.isCurrent
                            ? AetherBridge.safeAccent
                            : (yearChipHover.containsMouse ? AetherBridge.primarySubtle : "transparent")
                        border.width: yearChip.isCurrent ? 0 : 1
                        border.color: yearChipHover.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                        Text {
                            id: yearChipText
                            anchors.centerIn: parent
                            text: String(yearChip.modelData)
                            font.pixelSize: 10
                            font.bold: yearChip.isCurrent
                            font.features: ({ "tnum": 1 })
                            color: yearChip.isCurrent ? AetherBridge.safeAccentText : AetherBridge.onSurface
                        }

                        MouseArea {
                            id: yearChipHover
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: yearView.yearSelected(yearChip.modelData)
                        }
                    }
                }
            }
        }

        GridLayout {
            Layout.fillWidth: true
            columns: 4
            columnSpacing: 6
            rowSpacing: 6

            Repeater {
                model: yearView.monthIndices

                Rectangle {
                    id: miniMonthCard
                    required property int modelData
                    readonly property int month1: miniMonthCard.modelData + 1
                    readonly property bool isCurrentTodayMonth: yearView.todayParts !== null
                        && yearView.todayParts.year === yearView.activeYear
                        && yearView.todayParts.month === miniMonthCard.month1
                    readonly property bool hasAnyMarker: yearView.monthHasEvents(miniMonthCard.month1)
                    readonly property var miniCells: CalendarMath.buildMiniMonthCells(
                        yearView.activeYear,
                        miniMonthCard.month1,
                        yearView.sundayFirst,
                        yearView.todayIso,
                        yearView.selectedIso,
                        yearView.markersMap
                    )

                    Layout.fillWidth: true
                    implicitHeight: miniMonthCol.implicitHeight + 8
                    radius: 8
                    color: miniHeaderHover.containsMouse
                        ? AetherBridge.primarySubtle
                        : AetherBridge.glassPillBg
                    border.width: 1
                    border.color: miniMonthCard.isCurrentTodayMonth
                        ? AetherBridge.safeAccent
                        : (miniHeaderHover.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline)

                    ColumnLayout {
                        id: miniMonthCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 4
                        spacing: 3

                        Item {
                            Layout.fillWidth: true
                            implicitHeight: 14

                            RowLayout {
                                anchors.fill: parent
                                spacing: 3

                                Text {
                                    Layout.fillWidth: true
                                    text: AetherI18n.monthNameShort(miniMonthCard.modelData)
                                    color: miniMonthCard.isCurrentTodayMonth
                                        ? AetherBridge.accentLabel
                                        : AetherBridge.onSurface
                                    font.pixelSize: 9
                                    font.bold: true
                                    elide: Text.ElideRight
                                }

                                Rectangle {
                                    visible: miniMonthCard.hasAnyMarker
                                    implicitWidth: 4
                                    implicitHeight: 4
                                    radius: 2
                                    color: AetherBridge.safeAccent
                                }
                            }

                            MouseArea {
                                id: miniHeaderHover
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: yearView.monthSelected(yearView.activeYear, miniMonthCard.month1)
                            }
                        }

                        GridLayout {
                            Layout.fillWidth: true
                            columns: 7
                            columnSpacing: 0
                            rowSpacing: 1

                            Repeater {
                                model: miniMonthCard.miniCells

                                Item {
                                    id: miniDay
                                    required property var modelData
                                    Layout.fillWidth: true
                                    implicitHeight: 11

                                    Rectangle {
                                        anchors.centerIn: parent
                                        width: 11
                                        height: 11
                                        radius: 5
                                        color: miniDay.modelData.isToday
                                            ? AetherBridge.safeAccent
                                            : (miniDay.modelData.isSelected
                                                ? AetherBridge.primarySubtle
                                                : (miniDayMouse.containsMouse && miniDay.modelData.day > 0
                                                    ? AetherBridge.primarySubtle
                                                    : "transparent"))
                                        border.width: miniDay.modelData.isSelected && !miniDay.modelData.isToday ? 1 : 0
                                        border.color: AetherBridge.safeAccent
                                    }

                                    Text {
                                        anchors.centerIn: parent
                                        visible: miniDay.modelData.day > 0
                                        text: miniDay.modelData.day > 0 ? String(miniDay.modelData.day) : ""
                                        font.pixelSize: 7
                                        font.bold: miniDay.modelData.isToday || miniDay.modelData.isSelected
                                        font.features: ({ "tnum": 1 })
                                        color: miniDay.modelData.isToday
                                            ? AetherBridge.safeAccentText
                                            : AetherBridge.onSurface
                                    }

                                    Rectangle {
                                        visible: miniDay.modelData.hasMarker && !miniDay.modelData.isToday
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        anchors.bottom: parent.bottom
                                        width: 2
                                        height: 2
                                        radius: 1
                                        color: yearView.markerColorForTag(miniDay.modelData.primaryTag)
                                    }

                                    MouseArea {
                                        id: miniDayMouse
                                        anchors.fill: parent
                                        enabled: miniDay.modelData.day > 0
                                        hoverEnabled: true
                                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                        onClicked: yearView.daySelected(
                                            yearView.activeYear,
                                            miniMonthCard.month1,
                                            miniDay.modelData.isoDate
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
