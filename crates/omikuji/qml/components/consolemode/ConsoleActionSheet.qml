pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import omikuji 1.0
import "../lib/Nav.js" as Nav
import "../lib/MenuItems.js" as MenuItems

Item {
    id: sheet

    property string controllerKind: "xbox"
    property bool shown: false

    property var _build: null
    property var _path: []
    property int _revision: 0
    property int _keyIndex: -1
    property bool _shiftDown: false
    property Item _returnTo: null

    readonly property var _items: {
        _revision
        let items = _build ? _build() : []
        for (const i of _path) items = items[i] ? items[i].submenu || [] : []
        return items
    }
    readonly property bool _nested: _path.length > 0

    readonly property real rowHeight: Math.round(Theme.consoleType.subtitle.size * 2.6)
    readonly property real minRowWidth: 420
    readonly property real maxLabelWidth: width * 0.5 - Theme.space.xl * 2

    readonly property var hints: {
        const out = [{ button: "south", label: qsTr("Select") }]
        if (MenuItems.hasShift(_items)) out.push({ button: "lt", label: qsTr("Shift") })
        out.push({ button: "east", label: _nested ? qsTr("Back") : qsTr("Close") })
        return out
    }

    signal itemClicked(string action, var value)

    function open(build) {
        _returnTo = Window.window ? Window.window.activeFocusItem : null
        _shiftDown = false
        _build = build
        _path = []
        _revision++
        _keyIndex = MenuItems.step(_items, -1, 1)
        shown = true
        OverlayStack.push(sheet)
        panel.forceActiveFocus()
    }

    function close() {
        shown = false
        OverlayStack.pop(sheet)
        if (_returnTo) _returnTo.forceActiveFocus()
        _returnTo = null
    }

    Component.onDestruction: OverlayStack.pop(sheet)

    function _enter(index) {
        _path = _path.concat([index])
        const selected = _items.findIndex(item => item.checked === true)
        _keyIndex = selected >= 0 ? selected : MenuItems.step(_items, -1, 1)
    }

    function _back() {
        if (!_nested) {
            close()
            return
        }
        _keyIndex = _path[_path.length - 1]
        _path = _path.slice(0, -1)
    }

    function _activate(index) {
        const item = _items[index]
        if (!MenuItems.selectable(item)) return
        if (item.submenu) {
            _enter(index)
            return
        }
        const action = MenuItems.action(item, _shiftDown)
        if (item.keepOpen) {
            itemClicked(action, item.value)
            _revision++
            return
        }
        close()
        itemClicked(action, item.value)
    }

    opacity: shown ? 1 : 0
    visible: opacity > 0.01
    Behavior on opacity { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }

    Rectangle {
        anchors.fill: parent
        color: Theme.scrim
    }

    MouseArea {
        anchors.fill: parent
        onClicked: sheet.close()
    }

    SizeMorph {
        id: morph
        animated: sheet.opacity >= 1
        targetWidth: list.width + Theme.space.md * 2
        targetHeight: list.height + Theme.space.md * 2
    }

    RectangularShadow {
        anchors.fill: panel
        anchors.topMargin: 6
        anchors.bottomMargin: -6
        blur: 32
        radius: Theme.radius.lg
        color: Theme.shadow
        scale: panel.scale
    }

    Squircle {
        id: panel
        anchors.centerIn: parent
        width: morph.width
        height: morph.height
        radius: Theme.radius.lg
        fillColor: Theme.consolePanel
        scale: sheet.shown ? 1 : 0.94
        focus: true
        Behavior on scale { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }

        Keys.onPressed: (event) => {
            event.accepted = true
            switch (event.key) {
            case Qt.Key_Up: sheet._keyIndex = MenuItems.step(sheet._items, sheet._keyIndex, -1); break
            case Qt.Key_Down: sheet._keyIndex = MenuItems.step(sheet._items, sheet._keyIndex, 1); break
            case Qt.Key_Right:
                if (sheet._keyIndex >= 0 && sheet._items[sheet._keyIndex].submenu) sheet._activate(sheet._keyIndex)
                break
            case Qt.Key_Left:
            case Qt.Key_Escape: sheet._back(); break
            case Qt.Key_Shift: sheet._shiftDown = true; break
            case Qt.Key_Backtab: sheet._shiftDown = !sheet._shiftDown; break
            default: if (Nav.isActivate(event)) sheet._activate(sheet._keyIndex)
            }
        }
        Keys.onReleased: (event) => { if (event.key === Qt.Key_Shift) sheet._shiftDown = false }

        MouseArea {
            anchors.fill: parent
        }

        Item {
            anchors.fill: parent
            clip: true

            Column {
                id: list
                x: Theme.space.md
                y: Theme.space.md

                Repeater {
                    model: sheet._items

                    delegate: Item {
                        id: row
                        required property var modelData
                        required property int index

                        readonly property bool focused: sheet._keyIndex === index
                        readonly property real naturalWidth: label.width + Theme.space.xl * 2 + (trailing.width > 0 ? trailing.width + Theme.space.xl : 0)

                        width: Math.max(naturalWidth, sheet.minRowWidth)
                        height: modelData.separator ? Theme.space.md * 2 + 1 : sheet.rowHeight

                        Rectangle {
                            visible: !!row.modelData.separator
                            anchors.verticalCenter: parent.verticalCenter
                            x: Theme.space.xl
                            width: list.width - Theme.space.xl * 2
                            height: 1
                            color: Theme.separator
                        }

                        Rectangle {
                            visible: !row.modelData.separator
                            width: list.width
                            height: parent.height
                            radius: Theme.radius.md
                            color: row.focused && !row.modelData.disabled
                                ? MenuItems.highlightColor(row.modelData, Theme)
                                : "transparent"
                            Behavior on color { ColorAnimation { duration: Theme.dur.xs } }
                        }

                        Text {
                            id: label
                            visible: !row.modelData.separator
                            x: Theme.space.xl
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.min(implicitWidth, sheet.maxLabelWidth)
                            elide: Text.ElideRight
                            text: MenuItems.label(row.modelData, sheet._shiftDown && row.focused)
                            color: MenuItems.textColor(row.modelData, Theme)
                            font.pixelSize: Theme.consoleType.subtitle.size
                            font.weight: Font.Medium
                        }

                        Row {
                            id: trailing
                            x: list.width - Theme.space.xl - width
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: Theme.space.sm

                            readonly property real glyphSize: Math.round(Theme.consoleType.subtitle.size * 1.1)

                            Text {
                                visible: !!row.modelData.detail
                                anchors.verticalCenter: parent.verticalCenter
                                text: row.modelData.detail || ""
                                color: Theme.textMuted
                                font.pixelSize: Theme.consoleType.label.size
                            }

                            SvgIcon {
                                visible: name !== ""
                                anchors.verticalCenter: parent.verticalCenter
                                name: MenuItems.checkIcon(row.modelData)
                                size: trailing.glyphSize
                                color: Theme.accent
                            }

                            SvgIcon {
                                visible: !!row.modelData.submenu
                                anchors.verticalCenter: parent.verticalCenter
                                name: "chevron_left"
                                size: trailing.glyphSize
                                color: Theme.textMuted
                                rotation: 180
                            }
                        }

                        MouseArea {
                            enabled: !row.modelData.separator
                            width: list.width
                            height: parent.height
                            hoverEnabled: true
                            cursorShape: row.modelData.disabled ? Qt.ArrowCursor : Qt.PointingHandCursor
                            onEntered: if (!InputMode.keyboard && MenuItems.selectable(row.modelData)) sheet._keyIndex = row.index
                            onClicked: sheet._activate(row.index)
                        }
                    }
                }
            }
        }
    }

    ConsoleHintBar {
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottomMargin: 28
        controllerKind: sheet.controllerKind
        hints: sheet.hints
    }
}
