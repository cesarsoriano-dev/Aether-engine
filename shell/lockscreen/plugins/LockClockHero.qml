pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: heroRoot

    required property var clockDate
    required property string clockFormat
    required property string dateLabel
    required property string greetingText
    required property string quoteText
    required property color surfaceText
    required property color mutedText
    required property color primary
    required property color secondary
    required property bool isLight
    property bool compact: false
    property bool denseLayout: false

    readonly property int digitSize: heroRoot.compact ? 78 : (heroRoot.denseLayout ? 90 : 112)
    readonly property color shadowColor: heroRoot.isLight
        ? Qt.rgba(0.05, 0.08, 0.14, 0.14)
        : Qt.rgba(0.0, 0.0, 0.0, 0.42)
    readonly property string hourText: {
        if (!heroRoot.clockDate) return "--"
        return Qt.formatDateTime(heroRoot.clockDate, heroRoot.clockFormat === "hour12" ? "hh" : "HH")
    }
    readonly property string minuteText: {
        if (!heroRoot.clockDate) return "--"
        return Qt.formatDateTime(heroRoot.clockDate, "mm")
    }
    readonly property string meridiemText: {
        if (!heroRoot.clockDate || heroRoot.clockFormat !== "hour12") return ""
        return Qt.formatDateTime(heroRoot.clockDate, "AP")
    }

    spacing: heroRoot.compact ? 6 : (heroRoot.denseLayout ? 6 : 8)

    Item {
        visible: heroRoot.dateLabel.length > 0
        Layout.alignment: Qt.AlignHCenter
        implicitWidth: dateForeground.implicitWidth
        implicitHeight: dateForeground.implicitHeight

        Text {
            x: 0
            y: 2
            text: heroRoot.dateLabel.toUpperCase()
            color: heroRoot.shadowColor
            font.pixelSize: heroRoot.denseLayout ? 11 : 12
            font.weight: Font.DemiBold
            font.letterSpacing: 2.8
        }

        Text {
            id: dateForeground
            text: heroRoot.dateLabel.toUpperCase()
            color: Qt.tint(heroRoot.surfaceText, Qt.rgba(heroRoot.primary.r, heroRoot.primary.g, heroRoot.primary.b, 0.14))
            opacity: 0.88
            font.pixelSize: heroRoot.denseLayout ? 11 : 12
            font.weight: Font.DemiBold
            font.letterSpacing: 2.8
        }
    }

    Item {
        Layout.alignment: Qt.AlignHCenter
        implicitWidth: clockRow.implicitWidth
        implicitHeight: clockRow.implicitHeight

        Row {
            x: 0
            y: 5
            spacing: 2

            Text {
                text: heroRoot.hourText
                color: heroRoot.shadowColor
                font.pixelSize: heroRoot.digitSize
                font.weight: Font.Bold
                font.letterSpacing: -3.5
                font.features: ({ "tnum": 1 })
                lineHeight: 0.90
            }

            Text {
                text: ":"
                color: heroRoot.shadowColor
                font.pixelSize: Math.round(heroRoot.digitSize * 0.90)
                font.weight: Font.DemiBold
                lineHeight: 0.90
            }

            Text {
                text: heroRoot.minuteText
                color: heroRoot.shadowColor
                font.pixelSize: heroRoot.digitSize
                font.weight: Font.DemiBold
                font.letterSpacing: -3.0
                font.features: ({ "tnum": 1 })
                lineHeight: 0.90
            }
        }

        Row {
            id: clockRow
            spacing: 2

            Text {
                id: hourDigits
                text: heroRoot.hourText
                color: heroRoot.surfaceText
                font.pixelSize: heroRoot.digitSize
                font.weight: Font.Bold
                font.letterSpacing: -3.5
                font.features: ({ "tnum": 1 })
                lineHeight: 0.90
            }

            Text {
                text: ":"
                color: heroRoot.primary
                font.pixelSize: Math.round(heroRoot.digitSize * 0.90)
                font.weight: Font.DemiBold
                lineHeight: 0.90
                opacity: 0.94
            }

            Text {
                text: heroRoot.minuteText
                color: Qt.tint(heroRoot.surfaceText, Qt.rgba(heroRoot.primary.r, heroRoot.primary.g, heroRoot.primary.b, 0.18))
                font.pixelSize: heroRoot.digitSize
                font.weight: Font.DemiBold
                font.letterSpacing: -3.0
                font.features: ({ "tnum": 1 })
                lineHeight: 0.90
            }

            Text {
                visible: heroRoot.meridiemText.length > 0
                text: heroRoot.meridiemText
                color: heroRoot.primary
                font.pixelSize: heroRoot.compact ? 14 : 18
                font.weight: Font.Bold
                font.letterSpacing: 1.4
                anchors.baseline: hourDigits.baseline
                leftPadding: 8
            }
        }
    }

    Text {
        visible: !heroRoot.compact && heroRoot.greetingText.length > 0
        Layout.alignment: Qt.AlignHCenter
        text: heroRoot.greetingText
        color: heroRoot.surfaceText
        font.pixelSize: heroRoot.denseLayout ? 14 : 16
        font.weight: Font.Medium
        font.letterSpacing: 0.3
        opacity: 0.94
    }

    Text {
        visible: !heroRoot.compact && heroRoot.quoteText.length > 0
        Layout.alignment: Qt.AlignHCenter
        Layout.maximumWidth: 500
        text: "“" + heroRoot.quoteText + "”"
        color: heroRoot.mutedText
        font.pixelSize: 13
        font.italic: true
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
    }
}
