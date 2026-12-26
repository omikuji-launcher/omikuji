pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

Item {
    id: root

    property string text: ""
    property int iconSize: 14

    implicitWidth: Theme.scaled(iconSize)
    implicitHeight: Theme.scaled(iconSize)

    SvgIcon {
        anchors.centerIn: parent
        name: "info"
        size: Theme.scaled(root.iconSize)
        color: hover.hovered ? Theme.icon : Theme.textMuted

        Behavior on color {
            ColorAnimation { duration: Theme.dur.md }
        }
    }

    HoverHandler {
        id: hover
        cursorShape: Qt.WhatsThisCursor
    }

    Tooltip {
        text: root.text
        tipVisible: hover.hovered
        showDelay: 0
    }
}
