pragma ComponentBehavior: Bound

import QtQuick
import QtMultimedia
import Quickshell
import Quickshell.Wayland
import "../bridge"

PanelWindow {
    id: wallpaperWindow

    required property var targetScreen

    readonly property string monitorName: wallpaperWindow.targetScreen ? wallpaperWindow.targetScreen.name : ""
    readonly property var wpEntry: AetherBridge.wallpaperForMonitor(wallpaperWindow.monitorName)
    readonly property string wpKind: wallpaperWindow.wpEntry && wallpaperWindow.wpEntry.kind
        ? String(wallpaperWindow.wpEntry.kind)
        : "static"
    readonly property string wpUrl: AetherBridge.resolveWallpaperUrl(wallpaperWindow.wpEntry)
    readonly property bool isPaused: AetherBridge.ecoMode || AetherBridge.isMonitorPaused(wallpaperWindow.monitorName)
    readonly property bool isPixelArtTheme: AetherBridge.isPixelArtTheme
    readonly property bool isVideo: wallpaperWindow.wpKind === "video"
    readonly property bool isAnimatedImage: wallpaperWindow.wpKind === "animated_webp" || wallpaperWindow.wpKind === "animated_gif"
    readonly property string fallbackThumbUrl: {
        const entry = wallpaperWindow.wpEntry
        if (!entry || !Array.isArray(AetherBridge.availableWallpapers)) {
            return ""
        }
        const targetPath = String(entry.path || "")
        for (let i = 0; i < AetherBridge.availableWallpapers.length; i++) {
            const item = AetherBridge.availableWallpapers[i]
            if (item && String(item.path) === targetPath && item.thumbnail_path) {
                return AetherBridge.toFileUrl(item.thumbnail_path)
            }
        }
        return ""
    }
    readonly property string effectiveShaderName: {
        const mode = String(AetherBridge.wallpaperTransitionMode || "auto")
        const known = [
            "crossfade_organic",
            "radial_mist",
            "prismatic_wipe",
            "glacial_fracture",
            "pixel_dissolve",
            "eclipse_iris"
        ]
        if (known.indexOf(mode) >= 0) {
            return mode
        }
        if (wallpaperWindow.isPixelArtTheme) {
            return "pixel_dissolve"
        }
        const manifestShader = String(AetherBridge.wallpaperTransitionShader || "")
        for (let i = 0; i < known.length; i++) {
            if (manifestShader.indexOf(known[i]) >= 0) {
                return known[i]
            }
        }
        return "crossfade_organic"
    }
    readonly property url effectiveShaderUrl: Qt.resolvedUrl(
        "../shaders/" + wallpaperWindow.effectiveShaderName + ".frag.qsb"
    )
    readonly property bool transitionsEnabled: !AetherBridge.ecoMode
        && !AetherBridge.gameModeActive
        && AetherBridge.effectiveMotionMs > 0
    readonly property int effectiveTransitionDurationMs: !wallpaperWindow.transitionsEnabled
        ? 0
        : (AetherBridge.effectiveMotionMs <= 100 ? 290 : 580)

    property string committedUrl: ""
    property string committedKind: "static"
    property string committedThumbUrl: ""
    property bool transitionPending: false
    property bool shaderTransitionActive: false
    property bool previewBackdropActive: false
    property real transitionProgress: 0.0

    function finishTransition() {
        shaderTransitionAnim.stop()
        frameSettleTimer.stop()
        wallpaperWindow.transitionPending = false
        wallpaperWindow.shaderTransitionActive = false
        wallpaperWindow.previewBackdropActive = false
        wallpaperWindow.transitionProgress = 0.0
        frontLayer.opacity = 1.0
        backLayer.visible = false
        backLayer.sourceUrl = ""
        backLayer.wallpaperKind = "static"
        backLayer.fallbackThumbUrl = ""
    }

    function beginTransitionAnimation() {
        if (!wallpaperWindow.transitionPending) {
            return
        }
        if (!wallpaperWindow.transitionsEnabled || wallpaperWindow.effectiveTransitionDurationMs <= 0) {
            wallpaperWindow.finishTransition()
            return
        }
        frontLayer.opacity = 1.0
        wallpaperWindow.transitionProgress = 0.0
        wallpaperWindow.shaderTransitionActive = true
        shaderTransitionAnim.restart()
    }

    function applyNextWallpaper(nextUrl, nextKind, nextThumb) {
        if (nextUrl.length === 0) {
            return
        }
        if (nextUrl === wallpaperWindow.committedUrl && nextKind === wallpaperWindow.committedKind) {
            return
        }

        const hadPrevious = wallpaperWindow.committedUrl.length > 0
        const prevUrl = wallpaperWindow.committedUrl
        const prevKind = wallpaperWindow.committedKind
        const prevThumb = wallpaperWindow.committedThumbUrl

        wallpaperWindow.committedUrl = nextUrl
        wallpaperWindow.committedKind = nextKind
        wallpaperWindow.committedThumbUrl = nextThumb

        shaderTransitionAnim.stop()
        frameSettleTimer.stop()
        wallpaperWindow.shaderTransitionActive = false
        wallpaperWindow.previewBackdropActive = false
        wallpaperWindow.transitionProgress = 0.0

        if (!hadPrevious || !wallpaperWindow.transitionsEnabled) {
            frontLayer.wallpaperKind = nextKind
            frontLayer.fallbackThumbUrl = nextThumb
            frontLayer.sourceUrl = nextUrl
            wallpaperWindow.finishTransition()
            return
        }

        backLayer.wallpaperKind = prevKind
        backLayer.fallbackThumbUrl = prevThumb
        backLayer.sourceUrl = prevUrl
        backLayer.visible = true

        frontLayer.opacity = 0.0
        frontLayer.wallpaperKind = nextKind
        frontLayer.fallbackThumbUrl = nextThumb
        frontLayer.sourceUrl = nextUrl
        wallpaperWindow.transitionPending = true

        if (frontLayer.mediaReady) {
            frameSettleTimer.restart()
        }
    }

    function replayPreviewTransition() {
        if (wallpaperWindow.committedUrl.length === 0 || !wallpaperWindow.transitionsEnabled) {
            return
        }
        shaderTransitionAnim.stop()
        frameSettleTimer.stop()
        wallpaperWindow.shaderTransitionActive = false
        wallpaperWindow.transitionProgress = 0.0
        backLayer.sourceUrl = ""
        backLayer.wallpaperKind = "static"
        backLayer.fallbackThumbUrl = ""
        backLayer.visible = true
        wallpaperWindow.previewBackdropActive = true
        frontLayer.opacity = 1.0
        wallpaperWindow.transitionPending = true
        frameSettleTimer.restart()
    }

    screen: wallpaperWindow.targetScreen
    visible: true
    color: AetherBridge.surfaceColor
    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.namespace: "aether-wallpaper"
    WlrLayershell.exclusiveZone: -1
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Component.onCompleted: {
        if (wallpaperWindow.wpUrl.length > 0) {
            wallpaperWindow.applyNextWallpaper(
                wallpaperWindow.wpUrl,
                wallpaperWindow.wpKind,
                wallpaperWindow.fallbackThumbUrl
            )
        }
    }

    onWpUrlChanged: {
        wallpaperWindow.applyNextWallpaper(
            wallpaperWindow.wpUrl,
            wallpaperWindow.wpKind,
            wallpaperWindow.fallbackThumbUrl
        )
    }

    onWpKindChanged: {
        wallpaperWindow.applyNextWallpaper(
            wallpaperWindow.wpUrl,
            wallpaperWindow.wpKind,
            wallpaperWindow.fallbackThumbUrl
        )
    }

    Connections {
        target: AetherBridge
        function onTransitionPreviewNonceChanged() {
            wallpaperWindow.replayPreviewTransition()
        }
    }

    Timer {
        id: frameSettleTimer
        interval: 16
        repeat: false
        onTriggered: wallpaperWindow.beginTransitionAnimation()
    }

    NumberAnimation {
        id: shaderTransitionAnim
        target: wallpaperWindow
        property: "transitionProgress"
        from: 0.0
        to: 1.0
        duration: wallpaperWindow.effectiveTransitionDurationMs
        easing.type: Easing.InOutCubic
        onFinished: wallpaperWindow.finishTransition()
    }

    component WallpaperBuffer: Item {
        id: bufferRoot

        property string sourceUrl: ""
        property string wallpaperKind: "static"
        property string fallbackThumbUrl: ""
        property bool paused: false
        property bool isPixelArt: false
        property bool previewSurface: false
        property real dpr: Math.max(1.0, Screen.devicePixelRatio || 1.0)
        property int decodeWidth: Math.max(1, Math.ceil(width * dpr))
        property int decodeHeight: Math.max(1, Math.ceil(height * dpr))
        readonly property bool geometryReady: width > 0 && height > 0
        readonly property bool isVideoUrl: /\.(webm|mp4|mkv|mov)$/i.test(sourceUrl)
        readonly property bool isVideoKind: wallpaperKind === "video" || isVideoUrl
        readonly property bool isAnimKind: !isVideoKind && (wallpaperKind === "animated_webp" || wallpaperKind === "animated_gif")
        readonly property bool isStaticKind: !isVideoKind && !isAnimKind
        readonly property bool mediaReady: {
            if (previewSurface) {
                return true
            }
            if (sourceUrl.length === 0) {
                return false
            }
            if (isStaticKind) {
                return staticImg.status === Image.Ready
            }
            if (isAnimKind) {
                return animImg.status === AnimatedImage.Ready
            }
            return videoLoader.item !== null && videoLoader.item.videoReady
        }

        signal becameReady()

        Rectangle {
            visible: bufferRoot.previewSurface
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: AetherBridge.surfaceContainerColor }
                GradientStop { position: 0.5; color: AetherBridge.surfaceColor }
                GradientStop { position: 1.0; color: AetherBridge.primarySubtle }
            }
        }

        Image {
            id: staticImg
            anchors.fill: parent
            visible: !bufferRoot.previewSurface && bufferRoot.isStaticKind && bufferRoot.sourceUrl.length > 0
            source: (bufferRoot.geometryReady && bufferRoot.isStaticKind && !bufferRoot.previewSurface) ? bufferRoot.sourceUrl : ""
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            smooth: !bufferRoot.isPixelArt
            mipmap: false
            sourceSize.width: bufferRoot.decodeWidth
            sourceSize.height: bufferRoot.decodeHeight
            onStatusChanged: {
                if (status === Image.Ready) {
                    bufferRoot.becameReady()
                }
            }
        }

        AnimatedImage {
            id: animImg
            anchors.fill: parent
            visible: !bufferRoot.previewSurface && bufferRoot.isAnimKind && bufferRoot.sourceUrl.length > 0
            source: (bufferRoot.geometryReady && bufferRoot.isAnimKind && !bufferRoot.previewSurface) ? bufferRoot.sourceUrl : ""
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            smooth: !bufferRoot.isPixelArt
            playing: visible && !bufferRoot.paused
            paused: bufferRoot.paused
            sourceSize.width: bufferRoot.decodeWidth
            sourceSize.height: bufferRoot.decodeHeight
            onStatusChanged: {
                if (status === AnimatedImage.Ready) {
                    bufferRoot.becameReady()
                }
            }
        }

        Loader {
            id: videoLoader
            anchors.fill: parent
            active: bufferRoot.geometryReady && !bufferRoot.previewSurface && bufferRoot.isVideoKind && bufferRoot.sourceUrl.length > 0
            sourceComponent: Item {
                id: videoItem
                anchors.fill: parent

                readonly property bool videoReady: videoPlayer.playbackState === MediaPlayer.PlayingState
                    || videoPlayer.mediaStatus === MediaPlayer.BufferedMedia
                    || videoPlayer.mediaStatus === MediaPlayer.LoadedMedia

                onVideoReadyChanged: {
                    if (videoReady) {
                        bufferRoot.becameReady()
                    }
                }

                Image {
                    anchors.fill: parent
                    visible: bufferRoot.fallbackThumbUrl.length > 0 && !videoItem.videoReady
                    source: bufferRoot.fallbackThumbUrl
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    cache: false
                    smooth: !bufferRoot.isPixelArt
                    mipmap: false
                    sourceSize.width: bufferRoot.decodeWidth
                    sourceSize.height: bufferRoot.decodeHeight
                }

                MediaPlayer {
                    id: videoPlayer
                    source: bufferRoot.sourceUrl
                    loops: MediaPlayer.Infinite
                    videoOutput: videoSurface

                    Component.onCompleted: {
                        if (!bufferRoot.paused) {
                            play()
                        }
                    }

                    onSourceChanged: {
                        if (source !== "" && !bufferRoot.paused) {
                            play()
                        }
                    }
                }

                Connections {
                    target: bufferRoot
                    function onPausedChanged() {
                        if (bufferRoot.paused) {
                            videoPlayer.pause()
                        } else if (bufferRoot.sourceUrl.length > 0) {
                            videoPlayer.play()
                        }
                    }
                }

                VideoOutput {
                    id: videoSurface
                    anchors.fill: parent
                    fillMode: VideoOutput.PreserveAspectCrop
                }
            }
        }
    }

    WallpaperBuffer {
        id: backLayer
        anchors.fill: parent
        z: 1
        visible: false
        paused: true
        isPixelArt: wallpaperWindow.isPixelArtTheme
        previewSurface: wallpaperWindow.previewBackdropActive
    }

    WallpaperBuffer {
        id: frontLayer
        anchors.fill: parent
        z: 2
        opacity: 1.0
        paused: wallpaperWindow.isPaused
        isPixelArt: wallpaperWindow.isPixelArtTheme
        onBecameReady: {
            if (wallpaperWindow.transitionPending) {
                frameSettleTimer.restart()
            }
        }
    }

    Loader {
        id: shaderTransitionLoader
        anchors.fill: parent
        z: 10
        active: wallpaperWindow.shaderTransitionActive
        sourceComponent: Item {
            anchors.fill: parent

            ShaderEffectSource {
                id: previousTexture
                sourceItem: backLayer
                hideSource: false
                live: false
                recursive: false
                smooth: !wallpaperWindow.isPixelArtTheme
            }

            ShaderEffectSource {
                id: currentTexture
                sourceItem: frontLayer
                hideSource: false
                live: frontLayer.wallpaperKind !== "static"
                recursive: false
                smooth: !wallpaperWindow.isPixelArtTheme
            }

            ShaderEffect {
                anchors.fill: parent
                fragmentShader: wallpaperWindow.effectiveShaderUrl
                property variant sourcePrevious: previousTexture
                property variant sourceCurrent: currentTexture
                property real progress: wallpaperWindow.transitionProgress
                property real aspect: width / Math.max(1.0, height)
                property color accentColor: AetherBridge.primary
            }
        }
    }

    Rectangle {
        visible: wallpaperWindow.wpUrl.length === 0
        anchors.fill: parent
        z: 0
        gradient: Gradient {
            GradientStop { position: 0.0; color: AetherBridge.surfaceColor }
            GradientStop { position: 1.0; color: AetherBridge.surfaceContainerColor }
        }
    }
}
