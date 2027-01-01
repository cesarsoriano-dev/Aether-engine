pragma Singleton

import QtQuick
import Quickshell

Singleton {
    id: root

    readonly property alias transport: ipcTransport
    readonly property alias theme: themeStore
    readonly property alias widgets: widgetsStore
    readonly property alias system: systemStore
    readonly property alias overlay: overlayStore
    readonly property alias edition: editionStore

    property int lastDiffMutations: 0
    property int applyCount: 0

    readonly property alias protocolVersion: ipcTransport.protocolVersion
    readonly property alias minBackoffMs: ipcTransport.minBackoffMs
    readonly property alias maxBackoffMs: ipcTransport.maxBackoffMs
    readonly property alias connected: ipcTransport.connected
    property alias stateRevision: ipcTransport.stateRevision
    property alias backoffMs: ipcTransport.backoffMs

    property alias activeTheme: themeStore.activeTheme
    property alias themeMode: themeStore.themeMode
    property alias renderingStyle: themeStore.renderingStyle
    readonly property alias isPixelArtTheme: themeStore.isPixelArtTheme
    readonly property alias effectiveRounding: themeStore.effectiveRounding
    readonly property alias surfaceColor: themeStore.surfaceColor
    readonly property alias surfaceContainerColor: themeStore.surfaceContainerColor
    readonly property alias textColor: themeStore.textColor
    readonly property alias accentColor: themeStore.accentColor
    readonly property alias secondaryColor: themeStore.secondaryColor
    readonly property alias tertiaryColor: themeStore.tertiaryColor
    readonly property alias targetPrimary: themeStore.targetAccentColor
    readonly property alias targetSecondary: themeStore.targetSecondaryColor
    readonly property alias targetTertiary: themeStore.targetTertiaryColor
    property alias paletteHarmony: themeStore.paletteHarmony
    property alias accentPalette: themeStore.accentPalette
    property alias mprisDynamicPalette: themeStore.mprisDynamicPalette
    property alias mprisOverrideActive: themeStore.mprisOverrideActive
    property alias accentSlots: themeStore.accentSlots
    property alias accentTextSlots: themeStore.accentTextSlots
    property alias accentMode: themeStore.accentMode
    property alias geometryRounding: themeStore.geometryRounding
    property alias geometryBorderSize: themeStore.geometryBorderSize
    property alias geometryGapsOut: themeStore.geometryGapsOut
    readonly property alias primary: themeStore.primary
    readonly property alias secondary: themeStore.secondary
    readonly property alias tertiary: themeStore.tertiary
    readonly property alias isHybridPalette: themeStore.isHybridPalette
    readonly property alias isMultihybridPalette: themeStore.isMultihybridPalette
    readonly property alias gradientMidAccent: themeStore.gradientMidAccent
    readonly property alias gradientEndAccent: themeStore.gradientEndAccent
    readonly property alias borderEndAccent: themeStore.borderEndAccent
    readonly property alias ambientParticleKind: themeStore.ambientParticleKind
    readonly property alias surfaceContainer: themeStore.surfaceContainer
    readonly property alias onSurface: themeStore.onSurface
    readonly property alias onSurfaceMuted: themeStore.onSurfaceMuted
    readonly property alias accentLabel: themeStore.accentLabel
    readonly property alias safeAccent: themeStore.safeAccent
    readonly property alias safeAccentText: themeStore.safeAccentText
    readonly property alias outline: themeStore.outline
    readonly property alias outlineHover: themeStore.outlineHover
    readonly property alias primarySubtle: themeStore.primarySubtle
    readonly property alias secondarySubtle: themeStore.secondarySubtle
    readonly property alias tertiarySubtle: themeStore.tertiarySubtle
    readonly property alias primaryGlow: themeStore.primaryGlow
    readonly property alias luminousHalo: themeStore.luminousHalo
    readonly property alias glassSurfaceTop: themeStore.glassSurfaceTop
    readonly property alias glassSurfaceBottom: themeStore.glassSurfaceBottom
    readonly property alias glassPopoverTop: themeStore.glassPopoverTop
    readonly property alias glassPopoverBottom: themeStore.glassPopoverBottom
    readonly property alias glassBarBg: themeStore.glassBarBg
    readonly property alias glassPillBg: themeStore.glassPillBg
    readonly property alias specularHighlight: themeStore.specularHighlight
    readonly property alias dangerColor: themeStore.dangerColor
    readonly property alias warningColor: themeStore.warningColor
    property alias wallpapersByMonitor: themeStore.wallpapersByMonitor
    readonly property alias wallpapers: themeStore.wallpapers
    property alias pausedByMonitor: themeStore.pausedByMonitor
    property alias availableWallpapers: themeStore.availableWallpapers
    property alias availableThemes: themeStore.availableThemes
    property alias cursorSize: themeStore.cursorSize
    property alias cursorThemeSourceKind: themeStore.cursorThemeSourceKind
    property alias cursorCustomThemeName: themeStore.cursorCustomThemeName
    property alias resolvedCursorTheme: themeStore.resolvedCursorTheme
    property alias availableCursorThemes: themeStore.availableCursorThemes
    property alias wallpaperTransitionShader: themeStore.wallpaperTransitionShader
    property alias wallpaperTransitionMode: themeStore.wallpaperTransitionMode
    property alias panelTransitionPreset: themeStore.panelTransitionPreset
    property alias surfaceGrainPreset: themeStore.surfaceGrainPreset
    property alias surfaceGrainOpacity: themeStore.surfaceGrainOpacity
    property alias surfaceGrainOverride: themeStore.surfaceGrainOverride
    property alias surfaceGrainOpacityOverrideMilli: themeStore.surfaceGrainOpacityOverrideMilli
    readonly property string resolvedPanelTransition: themeStore.resolvedPanelTransition
    readonly property string resolvedSurfaceGrain: themeStore.resolvedSurfaceGrain
    readonly property real resolvedSurfaceGrainOpacity: themeStore.resolvedSurfaceGrainOpacity
    readonly property alias transitionPreviewNonce: themeStore.transitionPreviewNonce
    property alias barMaterialMode: themeStore.barMaterialMode
    property alias resolvedBarMaterial: themeStore.resolvedBarMaterial
    property alias barMaterialIntensity: themeStore.barMaterialIntensity
    property alias barSurfaceMode: themeStore.barSurfaceMode
    property alias glassModeOverride: themeStore.glassModeOverride
    property alias effectiveGlassMode: themeStore.effectiveGlassMode
    property alias studioMotion: themeStore.studioMotion
    property alias studioExtractedMode: themeStore.studioExtractedMode
    property alias studioCandidates: themeStore.studioCandidates
    property alias studioApcaStatus: themeStore.studioApcaStatus
    property alias studioQuotaReport: themeStore.studioQuotaReport
    property alias studioLivePreviewState: themeStore.studioLivePreviewState
    property alias studioLastActionReport: themeStore.studioLastActionReport
    property alias customBarSurface: themeStore.customBarSurface
    property alias resolvedBarSurface: themeStore.resolvedBarSurface
    property alias resolvedCustomBarShaderPath: themeStore.resolvedCustomBarShaderPath
    property alias availableCustomBarShaders: themeStore.availableCustomBarShaders
    property alias resolvedPetAsset: themeStore.resolvedPetAsset
    property alias resolvedFetchAsset: themeStore.resolvedFetchAsset
    readonly property alias activeWallpaperThumb: themeStore.activeWallpaperThumb

    property alias desktopWidgetsState: widgetsStore.desktopWidgetsState
    property alias desktopWidgetsEnabled: widgetsStore.desktopWidgetsEnabled
    property alias widgetsAutoSuspendGaming: widgetsStore.widgetsAutoSuspendGaming
    readonly property alias desktopWidgetsActive: widgetsStore.desktopWidgetsActive
    property alias clockWidgetEnabled: widgetsStore.clockWidgetEnabled
    property alias clockWidgetAnchor: widgetsStore.clockWidgetAnchor
    property alias clockWidgetScale: widgetsStore.clockWidgetScale
    property alias clockWidgetFormat: widgetsStore.clockWidgetFormat
    property alias clockWidgetSilhouette: widgetsStore.clockWidgetSilhouette
    property alias resolvedClockSilhouette: widgetsStore.resolvedClockSilhouette
    property alias widgetStyleSourceKind: widgetsStore.widgetStyleSourceKind
    property alias resolvedWidgetStyle: widgetsStore.resolvedWidgetStyle
    property alias resolvedGaugeStyle: widgetsStore.resolvedGaugeStyle
    property alias resolvedGlowLevel: widgetsStore.resolvedGlowLevel
    property alias clockQuoteSourceKind: widgetsStore.clockQuoteSourceKind
    property alias clockQuoteCustom: widgetsStore.clockQuoteCustom
    property alias clockWidgetQuote: widgetsStore.clockWidgetQuote
    property alias hwWidgetEnabled: widgetsStore.hwWidgetEnabled
    property alias hwWidgetAnchor: widgetsStore.hwWidgetAnchor
    property alias hwWidgetScale: widgetsStore.hwWidgetScale
    property alias mediaWidgetEnabled: widgetsStore.mediaWidgetEnabled
    property alias networkWidgetEnabled: widgetsStore.networkWidgetEnabled
    property alias weatherWidgetEnabled: widgetsStore.weatherWidgetEnabled
    property alias weatherLocation: widgetsStore.weatherLocation
    property alias notesWidgetEnabled: widgetsStore.notesWidgetEnabled
    property alias calendarWidgetEnabled: widgetsStore.calendarWidgetEnabled
    property alias focusTimerWidgetEnabled: widgetsStore.focusTimerWidgetEnabled
    property alias devHudWidgetEnabled: widgetsStore.devHudWidgetEnabled
    property alias devHudSnapshot: widgetsStore.devHudSnapshot
    property alias activeWidgetPreset: widgetsStore.activeWidgetPreset
    property alias widgetPlacements: widgetsStore.widgetPlacements
    property alias visualizerWidgetEnabled: widgetsStore.visualizerWidgetEnabled
    property alias visualizerStyle: widgetsStore.visualizerStyle
    property alias resolvedVisualizerStyle: widgetsStore.resolvedVisualizerStyle
    property alias audioSpectrumBands: widgetsStore.audioSpectrumBands
    property alias audioSpectrumActive: widgetsStore.audioSpectrumActive
    property alias audioEnergy: widgetsStore.audioEnergy
    property alias audioReactiveActive: systemStore.audioReactiveActive
    property alias petWidgetEnabled: widgetsStore.petWidgetEnabled
    property alias petAssetSourceKind: widgetsStore.petAssetSourceKind
    property alias petCustomPath: widgetsStore.petCustomPath
    property alias petMotionMode: widgetsStore.petMotionMode
    property alias petSpeed: widgetsStore.petSpeed
    property alias petScale: widgetsStore.petScale
    property alias petAnchor: widgetsStore.petAnchor
    property alias petReactionsEnabled: widgetsStore.petReactionsEnabled
    property alias petReaction: widgetsStore.petReaction
    property alias petReactionPersistent: widgetsStore.petReactionPersistent
    property alias petXpEnabled: widgetsStore.petXpEnabled
    property alias petXpLevel: widgetsStore.petXpLevel
    property alias petXpTotal: widgetsStore.petXpTotal
    property alias petXpIntoLevel: widgetsStore.petXpIntoLevel
    property alias petXpForNextLevel: widgetsStore.petXpForNextLevel
    property alias quickNotes: widgetsStore.quickNotes
    property alias notesMarkdownPath: widgetsStore.notesMarkdownPath
    property alias notesMarkdownTasks: widgetsStore.notesMarkdownTasks
    property alias notesMarkdownRaw: widgetsStore.notesMarkdownRaw
    property alias notesMarkdownSynced: widgetsStore.notesMarkdownSynced
    property alias notesMarkdownError: widgetsStore.notesMarkdownError
    property alias quickNotesExternalPath: widgetsStore.notesMarkdownPath
    property alias quickNotesTasks: widgetsStore.notesMarkdownTasks
    property alias quickNotesSynced: widgetsStore.notesMarkdownSynced
    property alias quickNotesError: widgetsStore.notesMarkdownError
    property alias calendarEvents: widgetsStore.calendarEvents
    property alias icsCalendarEvents: widgetsStore.icsCalendarEvents
    property alias focusDurationMinutes: widgetsStore.focusDurationMinutes
    property alias focusBreakMinutes: widgetsStore.focusBreakMinutes
    property alias focusSessionLabel: widgetsStore.focusSessionLabel
    property alias focusCompletedCount: widgetsStore.focusCompletedCount
    property alias focusTimerConfigRevision: widgetsStore.focusTimerConfigRevision
    property alias focusZenSound: widgetsStore.focusZenSound
    property alias focusZenVolume: widgetsStore.focusZenVolume
    property alias focusZenActive: widgetsStore.focusZenActive
    property alias weatherData: widgetsStore.weatherData
    property alias weatherStatus: widgetsStore.weatherStatus
    property alias weatherErrorReason: widgetsStore.weatherErrorReason
    property alias externalWidgets: widgetsStore.externalWidgets

    property alias ecoMode: systemStore.ecoMode
    property alias serialPorts: systemStore.serialPorts
    property alias failedAuthAttempts: systemStore.failedAuthAttempts
    property alias lastFailedAuthUnix: systemStore.lastFailedAuthUnix
    property alias monitorList: systemStore.monitorList
    property alias monitorVrrMode: systemStore.monitorVrrMode
    property alias monitorConfirmPending: systemStore.monitorConfirmPending
    property alias monitorConfirmName: systemStore.monitorConfirmName
    property alias monitorConfirmRemainingSecs: systemStore.monitorConfirmRemainingSecs
    property alias notificationHistory: systemStore.notificationHistory
    property alias unreadNotifications: systemStore.unreadNotifications
    property alias activeToasts: systemStore.activeToasts
    property alias favoriteApps: systemStore.favoriteApps
    property alias pinnedDockApps: systemStore.pinnedDockApps
    property alias dockMode: systemStore.dockMode
    property alias motionPreference: systemStore.motionPreference
    property alias effectiveMotionMs: systemStore.effectiveMotionMs
    property alias soundEffectsEnabled: systemStore.soundEffectsEnabled
    property alias gameModeActive: systemStore.gameModeActive
    property alias appIntegrations: systemStore.appIntegrations
    property alias barStyle: systemStore.barStyle
    property alias barPosition: systemStore.barPosition
    property alias topProcesses: systemStore.topProcesses
    property alias topCpuProcesses: systemStore.topCpuProcesses
    property alias topMemProcesses: systemStore.topMemProcesses
    property alias lastProcessSignalStatus: systemStore.lastProcessSignalStatus
    property alias networkDetails: systemStore.networkDetails
    property alias keyboardLayout: systemStore.keyboardLayout
    property alias nightLightEnabled: systemStore.nightLightEnabled
    property alias nightLightKelvin: systemStore.nightLightKelvin
    property alias performanceProfile: systemStore.performanceProfile
    property alias pointerAccel: systemStore.pointerAccel
    property alias doNotDisturb: systemStore.doNotDisturb
    property alias caffeineActive: systemStore.caffeineActive
    property alias uiLanguage: systemStore.uiLanguage
    readonly property bool isRtl: systemStore.isRtl
    readonly property int textDirection: systemStore.textDirection
    property alias activeWorkspace: systemStore.activeWorkspace
    property alias occupiedWorkspaces: systemStore.occupiedWorkspaces
    property alias specialWorkspaceActive: systemStore.specialWorkspaceActive
    property alias specialWorkspaceName: systemStore.specialWorkspaceName
    property alias specialWorkspaceWindowCount: systemStore.specialWorkspaceWindowCount
    property alias niriStrip: systemStore.niriStrip
    property alias swayState: systemStore.swayState
    property alias swayScratchpadEntries: systemStore.swayScratchpadEntries
    property alias labwcTaskbar: systemStore.labwcTaskbar
    property alias tagBitmaskState: systemStore.tagBitmaskState
    property alias activeWindowClass: systemStore.activeWindowClass
    property alias lastErrorMessage: systemStore.lastErrorMessage
    property alias cpuPercent: systemStore.cpuPercent
    property alias ramUsedMib: systemStore.ramUsedMib
    property alias ramTotalMib: systemStore.ramTotalMib
    property alias ramPercent: systemStore.ramPercent
    property alias cpuTempC: systemStore.cpuTempC
    property alias gpuTempC: systemStore.gpuTempC
    property alias gpuState: systemStore.gpuState
    property alias diskPercent: systemStore.diskPercent
    property alias netRxKibS: systemStore.netRxKibS
    property alias netTxKibS: systemStore.netTxKibS
    property alias netState: systemStore.netState
    property alias netRxHistory: systemStore.netRxHistory
    property alias netTxHistory: systemStore.netTxHistory
    property alias activeBuild: systemStore.activeBuild
    property alias btAvailable: systemStore.btAvailable
    property alias btPowered: systemStore.btPowered
    property alias btScanning: systemStore.btScanning
    property alias btAdapterName: systemStore.btAdapterName
    property alias btDevices: systemStore.btDevices
    property alias btPeripherals: systemStore.btPeripherals
    property alias ddcAvailable: systemStore.ddcAvailable
    property alias ddcDisplays: systemStore.ddcDisplays
    property alias ddcError: systemStore.ddcError
    property alias powerControlState: systemStore.powerControlState
    property alias powerControlError: systemStore.powerControlError
    property alias userProfile: systemStore.userProfile
    property alias userProfileRevision: systemStore.userProfileRevision
    property alias accountSecurity: systemStore.accountSecurity
    property alias accountLoading: systemStore.accountLoading
    property alias accountAvatarBusy: systemStore.accountAvatarBusy
    property alias accountAvatarError: systemStore.accountAvatarError
    property alias passwordReauthToken: systemStore.passwordReauthToken
    property alias passwordVerifyBusy: systemStore.passwordVerifyBusy
    property alias passwordVerifyError: systemStore.passwordVerifyError
    property alias passwordBackoffSecs: systemStore.passwordBackoffSecs
    property alias passwordChangeBusy: systemStore.passwordChangeBusy
    property alias passwordChangeStatusKind: systemStore.passwordChangeStatusKind
    property alias passwordChangeStatusReason: systemStore.passwordChangeStatusReason
    property alias passwordStatusRevision: systemStore.passwordStatusRevision
    property alias terminalFetchHookStatus: systemStore.terminalFetchHookStatus
    property alias terminalFetchHookBusy: systemStore.terminalFetchHookBusy
    property alias terminalFetchHookError: systemStore.terminalFetchHookError
    property alias btError: systemStore.btError
    property alias btLoading: systemStore.btLoading
    property alias btBusyMac: systemStore.btBusyMac
    property alias btDeviceErrorMac: systemStore.btDeviceErrorMac
    property alias btDeviceErrorMessage: systemStore.btDeviceErrorMessage
    property alias btConnectedCount: systemStore.btConnectedCount
    property alias netAvailable: systemStore.netAvailable
    property alias wifiEnabled: systemStore.wifiEnabled
    property alias wifiActiveSsid: systemStore.wifiActiveSsid
    property alias netActiveIface: systemStore.netActiveIface
    property alias ethernetConnected: systemStore.ethernetConnected
    property alias netIpv4: systemStore.netIpv4
    property alias wifiNetworks: systemStore.wifiNetworks
    property alias vpnProfiles: systemStore.vpnProfiles
    property alias tailscaleState: systemStore.tailscaleState
    property alias vpnBusyId: systemStore.vpnBusyId
    property alias localDevPorts: systemStore.localDevPorts
    property alias devPowerSnapshot: systemStore.devPowerSnapshot
    property alias devPowerVpnConnections: systemStore.devPowerVpnConnections
    property alias devPowerActivePorts: systemStore.devPowerActivePorts
    property alias devPowerVpnBusy: systemStore.devPowerVpnBusy
    property alias wifiQrSsid: systemStore.wifiQrSsid
    property alias wifiQrSvgUri: systemStore.wifiQrSvgUri
    property alias wifiQrError: systemStore.wifiQrError
    property alias wifiQrLoading: systemStore.wifiQrLoading
    property alias netError: systemStore.netError
    property alias audioAvailable: systemStore.audioAvailable
    property alias audioSinks: systemStore.audioSinks
    property alias audioSources: systemStore.audioSources
    property alias audioStreams: systemStore.audioStreams
    property alias rnnoiseState: systemStore.rnnoiseState
    property alias audioError: systemStore.audioError
    property alias audioMasterVolume: systemStore.audioMasterVolume
    property alias audioMasterMuted: systemStore.audioMasterMuted
    property alias audioMasterSinkName: systemStore.audioMasterSinkName
    property alias audioMasterHydrated: systemStore.audioMasterHydrated
    property alias notificationRules: systemStore.notificationRules
    property alias notificationSnoozeUntilUnix: systemStore.notificationSnoozeUntilUnix
    property alias regionalTimeFormat: systemStore.regionalTimeFormat
    property alias regionalTempUnit: systemStore.regionalTempUnit
    property alias regionalWeekStart: systemStore.regionalWeekStart
    property alias effectiveTimeFormat: systemStore.effectiveTimeFormat
    property alias effectiveTempUnit: systemStore.effectiveTempUnit
    property alias effectiveWeekStart: systemStore.effectiveWeekStart
    property alias wifiLoading: systemStore.wifiLoading
    property alias wifiScanning: systemStore.wifiScanning
    property alias wifiPowerBusy: systemStore.wifiPowerBusy
    property alias powerActionError: systemStore.powerActionError
    property alias wifiConnectingSsid: systemStore.wifiConnectingSsid
    property alias wifiAuthErrorSsid: systemStore.wifiAuthErrorSsid
    property alias wifiAuthErrorMessage: systemStore.wifiAuthErrorMessage
    property alias wifiActionRevision: systemStore.wifiActionRevision
    property alias wifiLastActionOk: systemStore.wifiLastActionOk
    property alias wifiActiveSignal: systemStore.wifiActiveSignal

    property alias settingsHubVisible: overlayStore.settingsHubVisible
    property alias requestedHubSection: overlayStore.requestedHubSection
    property alias launcherVisible: overlayStore.launcherVisible
    property alias launcherStyle: overlayStore.launcherStyle
    property alias launcherPreviewStyle: overlayStore.launcherPreviewStyle
    readonly property alias effectiveLauncherStyle: overlayStore.effectiveLauncherStyle
    property alias launcherModularConfig: overlayStore.launcherModularConfig
    property alias launcherUsageRanking: overlayStore.launcherUsageRanking
    property alias launcherShortcutLabel: overlayStore.launcherShortcutLabel
    property alias filesVisible: overlayStore.filesVisible
    property alias filesWindows: overlayStore.filesWindows
    property alias filesSnapshot: overlayStore.filesSnapshot
    signal filesWindowSnapshotReady(int windowId, var snapshot, bool appendPage)
    property alias filesTrashEntries: overlayStore.filesTrashEntries
    property alias filesQuickLook: overlayStore.filesQuickLook
    property alias filesActionError: overlayStore.filesActionError
    property alias filesActionRevision: overlayStore.filesActionRevision
    property alias filesClipboardMode: overlayStore.filesClipboardMode
    property alias filesClipboardPaths: overlayStore.filesClipboardPaths
    property alias filesOpenWithPath: overlayStore.filesOpenWithPath
    property alias filesOpenWithMime: overlayStore.filesOpenWithMime
    property alias filesOpenWithApps: overlayStore.filesOpenWithApps
    property alias filesActionReport: overlayStore.filesActionReport
    property alias filesBatchReport: overlayStore.filesBatchReport
    property alias filesUserDirs: overlayStore.filesUserDirs
    property alias filesJobs: overlayStore.filesJobs
    property alias filesCanUndo: overlayStore.filesCanUndo
    property alias filesCanRedo: overlayStore.filesCanRedo
    property alias filesUndoLabel: overlayStore.filesUndoLabel
    property alias filesRedoLabel: overlayStore.filesRedoLabel
    property alias filesArchiveCaps: overlayStore.filesArchiveCaps
    property alias filesProperties: overlayStore.filesProperties
    property alias filesMounts: overlayStore.filesMounts
    property alias filesUdisksAvailable: overlayStore.filesUdisksAvailable
    property alias filesSearchResults: overlayStore.filesSearchResults
    property alias filesSearchBusy: overlayStore.filesSearchBusy
    property alias filesBatchRenamePreview: overlayStore.filesBatchRenamePreview
    property alias filesTransferSimulation: overlayStore.filesTransferSimulation
    property alias filesGitStatus: overlayStore.filesGitStatus
    property alias filesHashResult: overlayStore.filesHashResult
    property alias filesDuplicates: overlayStore.filesDuplicates
    property alias filesDuplicatesBusy: overlayStore.filesDuplicatesBusy
    property alias filesTerminalHistory: overlayStore.filesTerminalHistory
    property alias commandPaletteVisible: overlayStore.commandPaletteVisible
    property alias clipboardVisible: overlayStore.clipboardVisible
    property alias clipboardPins: overlayStore.clipboardPins
    property alias clipboardOcrBusyId: overlayStore.clipboardOcrBusyId
    property alias clipboardOcrMessage: overlayStore.clipboardOcrMessage
    property alias clipboardOcrError: overlayStore.clipboardOcrError
    property alias clipboardOcrRevision: overlayStore.clipboardOcrRevision
    property alias clipboardSecretExpirySecs: overlayStore.clipboardSecretExpirySecs
    property alias clipboardSecretExpiryRevision: overlayStore.clipboardSecretExpiryRevision
    property alias wallpaperPickerVisible: overlayStore.wallpaperPickerVisible
    property alias sessionOverlayVisible: overlayStore.sessionOverlayVisible
    property alias screenshotBarOpen: overlayStore.screenshotBarOpen
    property alias screenshotCapturePending: overlayStore.screenshotCapturePending
    property alias screenshotBarMode: overlayStore.screenshotBarMode
    property alias screenshotSessionActive: overlayStore.screenshotSessionActive
    property alias screenshotSessionId: overlayStore.screenshotSessionId
    property alias screenshotImagePath: overlayStore.screenshotImagePath
    property alias screenshotImageWidth: overlayStore.screenshotImageWidth
    property alias screenshotImageHeight: overlayStore.screenshotImageHeight
    property alias screenshotMode: overlayStore.screenshotMode
    property alias screenshotInitialCrop: overlayStore.screenshotInitialCrop
    property alias screenshotOcrAvailable: overlayStore.screenshotOcrAvailable
    property alias screenshotExternalEditor: overlayStore.screenshotExternalEditor
    property alias screenshotDelaySecs: overlayStore.screenshotDelaySecs
    property alias screenshotCountdownRemaining: overlayStore.screenshotCountdownRemaining
    property alias screenshotCountdownMode: overlayStore.screenshotCountdownMode
    property alias pinnedScreenshots: overlayStore.pinnedScreenshots
    property alias widgetGalleryVisible: overlayStore.widgetGalleryVisible
    property alias widgetEditModeActive: overlayStore.widgetEditModeActive
    property alias welcomeOverlayVisible: overlayStore.welcomeOverlayVisible
    property alias onboardingCompleted: overlayStore.onboardingCompleted
    property alias welcomeVersion: overlayStore.welcomeVersion
    property alias welcomeLaunchMode: overlayStore.welcomeLaunchMode
    property alias welcomeProfilePreset: overlayStore.welcomeProfilePreset
    property alias preferredFileManager: overlayStore.preferredFileManager
    property alias preferredTerminal: overlayStore.preferredTerminal
    property alias devHudRepoPath: overlayStore.devHudRepoPath
    property alias welcomeCapabilities: overlayStore.welcomeCapabilities
    property alias welcomeCapabilitiesLoading: overlayStore.welcomeCapabilitiesLoading
    property alias preferredFileManagerNotice: overlayStore.preferredFileManagerNotice
    property alias gamingProfiles: overlayStore.gamingProfiles
    property alias gameSession: overlayStore.gameSession
    property alias monitorProfiles: overlayStore.monitorProfiles
    property alias presentationMode: overlayStore.presentationMode
    property alias monitorTopologyKey: overlayStore.monitorTopologyKey
    property alias connectedMonitorFingerprints: overlayStore.connectedMonitorFingerprints
    property alias monitorMirrorSupported: overlayStore.monitorMirrorSupported
    property alias activeMonitorProfileKey: overlayStore.activeMonitorProfileKey
    property alias streamerMode: overlayStore.streamerMode
    property alias streamerPrivacy: overlayStore.streamerPrivacy
    property alias recorderActive: overlayStore.recorderActive
    property alias recorderOutput: overlayStore.recorderOutput
    property alias storeVisible: overlayStore.storeVisible
    property alias storeCatalog: overlayStore.storeCatalog
    property alias storeBusy: overlayStore.storeBusy
    property alias storeMessage: overlayStore.storeMessage
    property alias storeMessageIsError: overlayStore.storeMessageIsError
    property alias storeTotalMatching: overlayStore.storeTotalMatching
    property alias storeTotalCatalog: overlayStore.storeTotalCatalog
    property alias storeInstalledCount: overlayStore.storeInstalledCount
    property alias storePage: overlayStore.storePage
    property alias activeWidgetPopoverKind: overlayStore.activeWidgetPopoverKind
    property alias activeWidgetPopoverData: overlayStore.activeWidgetPopoverData
    property alias osdVisible: overlayStore.osdVisible
    property alias osdKind: overlayStore.osdKind
    property alias osdValue: overlayStore.osdValue
    property alias osdMuted: overlayStore.osdMuted
    property alias osdRevision: overlayStore.osdRevision

    function sendCommand(commandObj) { ipcTransport.sendCommand(commandObj) }
    function requestFullSnapshot() { ipcTransport.requestFullSnapshot() }

    function accentAt(index) { return themeStore.accentAt(index) }
    function accentTextAt(index) { return themeStore.accentTextAt(index) }
    function spectrumStopColor(fraction, alphaScale) { return themeStore.spectrumStopColor(fraction, alphaScale) }
    function isMonitorPaused(monitorName) { return themeStore.isMonitorPaused(monitorName) }
    function wallpaperForMonitor(monitorName) { return themeStore.wallpaperForMonitor(monitorName) }
    function toFileUrl(rawPath) { return themeStore.toFileUrl(rawPath) }
    function resolveWallpaperUrl(entry) { return themeStore.resolveWallpaperUrl(entry) }
    function setWallpaperTransitionMode(mode) { themeStore.setWallpaperTransitionMode(mode) }
    function requestPreviewWallpaperTransition() { themeStore.requestPreviewWallpaperTransition() }
    function requestSetSurfaceGrain(presetOrAuto, opacityMilliOrNull) { themeStore.requestSetSurfaceGrain(presetOrAuto, opacityMilliOrNull) }
    function requestSetBarMaterialMode(mode) { themeStore.requestSetBarMaterialMode(mode) }
    function requestSetBarSurfaceConfig(mode, customSpec) { themeStore.requestSetBarSurfaceConfig(mode, customSpec) }
    function requestApplyTheme(themeId) { themeStore.requestApplyTheme(themeId) }
    function requestNextWallpaper(monitorName) { themeStore.requestNextWallpaper(monitorName) }
    function requestSetWallpaper(monitorName, relativePath) { themeStore.requestSetWallpaper(monitorName, relativePath) }
    function requestSetCursorSize(px) { themeStore.requestSetCursorSize(px) }
    function requestSetCursorThemeDefault() { themeStore.requestSetCursorThemeDefault() }
    function requestSetCursorCustomTheme(themeName) { themeStore.requestSetCursorCustomTheme(themeName) }
    function requestGetStudioMotion() { themeStore.requestGetStudioMotion() }
    function requestApplyStudioMotion(motionPayload) { themeStore.requestApplyStudioMotion(motionPayload) }
    function requestStudioExtractFromWallpaper(imagePath, modeStr) { themeStore.requestStudioExtractFromWallpaper(imagePath, modeStr) }
    function requestStudioAutoFixApca(fgHex, surfaceHex, modeStr) { themeStore.requestStudioAutoFixApca(fgHex, surfaceHex, modeStr) }
    function requestStudioAuditQuota(draftPayload) { themeStore.requestStudioAuditQuota(draftPayload) }
    function requestStudioLivePreviewStart(draftPayload, durationSecs) { themeStore.requestStudioLivePreviewStart(draftPayload, durationSecs) }
    function requestStudioLivePreviewKeep() { themeStore.requestStudioLivePreviewKeep() }
    function requestStudioLivePreviewRevert(keepPreview) { themeStore.requestStudioLivePreviewRevert(keepPreview) }
    function requestStudioSaveLocal(draftPayload) { themeStore.requestStudioSaveLocal(draftPayload) }
    function requestStudioExportPackage(draftPayload, outDir) { themeStore.requestStudioExportPackage(draftPayload, outDir) }

    function placementFor(kind) { return widgetsStore.placementFor(kind) }
    function isWidgetVisible(kind) { return widgetsStore.isWidgetVisible(kind) }
    function requestAddQuickNote(text) { widgetsStore.requestAddQuickNote(text) }
    function requestToggleQuickNote(noteId) { widgetsStore.requestToggleQuickNote(noteId) }
    function requestRemoveQuickNote(noteId) { widgetsStore.requestRemoveQuickNote(noteId) }
    function requestSaveQuickNote(noteId, title, body, kind, dateStr, pinned) { widgetsStore.requestSaveQuickNote(noteId, title, body, kind, dateStr, pinned) }
    function requestTogglePinQuickNote(noteId) { widgetsStore.requestTogglePinQuickNote(noteId) }
    function requestToggleQuickNoteTask(lineIndex) { widgetsStore.requestToggleQuickNoteTask(lineIndex) }
    function requestAddQuickNoteTask(text) { widgetsStore.requestAddQuickNoteTask(text) }
    function requestSetQuickNotesFilePath(pathStr) { widgetsStore.requestSetQuickNotesFilePath(pathStr) }
    function requestSaveQuickNotesMarkdownRaw(content) { widgetsStore.requestSaveQuickNotesMarkdownRaw(content) }
    function toggleQuickNoteTask(lineIndex) { widgetsStore.requestToggleQuickNoteTask(lineIndex) }
    function addQuickNoteTask(text) { widgetsStore.requestAddQuickNoteTask(text) }
    function setQuickNotesFilePath(pathStr) { widgetsStore.requestSetQuickNotesFilePath(pathStr) }
    function requestSaveCalendarEvent(eventId, dateStr, timeStr, title, accentTag) { widgetsStore.requestSaveCalendarEvent(eventId, dateStr, timeStr, title, accentTag) }
    function requestToggleCalendarEvent(eventId) { widgetsStore.requestToggleCalendarEvent(eventId) }
    function requestRemoveCalendarEvent(eventId) { widgetsStore.requestRemoveCalendarEvent(eventId) }
    function requestRefreshLocalCalendars() { widgetsStore.requestRefreshLocalCalendars() }
    function requestSetWeatherLocation(city) { widgetsStore.requestSetWeatherLocation(city) }
    function requestRefreshWeather() { widgetsStore.requestRefreshWeather() }
    function requestUpdateDesktopWidgets(overrides) { widgetsStore.requestUpdateDesktopWidgets(overrides) }
    function requestUseThemeDefaultPet() { widgetsStore.requestUseThemeDefaultPet() }
    function requestSetDesktopPetAsset(rawPath) { widgetsStore.requestSetDesktopPetAsset(rawPath) }
    function requestTriggerPetReaction(reaction) { widgetsStore.requestTriggerPetReaction(reaction) }
    function requestGetPetXpStatus() { widgetsStore.requestGetPetXpStatus() }
    function requestSetPetXpEnabled(enabled) { widgetsStore.requestSetPetXpEnabled(enabled) }
    function requestRecordFocusSessionCompleted(sessionId, completedMinutes, kind) { widgetsStore.requestRecordFocusSessionCompleted(sessionId, completedMinutes, kind) }
    function requestSetAudioPlaybackState(isPlaying) { widgetsStore.requestSetAudioPlaybackState(isPlaying) }
    function requestSetWidgetPlacement(kind, xPermille, yPermille, scalePercent, visibility) { widgetsStore.requestSetWidgetPlacement(kind, xPermille, yPermille, scalePercent, visibility) }
    function requestAddDesktopWidget(kind) { widgetsStore.requestAddDesktopWidget(kind) }
    function requestRemoveDesktopWidget(kind) { widgetsStore.requestRemoveDesktopWidget(kind) }
    function requestApplyWidgetLayoutPreset(preset) { widgetsStore.requestApplyWidgetLayoutPreset(preset) }
    function requestGetDevHudSnapshot() { widgetsStore.requestGetDevHudSnapshot() }
    function requestSetDevHudWatch(active) { widgetsStore.requestSetDevHudWatch(active) }

    function isWorkspaceOccupied(wsId) { return systemStore.isWorkspaceOccupied(wsId) }
    function isFavoriteApp(appId) { return systemStore.isFavoriteApp(appId) }
    function isPinnedDockApp(appId) { return systemStore.isPinnedDockApp(appId) }
    function pushActiveToast(notificationItem) { systemStore.pushActiveToast(notificationItem) }
    function dismissActiveToast(id) { systemStore.dismissActiveToast(id) }
    function requestSetEcoMode(enabled) { systemStore.requestSetEcoMode(enabled) }
    function requestDismissFailedAuthTelemetry() { systemStore.requestDismissFailedAuthTelemetry() }
    function requestSetKeyboardLayout(layout) { systemStore.requestSetKeyboardLayout(layout) }
    function requestSetNightLight(enabled, kelvin) { systemStore.requestSetNightLight(enabled, kelvin) }
    function requestSetPerformanceProfile(profile) { systemStore.requestSetPerformanceProfile(profile) }
    function requestSetPointerAccel(profile) { systemStore.requestSetPointerAccel(profile) }
    function requestSetNotificationMode(dndEnabled) { systemStore.requestSetNotificationMode(dndEnabled) }
    function requestSetCaffeineMode(active) { systemStore.requestSetCaffeineMode(active) }
    function requestSwitchWorkspace(workspaceId) { systemStore.requestSwitchWorkspace(workspaceId) }
    function requestToggleSpecialWorkspace(name) { systemStore.requestToggleSpecialWorkspace(name) }
    function dispatchNiriAction(actionKind, extra) { systemStore.dispatchNiriAction(actionKind, extra) }
    function dispatchSwayAction(actionKind, extra) { systemStore.dispatchSwayAction(actionKind, extra) }
    function dispatchLabwcAction(actionKind, extra) { systemStore.dispatchLabwcAction(actionKind, extra) }
    function dispatchMangoAction(actionKind, extra) { systemStore.dispatchMangoAction(actionKind, extra) }
    function dispatchRiverAction(actionKind, extra) { systemStore.dispatchRiverAction(actionKind, extra) }
    function requestSwayScratchpadList() { systemStore.requestSwayScratchpadList() }
    function focusSwayScratchpadCon(conId) { systemStore.focusSwayScratchpadCon(conId) }
    function requestMoveWindowToWorkspace(workspaceId) { systemStore.requestMoveWindowToWorkspace(workspaceId) }
    function requestSetUiLanguage(langCode) { systemStore.requestSetUiLanguage(langCode) }
    function requestSetBarStyle(style) { systemStore.requestSetBarStyle(style) }
    function requestSetBarPosition(position) { systemStore.requestSetBarPosition(position) }
    function requestSystemDetails() { systemStore.requestSystemDetails() }
    function requestRecordNotification(appName, summary, body, urgency) { systemStore.requestRecordNotification(appName, summary, body, urgency) }
    function requestDismissNotificationHistoryItem(id) { systemStore.requestDismissNotificationHistoryItem(id) }
    function requestClearNotificationHistory() { systemStore.requestClearNotificationHistory() }
    function requestMarkNotificationsRead() { systemStore.requestMarkNotificationsRead() }
    function requestToggleFavoriteApp(appId) { systemStore.requestToggleFavoriteApp(appId) }
    function requestSetPinnedDockApps(appsList) { systemStore.requestSetPinnedDockApps(appsList) }
    function requestTogglePinDockApp(appId) { systemStore.requestTogglePinDockApp(appId) }
    function requestSetDockMode(mode) { systemStore.requestSetDockMode(mode) }
    function requestSetMotionPreference(preference) { systemStore.requestSetMotionPreference(preference) }
    function requestSetSoundEffectsMode(enabled) { systemStore.requestSetSoundEffectsMode(enabled) }
    function requestPlaySound(eventName) { systemStore.requestPlaySound(eventName) }
    function requestSetZenFocusAmbient(sound, volumePercent) { widgetsStore.requestSetZenFocusAmbient(sound, volumePercent) }
    function applyMprisAlbumArtSeed(seedColor, isPlaying) { themeStore.applyMprisAlbumArtSeed(seedColor, isPlaying) }
    function requestSyncAppIntegrations() { systemStore.requestSyncAppIntegrations() }
    function requestRefreshAppIntegrations() { systemStore.requestRefreshAppIntegrations() }
    function requestRefreshMonitors() { systemStore.requestRefreshMonitors() }
    function requestApplyMonitorConfig(monitorName, width, height, refreshHz, scaleFactor, vrrMode) { systemStore.requestApplyMonitorConfig(monitorName, width, height, refreshHz, scaleFactor, vrrMode) }
    function requestConfirmMonitorConfig() { systemStore.requestConfirmMonitorConfig() }
    function requestRevertMonitorConfig() { systemStore.requestRevertMonitorConfig() }
    function requestBluetoothState() { systemStore.requestBluetoothState() }
    function requestToggleBluetoothPower(powered) { systemStore.requestToggleBluetoothPower(powered) }
    function requestBluetoothScan(enable) { systemStore.requestBluetoothScan(enable) }
    function requestBluetoothConnect(mac) { systemStore.requestBluetoothConnect(mac) }
    function requestBluetoothDisconnect(mac) { systemStore.requestBluetoothDisconnect(mac) }
    function requestBluetoothPair(mac) { systemStore.requestBluetoothPair(mac) }
    function requestBluetoothRemove(mac) { systemStore.requestBluetoothRemove(mac) }
    function requestNetworkState(rescan) { systemStore.requestNetworkState(rescan) }
    function requestCancelNetworkScan() { systemStore.requestCancelNetworkScan() }
    function requestToggleWifiPower(enabled) { systemStore.requestToggleWifiPower(enabled) }
    function clearPowerActionError() { systemStore.clearPowerActionError() }
    function requestWifiConnect(ssid, password) { systemStore.requestWifiConnect(ssid, password) }
    function requestWifiDisconnect(target) { systemStore.requestWifiDisconnect(target) }
    function clearWifiAuthError() { systemStore.clearWifiAuthError() }
    function requestWifiQr(ssid) { systemStore.requestWifiQr(ssid) }
    function clearWifiQr() { systemStore.clearWifiQr() }
    function requestToggleVpnProfile(id, enable) { systemStore.requestToggleVpnProfile(id, enable) }
    function requestSetTailscaleActive(enable) { systemStore.requestSetTailscaleActive(enable) }
    function requestToggleVpn(target) { systemStore.requestToggleVpn(target) }
    function requestGetLocalDevPorts(ports) { systemStore.requestGetLocalDevPorts(ports) }
    function requestDevPowerSnapshot() { systemStore.requestDevPowerSnapshot() }
    function requestToggleVpnWithBackend(backend, target, enable) { systemStore.requestToggleVpnWithBackend(backend, target, enable) }
    function requestPeripheralBatteries() { systemStore.requestPeripheralBatteries() }
    function requestAudioMixerState() { systemStore.requestAudioMixerState() }
    function requestAudioMixerWatch(active) { systemStore.requestAudioMixerWatch(active) }
    function requestTopProcesses(limit) { systemStore.requestTopProcesses(limit) }
    function requestSignalProcess(pid, forceKill) { systemStore.requestSignalProcess(pid, forceKill) }
    function requestSetAudioDeviceVolume(kind, id, percent) { systemStore.requestSetAudioDeviceVolume(kind, id, percent) }
    function requestSetAudioDeviceMute(kind, id, muted) { systemStore.requestSetAudioDeviceMute(kind, id, muted) }
    function requestSetDefaultAudioDevice(kind, name) { systemStore.requestSetDefaultAudioDevice(kind, name) }
    function requestSetStreamVolume(id, percent) { systemStore.requestSetStreamVolume(id, percent) }
    function requestSetStreamMute(id, muted) { systemStore.requestSetStreamMute(id, muted) }
    function requestMoveStreamToSink(streamId, sinkName) { systemStore.requestMoveStreamToSink(streamId, sinkName) }
    function requestSetRnnoiseEnabled(enabled) { systemStore.requestSetRnnoiseEnabled(enabled) }
    function requestSetDefaultAudioVolume(percent) { systemStore.requestSetDefaultAudioVolume(percent) }
    function requestStepDefaultAudioVolume(deltaPercent) { systemStore.requestStepDefaultAudioVolume(deltaPercent) }
    function requestToggleDefaultAudioMute() { systemStore.requestToggleDefaultAudioMute() }
    function requestGetNotificationRules() { systemStore.requestGetNotificationRules() }
    function requestUpsertNotificationRule(appFilter, keyword, action) { systemStore.requestUpsertNotificationRule(appFilter, keyword, action) }
    function requestRemoveNotificationRule(id) { systemStore.requestRemoveNotificationRule(id) }
    function requestSetNotificationRuleEnabled(id, enabled) { systemStore.requestSetNotificationRuleEnabled(id, enabled) }
    function requestDismissNotificationGroup(appName) { systemStore.requestDismissNotificationGroup(appName) }
    function requestSetNotificationSnooze(minutes) { systemStore.requestSetNotificationSnooze(minutes) }
    function requestSetRegionalFormat(timeFmt, tempUnit, weekStart) { systemStore.requestSetRegionalFormat(timeFmt, tempUnit, weekStart) }
    function formatTemp(tempC, includeLetter) { return systemStore.formatTemp(tempC, includeLetter) }
    function formatClockShort(dateObj) { return systemStore.formatClockShort(dateObj) }
    function requestOpenExternalManager(kind) { systemStore.requestOpenExternalManager(kind) }

    function triggerOsd(kind, percent) { overlayStore.triggerOsd(kind, percent) }
    function requestGetDdcDisplays() { systemStore.requestGetDdcDisplays() }
    function requestSetDdcBrightness(displayIndex, percent) { systemStore.requestSetDdcBrightness(displayIndex, percent) }
    function requestGetPowerControlState() { systemStore.requestGetPowerControlState() }
    function requestSetBatteryChargeThreshold(percent) { systemStore.requestSetBatteryChargeThreshold(percent) }
    function requestSetTdpProfile(profile) { systemStore.requestSetTdpProfile(profile) }
    function requestGetAccountProfileSecurity() { systemStore.requestGetAccountProfileSecurity() }
    function requestUpdateUserProfile(displayName, ringStyle, showOnLockscreen, syncDotFace) { systemStore.requestUpdateUserProfile(displayName, ringStyle, showOnLockscreen, syncDotFace) }
    function requestSetUserAvatar(sourcePath, cropX, cropY, cropZoom, pixelArtMode) { systemStore.requestSetUserAvatar(sourcePath, cropX, cropY, cropZoom, pixelArtMode) }
    function requestClearUserAvatar() { systemStore.requestClearUserAvatar() }
    function requestVerifyCurrentPassword(currentPassword) { systemStore.requestVerifyCurrentPassword(currentPassword) }
    function requestChangeUserPassword(reauthToken, currentPassword, newPassword, confirmPassword) { systemStore.requestChangeUserPassword(reauthToken, currentPassword, newPassword, confirmPassword) }
    function clearAccountPasswordState() { systemStore.clearAccountPasswordState() }
    function requestGetTerminalFetchHookStatus() { systemStore.requestGetTerminalFetchHookStatus() }
    function requestSetTerminalFetchHook(enabled, shell) { systemStore.requestSetTerminalFetchHook(enabled, shell) }
    function dismissOsd() { overlayStore.dismissOsd() }
    function openWidgetPopover(kind, data) { overlayStore.openWidgetPopover(kind, data) }
    function closeWidgetPopover() { overlayStore.closeWidgetPopover() }
    function requestLockSession() { overlayStore.requestLockSession() }
    function requestLogoutSession() {
        systemStore.clearPowerActionError()
        overlayStore.requestLogoutSession()
    }
    function requestSystemPowerAction(action) {
        systemStore.clearPowerActionError()
        overlayStore.requestSystemPowerAction(action)
    }
    function requestToggleSettingsHub() { overlayStore.requestToggleSettingsHub() }
    function requestOpenSettingsSection(sectionId) { overlayStore.requestOpenSettingsSection(sectionId) }
    function requestCloseSettingsHub() { overlayStore.requestCloseSettingsHub() }
    function toggleLauncher() { overlayStore.toggleLauncher() }
    function requestCloseLauncher() { overlayStore.requestCloseLauncher() }
    function getLauncherConfig() { overlayStore.getLauncherConfig() }
    function setLauncherStyle(style) { overlayStore.setLauncherStyle(style) }
    function setLauncherPreviewStyle(styleOrEmpty) { overlayStore.setLauncherPreviewStyle(styleOrEmpty) }
    function setLauncherModularConfig(config) { overlayStore.setLauncherModularConfig(config) }
    function resetLauncherModularConfig() { overlayStore.resetLauncherModularConfig() }
    function recordLauncherAppLaunch(desktopId) { overlayStore.recordLauncherAppLaunch(desktopId) }
    function toggleCommandPalette() { overlayStore.toggleCommandPalette() }
    function requestCloseCommandPalette() { overlayStore.requestCloseCommandPalette() }
    function toggleClipboard() { overlayStore.toggleClipboard() }
    function requestCloseClipboard() { overlayStore.requestCloseClipboard() }
    function requestGetClipboardPins() { overlayStore.requestGetClipboardPins() }
    function requestPinClipboardEntry(cliphistId) { overlayStore.requestPinClipboardEntry(cliphistId) }
    function requestUnpinClipboardItem(id) { overlayStore.requestUnpinClipboardItem(id) }
    function requestCopyClipboardPin(id) { overlayStore.requestCopyClipboardPin(id) }
    function requestRunClipboardImageOcr(cliphistId) { overlayStore.requestRunClipboardImageOcr(cliphistId) }
    function requestScheduleClipboardSecretExpiry(seconds) { overlayStore.requestScheduleClipboardSecretExpiry(seconds) }
    function toggleFiles() { overlayStore.toggleFiles() }
    function openFilesWindow(initialPath) { return overlayStore.openFilesWindow(initialPath) }
    function requestNewFilesWindow(initialPath) { overlayStore.requestNewFilesWindow(initialPath) }
    function closeFilesWindow(windowId) { overlayStore.closeFilesWindow(windowId) }
    function setWindowFilesWatches(windowId, pathsList) { overlayStore.setWindowFilesWatches(windowId, pathsList) }
    function requestCloseFiles() { overlayStore.requestCloseFiles() }
    function requestListFilesDir(pathStr, showHidden, sortBy, descending, filterQuery, offset, limit, windowId, dirsFirst) { overlayStore.requestListFilesDir(pathStr, showHidden, sortBy, descending, filterQuery, offset, limit, windowId, dirsFirst) }
    function requestFilesClipboardSet(pathsList, cut) { overlayStore.requestFilesClipboardSet(pathsList, cut) }
    function requestFilesClipboardPaste(destDir) { overlayStore.requestFilesClipboardPaste(destDir) }
    function requestFilesDuplicate(pathsList) { overlayStore.requestFilesDuplicate(pathsList) }
    function requestFilesDeletePermanent(pathsList) { overlayStore.requestFilesDeletePermanent(pathsList) }
    function requestFilesCopyPath(pathStr, asUri) { overlayStore.requestFilesCopyPath(pathStr, asUri) }
    function requestFilesCopyPaths(pathsList, mode, baseDir) { overlayStore.requestFilesCopyPaths(pathsList, mode, baseDir) }
    function requestFilesBatchOperate(operation, sourcesList, destDir, policy, applyToAll) { overlayStore.requestFilesBatchOperate(operation, sourcesList, destDir, policy, applyToAll) }
    function requestFilesOpenWithList(pathStr) { overlayStore.requestFilesOpenWithList(pathStr) }
    function requestFilesOpenWithApp(pathStr, desktopId) { overlayStore.requestFilesOpenWithApp(pathStr, desktopId) }
    function clearFilesOpenWith() { overlayStore.clearFilesOpenWith() }
    function requestFilesGetUserDirs() { overlayStore.requestFilesGetUserDirs() }
    function requestFilesEnqueueTransfer(sourcesList, destDir, cut) { overlayStore.requestFilesEnqueueTransfer(sourcesList, destDir, cut) }
    function requestFilesJobPause(id) { overlayStore.requestFilesJobPause(id) }
    function requestFilesJobResume(id) { overlayStore.requestFilesJobResume(id) }
    function requestFilesJobCancel(id) { overlayStore.requestFilesJobCancel(id) }
    function requestFilesJobResolveConflict(id, resolution, applyAll) { overlayStore.requestFilesJobResolveConflict(id, resolution, applyAll) }
    function requestFilesJobsDismiss(id) { overlayStore.requestFilesJobsDismiss(id) }
    function requestFilesUndo() { overlayStore.requestFilesUndo() }
    function requestFilesRedo() { overlayStore.requestFilesRedo() }
    function requestFilesArchiveCapabilities() { overlayStore.requestFilesArchiveCapabilities() }
    function requestFilesCreateArchive(sourcesList, destDir, archiveName, format) { overlayStore.requestFilesCreateArchive(sourcesList, destDir, archiveName, format) }
    function requestFilesExtractArchive(pathStr, destDir) { overlayStore.requestFilesExtractArchive(pathStr, destDir) }
    function requestFilesGetProperties(pathStr) { overlayStore.requestFilesGetProperties(pathStr) }
    function clearFilesProperties() { overlayStore.clearFilesProperties() }
    function requestFilesSetPermissions(pathStr, modeOctal, recursive) { overlayStore.requestFilesSetPermissions(pathStr, modeOctal, recursive) }
    function requestFilesListMounts() { overlayStore.requestFilesListMounts() }
    function requestFilesMountDevice(devOrUuid) { overlayStore.requestFilesMountDevice(devOrUuid) }
    function requestFilesUnmountDevice(target, eject) { overlayStore.requestFilesUnmountDevice(target, eject) }
    function requestSetFilesWatch(pathStr) { overlayStore.requestSetFilesWatch(pathStr) }
    function requestSetFilesWatches(pathsList) { overlayStore.requestSetFilesWatches(pathsList) }
    function requestFilesSearchStart(params) { return overlayStore.requestFilesSearchStart(params) }
    function requestFilesSearchCancel(requestId) { overlayStore.requestFilesSearchCancel(requestId) }
    function clearFilesSearchResults() { overlayStore.clearFilesSearchResults() }
    function requestFilesBatchRenamePreview(spec) { overlayStore.requestFilesBatchRenamePreview(spec) }
    function requestFilesBatchRenameApply(spec) { overlayStore.requestFilesBatchRenameApply(spec) }
    function clearFilesBatchRenamePreview() { overlayStore.clearFilesBatchRenamePreview() }
    function requestFilesOpenTerminal(dirStr) { overlayStore.requestFilesOpenTerminal(dirStr) }
    function requestFilesSimulateTransfer(pathsList, destDir, isMove) { overlayStore.requestFilesSimulateTransfer(pathsList, destDir, isMove) }
    function clearFilesTransferSimulation() { overlayStore.clearFilesTransferSimulation() }
    function requestFilesGetGitStatus(dirStr) { overlayStore.requestFilesGetGitStatus(dirStr) }
    function clearFilesGitStatus() { overlayStore.clearFilesGitStatus() }
    function requestFilesComputeHash(pathStr) { overlayStore.requestFilesComputeHash(pathStr) }
    function clearFilesHashResult() { overlayStore.clearFilesHashResult() }
    function requestFilesFindDuplicatesStart(rootDir, includeHidden, minBytes) { return overlayStore.requestFilesFindDuplicatesStart(rootDir, includeHidden, minBytes) }
    function requestFilesFindDuplicatesCancel(requestId) { overlayStore.requestFilesFindDuplicatesCancel(requestId) }
    function clearFilesDuplicates() { overlayStore.clearFilesDuplicates() }
    function requestFilesGetTerminalHistory() { overlayStore.requestFilesGetTerminalHistory() }
    function requestCreateFilesDir(parentPath, name) { overlayStore.requestCreateFilesDir(parentPath, name) }
    function requestFilesCreateFile(dirPath, name) { overlayStore.requestFilesCreateFile(dirPath, name) }
    function requestRenameFileEntry(pathStr, newName) { overlayStore.requestRenameFileEntry(pathStr, newName) }
    function requestTrashFileEntry(pathStr) { overlayStore.requestTrashFileEntry(pathStr) }
    function requestFilesTrashBatch(pathsList) { overlayStore.requestFilesTrashBatch(pathsList) }
    function requestListTrash() { overlayStore.requestListTrash() }
    function requestRestoreTrashEntry(trashId) { overlayStore.requestRestoreTrashEntry(trashId) }
    function requestDeleteTrashEntry(trashId) { overlayStore.requestDeleteTrashEntry(trashId) }
    function requestEmptyTrash() { overlayStore.requestEmptyTrash() }
    function requestOpenFileEntry(pathStr) { overlayStore.requestOpenFileEntry(pathStr) }
    function requestQuickLook(pathStr) { overlayStore.requestQuickLook(pathStr) }
    function clearFilesQuickLook() { overlayStore.clearFilesQuickLook() }
    function toggleWallpaperPicker() { overlayStore.toggleWallpaperPicker() }
    function requestCloseWallpaperPicker() { overlayStore.requestCloseWallpaperPicker() }
    function requestToggleSessionOverlay() { overlayStore.requestToggleSessionOverlay() }
    function requestCloseSessionOverlay() { overlayStore.requestCloseSessionOverlay() }
    function requestToggleWidgetGallery() { overlayStore.requestToggleWidgetGallery() }
    function requestCloseWidgetGallery() { overlayStore.requestCloseWidgetGallery() }
    function requestSetWidgetEditMode(active) { overlayStore.requestSetWidgetEditMode(active) }
    function requestOpenScreenshotBar(mode, delaySecs) { overlayStore.requestOpenScreenshotBar(mode, delaySecs) }
    function requestCloseScreenshotBar() { overlayStore.requestCloseScreenshotBar() }
    function setScreenshotBarMode(mode) { overlayStore.setScreenshotBarMode(mode) }
    function requestStartScreenshot(mode, delaySecs) { overlayStore.requestStartScreenshot(mode, delaySecs) }
    function setScreenshotDelaySecs(secs) { overlayStore.setScreenshotDelaySecs(secs) }
    function switchScreenshotToRegionEditor() { overlayStore.switchScreenshotToRegionEditor() }
    function switchScreenshotToPreview() { overlayStore.switchScreenshotToPreview() }
    function requestCommitScreenshot(sessionId, crop, annotations, action) { overlayStore.requestCommitScreenshot(sessionId, crop, annotations, action) }
    function requestCancelScreenshot(sessionId) { overlayStore.requestCancelScreenshot(sessionId) }
    function requestUnpinScreenshot(pinId) { overlayStore.requestUnpinScreenshot(pinId) }
    function requestCopyPinnedScreenshot(pinId) { overlayStore.requestCopyPinnedScreenshot(pinId) }
    function requestOpenWelcome() { overlayStore.requestOpenWelcome() }
    function requestOpenWelcomeMode(modeStr) { overlayStore.requestOpenWelcomeMode(modeStr) }
    function requestCloseWelcome() { overlayStore.requestCloseWelcome() }
    function requestDismissWelcome(targetVersion) { overlayStore.requestDismissWelcome(targetVersion) }
    function requestCompleteOnboarding() { overlayStore.requestCompleteOnboarding() }
    function requestGetWelcomeCapabilities() { overlayStore.requestGetWelcomeCapabilities() }
    function clearWelcomeCapabilities() { overlayStore.clearWelcomeCapabilities() }
    function requestApplyWelcomeSetup(setupObj) { overlayStore.requestApplyWelcomeSetup(setupObj) }
    function requestSetDefaultApps(fmObj, termObj, registerMime) { overlayStore.requestSetDefaultApps(fmObj, termObj, registerMime) }
    function requestOpenPreferredFileManager() { overlayStore.requestOpenPreferredFileManager() }
    function requestGetGamingStatus() { overlayStore.requestGetGamingStatus() }
    function requestUpsertGamingProfile(ruleObj) { overlayStore.requestUpsertGamingProfile(ruleObj) }
    function requestDeleteGamingProfile(appId) { overlayStore.requestDeleteGamingProfile(appId) }
    function requestSetGameKeyboardLock(enabled) { overlayStore.requestSetGameKeyboardLock(enabled) }
    function requestGetMonitorProfiles() { overlayStore.requestGetMonitorProfiles() }
    function requestUpsertMonitorProfile(label, mode) { overlayStore.requestUpsertMonitorProfile(label, mode) }
    function requestDeleteMonitorProfile(topologyKey) { overlayStore.requestDeleteMonitorProfile(topologyKey) }
    function requestApplyMonitorProfile(topologyKey) { overlayStore.requestApplyMonitorProfile(topologyKey) }
    function requestSetPresentationMode(mode) { overlayStore.requestSetPresentationMode(mode) }
    function requestSetStreamerMode(active) { overlayStore.requestSetStreamerMode(active) }
    function requestToggleStreamerMode() { overlayStore.requestToggleStreamerMode() }
    function requestStopRecording() { overlayStore.requestStopRecording() }
    function requestUpdateStreamerPrivacy(configObj) { overlayStore.requestUpdateStreamerPrivacy(configObj) }
    function requestToggleStore() { overlayStore.requestToggleStore() }
    function requestCloseStore() { overlayStore.requestCloseStore() }
    function requestGetStoreCatalog(page, pageSize, filterMode, filterInstalled, filterSource, query) { overlayStore.requestGetStoreCatalog(page, pageSize, filterMode, filterInstalled, filterSource, query) }
    function requestInstallStoreTheme(themeId) { overlayStore.requestInstallStoreTheme(themeId) }
    function requestRemoveStoreTheme(themeId) { overlayStore.requestRemoveStoreTheme(themeId) }
    function clearStoreCatalog() { overlayStore.clearStoreCatalog() }
    function clearStoreMessage() { overlayStore.clearStoreMessage() }

    function hydrateSnapshot(state) {
        let total = 0
        total += themeStore.hydrate(state)
        total += widgetsStore.hydrate(state)
        total += systemStore.hydrate(state)
        total += overlayStore.hydrate(state)
        total += editionStore.hydrate(state)
        root.lastDiffMutations = total
        root.applyCount = root.applyCount + 1
    }

    function dispatchEnvelope(envelope) {
        const payload = envelope.payload
        if (payload.type === "full_state_snapshot" && payload.state) {
            root.hydrateSnapshot(payload.state)
            return
        }
        if (payload.type === "osd_triggered" && payload.kind === "volume") {
            systemStore.applyVolumeOsd(payload.value, payload.muted)
        }
        if (payload.type === "audio_spectrum_updated") {
            systemStore.applyAudioSpectrum(payload)
        }
        let res = themeStore.handleEvent(payload)
        if (!res.handled) {
            res = widgetsStore.handleEvent(payload)
        }
        if (!res.handled) {
            res = systemStore.handleEvent(payload)
        }
        if (!res.handled) {
            res = overlayStore.handleEvent(payload)
        }
        if (res.handled) {
            root.lastDiffMutations = res.mutations
            root.applyCount = root.applyCount + 1
        }
    }

    IpcTransport {
        id: ipcTransport
        onFrameReceived: function (envelope) {
            root.dispatchEnvelope(envelope)
        }
    }

    ThemeStore {
        id: themeStore
        motionDurationMs: systemStore.effectiveMotionMs
        ecoMode: systemStore.ecoMode
        gameModeActive: systemStore.gameModeActive
        sendCommandFn: function (cmd) { ipcTransport.sendCommand(cmd) }
        requestSnapshotFn: function () { ipcTransport.requestFullSnapshot() }
        clearErrorFn: function () { systemStore.clearError() }
    }

    WidgetsStore {
        id: widgetsStore
        sendCommandFn: function (cmd) { ipcTransport.sendCommand(cmd) }
        clearErrorFn: function () { systemStore.clearError() }
        setResolvedPetAssetFn: function (rawPath) { return themeStore.setResolvedPetAsset(rawPath) }
    }

    SystemStore {
        id: systemStore
        sendCommandFn: function (cmd) { ipcTransport.sendCommand(cmd) }
        isConnectedFn: function () { return ipcTransport.connected }
    }

    EditionStore {
        id: editionStore
        ecoMode: systemStore.ecoMode
        userBarStyle: systemStore.barStyle
        userDockMode: systemStore.dockMode
        effectiveMotionMs: systemStore.effectiveMotionMs
    }

    OverlayStore {
        id: overlayStore
        sendCommandFn: function (cmd) { ipcTransport.sendCommand(cmd) }
        isConnectedFn: function () { return ipcTransport.connected }
        requestSnapshotFn: function () { ipcTransport.requestFullSnapshot() }
        requestSystemDetailsFn: function () { systemStore.requestSystemDetails() }
        onFilesWindowSnapshotReady: function (windowId, snapshot, appendPage) {
            root.filesWindowSnapshotReady(windowId, snapshot, appendPage)
        }
    }
}
