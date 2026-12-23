import QtQuick
import omikuji 1.0

Item {
    id: root

    property color accentColor: Theme.accent
    property bool animated: true

    implicitWidth: 176
    implicitHeight: 145

    property real _breath: 0

    SequentialAnimation on _breath {
        running: root.animated && root.visible
        loops: Animation.Infinite
        NumberAnimation { to: 1; duration: 1900; easing.type: Easing.InOutSine }
        NumberAnimation { to: 0; duration: 2300; easing.type: Easing.InOutSine }
    }

    PosedSpirit {
        id: spirit

        anchors.fill: parent
        accentColor: root.accentColor
        animated: root.animated
        blindfold: 1

        transform: Scale {
            origin.x: spirit.width / 2
            origin.y: spirit.height * 0.85
            xScale: 1 - root._breath * 0.008
            yScale: 1 + root._breath * 0.022
        }
    }
}
