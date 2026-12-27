pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import "bridge"
import "launcher"

PanelWindow {
    id: launcherWindow

    signal closeRequested()

    property alias searchQuery: launcherHost.searchQuery
    property alias selectedCategory: launcherHost.selectedCategory
    property alias sortOrder: launcherHost.sortOrder
    readonly property alias effectiveStyle: launcherHost.effectiveStyle

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:launcher"
    BackgroundEffect.blurRegion: Region {
        item: launcherHost.blurItem ? launcherHost.blurItem : launcherHost
        radius: Math.max(16, AetherBridge.geometryRounding + 2)
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    function releaseGpuResources() {
        launcherHost.releaseAndUnload()
        const win = launcherHost.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    function closeLauncher() {
        launcherWindow.releaseGpuResources()
        launcherWindow.closeRequested()
    }

    LauncherHost {
        id: launcherHost
        anchors.fill: parent
        launcherVisible: AetherBridge.launcherVisible
        onCloseRequested: launcherWindow.closeLauncher()
    }
}
