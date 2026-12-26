import QtQuick
import mitsuki 1.0

Rectangle {
    id: surface

    property bool focused: false
    property bool squareRight: false

    radius: Theme.radius.sm
    topRightRadius: squareRight ? 0 : radius
    bottomRightRadius: squareRight ? 0 : radius
    color: focused ? Theme.fieldBgFocus : Theme.fieldBg

    Behavior on color { ColorAnimation { duration: Theme.dur.md } }

    KeyLip {
        face: surface
        color: Theme.fieldLip
    }

    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        topRightRadius: surface.topRightRadius
        bottomRightRadius: surface.bottomRightRadius
        color: "transparent"
        border.width: 2
        border.color: Theme.accent
        opacity: parent.focused ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }
    }
}
