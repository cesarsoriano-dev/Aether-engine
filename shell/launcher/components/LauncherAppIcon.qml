pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Widgets
import "../../bridge"
import "../LauncherEngine.js" as Engine

Item {
    id: iconRoot

    property var entry: null
    property string iconName: ""
    property string fallbackName: ""
    property int iconSize: 48
    property int containerRadius: 12

    readonly property string resolvedSource: {
        const directCandidate = iconRoot.iconName.length > 0
            ? iconRoot.iconName
            : (iconRoot.entry && iconRoot.entry.icon ? String(iconRoot.entry.icon) : "")
        const direct = iconRoot.verifyIcon(directCandidate)
        if (direct.length > 0) {
            return direct
        }
        if (iconRoot.entry) {
            return iconRoot.verifyIcon(Engine.fallbackIconName(iconRoot.entry))
        }
        return ""
    }

    readonly property string displayLabel: iconRoot.fallbackName.length > 0
        ? iconRoot.fallbackName
        : (iconRoot.entry && iconRoot.entry.name ? String(iconRoot.entry.name) : "")

    function verifyIcon(candidate) {
        const name = String(candidate || "").trim()
        if (name.length === 0) {
            return ""
        }
        if (name.startsWith("file://")) {
            return name
        }
        if (name.startsWith("/")) {
            return "file://" + name
        }
        const verified = Quickshell.iconPath(name, true)
        if (verified && verified.length > 0) {
            return verified
        }
        if (Quickshell.hasThemeIcon(name)) {
            return Quickshell.iconPath(name, "")
        }
        return ""
    }

    implicitWidth: iconRoot.iconSize + 2
    implicitHeight: iconRoot.iconSize + 2

    IconImage {
        id: appIconImage
        visible: iconRoot.resolvedSource.length > 0 && status !== Image.Error
        anchors.centerIn: parent
        implicitSize: iconRoot.iconSize
        asynchronous: true
        mipmap: true
        source: iconRoot.resolvedSource
    }

    Rectangle {
        visible: !appIconImage.visible || appIconImage.status === Image.Error
        anchors.fill: parent
        radius: iconRoot.containerRadius
        color: AetherBridge.primarySubtle
        border.width: 1
        border.color: AetherBridge.outline

        Text {
            anchors.centerIn: parent
            text: Engine.monogramText(iconRoot.displayLabel)
            color: AetherBridge.safeAccent
            font.pixelSize: Math.max(12, Math.round(iconRoot.iconSize * 0.44))
            font.bold: true
        }
    }
}
