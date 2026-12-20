pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import omikuji 1.0

Item {
    id: root

    property var tabs: []
    property int currentIndex: 0
    property color fill: Theme.surface

    signal selected(int index)

    property int _seenCount: 0

    Component.onCompleted: _seenCount = tabs.length
    onTabsChanged: Qt.callLater(() => _seenCount = tabs.length)

    readonly property int tabHeight: Theme.scaled(42)
    readonly property int inactiveDrop: Theme.space.xs
    readonly property int foot: Theme.radius.sm
    readonly property int overlap: 20
    readonly property int pad: Theme.space.lg
    readonly property int iconSize: Theme.scaled(20)

    implicitWidth: row.implicitWidth
    implicitHeight: tabHeight

    component TabShape: Shape {
        id: shape
        property color fill
        property color edge: "transparent"
        property bool leftFoot: true
        readonly property real r: Theme.radius.md
        readonly property real f: root.foot
        readonly property real lf: leftFoot ? f : 0

        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeWidth: shape.edge.a > 0 ? 1 : -1
            strokeColor: shape.edge
            fillColor: shape.fill
            startX: -shape.lf; startY: shape.height
            PathArc { x: 0; y: shape.height - shape.lf; radiusX: shape.lf; radiusY: shape.lf; direction: PathArc.Counterclockwise }
            PathLine { x: 0; y: shape.r }
            PathArc { x: shape.r; y: 0; radiusX: shape.r; radiusY: shape.r }
            PathLine { x: shape.width - shape.r; y: 0 }
            PathArc { x: shape.width; y: shape.r; radiusX: shape.r; radiusY: shape.r }
            PathLine { x: shape.width; y: shape.height - shape.f }
            PathArc { x: shape.width + shape.f; y: shape.height; radiusX: shape.f; radiusY: shape.f; direction: PathArc.Counterclockwise }
            PathLine { x: -shape.lf; y: shape.height }
        }
    }

    Row {
        id: row
        spacing: -root.overlap

        Repeater {
            model: root.tabs

            delegate: Item {
                id: tab

                required property var modelData
                required property int index
                readonly property bool active: index === root.currentIndex
                property real fullWidth: root.pad * 2 + root.iconSize + (active ? Theme.space.sm + label.implicitWidth : 0)
                property real appear: index < root._seenCount ? 1 : 0

                Component.onCompleted: appear = 1

                z: root.tabs.length - Math.abs(index - root.currentIndex)
                width: fullWidth * appear
                height: root.tabHeight
                opacity: appear

                Behavior on fullWidth { NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard } }
                Behavior on appear { BounceAnimation {} }

                TabShape {
                    leftFoot: tab.index > 0
                    y: tab.active ? 0 : root.inactiveDrop
                    width: tab.width
                    height: tab.height - y
                    fill: tab.active ? root.fill
                        : press.containsMouse ? Qt.tint(Theme.bg, Theme.alpha(Theme.text, 0.06))
                        : Theme.bg
                    edge: tab.active ? "transparent" : Theme.bgAlt
                }

                Item {
                    anchors.fill: parent
                    clip: true

                    Row {
                        x: root.pad
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.verticalCenterOffset: tab.active ? 0 : root.inactiveDrop / 2
                        spacing: Theme.space.sm

                        SvgIcon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: tab.modelData.icon + (tab.active ? "_fill" : "")
                            size: root.iconSize
                            color: tab.active ? Theme.accent : Theme.icon
                        }

                        Text {
                            id: label
                            anchors.verticalCenter: parent.verticalCenter
                            text: tab.modelData.label
                            color: Theme.accent
                            font.pixelSize: Theme.type.body.size
                            font.weight: Font.DemiBold
                            opacity: tab.active ? 1 : 0
                            Behavior on opacity { NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard } }
                        }
                    }
                }

                PressArea {
                    id: press
                    anchors.fill: parent
                    hoverEnabled: true
                    ringRadius: Theme.radius.md
                    onActivated: root.selected(tab.index)
                }

                Tooltip {
                    tipVisible: press.containsMouse && !tab.active
                    text: tab.modelData.label
                }
            }
        }
    }
}
