pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: profileStep

    property color safeAccent: AetherBridge.safeAccent
    property color safeAccentSubtle: Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.14)
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 10

    signal inputFocusChanged(bool focused)

    property bool expandPasswordFlow: false
    property string displayNameDraft: ""
    property string pathDraft: ""
    property bool hydrated: false

    readonly property var prof: AetherBridge.userProfile || ({})
    readonly property var sec: AetherBridge.accountSecurity || ({})
    readonly property string username: String(profileStep.sec.username || "")
    readonly property string avatarPath: String(profileStep.prof.avatar_path || "")
    readonly property string avatarStaticPath: String(profileStep.prof.avatar_static_path || profileStep.prof.avatar_path || "")

    spacing: 14

    function urlToLocalPath(rawUrl) {
        const s = String(rawUrl || "").trim()
        if (s.startsWith("file://")) {
            return decodeURIComponent(s.substring(7))
        }
        return s
    }

    function applySelectedAvatar(raw) {
        const localPath = profileStep.urlToLocalPath(raw)
        if (localPath.length === 0) {
            return
        }
        profileStep.pathDraft = localPath
        AetherBridge.requestSetUserAvatar(localPath, 0.0, 0.0, 1.0, AetherBridge.isPixelArtTheme)
    }

    function saveDisplayName() {
        AetherBridge.requestUpdateUserProfile(
            profileStep.displayNameDraft,
            String(profileStep.prof.avatar_ring_style || "accent_ring"),
            profileStep.prof.show_avatar_on_lockscreen !== false,
            profileStep.prof.sync_dot_face !== false
        )
    }

    function clearStepSecrets() {
        profileStep.expandPasswordFlow = false
        welcomePwSection.wipeSecrets()
    }

    onVisibleChanged: {
        if (profileStep.visible) {
            AetherBridge.requestGetAccountProfileSecurity()
            if (!profileStep.hydrated) {
                profileStep.displayNameDraft = String(profileStep.prof.display_name || profileStep.sec.display_name || profileStep.username)
                profileStep.hydrated = true
            }
        } else {
            profileStep.clearStepSecrets()
        }
    }

    Component.onDestruction: {
        profileStep.clearStepSecrets()
    }

    Connections {
        target: AetherBridge
        function onAccountSecurityChanged() {
            if (profileStep.displayNameDraft.length === 0) {
                profileStep.displayNameDraft = String(profileStep.prof.display_name || profileStep.sec.display_name || profileStep.username)
            }
        }
    }

    FileDialog {
        id: welcomeAvatarDialog
        title: AetherI18n.t("account.choose_photo")
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.gif)"]
        onAccepted: profileStep.applySelectedAvatar(welcomeAvatarDialog.selectedFile)
    }

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2

        Text {
            text: AetherI18n.t("welcome.account_heading")
            font.pixelSize: 18
            font.bold: true
            color: AetherBridge.onSurface
        }

        Text {
            text: AetherI18n.t("welcome.profile_subtitle")
            font.pixelSize: 12
            color: AetherBridge.onSurfaceMuted
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: avatarCardCol.implicitHeight + 28
        cardRadius: profileStep.rowRadius

        ColumnLayout {
            id: avatarCardCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 12

            RowLayout {
                Layout.fillWidth: true
                spacing: 14

                Item {
                    implicitWidth: 86
                    implicitHeight: 86

                    AetherAvatar {
                        anchors.centerIn: parent
                        avatarSize: 82
                        avatarPath: profileStep.avatarPath
                        staticPath: profileStep.avatarStaticPath
                        isAnimated: Boolean(profileStep.prof.avatar_is_animated)
                        playbackAllowed: profileStep.visible
                        displayName: profileStep.displayNameDraft.length > 0
                            ? profileStep.displayNameDraft
                            : profileStep.username
                        ringStyle: String(profileStep.prof.avatar_ring_style || "accent_ring")
                        showAnimatedBadge: true
                        cacheBust: AetherBridge.userProfileRevision
                    }

                    DropArea {
                        anchors.fill: parent
                        onDropped: function (drop) {
                            if (drop.hasUrls && drop.urls.length > 0) {
                                profileStep.applySelectedAvatar(drop.urls[0])
                            } else if (drop.hasText) {
                                profileStep.applySelectedAvatar(drop.text)
                            }
                        }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Text {
                            text: AetherI18n.t("account.display_name_label")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }

                        Item { Layout.fillWidth: true }

                        Text {
                            visible: profileStep.username.length > 0
                            text: "@" + profileStep.username
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 34
                            radius: profileStep.rowRadius
                            color: AetherBridge.glassPillBg
                            border.width: 1
                            border.color: welcomeNameInput.activeFocus ? profileStep.safeAccent : AetherBridge.outline

                            TextInput {
                                id: welcomeNameInput
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                verticalAlignment: TextInput.AlignVCenter
                                color: AetherBridge.onSurface
                                selectionColor: profileStep.safeAccent
                                selectedTextColor: AetherBridge.safeAccentText
                                font.pixelSize: 12
                                maximumLength: 64
                                clip: true
                                text: profileStep.displayNameDraft
                                onActiveFocusChanged: profileStep.inputFocusChanged(welcomeNameInput.activeFocus)
                                onTextEdited: profileStep.displayNameDraft = welcomeNameInput.text
                                onEditingFinished: profileStep.saveDisplayName()
                            }
                        }

                        AetherButton {
                            implicitHeight: 34
                            fontSize: 11
                            variant: "primary"
                            text: AetherI18n.t("account.save_profile")
                            onClicked: profileStep.saveDisplayName()
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        AetherButton {
                            implicitHeight: 30
                            fontSize: 11
                            icon: "\uf03e"
                            text: AetherI18n.t("account.choose_photo")
                            onClicked: welcomeAvatarDialog.open()
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 30
                            radius: profileStep.rowRadius
                            color: AetherBridge.glassPillBg
                            border.width: 1
                            border.color: welcomePathInput.activeFocus ? profileStep.safeAccent : AetherBridge.outline

                            TextInput {
                                id: welcomePathInput
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 8
                                verticalAlignment: TextInput.AlignVCenter
                                color: AetherBridge.onSurface
                                font.pixelSize: 11
                                clip: true
                                text: profileStep.pathDraft
                                onActiveFocusChanged: profileStep.inputFocusChanged(welcomePathInput.activeFocus)
                                onTextEdited: profileStep.pathDraft = welcomePathInput.text
                                Keys.onReturnPressed: profileStep.applySelectedAvatar(welcomePathInput.text)
                                Keys.onEnterPressed: profileStep.applySelectedAvatar(welcomePathInput.text)

                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    text: AetherI18n.t("account.local_path_placeholder")
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 10
                                    visible: welcomePathInput.text.length === 0
                                }
                            }
                        }

                        AetherButton {
                            implicitHeight: 30
                            fontSize: 11
                            text: AetherI18n.t("account.load_path")
                            enabledState: profileStep.pathDraft.trim().length > 0 && !AetherBridge.accountAvatarBusy
                            onClicked: profileStep.applySelectedAvatar(profileStep.pathDraft)
                        }

                        AetherButton {
                            visible: profileStep.avatarPath.length > 0
                            implicitHeight: 30
                            fontSize: 11
                            variant: "danger"
                            icon: "\uf1f8"
                            onClicked: AetherBridge.requestClearUserAvatar()
                        }
                    }
                }
            }

            Text {
                visible: AetherBridge.accountAvatarError.length > 0
                Layout.fillWidth: true
                text: AetherBridge.accountAvatarError
                color: AetherBridge.dangerColor
                font.pixelSize: 11
                wrapMode: Text.WordWrap
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: pwChoiceCol.implicitHeight + 28
        cardRadius: profileStep.rowRadius

        ColumnLayout {
            id: pwChoiceCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            Text {
                text: AetherI18n.t("welcome.password_section_title")
                color: profileStep.safeAccent
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    implicitHeight: 34
                    fontSize: 11
                    active: !profileStep.expandPasswordFlow
                    icon: "\uf00c"
                    text: AetherI18n.t("welcome.password_keep_current")
                    onClicked: profileStep.clearStepSecrets()
                }

                AetherButton {
                    Layout.fillWidth: true
                    implicitHeight: 34
                    fontSize: 11
                    active: profileStep.expandPasswordFlow
                    icon: "\uf084"
                    text: AetherI18n.t("welcome.password_change_now")
                    onClicked: profileStep.expandPasswordFlow = true
                }
            }

            AetherPasswordSection {
                id: welcomePwSection
                visible: profileStep.expandPasswordFlow
                Layout.fillWidth: true
                compact: true
                username: profileStep.username
                pamAvailable: profileStep.sec.pam_available !== false
                onInputFocusChanged: function (focused) {
                    profileStep.inputFocusChanged(focused)
                }
            }
        }
    }
}
