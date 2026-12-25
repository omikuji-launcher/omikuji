import QtQuick
import omikuji 1.0

Item {
    id: root

    property bool checked: false
    property bool indeterminate: false
    property bool round: false
    property int boxSize: 20

    readonly property int _box: Theme.scaled(boxSize)
    readonly property bool _on: checked || indeterminate
    readonly property color _outlineOff: Theme.alpha(Theme.text, 0.5)

    implicitWidth: _box
    implicitHeight: _box
    opacity: enabled ? 1 : 0.45

    Rectangle {
        id: box
        anchors.centerIn: parent
        width: root._box
        height: root._box
        radius: root.round ? root._box / 2 : Math.max(2, Math.round(root._box * 0.14))
        color: root._on ? Theme.accent : "transparent"
        border.width: 2
        border.color: root._on ? Theme.accent : root._outlineOff

        Behavior on color { ColorAnimation { duration: Theme.dur.md } }
        Behavior on border.color { ColorAnimation { duration: Theme.dur.md } }

        KeyLip {
            face: box
            opacity: root._on ? 1 : 0

            Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }
        }

        SvgIcon {
            anchors.centerIn: parent
            name: "check"
            size: root._box
            color: Theme.accentOn
            opacity: root.checked && !root.indeterminate && !root.round ? 1 : 0

            Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }
        }

        Rectangle {
            anchors.centerIn: parent
            width: Math.round(root._box * 0.4)
            height: width
            radius: width / 2
            color: Theme.accentOn
            opacity: root.round && root.checked ? 1 : 0

            Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }
        }

        Rectangle {
            anchors.centerIn: parent
            width: Math.round(root._box * 0.55)
            height: 2
            radius: 1
            color: Theme.accentOn
            opacity: root.indeterminate ? 1 : 0

            Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }
        }
    }
}
