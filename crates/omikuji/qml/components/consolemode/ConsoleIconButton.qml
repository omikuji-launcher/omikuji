pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: button

    default property alias content: face.data
    readonly property bool hovered: mouse.containsMouse
    property var hints: []
    property color faceColor: Theme.surface
    property string icon: ""
    property real iconSize: 22
    property bool active: false
    property color iconColor: hovered || active ? Theme.iconHover : Theme.icon

    readonly property bool navigable: visible && enabled
    readonly property real navRingRadius: face.radius
    function navActivate() { clicked() }

    signal clicked()

    implicitWidth: 40
    implicitHeight: 40

    scale: mouse.containsPress ? 0.94 : (mouse.containsMouse ? 1.05 : 1.0)
    Behavior on scale { NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard } }

    Rectangle {
        id: face
        anchors.fill: parent
        color: button.faceColor
        radius: Theme.radius.md

        SvgIcon {
            visible: name !== ""
            anchors.centerIn: parent
            name: button.icon
            size: button.iconSize
            color: button.iconColor
        }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: button.clicked()
    }
}
