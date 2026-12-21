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
    required property color pillBg
    required property color glassBorder
    property bool compact: false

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

    spacing: heroRoot.compact ? 8 : 10

    Rectangle {
        visible: heroRoot.dateLabel.length > 0
        Layout.alignment: Qt.AlignHCenter
        implicitWidth: dateTextItem.implicitWidth + 24
        implicitHeight: 28
        radius: 14
        color: heroRoot.pillBg
        border.width: 1
        border.color: heroRoot.glassBorder

        Text {
            id: dateTextItem
            anchors.centerIn: parent
            text: heroRoot.dateLabel.toUpperCase()
            color: heroRoot.mutedText
            font.pixelSize: 11
            font.weight: Font.DemiBold
            font.letterSpacing: 2.0
        }
    }

    Row {
        Layout.alignment: Qt.AlignHCenter
        spacing: 2

        Text {
            text: heroRoot.hourText
            color: heroRoot.surfaceText
            font.pixelSize: heroRoot.compact ? 76 : 98
            font.weight: Font.Bold
            font.letterSpacing: -3
            font.features: ({ "tnum": 1 })
            lineHeight: 0.92
        }

        Text {
            text: ":"
            color: heroRoot.primary
            font.pixelSize: heroRoot.compact ? 72 : 90
            font.weight: Font.Light
            lineHeight: 0.92
            opacity: 0.92
        }

        Text {
            text: heroRoot.minuteText
            color: Qt.tint(heroRoot.surfaceText, Qt.rgba(heroRoot.primary.r, heroRoot.primary.g, heroRoot.primary.b, 0.22))
            font.pixelSize: heroRoot.compact ? 76 : 98
            font.weight: Font.Light
            font.letterSpacing: -2
            font.features: ({ "tnum": 1 })
            lineHeight: 0.92
        }

        Text {
            visible: heroRoot.meridiemText.length > 0
            text: heroRoot.meridiemText
            color: heroRoot.primary
            font.pixelSize: heroRoot.compact ? 14 : 17
            font.weight: Font.DemiBold
            font.letterSpacing: 1.2
            anchors.baseline: parent.children[0].baseline
            leftPadding: 6
        }
    }

    Text {
        visible: !heroRoot.compact && heroRoot.greetingText.length > 0
        Layout.alignment: Qt.AlignHCenter
        text: heroRoot.greetingText
        color: heroRoot.surfaceText
        font.pixelSize: 15
        font.weight: Font.Medium
        opacity: 0.92
    }

    Text {
        visible: !heroRoot.compact && heroRoot.quoteText.length > 0
        Layout.alignment: Qt.AlignHCenter
        Layout.maximumWidth: 520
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
