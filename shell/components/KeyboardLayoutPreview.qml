pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

Rectangle {
    id: kbRoot

    required property string layoutCode

    readonly property string primaryLayout: {
        const raw = String(kbRoot.layoutCode || "us").trim().toLowerCase()
        if (raw.length === 0) return "us"
        const first = raw.split(",")[0].trim()
        const base = first.split("(")[0].trim()
        return base.length > 0 ? base : "us"
    }

    readonly property bool isAnsi: kbRoot.primaryLayout === "us"
    readonly property string geometryBadge: kbRoot.isAnsi
        ? AetherI18n.t("keyboard_preview_ansi")
        : AetherI18n.t("keyboard_preview_iso")
    readonly property string layoutBadge: {
        const l = kbRoot.primaryLayout
        if (l === "latam") return "LATAM · QWERTY"
        if (l === "es") return "ES · QWERTY"
        if (l === "us") return "US · QWERTY"
        if (l === "de") return "DE · QWERTZ"
        if (l === "br") return "BR · ABNT2"
        if (l === "fr") return "FR · AZERTY"
        return l.toUpperCase()
    }

    readonly property var keyRows: kbRoot.buildRows(kbRoot.primaryLayout)

    function k(label, sub, units, accent) {
        return {
            l: label,
            s: sub || "",
            u: units || 1.0,
            a: Boolean(accent)
        }
    }

    function buildRows(code) {
        const bottomRow = [
            kbRoot.k("Ctrl", "", 1.25, false),
            kbRoot.k("Super", "", 1.25, true),
            kbRoot.k("Alt", "", 1.25, false),
            kbRoot.k("", "", 6.25, false),
            kbRoot.k(code === "us" ? "Alt" : "AltGr", "", 1.25, code !== "us"),
            kbRoot.k("Fn", "", 1.25, false),
            kbRoot.k("Menu", "", 1.25, false),
            kbRoot.k("Ctrl", "", 1.25, false)
        ]

        if (code === "us") {
            return [
                [
                    kbRoot.k("`", "~", 1), kbRoot.k("1", "!", 1), kbRoot.k("2", "@", 1), kbRoot.k("3", "#", 1),
                    kbRoot.k("4", "$", 1), kbRoot.k("5", "%", 1), kbRoot.k("6", "^", 1), kbRoot.k("7", "&", 1),
                    kbRoot.k("8", "*", 1), kbRoot.k("9", "(", 1), kbRoot.k("0", ")", 1), kbRoot.k("-", "_", 1),
                    kbRoot.k("=", "+", 1), kbRoot.k("Bksp", "", 2.0)
                ],
                [
                    kbRoot.k("Tab", "", 1.5), kbRoot.k("Q", "", 1), kbRoot.k("W", "", 1), kbRoot.k("E", "", 1),
                    kbRoot.k("R", "", 1), kbRoot.k("T", "", 1), kbRoot.k("Y", "", 1), kbRoot.k("U", "", 1),
                    kbRoot.k("I", "", 1), kbRoot.k("O", "", 1), kbRoot.k("P", "", 1), kbRoot.k("[", "{", 1),
                    kbRoot.k("]", "}", 1), kbRoot.k("\\", "|", 1.5, true)
                ],
                [
                    kbRoot.k("Caps", "", 1.75), kbRoot.k("A", "", 1), kbRoot.k("S", "", 1), kbRoot.k("D", "", 1),
                    kbRoot.k("F", "", 1), kbRoot.k("G", "", 1), kbRoot.k("H", "", 1), kbRoot.k("J", "", 1),
                    kbRoot.k("K", "", 1), kbRoot.k("L", "", 1), kbRoot.k(";", ":", 1), kbRoot.k("'", "\"", 1),
                    kbRoot.k("Enter", "", 2.25, true)
                ],
                [
                    kbRoot.k("Shift", "", 2.25), kbRoot.k("Z", "", 1), kbRoot.k("X", "", 1), kbRoot.k("C", "", 1),
                    kbRoot.k("V", "", 1), kbRoot.k("B", "", 1), kbRoot.k("N", "", 1), kbRoot.k("M", "", 1),
                    kbRoot.k(",", "<", 1), kbRoot.k(".", ">", 1), kbRoot.k("/", "?", 1), kbRoot.k("Shift", "", 2.75)
                ],
                bottomRow
            ]
        }

        if (code === "es") {
            return [
                [
                    kbRoot.k("º", "ª", 1, true), kbRoot.k("1", "!", 1), kbRoot.k("2", "\"", 1), kbRoot.k("3", "·", 1),
                    kbRoot.k("4", "$", 1), kbRoot.k("5", "%", 1), kbRoot.k("6", "&", 1), kbRoot.k("7", "/", 1),
                    kbRoot.k("8", "(", 1), kbRoot.k("9", ")", 1), kbRoot.k("0", "=", 1), kbRoot.k("'", "?", 1),
                    kbRoot.k("¡", "¿", 1, true), kbRoot.k("Bksp", "", 2.0)
                ],
                [
                    kbRoot.k("Tab", "", 1.5), kbRoot.k("Q", "", 1), kbRoot.k("W", "", 1), kbRoot.k("E", "", 1),
                    kbRoot.k("R", "", 1), kbRoot.k("T", "", 1), kbRoot.k("Y", "", 1), kbRoot.k("U", "", 1),
                    kbRoot.k("I", "", 1), kbRoot.k("O", "", 1), kbRoot.k("P", "", 1), kbRoot.k("`", "^", 1),
                    kbRoot.k("+", "*", 1), kbRoot.k("↵", "", 1.5, true)
                ],
                [
                    kbRoot.k("Caps", "", 1.75), kbRoot.k("A", "", 1), kbRoot.k("S", "", 1), kbRoot.k("D", "", 1),
                    kbRoot.k("F", "", 1), kbRoot.k("G", "", 1), kbRoot.k("H", "", 1), kbRoot.k("J", "", 1),
                    kbRoot.k("K", "", 1), kbRoot.k("L", "", 1), kbRoot.k("Ñ", "", 1, true), kbRoot.k("´", "¨", 1),
                    kbRoot.k("Ç", "", 1, true), kbRoot.k("Enter", "", 1.25, true)
                ],
                [
                    kbRoot.k("Shift", "", 1.25), kbRoot.k("<", ">", 1, true), kbRoot.k("Z", "", 1), kbRoot.k("X", "", 1),
                    kbRoot.k("C", "", 1), kbRoot.k("V", "", 1), kbRoot.k("B", "", 1), kbRoot.k("N", "", 1),
                    kbRoot.k("M", "", 1), kbRoot.k(",", ";", 1), kbRoot.k(".", ":", 1), kbRoot.k("-", "_", 1),
                    kbRoot.k("Shift", "", 2.75)
                ],
                bottomRow
            ]
        }

        if (code === "de") {
            return [
                [
                    kbRoot.k("^", "°", 1), kbRoot.k("1", "!", 1), kbRoot.k("2", "\"", 1), kbRoot.k("3", "§", 1),
                    kbRoot.k("4", "$", 1), kbRoot.k("5", "%", 1), kbRoot.k("6", "&", 1), kbRoot.k("7", "/", 1),
                    kbRoot.k("8", "(", 1), kbRoot.k("9", ")", 1), kbRoot.k("0", "=", 1), kbRoot.k("ß", "?", 1, true),
                    kbRoot.k("´", "`", 1), kbRoot.k("Bksp", "", 2.0)
                ],
                [
                    kbRoot.k("Tab", "", 1.5), kbRoot.k("Q", "", 1), kbRoot.k("W", "", 1), kbRoot.k("E", "", 1),
                    kbRoot.k("R", "", 1), kbRoot.k("T", "", 1), kbRoot.k("Z", "", 1, true), kbRoot.k("U", "", 1),
                    kbRoot.k("I", "", 1), kbRoot.k("O", "", 1), kbRoot.k("P", "", 1), kbRoot.k("Ü", "", 1, true),
                    kbRoot.k("+", "*", 1), kbRoot.k("↵", "", 1.5, true)
                ],
                [
                    kbRoot.k("Caps", "", 1.75), kbRoot.k("A", "", 1), kbRoot.k("S", "", 1), kbRoot.k("D", "", 1),
                    kbRoot.k("F", "", 1), kbRoot.k("G", "", 1), kbRoot.k("H", "", 1), kbRoot.k("J", "", 1),
                    kbRoot.k("K", "", 1), kbRoot.k("L", "", 1), kbRoot.k("Ö", "", 1, true), kbRoot.k("Ä", "", 1, true),
                    kbRoot.k("#", "'", 1), kbRoot.k("Enter", "", 1.25, true)
                ],
                [
                    kbRoot.k("Shift", "", 1.25), kbRoot.k("<", ">", 1, true), kbRoot.k("Y", "", 1, true), kbRoot.k("X", "", 1),
                    kbRoot.k("C", "", 1), kbRoot.k("V", "", 1), kbRoot.k("B", "", 1), kbRoot.k("N", "", 1),
                    kbRoot.k("M", "", 1), kbRoot.k(",", ";", 1), kbRoot.k(".", ":", 1), kbRoot.k("-", "_", 1),
                    kbRoot.k("Shift", "", 2.75)
                ],
                bottomRow
            ]
        }

        if (code === "br") {
            return [
                [
                    kbRoot.k("'", "\"", 1), kbRoot.k("1", "!", 1), kbRoot.k("2", "@", 1), kbRoot.k("3", "#", 1),
                    kbRoot.k("4", "$", 1), kbRoot.k("5", "%", 1), kbRoot.k("6", "¨", 1), kbRoot.k("7", "&", 1),
                    kbRoot.k("8", "*", 1), kbRoot.k("9", "(", 1), kbRoot.k("0", ")", 1), kbRoot.k("-", "_", 1),
                    kbRoot.k("=", "+", 1), kbRoot.k("Bksp", "", 2.0)
                ],
                [
                    kbRoot.k("Tab", "", 1.5), kbRoot.k("Q", "", 1), kbRoot.k("W", "", 1), kbRoot.k("E", "", 1),
                    kbRoot.k("R", "", 1), kbRoot.k("T", "", 1), kbRoot.k("Y", "", 1), kbRoot.k("U", "", 1),
                    kbRoot.k("I", "", 1), kbRoot.k("O", "", 1), kbRoot.k("P", "", 1), kbRoot.k("´", "`", 1),
                    kbRoot.k("[", "{", 1), kbRoot.k("↵", "", 1.5, true)
                ],
                [
                    kbRoot.k("Caps", "", 1.75), kbRoot.k("A", "", 1), kbRoot.k("S", "", 1), kbRoot.k("D", "", 1),
                    kbRoot.k("F", "", 1), kbRoot.k("G", "", 1), kbRoot.k("H", "", 1), kbRoot.k("J", "", 1),
                    kbRoot.k("K", "", 1), kbRoot.k("L", "", 1), kbRoot.k("Ç", "", 1, true), kbRoot.k("~", "^", 1, true),
                    kbRoot.k("]", "}", 1), kbRoot.k("Enter", "", 1.25, true)
                ],
                [
                    kbRoot.k("Shift", "", 1.25), kbRoot.k("\\", "|", 1, true), kbRoot.k("Z", "", 1), kbRoot.k("X", "", 1),
                    kbRoot.k("C", "", 1), kbRoot.k("V", "", 1), kbRoot.k("B", "", 1), kbRoot.k("N", "", 1),
                    kbRoot.k("M", "", 1), kbRoot.k(",", "<", 1), kbRoot.k(".", ">", 1), kbRoot.k(";", ":", 1),
                    kbRoot.k("Shift", "", 2.75)
                ],
                bottomRow
            ]
        }

        if (code === "fr") {
            return [
                [
                    kbRoot.k("²", "", 1), kbRoot.k("&", "1", 1, true), kbRoot.k("é", "2", 1, true), kbRoot.k("\"", "3", 1),
                    kbRoot.k("'", "4", 1), kbRoot.k("(", "5", 1), kbRoot.k("-", "6", 1), kbRoot.k("è", "7", 1, true),
                    kbRoot.k("_", "8", 1), kbRoot.k("ç", "9", 1, true), kbRoot.k("à", "0", 1, true), kbRoot.k(")", "°", 1),
                    kbRoot.k("=", "+", 1), kbRoot.k("Bksp", "", 2.0)
                ],
                [
                    kbRoot.k("Tab", "", 1.5), kbRoot.k("A", "", 1, true), kbRoot.k("Z", "", 1, true), kbRoot.k("E", "", 1),
                    kbRoot.k("R", "", 1), kbRoot.k("T", "", 1), kbRoot.k("Y", "", 1), kbRoot.k("U", "", 1),
                    kbRoot.k("I", "", 1), kbRoot.k("O", "", 1), kbRoot.k("P", "", 1), kbRoot.k("^", "¨", 1),
                    kbRoot.k("$", "£", 1), kbRoot.k("↵", "", 1.5, true)
                ],
                [
                    kbRoot.k("Caps", "", 1.75), kbRoot.k("Q", "", 1, true), kbRoot.k("S", "", 1), kbRoot.k("D", "", 1),
                    kbRoot.k("F", "", 1), kbRoot.k("G", "", 1), kbRoot.k("H", "", 1), kbRoot.k("J", "", 1),
                    kbRoot.k("K", "", 1), kbRoot.k("L", "", 1), kbRoot.k("M", "", 1, true), kbRoot.k("ù", "%", 1, true),
                    kbRoot.k("*", "µ", 1), kbRoot.k("Enter", "", 1.25, true)
                ],
                [
                    kbRoot.k("Shift", "", 1.25), kbRoot.k("<", ">", 1, true), kbRoot.k("W", "", 1, true), kbRoot.k("X", "", 1),
                    kbRoot.k("C", "", 1), kbRoot.k("V", "", 1), kbRoot.k("B", "", 1), kbRoot.k("N", "", 1),
                    kbRoot.k(",", "?", 1), kbRoot.k(";", ".", 1), kbRoot.k(":", "/", 1), kbRoot.k("!", "§", 1),
                    kbRoot.k("Shift", "", 2.75)
                ],
                bottomRow
            ]
        }

        return [
            [
                kbRoot.k("|", "°", 1), kbRoot.k("1", "!", 1), kbRoot.k("2", "\"", 1), kbRoot.k("3", "#", 1),
                kbRoot.k("4", "$", 1), kbRoot.k("5", "%", 1), kbRoot.k("6", "&", 1), kbRoot.k("7", "/", 1),
                kbRoot.k("8", "(", 1), kbRoot.k("9", ")", 1), kbRoot.k("0", "=", 1), kbRoot.k("'", "?", 1),
                kbRoot.k("¿", "¡", 1, true), kbRoot.k("Bksp", "", 2.0)
            ],
            [
                kbRoot.k("Tab", "", 1.5), kbRoot.k("Q", "", 1), kbRoot.k("W", "", 1), kbRoot.k("E", "", 1),
                kbRoot.k("R", "", 1), kbRoot.k("T", "", 1), kbRoot.k("Y", "", 1), kbRoot.k("U", "", 1),
                kbRoot.k("I", "", 1), kbRoot.k("O", "", 1), kbRoot.k("P", "", 1), kbRoot.k("´", "¨", 1),
                kbRoot.k("+", "*", 1), kbRoot.k("↵", "", 1.5, true)
            ],
            [
                kbRoot.k("Caps", "", 1.75), kbRoot.k("A", "", 1), kbRoot.k("S", "", 1), kbRoot.k("D", "", 1),
                kbRoot.k("F", "", 1), kbRoot.k("G", "", 1), kbRoot.k("H", "", 1), kbRoot.k("J", "", 1),
                kbRoot.k("K", "", 1), kbRoot.k("L", "", 1), kbRoot.k("Ñ", "", 1, true), kbRoot.k("{", "[", 1),
                kbRoot.k("}", "]", 1), kbRoot.k("Enter", "", 1.25, true)
            ],
            [
                kbRoot.k("Shift", "", 1.25), kbRoot.k("<", ">", 1, true), kbRoot.k("Z", "", 1), kbRoot.k("X", "", 1),
                kbRoot.k("C", "", 1), kbRoot.k("V", "", 1), kbRoot.k("B", "", 1), kbRoot.k("N", "", 1),
                kbRoot.k("M", "", 1), kbRoot.k(",", ";", 1), kbRoot.k(".", ":", 1), kbRoot.k("-", "_", 1),
                kbRoot.k("Shift", "", 2.75)
            ],
            bottomRow
        ]
    }

    Layout.fillWidth: true
    implicitHeight: kbCol.implicitHeight + 24
    radius: 14
    color: AetherBridge.themeMode === "light"
        ? Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.72)
        : Qt.rgba(AetherBridge.surfaceColor.r * 0.65, AetherBridge.surfaceColor.g * 0.65, AetherBridge.surfaceColor.b * 0.72, 0.76)
    border.width: 1
    border.color: AetherBridge.outline

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        anchors.topMargin: 1
        height: 1
        color: AetherBridge.specularHighlight
    }

    ColumnLayout {
        id: kbCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 12
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Text {
                text: AetherI18n.t("keyboard_preview_title")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.weight: Font.DemiBold
                font.letterSpacing: 0.4
            }

            Item { Layout.fillWidth: true }

            Rectangle {
                implicitWidth: layoutTagText.implicitWidth + 12
                implicitHeight: 19
                radius: 9
                color: AetherBridge.primarySubtle
                border.width: 1
                border.color: AetherBridge.primary

                Text {
                    id: layoutTagText
                    anchors.centerIn: parent
                    text: kbRoot.layoutBadge
                    color: AetherBridge.accentLabel
                    font.pixelSize: 9
                    font.bold: true
                }
            }

            Rectangle {
                implicitWidth: geomTagText.implicitWidth + 12
                implicitHeight: 19
                radius: 9
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    id: geomTagText
                    anchors.centerIn: parent
                    text: kbRoot.geometryBadge
                    color: AetherBridge.onSurface
                    font.pixelSize: 9
                    font.weight: Font.DemiBold
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 4

            Repeater {
                model: kbRoot.keyRows

                RowLayout {
                    id: keyRow
                    required property var modelData
                    required property int index

                    Layout.fillWidth: true
                    spacing: 4

                    Repeater {
                        model: keyRow.modelData

                        Rectangle {
                            id: keycap
                            required property var modelData
                            readonly property bool isAccent: Boolean(keycap.modelData.a)
                            readonly property string mainGlyph: String(keycap.modelData.l || "")
                            readonly property string subGlyph: String(keycap.modelData.s || "")
                            readonly property real units: Number(keycap.modelData.u || 1.0)

                            Layout.fillWidth: true
                            Layout.preferredWidth: Math.max(18, Math.round(keycap.units * 40))
                            implicitHeight: 28
                            radius: 6
                            color: keycap.isAccent
                                ? Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, AetherBridge.themeMode === "light" ? 0.22 : 0.24)
                                : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: keycap.isAccent
                                ? Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.72)
                                : AetherBridge.outline

                            Behavior on color {
                                ColorAnimation { duration: Math.min(180, AetherBridge.effectiveMotionMs) }
                            }
                            Behavior on border.color {
                                ColorAnimation { duration: Math.min(180, AetherBridge.effectiveMotionMs) }
                            }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.leftMargin: 3
                                anchors.rightMargin: 3
                                anchors.topMargin: 1
                                height: 1
                                color: AetherBridge.specularHighlight
                                opacity: 0.65
                            }

                            Text {
                                visible: keycap.subGlyph.length > 0
                                anchors.top: parent.top
                                anchors.right: parent.right
                                anchors.topMargin: 2
                                anchors.rightMargin: 4
                                text: keycap.subGlyph
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 7
                                font.weight: Font.Medium
                            }

                            Text {
                                anchors.centerIn: parent
                                anchors.verticalCenterOffset: keycap.subGlyph.length > 0 ? 3 : 0
                                text: keycap.mainGlyph
                                color: keycap.isAccent ? AetherBridge.accentLabel : AetherBridge.onSurface
                                font.pixelSize: keycap.mainGlyph.length > 2 ? 8 : 10
                                font.weight: keycap.isAccent ? Font.Bold : Font.DemiBold
                                elide: Text.ElideRight
                            }
                        }
                    }
                }
            }
        }
    }
}
