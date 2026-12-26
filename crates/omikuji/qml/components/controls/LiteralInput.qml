import QtQuick
import omikuji 1.0

TextInput {
    id: root

    property var resolver: null
    property int revision: 0
    property color textColor: Theme.text

    readonly property bool inlined: Theme.inlineLiterals && resolver !== null
        && echoMode === TextInput.Normal && !inputMethodComposing && text.indexOf("${") !== -1

    readonly property var pieces: {
        if (!inlined) return []
        let start = 0
        return text.split(/(\$\{[^}]*\})/).map((piece, i) => {
            const isLiteral = i % 2 === 1
            const value = isLiteral ? resolver(piece, revision) : piece
            const entry = { text: piece, start: start, value: value, resolved: isLiteral && value !== piece }
            start += piece.length
            return entry
        })
    }

    property int hoveredIndex: -1
    readonly property int cursorIndex: InputMode.keyFocus(root)
        ? pieces.findIndex(piece => piece.resolved && cursorPosition >= piece.start
            && cursorPosition <= piece.start + piece.text.length)
        : -1
    readonly property int activeIndex: hoveredIndex !== -1 ? hoveredIndex : cursorIndex

    onPiecesChanged: hoveredIndex = -1
    onActiveIndexChanged: if (activeIndex !== -1) popup.activeIndex = activeIndex

    color: inlined ? "transparent" : textColor
    verticalAlignment: TextInput.AlignVCenter
    font.pixelSize: Theme.type.body.size
    clip: true
    selectionColor: Theme.accent
    selectedTextColor: Theme.accentText
    cursorDelegate: inlined ? caret : null

    Component {
        id: caret

        Rectangle {
            id: bar

            property bool lit: true

            width: root.cursorRectangle.width
            color: root.textColor
            visible: root.cursorVisible && lit

            Timer {
                id: blink
                interval: Application.styleHints.cursorFlashTime / 2
                running: root.cursorVisible && interval > 0
                repeat: true
                onTriggered: bar.lit = !bar.lit
                onRunningChanged: bar.lit = true
            }

            Connections {
                target: root
                function onCursorRectangleChanged() {
                    bar.lit = true
                    if (blink.running) blink.restart()
                }
            }
        }
    }

    Repeater {
        id: repeater
        model: root.pieces

        Text {
            id: piece

            required property var modelData
            required property int index
            readonly property rect origin: {
                root.cursorRectangle
                root.width
                root.height
                return root.positionToRectangle(modelData.start)
            }

            x: origin.x
            y: origin.y
            z: -1
            text: modelData.text
            textFormat: Text.PlainText
            color: modelData.resolved ? Theme.accent : root.textColor
            font: root.font

            HoverHandler {
                enabled: piece.modelData.resolved
                onHoveredChanged: {
                    if (hovered) root.hoveredIndex = piece.index
                    else if (root.hoveredIndex === piece.index) root.hoveredIndex = -1
                }
            }
        }
    }

    ExpansionPopup {
        id: popup

        readonly property Item anchor: activeIndex < repeater.count ? repeater.itemAt(activeIndex) : null

        pieces: root.pieces
        pieceActive: root.activeIndex !== -1
        x: anchor ? anchor.x + (anchor.width - width) / 2 : 0
        y: (anchor ? anchor.y : 0) - height - gap
    }
}
