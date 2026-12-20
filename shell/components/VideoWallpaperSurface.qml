pragma ComponentBehavior: Bound

import QtQuick
import QtMultimedia

// Lazily instantiated hardware-friendly (VAAPI/FFmpeg default, no forced NVDEC)
// looping video wallpaper surface. Destroyed completely when WallpaperLayer switches
// to a static or WebP wallpaper so idle sessions keep 0 MB video buffers and 0 extra threads.
Item {
    id: videoRoot

    property string mediaSource: ""
    property bool animatePlayback: true

    readonly property bool isReady: player.mediaStatus === MediaPlayer.LoadedMedia
        || player.mediaStatus === MediaPlayer.BufferedMedia
        || player.mediaStatus === MediaPlayer.EndOfMedia
    readonly property bool hasError: player.error !== MediaPlayer.NoError

    function syncPlayback() {
        if (videoRoot.mediaSource.length === 0) {
            player.stop()
            return
        }
        if (videoRoot.animatePlayback) {
            if (player.playbackState !== MediaPlayer.PlayingState) {
                player.play()
            }
        } else if (player.playbackState === MediaPlayer.PlayingState) {
            player.pause()
        }
    }

    onMediaSourceChanged: {
        player.source = videoRoot.mediaSource
        videoRoot.syncPlayback()
    }

    onAnimatePlaybackChanged: videoRoot.syncPlayback()

    Component.onCompleted: {
        player.source = videoRoot.mediaSource
        videoRoot.syncPlayback()
    }

    Component.onDestruction: {
        player.stop()
        player.source = ""
    }

    MediaPlayer {
        id: player
        audioOutput: null
        videoOutput: videoSink
        loops: MediaPlayer.Infinite

        onMediaStatusChanged: {
            if (videoRoot.isReady) {
                videoRoot.syncPlayback()
            }
        }
    }

    VideoOutput {
        id: videoSink
        anchors.fill: parent
        fillMode: VideoOutput.PreserveAspectCrop
    }
}
