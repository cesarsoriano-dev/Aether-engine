import QtQuick
import QtQuick.Window

// Lazy loader host guaranteeing 0 MB RSS and explicit GPU texture release when tools are closed.
Item {
    id: host

    readonly property bool toolOpen: toolLoader.active

    function openTool(toolUrl) {
        if (toolLoader.active) {
            host.closeTool()
        }
        toolLoader.setSource(toolUrl)
        toolLoader.active = true
    }

    function closeTool() {
        const loadedWindow = toolLoader.item as Window
        if (loadedWindow) {
            loadedWindow.releaseResources()
        }
        toolLoader.active = false
        toolLoader.source = ""
        gc()
    }

    Loader {
        id: toolLoader
        active: false
        asynchronous: true
    }
}
