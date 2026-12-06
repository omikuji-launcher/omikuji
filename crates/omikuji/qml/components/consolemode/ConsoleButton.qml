import QtQuick
import omikuji 1.0

Item {
    id: button

    property string text: ""
    property var hints: [{ button: "south", label: text }]

    readonly property bool navigable: visible && enabled
    readonly property real navRingRadius: face.radius
    function navActivate() { clicked() }

    signal clicked()

    implicitWidth: Math.max(180, label.implicitWidth + 64)
    implicitHeight: 56
    opacity: enabled ? 1 : 0.4

    Rectangle {
        id: face
        anchors.fill: parent
        radius: Theme.radius.lg
        color: mouse.containsMouse ? Qt.lighter(Theme.accent, 1.08) : Theme.accent
        scale: mouse.containsPress ? 0.96 : 1.0
        Behavior on scale { NumberAnimation { duration: Theme.dur.sm; easing.type: Theme.ease.standard } }
    }

    Text {
        id: label
        anchors.centerIn: parent
        text: button.text
        color: Theme.accentOn
        font.pixelSize: Theme.consoleType.label.size
        font.weight: Font.DemiBold
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: button.clicked()
    }
}
