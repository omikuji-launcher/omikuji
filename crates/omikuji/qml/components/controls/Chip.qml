import QtQuick
import omikuji 1.0

Squircle {
    id: root

    property alias text: label.text
    property alias fontSize: label.font.pixelSize
    property color tone: Theme.secondary
    property bool filled: false

    implicitWidth: label.implicitWidth + Theme.space.sm * 2
    implicitHeight: Math.max(18, label.implicitHeight + Theme.space.xs)
    width: implicitWidth
    height: implicitHeight
    radius: Theme.radius.xs
    fillColor: root.filled ? root.tone : Theme.alpha(root.tone, 0.16)

    Text {
        id: label
        anchors.centerIn: parent
        color: root.filled ? Theme.bg : root.tone
        font.pixelSize: Theme.type.micro.size
        font.weight: Font.DemiBold
        font.capitalization: Font.AllUppercase
        font.letterSpacing: 0.5
    }
}
