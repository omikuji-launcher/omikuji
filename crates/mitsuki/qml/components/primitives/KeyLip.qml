import QtQuick
import QtQuick.Shapes
import mitsuki 1.0

Shape {
    id: root

    required property Rectangle face
    property color color: Theme.keyEdge(face.color)

    readonly property real _left: Math.min(face.bottomLeftRadius, face.height / 2)
    readonly property real _right: Math.min(face.bottomRightRadius, face.height / 2)

    width: face.width
    height: face.height
    preferredRendererType: Shape.CurveRenderer

    ShapePath {
        strokeColor: "transparent"
        fillColor: root.color
        startX: 0
        startY: root.height - root._left

        PathArc { x: root._left; y: root.height; radiusX: root._left; radiusY: root._left; direction: PathArc.Counterclockwise }
        PathLine { x: root.width - root._right; y: root.height }
        PathArc { x: root.width; y: root.height - root._right; radiusX: root._right; radiusY: root._right; direction: PathArc.Counterclockwise }
        PathLine { relativeX: 0; relativeY: Theme.keyDepth }
        PathArc { x: root.width - root._right; y: root.height + Theme.keyDepth; radiusX: root._right; radiusY: root._right }
        PathLine { x: root._left; y: root.height + Theme.keyDepth }
        PathArc { x: 0; y: root.height - root._left + Theme.keyDepth; radiusX: root._left; radiusY: root._left }
    }
}
