pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import "bridge"
import "components"

ShellRoot {
    id: shellRoot

    function scheduleDeferredGc() {
        deferredGcTimer.restart()
    }

    Timer {
        id: deferredGcTimer
        interval: 400
        repeat: false
        running: false
        onTriggered: gc()
    }

    Variants {
        model: Quickshell.screens

        WallpaperLayer {
            required property var modelData
            targetScreen: modelData
        }
    }

    Variants {
        model: Quickshell.screens

        Loader {
            id: desktopWidgetsLoader
            required property var modelData
            active: AetherBridge.desktopWidgetsActive || AetherBridge.widgetEditModeActive
            asynchronous: true
            sourceComponent: DesktopWidgetsLayer {
                targetScreen: desktopWidgetsLoader.modelData
            }
        }
    }

    Variants {
        model: Quickshell.screens

        Bar {
            required property var modelData
            targetScreen: modelData
        }
    }

    Loader {
        id: dockLoader
        active: AetherBridge.edition.resolvedDockMode !== "disabled"
        asynchronous: true
        sourceComponent: AetherDock {}
    }

    NotificationOverlay {
        id: notifications
    }

    Loader {
        id: launcherLoader
        active: AetherBridge.launcherVisible
        asynchronous: true
        onActiveChanged: {
            if (!active) {
                shellRoot.scheduleDeferredGc()
            }
        }
        sourceComponent: AetherLauncher {
            onCloseRequested: AetherBridge.requestCloseLauncher()
        }
    }

    Loader {
        id: paletteLoader
        active: AetherBridge.commandPaletteVisible
        asynchronous: true
        onActiveChanged: {
            if (!active) {
                shellRoot.scheduleDeferredGc()
            }
        }
        sourceComponent: AetherPalette {
            onCloseRequested: AetherBridge.requestCloseCommandPalette()
        }
    }

    Loader {
        id: clipboardLoader
        active: AetherBridge.clipboardVisible
        asynchronous: true
        sourceComponent: AetherClipboardModal {
            onCloseRequested: AetherBridge.requestCloseClipboard()
        }
    }

    Variants {
        model: AetherBridge.filesWindows

        AetherFiles {
            id: filesInstance
            required property var modelData
            windowId: Number(filesInstance.modelData.id)
            initialPath: String(filesInstance.modelData.initialPath || "")
            onCloseRequested: AetherBridge.closeFilesWindow(filesInstance.windowId)
        }
    }

    Loader {
        id: fastPickerLoader
        active: AetherBridge.wallpaperPickerVisible
        asynchronous: true
        onActiveChanged: {
            if (!active) {
                shellRoot.scheduleDeferredGc()
            }
        }
        sourceComponent: FastPicker {
            onCloseRequested: AetherBridge.requestCloseWallpaperPicker()
        }
    }

    Loader {
        id: screenshotStudioLoader
        active: AetherBridge.screenshotSessionActive
        asynchronous: false
        sourceComponent: AetherScreenshotOverlay {}
    }

    Loader {
        id: screenshotBarLoader
        active: !AetherBridge.screenshotCapturePending && (AetherBridge.screenshotBarOpen || AetherBridge.screenshotCountdownRemaining > 0)
        asynchronous: false
        sourceComponent: AetherScreenshotBar {}
    }

    Variants {
        model: AetherBridge.pinnedScreenshots

        AetherScreenshotPin {
            required property var modelData
            pinData: modelData
        }
    }

    Loader {
        id: sessionOverlayLoader
        active: AetherBridge.sessionOverlayVisible
        asynchronous: true
        sourceComponent: AetherSessionOverlay {
            onCloseRequested: AetherBridge.requestCloseSessionOverlay()
        }
    }

    Loader {
        id: widgetGalleryLoader
        active: AetherBridge.widgetGalleryVisible
        asynchronous: true
        onActiveChanged: {
            if (!active) {
                shellRoot.scheduleDeferredGc()
            }
        }
        sourceComponent: WidgetGalleryModal {
            onCloseRequested: AetherBridge.requestCloseWidgetGallery()
        }
    }

    Loader {
        id: widgetPopoverLoader
        active: AetherBridge.activeWidgetPopoverKind.length > 0
        asynchronous: true
        sourceComponent: AetherWidgetPopover {
            onCloseRequested: AetherBridge.closeWidgetPopover()
        }
    }

    Loader {
        id: settingsHubLoader
        active: AetherBridge.settingsHubVisible
        asynchronous: true
        onActiveChanged: {
            if (!active) {
                shellRoot.scheduleDeferredGc()
            }
        }
        sourceComponent: AetherSettingsHub {
            onCloseRequested: AetherBridge.requestCloseSettingsHub()
            onOpenToolRequested: function (toolUrl) {
                AetherBridge.requestCloseSettingsHub()
                lazyToolHost.openTool(toolUrl)
            }
        }
    }

    Loader {
        id: osdLoader
        active: AetherBridge.osdVisible
        asynchronous: true
        sourceComponent: OsdOverlay {}
    }

    Loader {
        id: welcomeLoader
        active: AetherBridge.welcomeOverlayVisible
        asynchronous: true
        onActiveChanged: {
            if (!active) {
                AetherBridge.clearWelcomeCapabilities()
                shellRoot.scheduleDeferredGc()
            }
        }
        sourceComponent: AetherWelcome {
            onCloseRequested: AetherBridge.requestCloseWelcome()
            onSkipRequested: AetherBridge.requestDismissWelcome(2)
            onCompleteRequested: function (setupPatch) {
                if (setupPatch) {
                    AetherBridge.requestApplyWelcomeSetup(setupPatch)
                } else {
                    AetherBridge.requestCompleteOnboarding()
                }
            }
            onOpenHubRequested: function (setupPatch) {
                if (setupPatch) {
                    AetherBridge.requestApplyWelcomeSetup(setupPatch)
                } else {
                    AetherBridge.requestCompleteOnboarding()
                }
                AetherBridge.requestOpenSettingsSection("dashboard")
            }
        }
    }

    Loader {
        id: storeLoader
        active: AetherBridge.storeVisible
        asynchronous: true
        onActiveChanged: {
            if (!active) {
                AetherBridge.clearStoreCatalog()
                shellRoot.scheduleDeferredGc()
            }
        }
        sourceComponent: AetherStore {
            onCloseRequested: AetherBridge.requestCloseStore()
        }
    }

    LazyToolHost {
        id: lazyToolHost
        onToolClosed: shellRoot.scheduleDeferredGc()
    }
}
