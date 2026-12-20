pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

FieldSurface {
    id: root

    property string icon: ""
    property bool blocked: false
    property string tooltip: ""

    readonly property bool hovered: mouse.containsMouse

    signal clicked()

    implicitWidth: Theme.scaled(44)
    implicitHeight: Theme.scaled(44)
    opacity: blocked ? 0.4 : 1.0
    focused: InputMode.keyFocus(root)

    readonly property bool navigable: !blocked
    function navActivate() { clicked() }

    Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }

    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        color: root.blocked ? "transparent"
              : mouse.containsPress ? Theme.statePressed
              : mouse.containsMouse ? Theme.stateHover
              : "transparent"

        Behavior on color { ColorAnimation { duration: Theme.dur.md } }
    }

    SvgIcon {
        anchors.centerIn: parent
        name: root.icon
        size: Theme.scaled(20)
        color: !root.blocked && mouse.containsMouse ? Theme.iconHover : Theme.icon

        Behavior on color { ColorAnimation { duration: Theme.dur.xs } }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: root.blocked ? Qt.ForbiddenCursor : Qt.PointingHandCursor
        onClicked: if (!root.blocked) root.clicked()
    }

    Tooltip {
        text: root.tooltip
        tipVisible: root.tooltip !== "" && root.hovered
    }
}
