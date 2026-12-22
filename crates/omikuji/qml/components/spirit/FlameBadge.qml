import QtQuick
import omikuji 1.0

SpiritFlame {
    id: root

    property bool shown: false

    anchors.top: parent.top
    anchors.right: parent.right
    anchors.topMargin: -13
    anchors.rightMargin: -10
    width: 20
    height: 26
    color: Theme.accent
    visible: shown
    scale: shown ? 1 : 0
    transformOrigin: Item.Bottom

    Behavior on scale {
        NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.emphasized; easing.overshoot: 1.6 }
    }
}
