pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: root

    property real hours: 0

    signal moved(real hours)

    readonly property bool navigable: true
    readonly property real navRingRadius: Theme.radius.sm
    readonly property bool focused: activeFocus || hoursBox.navFocusTarget.activeFocus || minutesBox.navFocusTarget.activeFocus
    readonly property int _wholeHours: Math.floor(hours)
    readonly property real _fraction: hours - _wholeHours

    property Item _editing: null

    function navActivate() { _editing = hoursBox }

    implicitWidth: minutesBox.x + minutesBox.width + minutesBox.suffixWidth
    implicitHeight: hoursBox.implicitHeight

    onActiveFocusChanged: if (!activeFocus) _editing = null

    Keys.onShortcutOverride: (event) => event.accepted = _editing !== null && event.key === Qt.Key_Escape

    Keys.onPressed: (event) => {
        event.accepted = _editing !== null
        if (!_editing) return
        switch (event.key) {
        case Qt.Key_Up: _editing.bump(1); break
        case Qt.Key_Down: _editing.bump(-1); break
        case Qt.Key_Left: _editing = hoursBox; break
        case Qt.Key_Right: _editing = minutesBox; break
        case Qt.Key_Return:
        case Qt.Key_Enter:
        case Qt.Key_Space:
        case Qt.Key_Escape: _editing = null; break
        case Qt.Key_Tab:
        case Qt.Key_Backtab:
            _editing = null
            event.accepted = false
            break
        }
    }

    M3SpinBox {
        id: hoursBox
        navigable: false
        highlighted: root._editing === hoursBox
        to: 99999
        value: root._wholeHours
        suffix: "h"
        onMoved: (val) => root.moved(val + root._fraction)
    }

    M3SpinBox {
        id: minutesBox
        navigable: false
        highlighted: root._editing === minutesBox
        x: hoursBox.width + hoursBox.suffixWidth + Theme.space.sm
        to: 59
        value: Math.min(59, Math.round(root._fraction * 60))
        suffix: "m"
        onMoved: (val) => root.moved(root._wholeHours + val / 60)
    }
}
