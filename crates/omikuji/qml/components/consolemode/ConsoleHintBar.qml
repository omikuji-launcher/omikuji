pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Row {
    id: bar

    property string controllerKind: "xbox"
    property var hints: []

    function _toneColor(tone, idle) {
        switch (tone) {
        case "danger": return Theme.error
        case "muted": return Theme.textFaint
        }
        return idle
    }

    spacing: 28

    Repeater {
        model: bar.hints
        delegate: Row {
            id: hint
            required property var modelData
            spacing: 8

            ConsolePadGlyph {
                anchors.verticalCenter: parent.verticalCenter
                controllerKind: bar.controllerKind
                button: hint.modelData.button
                glyphColor: bar._toneColor(hint.modelData.tone, Theme.text)
                danger: hint.modelData.tone === "danger"
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: hint.modelData.label
                color: bar._toneColor(hint.modelData.tone, Theme.textMuted)
                font.pixelSize: Theme.consoleType.micro.size
                font.weight: Font.Medium
            }
        }
    }
}
