import QtQuick
import omikuji 1.0

Item {
    id: key

    property string label: ""
    property bool isFocused: false
    property bool latched: false
    property real unit: 44
    property real gap: 5
    property real span: 1
    property int fontSize: Theme.consoleType.micro.size

    signal tapped()

    width: unit * span + gap * Math.max(Math.ceil(span) - 1, 0)
    height: unit

    Rectangle {
        anchors.fill: parent
        radius: Theme.radius.sm
        color: key.isFocused ? Theme.accent
            : key.latched ? Theme.alpha(Theme.accent, 0.35)
            : keyMouse.containsMouse ? Qt.darker(Theme.surface, 1.15)
            : Qt.darker(Theme.surface, 1.25)
        scale: keyMouse.containsPress ? 0.95 : 1.0
        Behavior on color { ColorAnimation { duration: Theme.dur.sm } }
        Behavior on scale { NumberAnimation { duration: Theme.dur.xs } }
    }

    Text {
        anchors.centerIn: parent
        text: key.label
        color: key.isFocused ? Theme.accentOn : Theme.text
        font.pixelSize: key.fontSize
        font.weight: Font.Medium
    }

    MouseArea {
        id: keyMouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: key.tapped()
    }
}
