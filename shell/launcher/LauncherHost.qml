pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Window
import Quickshell
import "../bridge"
import "LauncherEngine.js" as Engine

Item {
    id: host

    property bool launcherVisible: AetherBridge.launcherVisible
    property string searchQuery: ""
    property string selectedCategory: "all"
    property string sortOrder: "smart"
    property string transientExpandedStyle: ""
    readonly property string effectiveStyle: host.transientExpandedStyle.length > 0
        ? Engine.normalizeStyle(host.transientExpandedStyle)
        : Engine.normalizeStyle(AetherBridge.effectiveLauncherStyle)
    readonly property string resolvedViewUrl: Engine.resolveStyleViewUrl(host.effectiveStyle)

    readonly property var desktopEntries: Engine.deduplicateDesktopEntries(
        DesktopEntries.applications.values
    )

    readonly property var categoryCounts: Engine.computeCategoryCounts(
        host.desktopEntries,
        AetherBridge.favoriteApps
    )

    readonly property var filteredApps: host.effectiveStyle === "classic"
        ? Engine.filterAndRankApps(
            host.desktopEntries,
            host.searchQuery,
            host.selectedCategory,
            AetherBridge.favoriteApps,
            AetherBridge.launcherUsageRanking,
            host.sortOrder
        )
        : []

    readonly property Item blurItem: host.activeBlurItem
    property Item activeBlurItem: null

    signal closeRequested()

    onLauncherVisibleChanged: {
        if (!host.launcherVisible) {
            host.transientExpandedStyle = ""
            host.releaseAndUnload()
        } else {
            host.loadActiveView()
        }
    }

    onResolvedViewUrlChanged: {
        if (host.launcherVisible) {
            host.loadActiveView()
        }
    }

    Component.onCompleted: {
        AetherBridge.requestPlaySound("overlay_open")
        AetherBridge.getLauncherConfig()
        if (host.launcherVisible) {
            host.loadActiveView()
        }
    }

    Component.onDestruction: {
        host.releaseAndUnload()
    }

    function loadActiveView() {
        viewLoader.setSource(host.resolvedViewUrl, {
            host: host,
            launcherVisible: host.launcherVisible,
            searchQuery: host.searchQuery,
            selectedCategory: host.selectedCategory,
            sortOrder: host.sortOrder,
            desktopEntries: host.desktopEntries,
            categoryCounts: host.categoryCounts,
            filteredApps: host.filteredApps,
            shortcutLabel: AetherBridge.launcherShortcutLabel
        })
        viewLoader.active = true
    }

    function releaseAndUnload() {
        host.activeBlurItem = null
        const loaded = viewLoader.item
        if (loaded) {
            if (typeof loaded["releaseResources"] === "function") {
                loaded["releaseResources"]()
            }
            const win = loaded["Window"] ? loaded["Window"].window : null
            if (win) {
                win.releaseResources()
            }
        }
        viewLoader.active = false
        viewLoader.source = ""
        gc()
    }

    function launchApp(entry) {
        if (!entry) {
            return
        }
        const desktopId = entry.id ? String(entry.id) : ""
        entry.execute()
        if (desktopId.length > 0) {
            AetherBridge.recordLauncherAppLaunch(desktopId)
        }
        host.closeLauncher()
    }

    function requestExpandFullView() {
        host.transientExpandedStyle = "classic"
    }

    function closeLauncher() {
        host.transientExpandedStyle = ""
        host.releaseAndUnload()
        host.closeRequested()
    }

    Loader {
        id: viewLoader
        anchors.fill: parent
        active: false
        asynchronous: true
        onLoaded: {
            const loaded = viewLoader.item
            host.activeBlurItem = loaded && loaded["blurTarget"] ? loaded["blurTarget"] : null
        }
    }

    Connections {
        target: viewLoader.item
        ignoreUnknownSignals: true

        function onQueryChangedByUser(query) {
            host.searchQuery = String(query || "")
        }

        function onCategoryChangedByUser(categoryId) {
            host.selectedCategory = String(categoryId || "all")
        }

        function onSortOrderChangedByUser(order) {
            host.sortOrder = String(order || "smart")
        }

        function onLaunchRequested(entry) {
            host.launchApp(entry)
        }

        function onExpandFullViewRequested() {
            host.requestExpandFullView()
        }

        function onCloseRequested() {
            host.closeLauncher()
        }
    }

    Binding {
        target: viewLoader.item
        property: "launcherVisible"
        value: host.launcherVisible
        when: viewLoader.item !== null
    }
    Binding {
        target: viewLoader.item
        property: "searchQuery"
        value: host.searchQuery
        when: viewLoader.item !== null
    }
    Binding {
        target: viewLoader.item
        property: "selectedCategory"
        value: host.selectedCategory
        when: viewLoader.item !== null
    }
    Binding {
        target: viewLoader.item
        property: "sortOrder"
        value: host.sortOrder
        when: viewLoader.item !== null
    }
    Binding {
        target: viewLoader.item
        property: "desktopEntries"
        value: host.desktopEntries
        when: viewLoader.item !== null
    }
    Binding {
        target: viewLoader.item
        property: "categoryCounts"
        value: host.categoryCounts
        when: viewLoader.item !== null
    }
    Binding {
        target: viewLoader.item
        property: "filteredApps"
        value: host.filteredApps
        when: viewLoader.item !== null
    }
    Binding {
        target: viewLoader.item
        property: "shortcutLabel"
        value: AetherBridge.launcherShortcutLabel
        when: viewLoader.item !== null
    }
}
