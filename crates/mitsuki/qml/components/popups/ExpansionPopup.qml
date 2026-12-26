import QtQuick
import mitsuki 1.0
import QtQuick.Controls
import "../lib/Format.js" as Format

Tooltip {
    id: root

    property var pieces: []
    property int activeIndex: -1
    property bool pieceActive: false

    readonly property string value: pieces.map(piece => piece.value).join("")

    function markup(piece, index) {
        const escaped = Format.escapeHtml(piece.value).replace(/ /g, "&nbsp;")
        return index === activeIndex ? '<font color="' + Theme.accent + '">' + escaped + '</font>' : escaped
    }

    tipVisible: value !== "" && (pieceActive || popupHover.hovered || valueText.selectedText !== "")
    hideDelay: 300
    closePolicy: Popup.CloseOnPressOutside
    implicitWidth: Math.min(Math.ceil(metrics.advanceWidth) + 1, maxLineWidth)
        + valueText.leftPadding + valueText.rightPadding
    implicitHeight: valueText.implicitHeight

    onActiveIndexChanged: {
        if (!visible) return
        close()
        open()
    }
    onValueChanged: if (value === "") close()
    onClosed: valueText.deselect()

    background: PopupSurface {
        readonly property color base: Theme.popup

        color: Qt.hsla(Math.max(0, base.hslHue), base.hslSaturation,
            base.hslLightness + (base.hslLightness > 0.5 ? -0.12 : 0.12), 1)
    }

    contentItem: PathText {
        id: valueText

        leftPadding: Theme.space.md
        rightPadding: Theme.space.md
        topPadding: Theme.space.sm
        bottomPadding: Theme.space.sm
        text: root.pieces.map(root.markup).join("")
        textFormat: TextEdit.RichText
        color: Theme.text

        Keys.onShortcutOverride: (event) => event.accepted = event.key === Qt.Key_Escape
        Keys.onEscapePressed: {
            root.parent.forceActiveFocus()
            root.close()
        }

        HoverHandler { id: popupHover }

        TextMetrics {
            id: metrics
            text: root.value
            font: valueText.font
        }
    }
}
