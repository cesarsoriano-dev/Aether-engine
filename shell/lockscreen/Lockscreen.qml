pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Services.Pam
import Quickshell.Wayland
import "plugins"

ShellRoot {
    id: lockRoot

    property string sharedPassword: ""
    property string pendingPassword: ""
    property bool showPassword: false
    property bool authenticating: false
    property bool unlockedSuccess: false
    property bool touchKeyboardOpen: false
    property bool idleFrozen: false
    property string errorMessage: ""
    property int shakeRevision: 0
    property int typingPulseRev: 0

    readonly property string userInitials: {
        const name = String(lockState.username || "A").trim()
        if (name.length === 0) return "A"
        const parts = name.split(/[\s._-]+/)
        if (parts.length >= 2 && parts[0].length > 0 && parts[1].length > 0) {
            return String(parts[0].charAt(0) + parts[1].charAt(0)).toUpperCase()
        }
        return name.slice(0, 2).toUpperCase()
    }

    function markActivity() {
        if (lockRoot.idleFrozen) {
            lockRoot.idleFrozen = false
        }
        idleFreezeTimer.restart()
    }

    function clearSecrets() {
        lockRoot.sharedPassword = ""
        lockRoot.pendingPassword = ""
    }

    function submitPassword() {
        lockRoot.markActivity()
        if (lockRoot.authenticating || lockRoot.unlockedSuccess || lockState.inBackoff) {
            if (lockState.inBackoff) {
                lockRoot.shakeRevision += 1
            }
            return
        }
        const entered = lockRoot.sharedPassword
        if (entered.length === 0) {
            lockRoot.shakeRevision += 1
            return
        }

        lockRoot.errorMessage = ""
        lockRoot.authenticating = true
        lockRoot.pendingPassword = entered
        lockRoot.sharedPassword = ""

        if (pam.active) {
            if (pam.responseRequired) {
                const secret = lockRoot.pendingPassword
                lockRoot.pendingPassword = ""
                pam.respond(secret)
            }
            return
        }

        pam.start()
    }

    function finishUnlock() {
        lockRoot.clearSecrets()
        lockRoot.authenticating = false
        lockRoot.errorMessage = ""
        lockRoot.unlockedSuccess = true
        lockState.recordAuthSuccess()
        unlockExitTimer.restart()
    }

    function quitSessionLock() {
        if (typeof sessionLock.unlock === "function") {
            sessionLock.unlock()
        }
        sessionLock.locked = false
        Qt.callLater(function () {
            Qt.quit()
        })
    }

    Component.onCompleted: {
        idleFreezeTimer.restart()
    }

    Component.onDestruction: {
        lockRoot.clearSecrets()
        if (pam.active) {
            pam.abort()
        }
    }

    LockscreenState {
        id: lockState

        onAuthFailureRecorded: function (count, backoffMs) {
            if (backoffMs > 0) {
                lockRoot.errorMessage = lockState.backoffMessage(Math.ceil(backoffMs / 1000))
            }
        }
    }

    SystemClock {
        id: lockClock
        precision: SystemClock.Minutes
        enabled: true
    }

    Timer {
        id: idleFreezeTimer
        interval: 20000
        repeat: false
        onTriggered: lockRoot.idleFrozen = true
    }

    Timer {
        id: unlockExitTimer
        interval: lockState.effectiveMotionMs > 0 ? 180 : 10
        repeat: false
        onTriggered: lockRoot.quitSessionLock()
    }

    PamContext {
        id: pam
        config: "login"

        onPamMessage: {
            if (pam.responseRequired) {
                const secret = lockRoot.pendingPassword
                lockRoot.pendingPassword = ""
                pam.respond(secret)
            }
        }

        onCompleted: function (result) {
            lockRoot.authenticating = false
            lockRoot.pendingPassword = ""

            if (result === PamResult.Success) {
                lockRoot.finishUnlock()
                return
            }

            lockRoot.sharedPassword = ""
            lockRoot.errorMessage = lockState.authFailedMessage()
            lockRoot.shakeRevision += 1
            lockState.recordAuthFailure()
        }
    }

    WlSessionLock {
        id: sessionLock
        locked: true

        onSecureStateChanged: {
            if (sessionLock.secure) {
                lockState.notifyReady()
            }
        }

        WlSessionLockSurface {
            id: lockSurface

            readonly property string monitorName: {
                const scr = lockSurface.screen
                return scr && scr.name ? String(scr.name) : ""
            }
            readonly property bool isPrimaryScreen: {
                const screens = Quickshell.screens
                if (!screens || screens.length === 0 || !screens[0]) return true
                const primary = screens[0]
                return lockSurface.screen === primary
                    || (lockSurface.monitorName.length > 0 && primary.name && lockSurface.monitorName === String(primary.name))
            }
            readonly property string wallpaperUrl: lockState.wallpaperUrlForMonitor(lockSurface.monitorName)
            readonly property real dpr: Math.max(1.0, Number(Screen.devicePixelRatio || 1.0))

            Item {
                id: surfaceRoot
                anchors.fill: parent
                opacity: lockRoot.unlockedSuccess ? 0.0 : 1.0

                Behavior on opacity {
                    enabled: lockState.effectiveMotionMs > 0
                    NumberAnimation {
                        duration: 170
                        easing.type: Easing.OutCubic
                    }
                }

                Component.onCompleted: {
                    lockState.notifyReady()
                    if (lockSurface.isPrimaryScreen) {
                        accessCard.focusPassword()
                    }
                }

                Component.onDestruction: {
                    const win = surfaceRoot.Window.window
                    if (win) {
                        win.releaseResources()
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton
                    onPositionChanged: lockRoot.markActivity()
                    onClicked: {
                        lockRoot.markActivity()
                        if (lockSurface.isPrimaryScreen) {
                            accessCard.focusPassword()
                        }
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    color: lockState.surfaceBase
                }

                Image {
                    anchors.fill: parent
                    source: lockSurface.wallpaperUrl
                    visible: lockSurface.wallpaperUrl.length > 0 && status === Image.Ready
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    cache: false
                    smooth: !lockState.isPixelArtTheme
                    mipmap: !lockState.isPixelArtTheme
                    sourceSize.width: Math.max(1, Math.ceil(surfaceRoot.width * lockSurface.dpr))
                    sourceSize.height: Math.max(1, Math.ceil(surfaceRoot.height * lockSurface.dpr))
                    layer.enabled: visible && !lockState.isPixelArtTheme
                    layer.effect: MultiEffect {
                        blurEnabled: true
                        blurMax: 32
                        blur: 0.52
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: lockState.scrimOuter }
                        GradientStop { position: 0.45; color: lockState.scrimCenter }
                        GradientStop { position: 1.0; color: lockState.scrimOuter }
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 10
                    radius: Math.max(10, lockState.geometryRounding)
                    color: "transparent"
                    border.width: 1
                    border.color: Qt.rgba(lockState.primary.r, lockState.primary.g, lockState.primary.b, 0.22)
                }

                LockClockHero {
                    visible: !lockSurface.isPrimaryScreen
                    anchors.centerIn: parent
                    clockDate: lockClock.date
                    clockFormat: lockState.clockFormat
                    dateLabel: lockClock.date ? lockState.formatDateLong(lockClock.date) : ""
                    greetingText: ""
                    quoteText: ""
                    surfaceText: lockState.surfaceText
                    mutedText: lockState.mutedText
                    primary: lockState.primary
                    secondary: lockState.secondary
                    pillBg: lockState.pillBg
                    glassBorder: lockState.glassBorder
                    compact: true
                }

                Item {
                    visible: lockSurface.isPrimaryScreen
                    anchors.fill: parent

                    LockAtmospherePlugin {
                        anchors.top: parent.top
                        anchors.left: parent.left
                        anchors.topMargin: 28
                        anchors.leftMargin: 36
                        weather: lockState.weather
                        pillBg: lockState.pillBg
                        glassBorder: lockState.glassBorder
                        surfaceText: lockState.surfaceText
                        mutedText: lockState.mutedText
                        primary: lockState.primary
                        secondary: lockState.secondary
                        warningColor: lockState.warningColor
                        dangerColor: lockState.dangerColor
                    }

                    RowLayout {
                        anchors.top: parent.top
                        anchors.right: parent.right
                        anchors.topMargin: 28
                        anchors.rightMargin: 36
                        spacing: 10

                        LockPrivacyPlugin {
                            unreadCount: lockState.unreadNotifications
                            summaryText: lockState.unreadNotificationsLabel(lockState.unreadNotifications)
                            pillBg: lockState.pillBg
                            glassBorder: lockState.glassBorder
                            surfaceText: lockState.surfaceText
                            primary: lockState.primary
                        }

                        LockInputSecurityPlugin {
                            keyboardLayout: lockState.keyboardLayout
                            capsLockOn: lockState.capsLockOn
                            numLockOn: lockState.numLockOn
                            failedAttempts: lockState.failedAttempts
                            failedAttemptsText: lockState.failedAttemptsLabel(lockState.failedAttempts)
                            touchKeyboardOpen: lockRoot.touchKeyboardOpen
                            pillBg: lockState.pillBg
                            glassBorder: lockState.glassBorder
                            surfaceText: lockState.surfaceText
                            mutedText: lockState.mutedText
                            primary: lockState.primary
                            warningColor: lockState.warningColor
                            dangerColor: lockState.dangerColor
                            onCycleLayoutRequested: {
                                lockRoot.markActivity()
                                lockState.cycleKeyboardLayout()
                                accessCard.focusPassword()
                            }
                            onToggleTouchKeyboardRequested: {
                                lockRoot.markActivity()
                                lockRoot.touchKeyboardOpen = !lockRoot.touchKeyboardOpen
                                accessCard.focusPassword()
                            }
                        }
                    }

                    ColumnLayout {
                        anchors.centerIn: parent
                        anchors.verticalCenterOffset: lockRoot.touchKeyboardOpen ? -48 : -16
                        spacing: 24

                        LockClockHero {
                            Layout.alignment: Qt.AlignHCenter
                            clockDate: lockClock.date
                            clockFormat: lockState.clockFormat
                            dateLabel: lockClock.date ? lockState.formatDateLong(lockClock.date) : ""
                            greetingText: lockClock.date
                                ? (lockState.greetingForHour(lockClock.date.getHours()) + ", " + lockState.username)
                                : lockState.username
                            quoteText: lockState.resolvedClockQuote
                            surfaceText: lockState.surfaceText
                            mutedText: lockState.mutedText
                            primary: lockState.primary
                            secondary: lockState.secondary
                            pillBg: lockState.pillBg
                            glassBorder: lockState.glassBorder
                        }

                        LockAccessCard {
                            id: accessCard
                            Layout.alignment: Qt.AlignHCenter
                            username: lockState.username
                            userInitials: lockRoot.userInitials
                            passwordValue: lockRoot.sharedPassword
                            placeholderText: lockState.inBackoff
                                ? lockState.backoffMessage(Math.ceil(lockState.backoffRemainingMs / 1000))
                                : lockState.passwordPlaceholder()
                            errorText: lockState.inBackoff
                                ? lockState.backoffMessage(Math.ceil(lockState.backoffRemainingMs / 1000))
                                : lockRoot.errorMessage
                            showPassword: lockRoot.showPassword
                            authenticating: lockRoot.authenticating
                            unlockedSuccess: lockRoot.unlockedSuccess
                            inBackoff: lockState.inBackoff
                            backoffProgress: lockState.backoffProgress
                            shakeRevision: lockRoot.shakeRevision
                            typingPulseRev: lockRoot.typingPulseRev
                            effectiveMotionMs: lockState.effectiveMotionMs
                            cardRadius: lockState.geometryRounding
                            glassTop: lockState.glassTop
                            glassBottom: lockState.glassBottom
                            glassBorder: lockState.glassBorder
                            specularTop: lockState.specularTop
                            surfaceText: lockState.surfaceText
                            mutedText: lockState.mutedText
                            primary: lockState.primary
                            secondary: lockState.secondary
                            dangerColor: lockState.dangerColor
                            inputFill: lockState.inputFill
                            onPasswordEdited: function (nextText) {
                                lockRoot.markActivity()
                                lockRoot.sharedPassword = nextText
                                lockRoot.errorMessage = ""
                                lockRoot.typingPulseRev += 1
                            }
                            onSubmitRequested: lockRoot.submitPassword()
                            onEscapePressed: {
                                lockRoot.clearSecrets()
                                lockRoot.errorMessage = ""
                            }
                            onLockModifierKeyPressed: Qt.callLater(lockState.refreshLockIndicators)
                            onToggleShowPasswordRequested: {
                                lockRoot.markActivity()
                                lockRoot.showPassword = !lockRoot.showPassword
                            }
                            onActivityDetected: lockRoot.markActivity()
                        }

                        Loader {
                            id: touchKeyboardLoader
                            Layout.alignment: Qt.AlignHCenter
                            active: lockRoot.touchKeyboardOpen
                            visible: active
                            asynchronous: true
                            sourceComponent: Component {
                                LockTouchKeyboard {
                                    glassTop: lockState.glassTop
                                    glassBottom: lockState.glassBottom
                                    glassBorder: lockState.glassBorder
                                    surfaceText: lockState.surfaceText
                                    primary: lockState.primary
                                    cardRadius: lockState.geometryRounding
                                    onCharacterTyped: function (ch) {
                                        lockRoot.markActivity()
                                        if (!lockState.inBackoff && !lockRoot.authenticating) {
                                            lockRoot.sharedPassword = lockRoot.sharedPassword + ch
                                            lockRoot.errorMessage = ""
                                            lockRoot.typingPulseRev += 1
                                        }
                                    }
                                    onBackspacePressed: {
                                        lockRoot.markActivity()
                                        if (lockRoot.sharedPassword.length > 0) {
                                            lockRoot.sharedPassword = lockRoot.sharedPassword.slice(0, -1)
                                        }
                                    }
                                    onSubmitPressed: lockRoot.submitPassword()
                                }
                            }
                        }
                    }

                    LockPowerPill {
                        anchors.bottom: parent.bottom
                        anchors.left: parent.left
                        anchors.bottomMargin: 28
                        anchors.leftMargin: 36
                        suspendLabel: lockState.powerLabel("suspend")
                        rebootLabel: lockState.powerLabel("reboot")
                        poweroffLabel: lockState.powerLabel("poweroff")
                        pillBg: lockState.pillBg
                        glassBorder: lockState.glassBorder
                        surfaceText: lockState.surfaceText
                        mutedText: lockState.mutedText
                        primary: lockState.primary
                        dangerColor: lockState.dangerColor
                    }

                    LockMediaPlugin {
                        anchors.bottom: parent.bottom
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottomMargin: 24
                        glassTop: lockState.glassTop
                        glassBottom: lockState.glassBottom
                        glassBorder: lockState.glassBorder
                        specularTop: lockState.specularTop
                        surfaceText: lockState.surfaceText
                        mutedText: lockState.mutedText
                        primary: lockState.primary
                        secondary: lockState.secondary
                        cardRadius: lockState.geometryRounding
                        effectiveMotionMs: lockState.effectiveMotionMs
                        idleFrozen: lockRoot.idleFrozen
                    }

                    LockPetCompanion {
                        anchors.bottom: parent.bottom
                        anchors.right: parent.right
                        anchors.bottomMargin: 18
                        anchors.rightMargin: 32
                        assetUrl: lockState.toFileUrl(lockState.resolvedPetAsset)
                        primary: lockState.primary
                        effectiveMotionMs: lockState.effectiveMotionMs
                        isPixelArt: lockState.isPixelArtTheme
                        idleFrozen: lockRoot.idleFrozen
                        onInteracted: lockRoot.markActivity()
                    }
                }
            }
        }
    }
}
