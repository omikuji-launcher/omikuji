import QtQuick
import mitsuki 1.0

Item {
    id: root

    property color tone: Theme.secondary
    property real radius: Theme.radius.sm

    Squircle {
        y: Theme.keyDepth
        width: parent.width
        height: parent.height
        radius: root.radius
        fillColor: Theme.keyEdge(face.fillColor)
    }

    Squircle {
        id: face
        anchors.fill: parent
        radius: root.radius
        fillColor: Theme.keyFace(root.tone)
    }
}
