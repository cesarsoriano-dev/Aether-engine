pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import "bridge"
import "components"

// Root Quickshell entrypoint instantiating per-monitor WallpaperLayer + Adaptive Glassmorphism Bar,
// smart floating AetherDock, reactive NotificationOverlay, lazy AetherLauncher (Super + Space),
// lazy AetherSettingsHub (Super + Enter), lazy OsdOverlay, lazy AetherLockScreen, and LazyToolHost.
ShellRoot {
    id: shellRoot

    Variants {
        model: Quickshell.screens

        WallpaperLayer {
            required property var modelData
            targetScreen: modelData
        }
    }

    // Rust-managed Wallpaper Desktop Widgets (Clock, CPU/GPU, Animated Pet).
    // Lazy-loaded per monitor -> 0 FPS & 0 MB when suspended in Gaming/Eco mode or disabled.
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

    // Floating Bottom Mini Dock (unloads to 0 MB / 0 FPS when disabled).
    Loader {
        id: dockLoader
        active: AetherBridge.dockMode !== "disabled"
        asynchronous: true
        sourceComponent: AetherDock {}
    }

    NotificationOverlay {
        id: notifications
    }

    // Lazy Native App Launcher (Super + Space): 0 MB RSS & 0 FPS when closed.
    Loader {
        id: launcherLoader
        active: AetherBridge.launcherVisible
        asynchronous: true
        sourceComponent: AetherLauncher {
            onCloseRequested: AetherBridge.requestCloseLauncher()
        }
    }

    // Lazy Clipboard History Modal via cliphist (Super + V): 0 MB RSS & 0 FPS when closed.
    Loader {
        id: clipboardLoader
        active: AetherBridge.clipboardVisible
        asynchronous: true
        sourceComponent: AetherClipboardModal {
            onCloseRequested: AetherBridge.requestCloseClipboard()
        }
    }

    // Lazy Cinematic Fast Wallpaper & Theme Picker (Super + Shift + W): 0 MB RSS & 0 FPS when closed.
    Loader {
        id: fastPickerLoader
        active: AetherBridge.wallpaperPickerVisible
        asynchronous: true
        sourceComponent: FastPicker {
            onCloseRequested: AetherBridge.requestCloseWallpaperPicker()
        }
    }

    // Lazy Native Screenshot & Annotation Studio (0 MB RSS & 0 FPS when closed).
    Loader {
        id: screenshotStudioLoader
        active: AetherBridge.screenshotSessionActive
        asynchronous: false
        sourceComponent: AetherScreenshotOverlay {}
    }

    // Lazy Full-Screen Glassmorphism Session / Suspend Overlay (Super + S): 0 MB RSS & 0 FPS closed.
    Loader {
        id: sessionOverlayLoader
        active: AetherBridge.sessionOverlayVisible
        asynchronous: true
        sourceComponent: AetherSessionOverlay {
            onCloseRequested: AetherBridge.requestCloseSessionOverlay()
        }
    }

    // Lazy Native Wayland Lockscreen (ext-session-lock-v1 + PAM): 0 MB RSS & 0 FPS when unlocked.
    Loader {
        id: lockscreenLoader
        active: AetherBridge.sessionLocked
        asynchronous: false
        sourceComponent: AetherLockScreen {
            onUnlocked: AetherBridge.finishSessionUnlock()
        }
    }

    // Lazy Native Widget Gallery Modal: 0 MB RSS & 0 FPS when closed.
    Loader {
        id: widgetGalleryLoader
        active: AetherBridge.widgetGalleryVisible
        asynchronous: true
        sourceComponent: WidgetGalleryModal {
            onCloseRequested: AetherBridge.requestCloseWidgetGallery()
        }
    }

    // Lazy Interactive Desktop Widget Popover: 0 MB RSS & 0 FPS when closed.
    Loader {
        id: widgetPopoverLoader
        active: AetherBridge.activeWidgetPopoverKind.length > 0
        asynchronous: true
        sourceComponent: AetherWidgetPopover {
            onCloseRequested: AetherBridge.closeWidgetPopover()
        }
    }

    // Lazy Unified Settings Hub (Super + Enter): 0 MB RSS & 0 FPS when closed.
    Loader {
        id: settingsHubLoader
        active: AetherBridge.settingsHubVisible
        asynchronous: true
        onActiveChanged: {
            if (!active) {
                gc()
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

    // Lazy Bottom OSD Pill (Volume / Brightness): lives 1.5 s then unloads to 0 MB / 0 FPS.
    Loader {
        id: osdLoader
        active: AetherBridge.osdVisible
        asynchronous: true
        sourceComponent: OsdOverlay {}
    }

    // Lazy tool host (0 MB RSS / 0% GPU while closed).
    LazyToolHost {
        id: lazyToolHost
    }
}
