pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

ColumnLayout {
    id: pwSection

    property bool compact: false
    property string username: ""
    property bool pamAvailable: true

    signal inputFocusChanged(bool focused)

    property int step: 1
    property bool showCurrent: false
    property bool showNew: false
    property bool showConfirm: false
    property bool capsLockActive: false
    property string cachedCurrent: ""
    property string localFeedback: ""
    property bool localFeedbackError: false
    property int lastHandledRev: AetherBridge.passwordStatusRevision

    readonly property int fieldRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(8, Math.min(12, AetherBridge.geometryRounding - 4))
    readonly property string newPwText: newPwInput.text
    readonly property string confirmPwText: confirmPwInput.text
    readonly property int strengthScore: pwSection.computeStrengthScore(pwSection.newPwText, pwSection.username)
    readonly property bool passwordsMatch: pwSection.newPwText.length > 0
        && pwSection.confirmPwText.length > 0
        && pwSection.newPwText === pwSection.confirmPwText
    readonly property bool confirmMismatch: pwSection.confirmPwText.length > 0
        && pwSection.newPwText !== pwSection.confirmPwText
    readonly property bool canSubmitNew: pwSection.step === 2
        && !AetherBridge.passwordChangeBusy
        && pwSection.newPwText.length >= 8
        && pwSection.passwordsMatch
        && AetherBridge.passwordReauthToken.length > 0

    spacing: pwSection.compact ? 8 : 10

    function computeStrengthScore(pw, user) {
        const s = String(pw || "")
        if (s.length === 0) {
            return 0
        }
        const lowerUser = String(user || "").trim().toLowerCase()
        const lowerPw = s.toLowerCase()
        const containsUser = lowerUser.length >= 3 && lowerPw.indexOf(lowerUser) !== -1
        if (s.length < 8 || containsUser || lowerPw === lowerUser) {
            return 1
        }
        let classes = 0
        if (/[a-z]/.test(s)) classes += 1
        if (/[A-Z]/.test(s)) classes += 1
        if (/[0-9]/.test(s)) classes += 1
        if (/[^A-Za-z0-9]/.test(s)) classes += 1
        if ((s.length >= 12 && classes >= 3) || (s.length >= 16 && classes >= 2)) {
            return 4
        }
        if ((s.length >= 10 && classes >= 3) || (s.length >= 12 && classes >= 2)) {
            return 3
        }
        if (classes >= 2 || s.length >= 10) {
            return 2
        }
        return 1
    }

    function strengthLabel(score) {
        if (score >= 4) return AetherI18n.t("account.strength_strong")
        if (score === 3) return AetherI18n.t("account.strength_good")
        if (score === 2) return AetherI18n.t("account.strength_fair")
        return AetherI18n.t("account.strength_weak")
    }

    function strengthColor(score) {
        if (score >= 4) return AetherBridge.safeAccent
        if (score === 3) return AetherBridge.secondary
        if (score === 2) return AetherBridge.warningColor
        return AetherBridge.dangerColor
    }

    function mapErrorCode(code, retrySecs) {
        const key = String(code || "")
        if (key === "backoff_active") {
            return AetherI18n.t("account.err_backoff").replace("{secs}", String(Math.max(1, Number(retrySecs || 1))))
        }
        if (key === "invalid_current_password") return AetherI18n.t("account.err_invalid_current")
        if (key === "reauth_expired") return AetherI18n.t("account.err_reauth_expired")
        if (key === "immutable_user_database") return AetherI18n.t("account.err_immutable_db")
        if (key === "backend_unavailable") return AetherI18n.t("account.err_backend_unavailable")
        if (key === "too_short") return AetherI18n.t("account.err_too_short")
        if (key === "matches_username") return AetherI18n.t("account.err_matches_username")
        if (key === "unchanged") return AetherI18n.t("account.err_unchanged")
        if (key === "mismatch") return AetherI18n.t("account.err_mismatch")
        if (key === "dictionary_word") return AetherI18n.t("account.err_dictionary")
        return AetherI18n.t("account.err_generic")
    }

    function wipeSecrets() {
        reauthExpireTimer.stop()
        currentPwInput.text = ""
        newPwInput.text = ""
        confirmPwInput.text = ""
        pwSection.cachedCurrent = ""
        pwSection.showCurrent = false
        pwSection.showNew = false
        pwSection.showConfirm = false
        pwSection.step = 1
        AetherBridge.clearAccountPasswordState()
    }

    function submitVerifyCurrent() {
        if (AetherBridge.passwordVerifyBusy || currentPwInput.text.length === 0) {
            return
        }
        pwSection.localFeedback = ""
        pwSection.localFeedbackError = false
        pwSection.cachedCurrent = currentPwInput.text
        AetherBridge.requestVerifyCurrentPassword(currentPwInput.text)
    }

    function submitChangePassword() {
        if (!pwSection.canSubmitNew) {
            return
        }
        pwSection.localFeedback = ""
        pwSection.localFeedbackError = false
        AetherBridge.requestChangeUserPassword(
            AetherBridge.passwordReauthToken,
            pwSection.cachedCurrent,
            newPwInput.text,
            confirmPwInput.text
        )
        newPwInput.text = ""
        confirmPwInput.text = ""
        pwSection.cachedCurrent = ""
    }

    function trackCapsKey(event) {
        if (event.key === Qt.Key_CapsLock) {
            pwSection.capsLockActive = !pwSection.capsLockActive
            return
        }
        const t = String(event.text || "")
        if (t.length === 1 && /[A-Za-z]/.test(t)) {
            const isUpper = t === t.toUpperCase() && t !== t.toLowerCase()
            const shiftDown = Boolean(event.modifiers & Qt.ShiftModifier)
            pwSection.capsLockActive = isUpper !== shiftDown
        }
    }

    onVisibleChanged: {
        if (!pwSection.visible) {
            pwSection.wipeSecrets()
            pwSection.localFeedback = ""
        }
    }

    Component.onDestruction: {
        pwSection.wipeSecrets()
    }

    Timer {
        id: reauthExpireTimer
        interval: 120000
        repeat: false
        running: false
        onTriggered: {
            pwSection.wipeSecrets()
            pwSection.localFeedback = AetherI18n.t("account.err_reauth_expired")
            pwSection.localFeedbackError = true
        }
    }

    Connections {
        target: AetherBridge
        function onPasswordStatusRevisionChanged() {
            if (AetherBridge.passwordStatusRevision === pwSection.lastHandledRev) {
                return
            }
            pwSection.lastHandledRev = AetherBridge.passwordStatusRevision

            if (AetherBridge.passwordChangeStatusKind.length > 0) {
                const kind = AetherBridge.passwordChangeStatusKind
                const reason = AetherBridge.passwordChangeStatusReason
                const backoff = AetherBridge.passwordBackoffSecs
                pwSection.wipeSecrets()
                if (kind === "password_changed") {
                    pwSection.localFeedback = AetherI18n.t("account.password_updated_ok")
                    pwSection.localFeedbackError = false
                    AetherBridge.requestGetAccountProfileSecurity()
                } else if (kind === "policy_rejected") {
                    pwSection.localFeedback = pwSection.mapErrorCode(reason, backoff)
                    pwSection.localFeedbackError = true
                } else {
                    pwSection.localFeedback = pwSection.mapErrorCode(kind, backoff)
                    pwSection.localFeedbackError = true
                }
                return
            }

            if (AetherBridge.passwordReauthToken.length > 0) {
                currentPwInput.text = ""
                pwSection.step = 2
                pwSection.localFeedback = ""
                pwSection.localFeedbackError = false
                reauthExpireTimer.restart()
                newPwInput.forceActiveFocus()
            } else if (AetherBridge.passwordVerifyError.length > 0) {
                pwSection.cachedCurrent = ""
                currentPwInput.text = ""
                pwSection.localFeedback = pwSection.mapErrorCode(
                    AetherBridge.passwordVerifyError,
                    AetherBridge.passwordBackoffSecs
                )
                pwSection.localFeedbackError = true
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        Rectangle {
            implicitHeight: 22
            implicitWidth: step1Lbl.implicitWidth + 14
            radius: 11
            color: pwSection.step === 1
                ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.20)
                : AetherBridge.glassPillBg
            border.width: 1
            border.color: pwSection.step === 1 ? AetherBridge.safeAccent : AetherBridge.outline

            Text {
                id: step1Lbl
                anchors.centerIn: parent
                text: "1. " + AetherI18n.t("account.step_current")
                color: pwSection.step === 1 ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.weight: Font.Bold
            }
        }

        Text {
            text: AetherBridge.isRtl ? "\uf060" : "\uf061"
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 9
        }

        Rectangle {
            implicitHeight: 22
            implicitWidth: step2Lbl.implicitWidth + 14
            radius: 11
            color: pwSection.step === 2
                ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.20)
                : AetherBridge.glassPillBg
            border.width: 1
            border.color: pwSection.step === 2 ? AetherBridge.safeAccent : AetherBridge.outline

            Text {
                id: step2Lbl
                anchors.centerIn: parent
                text: "2. " + AetherI18n.t("account.step_new")
                color: pwSection.step === 2 ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.weight: Font.Bold
            }
        }

        Item { Layout.fillWidth: true }

        Rectangle {
            visible: pwSection.capsLockActive
            implicitHeight: 20
            implicitWidth: capsText.implicitWidth + 12
            radius: 10
            color: Qt.rgba(AetherBridge.warningColor.r, AetherBridge.warningColor.g, AetherBridge.warningColor.b, 0.18)
            border.width: 1
            border.color: AetherBridge.warningColor

            Text {
                id: capsText
                anchors.centerIn: parent
                text: AetherI18n.t("account.caps_lock")
                color: AetherBridge.warningColor
                font.pixelSize: 9
                font.weight: Font.Bold
            }
        }

        Rectangle {
            visible: String(AetherBridge.keyboardLayout || "").trim().length > 0
            implicitHeight: 20
            implicitWidth: xkbText.implicitWidth + 12
            radius: 10
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                id: xkbText
                anchors.centerIn: parent
                text: String(AetherBridge.keyboardLayout || "").toUpperCase()
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 9
                font.weight: Font.Bold
            }
        }
    }

    ColumnLayout {
        visible: pwSection.step === 1
        Layout.fillWidth: true
        spacing: 8

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 36
            radius: pwSection.fieldRadius
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: currentPwInput.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 8
                spacing: 6

                TextInput {
                    id: currentPwInput
                    Layout.fillWidth: true
                    color: AetherBridge.onSurface
                    selectionColor: AetherBridge.safeAccent
                    selectedTextColor: AetherBridge.safeAccentText
                    font.pixelSize: 12
                    echoMode: pwSection.showCurrent ? TextInput.Normal : TextInput.Password
                    clip: true
                    enabled: pwSection.pamAvailable && !AetherBridge.passwordVerifyBusy
                    onActiveFocusChanged: pwSection.inputFocusChanged(currentPwInput.activeFocus)
                    Keys.onPressed: function (event) {
                        pwSection.trackCapsKey(event)
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            pwSection.submitVerifyCurrent()
                            event.accepted = true
                        }
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        text: AetherI18n.t("account.current_password_placeholder")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 12
                        visible: currentPwInput.text.length === 0
                    }
                }

                Rectangle {
                    implicitWidth: 26
                    implicitHeight: 26
                    radius: 6
                    color: eyeCurArea.containsMouse ? AetherBridge.primaryGlow : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: pwSection.showCurrent ? "\uf070" : "\uf06e"
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: eyeCurArea
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: pwSection.showCurrent = !pwSection.showCurrent
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            AetherButton {
                Layout.fillWidth: true
                variant: "primary"
                implicitHeight: 34
                icon: "\uf023"
                text: AetherBridge.passwordVerifyBusy
                    ? AetherI18n.t("account.verifying")
                    : AetherI18n.t("account.verify_continue")
                enabledState: pwSection.pamAvailable
                    && !AetherBridge.passwordVerifyBusy
                    && currentPwInput.text.length > 0
                onClicked: pwSection.submitVerifyCurrent()
            }
        }
    }

    ColumnLayout {
        visible: pwSection.step === 2
        Layout.fillWidth: true
        spacing: 8

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("account.reauth_window_hint")
            color: AetherBridge.safeAccent
            font.pixelSize: 10
            wrapMode: Text.WordWrap
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 36
            radius: pwSection.fieldRadius
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: newPwInput.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 8
                spacing: 6

                TextInput {
                    id: newPwInput
                    Layout.fillWidth: true
                    color: AetherBridge.onSurface
                    selectionColor: AetherBridge.safeAccent
                    selectedTextColor: AetherBridge.safeAccentText
                    font.pixelSize: 12
                    echoMode: pwSection.showNew ? TextInput.Normal : TextInput.Password
                    clip: true
                    enabled: !AetherBridge.passwordChangeBusy
                    onActiveFocusChanged: pwSection.inputFocusChanged(newPwInput.activeFocus)
                    Keys.onPressed: function (event) {
                        pwSection.trackCapsKey(event)
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            confirmPwInput.forceActiveFocus()
                            event.accepted = true
                        }
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        text: AetherI18n.t("account.new_password_placeholder")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 12
                        visible: newPwInput.text.length === 0
                    }
                }

                Rectangle {
                    implicitWidth: 26
                    implicitHeight: 26
                    radius: 6
                    color: eyeNewArea.containsMouse ? AetherBridge.primaryGlow : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: pwSection.showNew ? "\uf070" : "\uf06e"
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: eyeNewArea
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: pwSection.showNew = !pwSection.showNew
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: 4
                delegate: Rectangle {
                    required property int index
                    Layout.fillWidth: true
                    implicitHeight: 4
                    radius: 2
                    color: pwSection.strengthScore > index
                        ? pwSection.strengthColor(pwSection.strengthScore)
                        : AetherBridge.outline
                }
            }

            Text {
                visible: pwSection.newPwText.length > 0
                text: pwSection.strengthLabel(pwSection.strengthScore)
                color: pwSection.strengthColor(pwSection.strengthScore)
                font.pixelSize: 10
                font.weight: Font.Bold
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 36
            radius: pwSection.fieldRadius
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: pwSection.confirmMismatch
                ? AetherBridge.dangerColor
                : (confirmPwInput.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline)

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 8
                spacing: 6

                TextInput {
                    id: confirmPwInput
                    Layout.fillWidth: true
                    color: AetherBridge.onSurface
                    selectionColor: AetherBridge.safeAccent
                    selectedTextColor: AetherBridge.safeAccentText
                    font.pixelSize: 12
                    echoMode: pwSection.showConfirm ? TextInput.Normal : TextInput.Password
                    clip: true
                    enabled: !AetherBridge.passwordChangeBusy
                    onActiveFocusChanged: pwSection.inputFocusChanged(confirmPwInput.activeFocus)
                    Keys.onPressed: function (event) {
                        pwSection.trackCapsKey(event)
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            pwSection.submitChangePassword()
                            event.accepted = true
                        }
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        text: AetherI18n.t("account.confirm_password_placeholder")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 12
                        visible: confirmPwInput.text.length === 0
                    }
                }

                Rectangle {
                    implicitWidth: 26
                    implicitHeight: 26
                    radius: 6
                    color: eyeConfArea.containsMouse ? AetherBridge.primaryGlow : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: pwSection.showConfirm ? "\uf070" : "\uf06e"
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: eyeConfArea
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: pwSection.showConfirm = !pwSection.showConfirm
                    }
                }
            }
        }

        Text {
            visible: pwSection.confirmPwText.length > 0
            text: pwSection.passwordsMatch
                ? ("\uf00c " + AetherI18n.t("account.passwords_match"))
                : ("\uf071 " + AetherI18n.t("account.err_mismatch"))
            color: pwSection.passwordsMatch ? AetherBridge.safeAccent : AetherBridge.dangerColor
            font.pixelSize: 10
            font.weight: Font.Medium
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            AetherButton {
                Layout.fillWidth: true
                variant: "primary"
                implicitHeight: 34
                icon: "\uf00c"
                text: AetherBridge.passwordChangeBusy
                    ? AetherI18n.t("account.updating_password")
                    : AetherI18n.t("account.update_password")
                enabledState: pwSection.canSubmitNew
                onClicked: pwSection.submitChangePassword()
            }

            AetherButton {
                variant: "ghost"
                implicitHeight: 34
                text: AetherI18n.t("account.cancel")
                onClicked: {
                    pwSection.wipeSecrets()
                    pwSection.localFeedback = ""
                }
            }
        }

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("account.keyring_note")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
            wrapMode: Text.WordWrap
        }
    }

    Rectangle {
        visible: pwSection.localFeedback.length > 0
        Layout.fillWidth: true
        implicitHeight: feedbackLbl.implicitHeight + 12
        radius: 8
        color: pwSection.localFeedbackError
            ? Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.14)
            : Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.14)
        border.width: 1
        border.color: pwSection.localFeedbackError ? AetherBridge.dangerColor : AetherBridge.safeAccent

        Text {
            id: feedbackLbl
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.margins: 8
            text: pwSection.localFeedback
            color: pwSection.localFeedbackError ? AetherBridge.dangerColor : AetherBridge.safeAccent
            font.pixelSize: 11
            wrapMode: Text.WordWrap
        }
    }
}
