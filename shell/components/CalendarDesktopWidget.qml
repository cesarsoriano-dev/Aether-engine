pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

AetherGlassCard {
    id: calCard

    required property date currentDate

    property int monthOffset: 0

    readonly property date viewDate: new Date(currentDate.getFullYear(), currentDate.getMonth() + monthOffset, 1)
    readonly property int activeYear: viewDate.getFullYear()
    readonly property int activeMonth: viewDate.getMonth()
    readonly property int activeDay: currentDate.getDate()

    readonly property bool sundayFirst: AetherBridge.effectiveWeekStart === "sunday"
    readonly property var weekdayLabels: {
        const raw = String(AetherI18n.t("cal_weekdays") || "L,M,X,J,V,S,D").split(",")
        if (raw.length === 7 && calCard.sundayFirst) {
            return [raw[6], raw[0], raw[1], raw[2], raw[3], raw[4], raw[5]]
        }
        return raw
    }

    readonly property string monthHeaderText: {
        const lang = AetherBridge.uiLanguage
        const localeName = lang === "en" ? "en_US"
            : (lang === "de" ? "de_DE"
                : (lang === "pt" ? "pt_BR"
                    : (lang === "fr" ? "fr_FR"
                        : (lang === "it" ? "it_IT" : "es_ES"))))
        const label = Qt.locale(localeName).monthName(calCard.activeMonth, Locale.LongFormat)
        const capitalized = label.length > 0
            ? (label.charAt(0).toUpperCase() + label.slice(1))
            : ""
        return capitalized + " " + calCard.activeYear
    }

    function isoForDay(dayNum) {
        const y = calCard.activeYear
        const m = String(calCard.activeMonth + 1).padStart(2, "0")
        const d = String(dayNum).padStart(2, "0")
        return y + "-" + m + "-" + d
    }

    readonly property var indicatorDaysMap: {
        const map = {}
        const prefix = calCard.activeYear + "-" + String(calCard.activeMonth + 1).padStart(2, "0") + "-"
        const events = Array.isArray(AetherBridge.calendarEvents) ? AetherBridge.calendarEvents : []
        for (let i = 0; i < events.length; i++) {
            const ev = events[i]
            if (ev && typeof ev.date === "string" && ev.date.indexOf(prefix) === 0) {
                map[ev.date] = ev.accent_tag === "tertiary" ? "tertiary" : "secondary"
            }
        }
        const notes = Array.isArray(AetherBridge.quickNotes) ? AetherBridge.quickNotes : []
        for (let j = 0; j < notes.length; j++) {
            const n = notes[j]
            if (n && typeof n.date === "string" && n.date.indexOf(prefix) === 0 && !map[n.date]) {
                map[n.date] = "tertiary"
            }
        }
        return map
    }

    readonly property var calendarCells: {
        const firstDay = new Date(calCard.activeYear, calCard.activeMonth, 1)
        const daysInMonth = new Date(calCard.activeYear, calCard.activeMonth + 1, 0).getDate()
        const isCurrentMonth = calCard.activeYear === currentDate.getFullYear()
            && calCard.activeMonth === currentDate.getMonth()
        const startOffset = calCard.sundayFirst ? firstDay.getDay() : ((firstDay.getDay() + 6) % 7)
        const cells = []
        for (let pad = 0; pad < startOffset; pad++) {
            cells.push({ day: 0, isToday: false, isoDate: "", indicatorTag: "" })
        }
        for (let d = 1; d <= daysInMonth; d++) {
            const iso = calCard.isoForDay(d)
            const tag = calCard.indicatorDaysMap[iso] || ""
            cells.push({
                day: d,
                isToday: isCurrentMonth && d === calCard.activeDay,
                isoDate: iso,
                indicatorTag: tag
            })
        }
        while (cells.length % 7 !== 0) {
            cells.push({ day: 0, isToday: false, isoDate: "", indicatorTag: "" })
        }
        return cells
    }

    implicitWidth: 264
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

            Text {
                text: "\uf073"
                color: AetherBridge.secondary
                font.pixelSize: 12
            }

            Text {
                text: calCard.monthHeaderText
                color: calCard.monthOffset === 0 ? AetherBridge.onSurface : AetherBridge.secondary
                font.pixelSize: 12
                font.bold: true
                Layout.fillWidth: true
                elide: Text.ElideRight

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: calCard.monthOffset = 0
                }
            }

            Rectangle {
                implicitWidth: 20
                implicitHeight: 20
                radius: 6
                color: prevHover.containsMouse ? AetherBridge.glassPillBg : "transparent"
                Text {
                    id: prevMonthIcon
                    anchors.centerIn: parent
                    font.pixelSize: 10
                    color: AetherBridge.onSurfaceMuted
                    text: "\uf053"
                    transform: Scale {
                        origin.x: prevMonthIcon.width / 2
                        xScale: AetherBridge.isRtl ? -1 : 1
                    }
                }
                MouseArea {
                    id: prevHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: calCard.monthOffset -= 1
                }
            }

            Rectangle {
                implicitWidth: 20
                implicitHeight: 20
                radius: 6
                color: nextHover.containsMouse ? AetherBridge.glassPillBg : "transparent"
                Text {
                    id: nextMonthIcon
                    anchors.centerIn: parent
                    font.pixelSize: 10
                    color: AetherBridge.onSurfaceMuted
                    text: "\uf054"
                    transform: Scale {
                        origin.x: nextMonthIcon.width / 2
                        xScale: AetherBridge.isRtl ? -1 : 1
                    }
                }
                MouseArea {
                    id: nextHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: calCard.monthOffset += 1
                }
            }
        }

        GridLayout {
            Layout.fillWidth: true
            columns: 7
            columnSpacing: 4
            rowSpacing: 4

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
                model: calCard.calendarCells

                Rectangle {
                    id: dayCell
                    required property var modelData
                    Layout.fillWidth: true
                    implicitHeight: 24
                    radius: 6
                    color: dayCell.modelData.isToday
                        ? AetherBridge.accentAt(9)
                        : (dayHover.containsMouse && dayCell.modelData.day > 0 ? AetherBridge.glassPillBg : "transparent")

                    Text {
                        anchors.centerIn: parent
                        anchors.verticalCenterOffset: dayCell.modelData.indicatorTag.length > 0 ? -2 : 0
                        visible: dayCell.modelData.day > 0
                        text: dayCell.modelData.day > 0 ? String(dayCell.modelData.day) : ""
                        color: dayCell.modelData.isToday
                            ? AetherBridge.surfaceColor
                            : AetherBridge.onSurface
                        font.pixelSize: 10
                        font.bold: dayCell.modelData.isToday
                        font.features: ({ "tnum": 1 })
                    }

                    Rectangle {
                        visible: dayCell.modelData.indicatorTag.length > 0
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 2
                        width: 4
                        height: 4
                        radius: 2
                        color: dayCell.modelData.isToday
                            ? AetherBridge.surfaceColor
                            : (dayCell.modelData.indicatorTag === "tertiary" ? AetherBridge.accentAt(10) : AetherBridge.accentAt(9))
                    }

                    MouseArea {
                        id: dayHover
                        anchors.fill: parent
                        enabled: dayCell.modelData.day > 0
                        hoverEnabled: true
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: AetherBridge.openWidgetPopover("calendar", { date: dayCell.modelData.isoDate })
                    }
                }
            }
        }
    }
}
