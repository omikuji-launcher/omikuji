import QtQuick
import omikuji 1.0

Rectangle {
    id: chip

    property string controllerKind: "xbox"
    property string button: ""
    property color glyphColor: Theme.text
    property bool danger: false

    readonly property var _glyph: PadFaces.glyph(controllerKind, button)
    readonly property string _icon: _glyph.icon || ""

    width: Math.round(Theme.consoleType.micro.size * 1.75)
    height: width
    radius: width / 2
    color: Theme.surface
    border.width: 1
    border.color: danger ? Theme.error : Theme.alpha(Theme.text, 0.15)

    SvgIcon {
        anchors.centerIn: parent
        visible: chip._icon !== ""
        name: chip._icon
        fillable: false
        size: Math.round(chip.width * 0.6)
        color: chip.glyphColor
    }

    Text {
        id: letter
        visible: chip._icon === ""
        text: chip._glyph.text || ""
        color: chip.glyphColor
        font.pixelSize: Theme.consoleType.micro.size
        font.weight: Font.Bold
        x: (chip.width - ink.tightBoundingRect.width) / 2 - ink.tightBoundingRect.x
        y: chip.height / 2 - letter.baselineOffset - ink.tightBoundingRect.y - ink.tightBoundingRect.height / 2

        TextMetrics {
            id: ink
            font: letter.font
            text: letter.text
        }
    }
}
