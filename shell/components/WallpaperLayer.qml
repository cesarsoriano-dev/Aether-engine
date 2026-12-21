pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import "../bridge"

// Per-monitor Zero-Idle wallpaper layer with double-buffered organic cross-dissolve
// (580ms InOutSine fade + subtle 1.012->1.0 OutCubic settle), optional RadialMist / .qsb shader mode,
// 1-frame VRAM upload settle delay, and reliable Qt6 AnimatedImage WebP/GIF playback (0 FPS in Game/Eco).
PanelWindow {
    id: wallpaperWindow

    required property var targetScreen
    readonly property string monitorName: targetScreen ? targetScreen.name : ""
    readonly property var wallpaperState: AetherBridge.wallpaperForMonitor(monitorName)
    readonly property bool isPaused: AetherBridge.isMonitorPaused(monitorName)
    readonly property bool shouldAnimate: !wallpaperWindow.isPaused
        && !AetherBridge.gameModeActive
        && !AetherBridge.ecoMode

    readonly property real pixelRatio: Math.max(1.0, Number(Screen.devicePixelRatio || 1.0))
    readonly property bool isPixelArtTheme: {
        const id = String(AetherBridge.activeTheme || "").toLowerCase()
        return id.startsWith("pixel-") || id === "gameboy-sage" || id === "cyber-bit"
    }
    readonly property string activeSource: AetherBridge.resolveWallpaperUrl(wallpaperState)
    readonly property string activeKind: wallpaperState && wallpaperState.kind
        ? String(wallpaperState.kind)
        : ""
    readonly property int transitionMs: AetherBridge.effectiveMotionMs > 0
        ? 350
        : 0
    readonly property bool useRadialMist: AetherBridge.wallpaperTransitionMode === "radial_mist"
        || AetherBridge.wallpaperTransitionShader.length > 0

    property string settledSource: ""
    property string settledKind: ""
    property bool waitingForFrontReady: false
    property real mistProgress: 1.0

    function isVideoAsset(kind, url) {
        if (kind === "video") {
            return true
        }
        const lower = String(url || "").toLowerCase()
        return lower.endsWith(".webm") || lower.endsWith(".mp4")
    }

    function isAnimatedAsset(kind, url) {
        if (kind === "animated_webp" || kind === "animated_gif") {
            return true
        }
        if (kind === "static" || kind === "video") {
            return false
        }
        const lower = String(url || "").toLowerCase()
        return lower.endsWith(".webp") || lower.endsWith(".gif")
    }

    function commitImmediateTransition() {
        frameSettleTimer.stop()
        revealAnim.stop()
        wallpaperWindow.waitingForFrontReady = false
        wallpaperWindow.mistProgress = 1.0
        frontLayer.opacity = 1.0
        frontLayer.scale = 1.0
        backLayer.opacity = 1.0
        backLayer.mediaSource = ""
        backLayer.mediaKind = ""
    }

    function scheduleRevealAfterVramUpload() {
        if (!wallpaperWindow.waitingForFrontReady || !frontLayer.isReady) {
            return
        }
        wallpaperWindow.waitingForFrontReady = false
        if (wallpaperWindow.transitionMs <= 0) {
            wallpaperWindow.commitImmediateTransition()
            return
        }
        // Wait 1 clean frame cycle (16ms) so Qt's texture upload to VRAM completes before animating.
        frameSettleTimer.restart()
    }

    function syncWallpaperBuffers() {
        const nextUrl = wallpaperWindow.activeSource
        const nextKind = wallpaperWindow.activeKind
        if (nextUrl.length === 0) {
            return
        }
        if (nextUrl === wallpaperWindow.settledSource) {
            if (nextKind !== wallpaperWindow.settledKind) {
                wallpaperWindow.settledKind = nextKind
                frontLayer.mediaKind = nextKind
            }
            return
        }

        frameSettleTimer.stop()
        revealAnim.stop()
        if (wallpaperWindow.settledSource.length > 0 && wallpaperWindow.transitionMs > 0) {
            backLayer.opacity = 1.0
            backLayer.mediaKind = wallpaperWindow.settledKind
            backLayer.mediaSource = wallpaperWindow.settledSource
        } else {
            backLayer.mediaSource = ""
            backLayer.mediaKind = ""
        }

        wallpaperWindow.settledSource = nextUrl
        wallpaperWindow.settledKind = nextKind

        if (backLayer.mediaSource.length === 0 || wallpaperWindow.transitionMs <= 0) {
            wallpaperWindow.mistProgress = 1.0
            frontLayer.opacity = 1.0
            frontLayer.scale = 1.0
            frontLayer.mediaKind = nextKind
            frontLayer.mediaSource = nextUrl
            backLayer.mediaSource = ""
            backLayer.mediaKind = ""
            return
        }

        wallpaperWindow.mistProgress = 0.0
        frontLayer.opacity = 0.0
        frontLayer.scale = 1.012
        wallpaperWindow.waitingForFrontReady = true
        frontLayer.mediaKind = nextKind
        frontLayer.mediaSource = nextUrl
        Qt.callLater(wallpaperWindow.scheduleRevealAfterVramUpload)
    }

    screen: targetScreen
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.namespace: "aether:wallpaper"
    color: AetherBridge.surfaceColor

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    onActiveSourceChanged: wallpaperWindow.syncWallpaperBuffers()
    onActiveKindChanged: wallpaperWindow.syncWallpaperBuffers()
    Component.onCompleted: wallpaperWindow.syncWallpaperBuffers()

    // Single-shot 1-frame VRAM upload settle timer (0 timers active at rest).
    Timer {
        id: frameSettleTimer
        interval: 16
        repeat: false
        running: false
        onTriggered: {
            if (wallpaperWindow.transitionMs <= 0) {
                wallpaperWindow.commitImmediateTransition()
            } else {
                revealAnim.restart()
            }
        }
    }

    component WallpaperBuffer: Item {
        id: bufferRoot

        property string mediaSource: ""
        property string mediaKind: ""
        property bool animatePlayback: true

        readonly property bool useVideo: mediaSource.length > 0
            && wallpaperWindow.isVideoAsset(mediaKind, mediaSource)
        readonly property bool useAnimated: mediaSource.length > 0
            && !useVideo
            && wallpaperWindow.isAnimatedAsset(mediaKind, mediaSource)
        readonly property var videoSurface: videoLoader.item
        readonly property bool videoReady: videoLoader.status === Loader.Ready
            && videoSurface !== null
            && Boolean(videoSurface.isReady)
            && !Boolean(videoSurface.hasError)
        readonly property bool videoFailed: useVideo
            && (videoLoader.status === Loader.Error
                || (videoSurface !== null && Boolean(videoSurface.hasError)))
        readonly property bool isReady: mediaSource.length > 0
            && (useVideo
                ? (videoReady || videoFailed || videoFallbackImg.status === Image.Ready)
                : (useAnimated ? animImg.status === Image.Ready : staticImg.status === Image.Ready))

        onIsReadyChanged: {
            if (isReady && bufferRoot === frontLayer) {
                wallpaperWindow.scheduleRevealAfterVramUpload()
            }
        }

        readonly property int decodeWidth: Math.max(1, Math.ceil(bufferRoot.width * wallpaperWindow.pixelRatio))
        readonly property int decodeHeight: Math.max(1, Math.ceil(bufferRoot.height * wallpaperWindow.pixelRatio))

        Image {
            id: staticImg
            anchors.fill: parent
            visible: !bufferRoot.useAnimated && !bufferRoot.useVideo && bufferRoot.mediaSource.length > 0
            asynchronous: true
            cache: false
            smooth: !wallpaperWindow.isPixelArtTheme
            mipmap: !wallpaperWindow.isPixelArtTheme
            fillMode: Image.PreserveAspectCrop
            source: (!bufferRoot.useAnimated && !bufferRoot.useVideo && bufferRoot.mediaSource.length > 0)
                ? bufferRoot.mediaSource
                : ""
            sourceSize.width: bufferRoot.decodeWidth
            sourceSize.height: bufferRoot.decodeHeight
        }

        AnimatedImage {
            id: animImg
            anchors.fill: parent
            visible: bufferRoot.useAnimated && bufferRoot.mediaSource.length > 0
            asynchronous: true
            cache: false
            smooth: !wallpaperWindow.isPixelArtTheme
            fillMode: Image.PreserveAspectCrop
            source: (bufferRoot.useAnimated && bufferRoot.mediaSource.length > 0)
                ? bufferRoot.mediaSource
                : ""
            sourceSize.width: bufferRoot.decodeWidth
            sourceSize.height: bufferRoot.decodeHeight
            playing: bufferRoot.animatePlayback && visible && status === Image.Ready

            onStatusChanged: {
                if (status === Image.Ready && bufferRoot.animatePlayback && visible) {
                    playing = false
                    playing = true
                }
            }
        }

        // Community fallback image shown while VideoWallpaperSurface buffers or when QtMultimedia is absent.
        Image {
            id: videoFallbackImg
            anchors.fill: parent
            visible: bufferRoot.useVideo && !bufferRoot.videoReady
            asynchronous: true
            cache: false
            smooth: !wallpaperWindow.isPixelArtTheme
            mipmap: !wallpaperWindow.isPixelArtTheme
            fillMode: Image.PreserveAspectCrop
            source: bufferRoot.useVideo ? AetherBridge.activeWallpaperThumb : ""
            sourceSize.width: bufferRoot.decodeWidth
            sourceSize.height: bufferRoot.decodeHeight
        }

        // Zero-Idle lazy video loader: stays unloaded (0 MB / 0 threads) for static & WebP wallpapers.
        Loader {
            id: videoLoader
            anchors.fill: parent
            active: bufferRoot.useVideo
            asynchronous: true
            visible: bufferRoot.useVideo && !bufferRoot.videoFailed
            source: bufferRoot.useVideo ? "VideoWallpaperSurface.qml" : ""

            onLoaded: {
                const surface = bufferRoot.videoSurface
                if (surface) {
                    surface.mediaSource = Qt.binding(function() { return bufferRoot.mediaSource })
                    surface.animatePlayback = Qt.binding(function() { return bufferRoot.animatePlayback })
                }
            }
        }
    }

    // Back buffer stays frozen at opacity 1.0 while front buffer decodes asynchronously.
    WallpaperBuffer {
        id: backLayer
        anchors.fill: parent
        opacity: 1.0
        animatePlayback: false
    }

    // Front buffer fades in organically (InOutSine) with subtle 1.012->1.0 OutCubic settle.
    WallpaperBuffer {
        id: frontLayer
        anchors.fill: parent
        transformOrigin: Item.Center
        animatePlayback: wallpaperWindow.shouldAnimate
    }

    // Optional soft RadialMist veil during transition (hidden and 0 FPS once finished).
    Shape {
        id: radialMistVeil
        anchors.fill: parent
        visible: wallpaperWindow.useRadialMist && revealAnim.running
        opacity: Math.sin(wallpaperWindow.mistProgress * Math.PI) * 0.24
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillGradient: RadialGradient {
                centerX: radialMistVeil.width * 0.5
                centerY: radialMistVeil.height * 0.5
                centerRadius: Math.max(radialMistVeil.width, radialMistVeil.height)
                    * (0.25 + wallpaperWindow.mistProgress * 0.85)
                focalX: centerX
                focalY: centerY

                GradientStop {
                    position: 0.0
                    color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.35)
                }
                GradientStop {
                    position: 0.6
                    color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.12)
                }
                GradientStop {
                    position: 1.0
                    color: "transparent"
                }
            }

            PathMove { x: 0; y: 0 }
            PathLine { x: radialMistVeil.width; y: 0 }
            PathLine { x: radialMistVeil.width; y: radialMistVeil.height }
            PathLine { x: 0; y: radialMistVeil.height }
            PathLine { x: 0; y: 0 }
        }
    }

    ParallelAnimation {
        id: revealAnim

        NumberAnimation {
            target: backLayer
            property: "opacity"
            from: 1.0
            to: 0.0
            duration: wallpaperWindow.transitionMs
            easing.type: Easing.InOutSine
        }

        NumberAnimation {
            target: frontLayer
            property: "opacity"
            from: 0.0
            to: 1.0
            duration: wallpaperWindow.transitionMs
            easing.type: Easing.InOutSine
        }

        NumberAnimation {
            target: frontLayer
            property: "scale"
            from: 1.012
            to: 1.0
            duration: wallpaperWindow.transitionMs
            easing.type: Easing.OutCubic
        }

        NumberAnimation {
            target: wallpaperWindow
            property: "mistProgress"
            from: 0.0
            to: 1.0
            duration: wallpaperWindow.transitionMs
            easing.type: Easing.InOutSine
        }

        onRunningChanged: {
            if (!running) {
                wallpaperWindow.mistProgress = 1.0
                backLayer.opacity = 1.0
                backLayer.mediaSource = ""
                backLayer.mediaKind = ""
            }
        }
    }
}
