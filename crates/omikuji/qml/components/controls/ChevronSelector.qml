pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: root

    property var options: []
    property int currentIndex: 0
    property int chevronSize: 40

    signal selected(int index)

    readonly property real longestLabel: options.reduce((width, option) => Math.max(width, metrics.advanceWidth(option)), 0)

    implicitWidth: Math.ceil(longestLabel) + (previous.width + Theme.space.sm) * 2
    implicitHeight: previous.height

    readonly property bool navigable: options.length > 1
    readonly property real navRingRadius: Theme.radius.sm
    Keys.onPressed: (event) => {
        const direction = event.key === Qt.Key_Right ? 1 : (event.key === Qt.Key_Left ? -1 : 0)
        event.accepted = direction !== 0 && navigable
        if (event.accepted) step(direction)
    }

    function step(direction) {
        selected((currentIndex + direction + options.length) % options.length)
    }

    FontMetrics {
        id: metrics
        font: label.font
    }

    IconButton {
        id: previous
        anchors.left: parent.left
        visible: root.navigable
        icon: "chevron_left"
        size: root.chevronSize
        onClicked: root.step(-1)
    }

    Text {
        id: label
        anchors.left: previous.right
        anchors.right: next.left
        anchors.leftMargin: Theme.space.sm
        anchors.rightMargin: Theme.space.sm
        anchors.verticalCenter: parent.verticalCenter
        horizontalAlignment: Text.AlignHCenter
        elide: Text.ElideRight
        text: root.options[root.currentIndex] || ""
        color: Theme.text
        font.pixelSize: Theme.type.title.size
        font.weight: Theme.type.title.weight
    }

    IconButton {
        id: next
        anchors.right: parent.right
        visible: root.navigable
        icon: "chevron_left"
        size: root.chevronSize
        rotation: 180
        onClicked: root.step(1)
    }
}
