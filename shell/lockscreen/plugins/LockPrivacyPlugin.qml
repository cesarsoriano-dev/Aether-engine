pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

Rectangle {
    id: privacyPill

    required property int unreadCount
    required property string summaryText
    required property color pillBg
    required property color glassBorder
    required property color surfaceText
    required property color primary

    visible: privacyPill.unreadCount > 0
    implicitWidth: row.implicitWidth + 24
    implicitHeight: 36
    radius: 18
    color: privacyPill.pillBg
    border.width: 1
    border.color: Qt.rgba(privacyPill.primary.r, privacyPill.primary.g, privacyPill.primary.b, 0.36)

    RowLayout {
        id: row
        anchors.centerIn: parent
        spacing: 8

        Rectangle {
            implicitWidth: 8
            implicitHeight: 8
            radius: 4
            color: privacyPill.primary
        }

        Text {
            text: "\uf0f3"
            color: privacyPill.primary
            font.pixelSize: 12
        }

        Text {
            text: privacyPill.summaryText
            color: privacyPill.surfaceText
            font.pixelSize: 12
            font.weight: Font.Medium
        }
    }
}
