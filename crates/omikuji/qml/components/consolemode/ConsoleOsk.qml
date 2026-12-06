pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../lib/Nav.js" as Nav

Item {
    id: osk

    property Item target: null
    property string controllerKind: "xbox"
    property bool enhanced: false
    readonly property bool shown: target !== null

    function open(item) {
        target = item
        enhanced = false
        OverlayStack.push(osk)
        forceActiveFocus()
    }

    function close() {
        const item = target
        target = null
        OverlayStack.pop(osk)
        if (item) item.forceActiveFocus()
        return item
    }

    Component.onDestruction: OverlayStack.pop(osk)

    function _dropSelection() {
        if (target.selectedText.length > 0) target.remove(target.selectionStart, target.selectionEnd)
    }

    function type(ch) {
        _dropSelection()
        target.insert(target.cursorPosition, ch)
    }

    function backspace() {
        if (target.selectedText.length > 0) _dropSelection()
        else if (target.cursorPosition > 0) target.remove(target.cursorPosition - 1, target.cursorPosition)
    }

    function clear() {
        target.remove(0, target.length)
    }

    function erase() {
        if (enhanced) clear()
        else backspace()
    }

    function submit() {
        const item = close()
        if (item && typeof item.accepted === "function") item.accepted()
    }

    Keys.onPressed: (event) => {
        event.accepted = true
        const step = Nav.tabCycleStep(event)
        if (step < 0) osk.backspace()
        else if (step > 0) osk.submit()
        else if (event.text.length === 1 && event.text >= " ") osk.type(event.text)
        else switch (event.key) {
        case Qt.Key_Left: osk._moveAcross(-1); break
        case Qt.Key_Right: osk._moveAcross(1); break
        case Qt.Key_Up: osk._moveRows(-1); break
        case Qt.Key_Down: osk._moveRows(1); break
        case Qt.Key_Return:
        case Qt.Key_Enter: osk._press(osk.cursorRow, osk.cursorCol); break
        case Qt.Key_Backspace: osk.backspace(); break
        case Qt.Key_Escape: osk.close(); break
        case Qt.Key_Backtab: osk.enhanced = !osk.enhanced; break
        case Qt.Key_Q: osk.erase(); break
        case Qt.Key_F: osk.type(" "); break
        case Qt.Key_E: osk.submit(); break
        default: event.accepted = false
        }
    }

    function _letters(base, shifted) {
        return base.split("").map((ch, i) => ({ base: ch, shifted: shifted[i], span: 1 }))
    }

    readonly property var _rows: [
        _letters("`1234567890-=", "~!@#$%^&*()_+"),
        _letters("qwertyuiop[]\\", "QWERTYUIOP{}|"),
        _letters("asdfghjkl;'", "ASDFGHJKL:\""),
        _letters("zxcvbnm,./", "ZXCVBNM<>?"),
        [
            { label: qsTr("Backspace"), span: 2.5, act: () => osk.backspace() },
            { label: qsTr("Caps"), span: 2, act: () => osk.enhanced = !osk.enhanced, latch: true },
            { label: qsTr("Space"), span: 5, act: () => osk.type(" ") },
            { label: qsTr("Enter"), span: 2.5, act: () => osk.submit() }
        ]
    ]

    readonly property var hints: [
        { button: "west", label: enhanced ? qsTr("Clear") : qsTr("Delete") },
        { button: "north", label: qsTr("Space") },
        { button: "lt", label: qsTr("Caps") },
        { button: "east", label: qsTr("Close") }
    ]

    property int cursorRow: 1
    property int cursorCol: 0

    readonly property int keySize: 44
    readonly property int keySpacing: 5
    readonly property int padding: 28

    implicitWidth: Math.max(keys.width, hintBar.width) + padding * 2
    implicitHeight: keys.height + hintBar.height + padding * 3

    function _label(key) {
        return key.act ? key.label : (enhanced ? key.shifted : key.base)
    }

    function _press(row, col) {
        cursorRow = row
        cursorCol = col
        const key = _rows[row][col]
        if (key.act) key.act()
        else type(_label(key))
    }

    function _moveAcross(step) {
        const length = _rows[cursorRow].length
        cursorCol = (cursorCol + step + length) % length
    }

    function _keyCenter(row, col) {
        const item = rowRepeater.itemAt(row).keyAt(col)
        return item.mapToItem(osk, item.width / 2, 0).x
    }

    function _moveRows(step) {
        const x = _keyCenter(cursorRow, cursorCol)
        const row = (cursorRow + step + _rows.length) % _rows.length
        let best = 0
        for (let col = 1; col < _rows[row].length; col++) {
            if (Math.abs(_keyCenter(row, col) - x) < Math.abs(_keyCenter(row, best) - x)) best = col
        }
        cursorRow = row
        cursorCol = best
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.consolePanel
        radius: Theme.radius.lg
    }

    Column {
        id: keys
        x: osk.padding
        y: osk.padding
        spacing: osk.keySpacing

        Repeater {
            id: rowRepeater
            model: osk._rows

            delegate: Row {
                id: keyRow
                required property var modelData
                required property int index

                function keyAt(col) { return keyRepeater.itemAt(col) }

                anchors.horizontalCenter: parent.horizontalCenter
                spacing: osk.keySpacing

                Repeater {
                    id: keyRepeater
                    model: keyRow.modelData

                    delegate: ConsoleOskKey {
                        required property var modelData
                        required property int index
                        unit: osk.keySize
                        gap: osk.keySpacing
                        span: modelData.span
                        label: osk._label(modelData)
                        fontSize: modelData.act ? Theme.consoleType.micro.size : Theme.consoleType.caption.size
                        latched: modelData.latch === true && osk.enhanced
                        isFocused: keyRow.index === osk.cursorRow && index === osk.cursorCol
                        onTapped: osk._press(keyRow.index, index)
                    }
                }
            }
        }
    }

    ConsoleHintBar {
        id: hintBar
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: osk.padding
        controllerKind: osk.controllerKind
        hints: osk.hints
    }
}
