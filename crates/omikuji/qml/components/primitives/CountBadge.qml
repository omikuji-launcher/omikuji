import QtQuick
import omikuji 1.0

Rectangle {
    id: root

    required property int count

    height: label.implicitHeight + Theme.space.xs * 2
    width: Math.max(height, label.implicitWidth + Theme.space.md)
    radius: Theme.radius.pill
    color: Theme.accent

    Text {
        id: label
        anchors.centerIn: parent
        text: "+" + root.count
        color: Theme.accentText
        font.pixelSize: Theme.type.label.size
        font.weight: Theme.type.label.weight
    }
}
