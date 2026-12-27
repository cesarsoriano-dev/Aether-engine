pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import "../bridge"

Item {
    id: avatarRoot

    property string avatarPath: ""
    property string staticPath: ""
    property bool isAnimated: false
    property bool playbackAllowed: true
    property bool pixelArtMode: false
    property string displayName: ""
    property string ringStyle: "accent_ring"
    property int avatarSize: 64
    property bool showAnimatedBadge: false
    property real previewPanX: 0.0
    property real previewPanY: 0.0
    property real previewZoom: 1.0
    property int cacheBust: 0

    property bool reloadPulse: false

    implicitWidth: avatarRoot.avatarSize
    implicitHeight: avatarRoot.avatarSize

    function toFileUrl(rawPath) {
        const s = String(rawPath || "").trim()
        if (s.length === 0) {
            return ""
        }
        if (s.startsWith("file://") || s.startsWith("qrc:/")) {
            return s
        }
        return "file://" + s
    }

    readonly property string resolvedAnimatedUrl: avatarRoot.reloadPulse
        ? ""
        : avatarRoot.toFileUrl(avatarRoot.avatarPath)
    readonly property string resolvedStaticUrl: avatarRoot.reloadPulse
        ? ""
        : avatarRoot.toFileUrl(
            avatarRoot.staticPath.length > 0 ? avatarRoot.staticPath : avatarRoot.avatarPath
        )
    readonly property bool hasAnyImage: avatarRoot.resolvedStaticUrl.length > 0
        || avatarRoot.resolvedAnimatedUrl.length > 0
    readonly property bool canAnimate: avatarRoot.isAnimated
        && avatarRoot.visible
        && avatarRoot.playbackAllowed
        && AetherBridge.effectiveMotionMs > 0
        && avatarRoot.resolvedAnimatedUrl.length > 0
    readonly property bool useNearest: avatarRoot.pixelArtMode || AetherBridge.isPixelArtTheme
    readonly property real effectiveZoom: Math.max(1.0, Math.min(3.0, Number(avatarRoot.previewZoom || 1.0)))
    readonly property real effectivePanX: Math.max(-1.0, Math.min(1.0, Number(avatarRoot.previewPanX || 0.0)))
    readonly property real effectivePanY: Math.max(-1.0, Math.min(1.0, Number(avatarRoot.previewPanY || 0.0)))
    readonly property int ringBorderWidth: avatarRoot.ringStyle === "none"
        ? 0
        : (avatarRoot.avatarSize >= 72 ? 2 : 1)
    readonly property int innerMargin: avatarRoot.ringStyle === "none" ? 0 : (avatarRoot.ringBorderWidth + 2)
    readonly property string initials: {
        const cleaned = String(avatarRoot.displayName || "").trim()
        if (cleaned.length === 0) {
            return "A"
        }
        const parts = cleaned.split(/\s+/)
        if (parts.length >= 2 && parts[0].length > 0 && parts[1].length > 0) {
            return String(parts[0].charAt(0) + parts[1].charAt(0)).toUpperCase()
        }
        return cleaned.substring(0, Math.min(2, cleaned.length)).toUpperCase()
    }

    onCacheBustChanged: {
        avatarRoot.reloadPulse = true
        avatarRoot.reloadPulse = false
    }

    Rectangle {
        id: outerRing
        anchors.fill: parent
        radius: width / 2
        color: "transparent"
        border.width: avatarRoot.ringBorderWidth
        border.color: avatarRoot.ringStyle === "accent_ring"
            ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.72)
            : (avatarRoot.ringStyle === "glass_ring" ? AetherBridge.outlineHover : "transparent")
    }

    Item {
        id: innerFrame
        anchors.fill: parent
        anchors.margins: avatarRoot.innerMargin

        Item {
            id: circleMask
            anchors.fill: parent
            layer.enabled: true
            visible: false

            Rectangle {
                anchors.fill: parent
                radius: width / 2
                color: AetherBridge.onSurface
            }
        }

        Rectangle {
            id: monogramBackdrop
            anchors.fill: parent
            radius: width / 2
            color: Qt.rgba(
                AetherBridge.safeAccent.r,
                AetherBridge.safeAccent.g,
                AetherBridge.safeAccent.b,
                0.16
            )

            Text {
                anchors.centerIn: parent
                text: avatarRoot.initials
                color: AetherBridge.safeAccent
                font.pixelSize: Math.max(11, Math.round(innerFrame.width * 0.36))
                font.weight: Font.Bold
                visible: !staticImg.visible && !animImg.visible
            }
        }

        Item {
            id: mediaHost
            anchors.fill: parent
            visible: avatarRoot.hasAnyImage
            layer.enabled: mediaHost.visible
            layer.effect: MultiEffect {
                maskEnabled: true
                maskSource: circleMask
                maskThresholdMin: 0.5
                maskSpreadAtMin: 1.0
            }

            Image {
                id: staticImg
                width: mediaHost.width * avatarRoot.effectiveZoom
                height: mediaHost.height * avatarRoot.effectiveZoom
                x: (mediaHost.width - width) * 0.5 - (avatarRoot.effectivePanX * (width - mediaHost.width) * 0.5)
                y: (mediaHost.height - height) * 0.5 - (avatarRoot.effectivePanY * (height - mediaHost.height) * 0.5)
                source: avatarRoot.resolvedStaticUrl
                visible: avatarRoot.resolvedStaticUrl.length > 0
                    && status === Image.Ready
                    && !animImg.visible
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                cache: false
                mipmap: !avatarRoot.useNearest
                smooth: !avatarRoot.useNearest
                sourceSize.width: Math.max(64, Math.ceil(mediaHost.width * 2))
                sourceSize.height: Math.max(64, Math.ceil(mediaHost.height * 2))
            }

            AnimatedImage {
                id: animImg
                width: mediaHost.width * avatarRoot.effectiveZoom
                height: mediaHost.height * avatarRoot.effectiveZoom
                x: (mediaHost.width - width) * 0.5 - (avatarRoot.effectivePanX * (width - mediaHost.width) * 0.5)
                y: (mediaHost.height - height) * 0.5 - (avatarRoot.effectivePanY * (height - mediaHost.height) * 0.5)
                source: avatarRoot.canAnimate ? avatarRoot.resolvedAnimatedUrl : ""
                playing: avatarRoot.canAnimate
                visible: avatarRoot.canAnimate && status === AnimatedImage.Ready
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                cache: false
                smooth: !avatarRoot.useNearest
            }
        }
    }

    Rectangle {
        visible: avatarRoot.showAnimatedBadge && avatarRoot.isAnimated && avatarRoot.hasAnyImage
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        implicitWidth: liveBadgeText.implicitWidth + 10
        implicitHeight: 17
        radius: 8
        color: AetherBridge.safeAccent
        border.width: 1
        border.color: AetherBridge.surfaceColor

        Text {
            id: liveBadgeText
            anchors.centerIn: parent
            text: "GIF"
            color: AetherBridge.safeAccentText
            font.pixelSize: 9
            font.weight: Font.Bold
        }
    }
}
