pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: btn

    property string icon: ""
    property int size: 28
    property bool rounded: false
    property bool danger: false
    property bool tonal: false
    property bool squircle: false
    property string tooltip: ""
    // blocked: looks disabled and swallows clicks but still hovers, Item.enabled would kill hover events
    property bool blocked: false

    readonly property int _size: Theme.scaled(size)
    readonly property int iconSize: Math.round(_size * 0.55)
    readonly property bool hovered: hoverArea.containsMouse
    readonly property bool lit: hovered || InputMode.keyFocus(btn)

    readonly property color fill: {
        if (btn.tonal)
            return Theme.alpha(Theme.secondary, hoverArea.containsPress ? 0.28
                : btn.lit ? 0.20 : 0.13)
        if (hoverArea.containsPress)
            return btn.danger ? Theme.alpha(Theme.error, 0.28) : Theme.statePressed
        if (btn.lit)
            return btn.danger ? Theme.alpha(Theme.error, 0.18) : Theme.stateHover
        return Theme.alpha(Theme.text, 0)
    }

    signal clicked()

    width: _size
    height: _size

    opacity: blocked ? 0.35 : 1.0
    Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }

    readonly property bool navigable: !blocked
    readonly property real navRingRadius: rounded ? _size / 2 : (squircle ? Theme.radius.md : 8)
    function navActivate() { clicked() }

    Item {
        anchors.fill: parent
        scale: hoverArea.containsPress ? 0.9 : 1.0

        Behavior on scale {
            NumberAnimation { duration: Theme.dur.xs; easing.type: Theme.ease.standard }
        }

        Rectangle {
            anchors.fill: parent
            visible: !btn.squircle
            radius: btn.rounded ? btn._size / 2 : 8
            color: btn.fill

            Behavior on color {
                ColorAnimation { duration: Theme.dur.xs }
            }
        }

        Squircle {
            anchors.fill: parent
            visible: btn.squircle
            radius: btn.rounded ? btn._size / 2 : Theme.radius.md
            fillColor: btn.fill

            Behavior on fillColor {
                ColorAnimation { duration: Theme.dur.xs }
            }
        }
    }

    SvgIcon {
        anchors.centerIn: parent
        name: btn.icon
        size: btn.iconSize
        color: btn.tonal ? Theme.secondary
            : btn.lit ? (btn.danger ? Theme.error : Theme.iconHover)
            : Theme.icon

        Behavior on color {
            ColorAnimation { duration: Theme.dur.xs }
        }
    }

    MouseArea {
        id: hoverArea
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: btn.blocked ? Qt.ForbiddenCursor : Qt.PointingHandCursor
        onClicked: {
            if (btn.blocked) return
            btn.clicked()
        }
    }

    Tooltip {
        text: btn.tooltip
        tipVisible: btn.tooltip !== "" && btn.lit
    }
}
