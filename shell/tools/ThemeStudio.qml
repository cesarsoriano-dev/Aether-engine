pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import "../bridge"
import "../components"
import "studio"

Window {
    id: studioWindow

    signal closeRequested()

    property string themeName: ""
    property string themeMode: AetherBridge.themeMode === "light" ? "light" : "dark"
    property string wallpaperPath: ""
    property string liveWallpaperPath: ""
    property string petPath: ""
    property string fetchPath: ""
    property bool reusePetForFetch: true
    property bool pixelArt: false
    property string selectedVariant: "balanced"
    property string seedHex: ""
    property string primaryHex: ""
    property string surfaceHex: ""
    property string foregroundHex: ""
    property int apcaLcTenths: 820
    property bool apcaPasses: true
    property string panelTransition: "origami_fold"
    property string surfaceGrain: "film_subtle"
    property string audioProfile: "crystal_bell"
    property bool livePreviewActive: false
    property int livePreviewSeconds: 0
    property string statusMessage: AetherI18n.t("studio_status_ready")

    readonly property string themeId: {
        const raw = String(studioWindow.themeName || "").trim().toLowerCase()
        const cleaned = raw.replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "")
        return cleaned.length > 0 ? cleaned : "custom-studio-theme"
    }

    readonly property bool canRunDraft: studioWindow.wallpaperPath.length > 0
        && Boolean(AetherBridge.studioQuotaReport.within_budget)

    readonly property color previewPrimaryColor: studioWindow.primaryHex.length > 0
        ? studioWindow.primaryHex
        : AetherBridge.safeAccent
    readonly property color previewSurfaceColor: studioWindow.surfaceHex.length > 0
        ? studioWindow.surfaceHex
        : AetherBridge.surfaceColor
    readonly property color previewForegroundColor: studioWindow.foregroundHex.length > 0
        ? studioWindow.foregroundHex
        : AetherBridge.onSurface

    width: 1160
    height: 740
    minimumWidth: 1120
    minimumHeight: 620
    visible: true
    title: AetherI18n.t("studio_title")
    color: AetherBridge.surfaceColor

    function buildDraftPayload() {
        return {
            name: studioWindow.themeName.trim().length > 0 ? studioWindow.themeName.trim() : studioWindow.themeId,
            theme_id: studioWindow.themeId,
            mode: studioWindow.themeMode === "light" ? "light" : "dark",
            wallpaper_path: studioWindow.wallpaperPath,
            live_wallpaper_path: studioWindow.liveWallpaperPath.length > 0 ? studioWindow.liveWallpaperPath : null,
            pet_path: studioWindow.petPath.length > 0 ? studioWindow.petPath : null,
            fetch_path: (!studioWindow.reusePetForFetch && studioWindow.fetchPath.length > 0) ? studioWindow.fetchPath : null,
            reuse_pet_for_fetch: studioWindow.reusePetForFetch,
            pixel_art: studioWindow.pixelArt,
            variant: studioWindow.selectedVariant,
            seed_hex: studioWindow.seedHex,
            primary_hex: studioWindow.primaryHex,
            surface_hex: studioWindow.surfaceHex,
            foreground_hex: studioWindow.foregroundHex,
            panel_transition: studioWindow.panelTransition,
            surface_grain: studioWindow.surfaceGrain,
            audio_profile: studioWindow.audioProfile
        }
    }

    function requestQuotaRefresh() {
        AetherBridge.requestStudioAuditQuota(studioWindow.buildDraftPayload())
    }

    function applyCandidateVariant(variantId) {
        studioWindow.selectedVariant = variantId
        const list = AetherBridge.studioCandidates || []
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (String(item.variant || "") === variantId) {
                studioWindow.seedHex = String(item.seed_hex || "")
                studioWindow.primaryHex = String(item.primary_hex || "")
                studioWindow.surfaceHex = String(item.surface_hex || "")
                studioWindow.foregroundHex = String(item.foreground_hex || "")
                studioWindow.apcaLcTenths = Number(item.apca_lc_tenths || 0)
                studioWindow.apcaPasses = studioWindow.apcaLcTenths >= 750
                return
            }
        }
    }

    function resetDraft() {
        if (studioWindow.livePreviewActive) {
            AetherBridge.requestStudioLivePreviewRevert(false)
        }
        studioWindow.themeName = ""
        studioWindow.themeMode = AetherBridge.themeMode === "light" ? "light" : "dark"
        studioWindow.wallpaperPath = ""
        studioWindow.liveWallpaperPath = ""
        studioWindow.petPath = ""
        studioWindow.fetchPath = ""
        studioWindow.reusePetForFetch = true
        studioWindow.pixelArt = false
        studioWindow.selectedVariant = "balanced"
        studioWindow.seedHex = ""
        studioWindow.primaryHex = ""
        studioWindow.surfaceHex = ""
        studioWindow.foregroundHex = ""
        studioWindow.apcaLcTenths = 820
        studioWindow.apcaPasses = true
        studioWindow.panelTransition = "origami_fold"
        studioWindow.surfaceGrain = "film_subtle"
        studioWindow.audioProfile = "crystal_bell"
        studioWindow.statusMessage = AetherI18n.t("studio_status_ready")
        studioWindow.requestQuotaRefresh()
    }

    Timer {
        id: livePreviewTimer
        interval: 1000
        repeat: true
        running: studioWindow.visible && studioWindow.livePreviewActive && studioWindow.livePreviewSeconds > 0
        onTriggered: {
            if (studioWindow.livePreviewSeconds > 1) {
                studioWindow.livePreviewSeconds = studioWindow.livePreviewSeconds - 1
            } else {
                studioWindow.livePreviewSeconds = 0
                studioWindow.livePreviewActive = false
            }
        }
    }

    Connections {
        target: AetherBridge

        function onStudioCandidatesChanged() {
            const list = AetherBridge.studioCandidates || []
            if (list.length > 0) {
                studioWindow.applyCandidateVariant(studioWindow.selectedVariant)
            }
        }

        function onStudioApcaStatusChanged() {
            const st = AetherBridge.studioApcaStatus
            if (!st) return
            if (String(st.foreground_hex || "").length > 0) {
                studioWindow.foregroundHex = String(st.foreground_hex)
            }
            studioWindow.apcaLcTenths = Number(st.apca_lc_tenths || 0)
            studioWindow.apcaPasses = Boolean(st.passes)
        }

        function onStudioLivePreviewStateChanged() {
            const st = AetherBridge.studioLivePreviewState
            if (!st) return
            studioWindow.livePreviewActive = Boolean(st.active)
            studioWindow.livePreviewSeconds = Number(st.remaining_secs || 0)
        }

        function onStudioLastActionReportChanged() {
            const r = AetherBridge.studioLastActionReport
            if (!r) return
            if (r.ok) {
                studioWindow.statusMessage = String(r.output_path || r.theme_id || "OK")
            } else if (String(r.error || "").length > 0) {
                studioWindow.statusMessage = String(r.error)
            }
        }
    }

    onVisibleChanged: {
        if (!studioWindow.visible && studioWindow.livePreviewActive) {
            AetherBridge.requestStudioLivePreviewRevert(false)
        }
    }

    onClosing: {
        if (studioWindow.livePreviewActive) {
            AetherBridge.requestStudioLivePreviewRevert(false)
        }
        studioWindow.closeRequested()
    }

    Component.onCompleted: {
        studioWindow.requestQuotaRefresh()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 14
        spacing: 12

        StudioTopBar {
            themeName: studioWindow.themeName
            themeId: studioWindow.themeId
            themeMode: studioWindow.themeMode
            apcaLcTenths: studioWindow.apcaLcTenths
            apcaPasses: studioWindow.apcaPasses
            canPreview: studioWindow.canRunDraft
            livePreviewActive: studioWindow.livePreviewActive
            livePreviewSeconds: studioWindow.livePreviewSeconds

            onThemeNameEdited: function (nextName) {
                studioWindow.themeName = nextName
            }
            onModeSelected: function (nextMode) {
                studioWindow.themeMode = nextMode
                if (studioWindow.wallpaperPath.length > 0) {
                    AetherBridge.requestStudioExtractFromWallpaper(studioWindow.wallpaperPath, nextMode)
                }
            }
            onAutoFixRequested: {
                AetherBridge.requestStudioAutoFixApca(
                    studioWindow.foregroundHex.length > 0 ? studioWindow.foregroundHex : String(AetherBridge.onSurface),
                    studioWindow.surfaceHex.length > 0 ? studioWindow.surfaceHex : String(AetherBridge.surfaceColor),
                    studioWindow.themeMode
                )
            }
            onLivePreviewRequested: {
                AetherBridge.requestStudioLivePreviewStart(studioWindow.buildDraftPayload(), 15)
            }
            onKeepPreviewRequested: {
                AetherBridge.requestStudioLivePreviewKeep()
            }
            onRevertPreviewRequested: {
                AetherBridge.requestStudioLivePreviewRevert(false)
            }
            onCloseClicked: {
                studioWindow.close()
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 12

            StudioAssetsColumn {
                wallpaperPath: studioWindow.wallpaperPath
                liveWallpaperPath: studioWindow.liveWallpaperPath
                petPath: studioWindow.petPath
                fetchPath: studioWindow.fetchPath
                reusePetForFetch: studioWindow.reusePetForFetch
                pixelArt: studioWindow.pixelArt

                onWallpaperSelected: function (localPath) {
                    studioWindow.wallpaperPath = localPath
                    studioWindow.requestQuotaRefresh()
                    if (localPath.length > 0) {
                        AetherBridge.requestStudioExtractFromWallpaper(localPath, studioWindow.themeMode)
                    }
                }
                onLiveWallpaperSelected: function (localPath) {
                    studioWindow.liveWallpaperPath = localPath
                    studioWindow.requestQuotaRefresh()
                }
                onPetSelected: function (localPath) {
                    studioWindow.petPath = localPath
                    studioWindow.requestQuotaRefresh()
                }
                onFetchSelected: function (localPath) {
                    studioWindow.fetchPath = localPath
                    studioWindow.requestQuotaRefresh()
                }
                onReusePetForFetchToggled: function (enabled) {
                    studioWindow.reusePetForFetch = enabled
                    studioWindow.requestQuotaRefresh()
                }
                onPixelArtToggled: function (enabled) {
                    studioWindow.pixelArt = enabled
                }
            }

            StudioPreviewColumn {
                themeName: studioWindow.themeName.length > 0 ? studioWindow.themeName : studioWindow.themeId
                wallpaperPath: studioWindow.wallpaperPath
                petPath: studioWindow.petPath
                fetchPath: studioWindow.fetchPath
                reusePetForFetch: studioWindow.reusePetForFetch
                pixelArt: studioWindow.pixelArt
                surfaceGrain: studioWindow.surfaceGrain
                previewPrimary: studioWindow.previewPrimaryColor
                previewSurface: studioWindow.previewSurfaceColor
                previewForeground: studioWindow.previewForegroundColor
                quotaReport: AetherBridge.studioQuotaReport
            }

            StudioPaletteColumn {
                candidates: AetherBridge.studioCandidates
                selectedVariant: studioWindow.selectedVariant
                panelTransition: studioWindow.panelTransition
                surfaceGrain: studioWindow.surfaceGrain
                audioProfile: studioWindow.audioProfile
                canExtract: studioWindow.wallpaperPath.length > 0

                onExtractRequested: {
                    if (studioWindow.wallpaperPath.length > 0) {
                        AetherBridge.requestStudioExtractFromWallpaper(studioWindow.wallpaperPath, studioWindow.themeMode)
                    }
                }
                onVariantSelected: function (variantId) {
                    studioWindow.applyCandidateVariant(variantId)
                }
                onPanelTransitionSelected: function (presetId) {
                    studioWindow.panelTransition = presetId
                }
                onSurfaceGrainSelected: function (presetId) {
                    studioWindow.surfaceGrain = presetId
                }
                onAudioProfileSelected: function (profileId) {
                    studioWindow.audioProfile = profileId
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: footerRow.implicitHeight + 20

            RowLayout {
                id: footerRow
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 10

                Text {
                    Layout.fillWidth: true
                    text: studioWindow.statusMessage
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    elide: Text.ElideMiddle
                }

                Rectangle {
                    id: shaChip
                    readonly property string exportSha: {
                        const r = AetherBridge.studioLastActionReport
                        return (r && r.ok && r.sha256_hex) ? String(r.sha256_hex) : ""
                    }
                    visible: shaChip.exportSha.length > 0
                    implicitHeight: 28
                    implicitWidth: shaRow.implicitWidth + 16
                    radius: Math.min(7, AetherBridge.effectiveRounding)
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.safeAccent

                    TextInput {
                        id: shaCopyHelper
                        visible: false
                        text: shaChip.exportSha
                    }

                    RowLayout {
                        id: shaRow
                        anchors.centerIn: parent
                        spacing: 6

                        Text {
                            text: "SHA-256: " + shaChip.exportSha.slice(0, 12) + "…"
                            color: AetherBridge.onSurface
                            font.pixelSize: 10
                            font.family: "monospace"
                        }

                        Text {
                            text: AetherI18n.t("studio_copy_sha")
                            color: AetherBridge.safeAccent
                            font.pixelSize: 10
                            font.bold: true
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            shaCopyHelper.selectAll()
                            shaCopyHelper.copy()
                            studioWindow.statusMessage = AetherI18n.t("studio_sha_copied")
                        }
                    }
                }

                Rectangle {
                    implicitHeight: 32
                    implicitWidth: resetLbl.implicitWidth + 24
                    radius: Math.min(8, AetherBridge.effectiveRounding)
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        id: resetLbl
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_reset")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: studioWindow.resetDraft()
                    }
                }

                Rectangle {
                    implicitHeight: 32
                    implicitWidth: saveLbl.implicitWidth + 24
                    radius: Math.min(8, AetherBridge.effectiveRounding)
                    color: studioWindow.canRunDraft ? AetherBridge.surfaceContainer : AetherBridge.glassPillBg
                    border.width: 1
                    border.color: studioWindow.canRunDraft ? AetherBridge.safeAccent : AetherBridge.outline
                    opacity: studioWindow.canRunDraft ? 1.0 : 0.55

                    Text {
                        id: saveLbl
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_save_local")
                        color: studioWindow.canRunDraft ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        font.bold: true
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: studioWindow.canRunDraft
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: AetherBridge.requestStudioSaveLocal(studioWindow.buildDraftPayload())
                    }
                }

                Rectangle {
                    implicitHeight: 32
                    implicitWidth: exportLbl.implicitWidth + 26
                    radius: Math.min(8, AetherBridge.effectiveRounding)
                    color: studioWindow.canRunDraft ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                    border.width: 1
                    border.color: studioWindow.canRunDraft ? AetherBridge.safeAccent : AetherBridge.outline
                    opacity: studioWindow.canRunDraft ? 1.0 : 0.55

                    Text {
                        id: exportLbl
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_export_bundle")
                        color: studioWindow.canRunDraft ? AetherBridge.accentLabel : AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        font.bold: true
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: studioWindow.canRunDraft
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: AetherBridge.requestStudioExportPackage(studioWindow.buildDraftPayload(), "")
                    }
                }
            }
        }
    }
}
