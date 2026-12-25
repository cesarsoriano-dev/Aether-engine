pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

RowLayout {
    id: iconLabel

    property string icon: ""
    property string text: ""
    property color iconColor: AetherBridge.primary
    property color textColor: AetherBridge.onSurface
    property int iconSize: 13
    property int fontSize: 12
    property bool bold: false
    property bool tabularNumbers: true
    property int gap: 6
    property bool fillText: false
    property bool forceLtr: false

    LayoutMirroring.enabled: iconLabel.forceLtr ? false : AetherBridge.isRtl
    LayoutMirroring.childrenInherit: iconLabel.forceLtr
    spacing: iconLabel.gap

    Text {
        id: iconGlyph
        visible: iconLabel.icon.length > 0
        text: iconLabel.icon
        color: iconLabel.iconColor
        font.pixelSize: iconLabel.iconSize
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        Layout.minimumWidth: 16
        Layout.preferredWidth: Math.max(iconGlyph.implicitHeight, 16)
    }

    Text {
        visible: iconLabel.text.length > 0
        text: iconLabel.forceLtr ? ("\u2066" + iconLabel.text + "\u2069") : iconLabel.text
        color: iconLabel.textColor
        font.pixelSize: iconLabel.fontSize
        font.bold: iconLabel.bold
        font.features: iconLabel.tabularNumbers ? ({ "tnum": 1 }) : ({})
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        Layout.fillWidth: iconLabel.fillText
    }
}
