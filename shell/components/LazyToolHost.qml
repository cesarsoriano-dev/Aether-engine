import QtQuick
import QtQuick.Window

Item {
    id: host

    readonly property bool toolOpen: toolLoader.active

    signal toolClosed()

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
        host.toolClosed()
    }

    Loader {
        id: toolLoader
        active: false
        asynchronous: true
    }
}
