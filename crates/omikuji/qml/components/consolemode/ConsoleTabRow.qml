pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Row {
    id: tabs

    property var labels: []
    property int currentIndex: 0
    property string controllerKind: ""

    readonly property bool _bumpers: controllerKind !== "" && labels.length > 1

    signal tabClicked(int index)

    height: 50
    spacing: 26

    component Bumper: ConsolePadGlyph {
        visible: tabs._bumpers
        anchors.bottom: parent.bottom
        anchors.bottomMargin: (Theme.consoleType.title.size * 1.3 - height) / 2
        controllerKind: tabs.controllerKind
    }

    Bumper { button: "lb" }

    Repeater {
        model: tabs.labels
        delegate: Item {
            id: tab
            required property int index
            required property string modelData

            readonly property bool isSelected: tabs.currentIndex === index

            implicitWidth: label.implicitWidth * label.scale
            implicitHeight: tabs.height

            Text {
                id: label
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 2
                transformOrigin: Item.BottomLeft
                text: tab.modelData
                color: tab.isSelected ? Theme.text : Theme.textMuted
                font.pixelSize: Theme.consoleType.display.size
                font.weight: tab.isSelected ? Font.Bold : Font.Medium
                scale: tab.isSelected ? 1 : Theme.consoleType.title.size / Theme.consoleType.display.size

                Behavior on color { ColorAnimation { duration: Theme.dur.lg } }
                Behavior on scale { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: tabs.tabClicked(tab.index)
            }
        }
    }

    Bumper { button: "rb" }
}
