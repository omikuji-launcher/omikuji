import QtQuick
import mitsuki 1.0

PressArea {
    id: root

    readonly property real trailingWidth: icon.width + Theme.space.lg * 2

    hoverEnabled: true
    ringRadius: Theme.radius.md

    Rectangle {
        anchors.fill: parent
        anchors.margins: Theme.space.xs
        radius: Theme.radius.sm
        color: root.containsMouse ? Theme.stateHover : "transparent"

        Behavior on color { ColorAnimation { duration: Theme.dur.md } }
    }

    IconTile {
        id: icon
        anchors.right: parent.right
        anchors.rightMargin: Theme.space.lg
        anchors.verticalCenter: parent.verticalCenter
        width: Theme.scaled(28)
        height: Theme.scaled(28)
        iconSize: 20
        icon: "chevron_left"
        rotation: 180
        opacity: root.containsMouse ? 1 : 0.8

        Behavior on opacity { NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard } }
    }
}
