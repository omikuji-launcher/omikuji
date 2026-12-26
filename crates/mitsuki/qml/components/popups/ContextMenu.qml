pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0
import QtQuick.Controls
import QtQuick.Window
import "../lib/Nav.js" as Nav
import "../lib/MenuItems.js" as MenuItems
import "../lib/Placement.js" as Placement

Popup {
    id: root

    property var items: []
    property int itemWidth: 160
    // caller-supplied floor, long items still grow past it
    property int minWidth: 0
    property var avoid: []

    readonly property int edgeGap: 4
    readonly property int avoidGap: Theme.space.sm

    // CloseOnPressOutside eats thee click before it reaches the trigger, callers check lastClosedAt to skip an immediate reopen
    property double lastClosedAt: 0

    readonly property int _defaultClosePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    property int _submenuIndex: -1
    property int _submenuSide: 1
    property Item _submenuAnchor: null
    property var _submenu: null
    property bool _subCloseExpected: false

    // tracks shift for items that declare a shiftText/shiftAction variant
    property bool _shiftDown: false

    signal itemClicked(string action)
    signal navigateBack()

    property int _keyIndex: -1

    function _moveKey(step) {
        _keyIndex = MenuItems.step(items, _keyIndex, step)
        Nav.ensureVisible(menuFlick, itemRepeater.itemAt(_keyIndex), 0)
    }

    function _hover(index, row) {
        if (InputMode.keyboard) return
        _keyIndex = index
        if (items[index].submenu) _scheduleSubmenu(index, row)
        else _closeSubmenu()
    }

    function _activate(index, shiftHeld) {
        if (index < 0 || index >= items.length || !MenuItems.selectable(items[index])) return
        const it = items[index]
        if (it.submenu) {
            _openSubmenuNow(index, itemRepeater.itemAt(index))
            return
        }
        itemClicked(MenuItems.action(it, shiftHeld || _shiftDown))
        close()
    }

    padding: 8
    margins: 0
    width: itemWidth + padding * 2
    height: _computedHeight()
    focus: true

    readonly property real _maxHeight: parent && parent.Window.height > 0
        ? (parent.Window.height - edgeGap * 2) / Theme.uiScale
        : Infinity

    onClosed: {
        lastClosedAt = Date.now()
        closePolicy = _defaultClosePolicy
        _closeSubmenu()
    }

    onAboutToShow: {
        _shiftDown = false
        _keyIndex = -1
        menuFlick.contentY = 0
    }

    Component.onDestruction: {
        if (_submenu) _submenu.destroy()
    }

    onItemsChanged: Qt.callLater(calculateWidth)

    FontMetrics {
        id: labelMetrics
        font.pixelSize: Theme.type.label.size
    }

    function _rowWidth(item) {
        const label = Math.max(...[false, true].map(shifted => labelMetrics.advanceWidth(MenuItems.label(item, shifted))))
        return Math.ceil(label) + 24 + (item.submenu ? 24 : 0)
    }

    function calculateWidth() {
        const rows = items.filter(item => !item.separator).map(_rowWidth)
        itemWidth = Math.min(360, Math.max(minWidth > 0 ? minWidth : 160, ...rows))
    }

    onMinWidthChanged: calculateWidth()

    // sized before open() to avoid the top-left flash from implicit size resolution
    function _computedHeight() {
        let h = padding * 2
        for (let i = 0; i < items.length; i++) {
            h += items[i].separator ? 17 : 32
        }
        return Math.min(h, _maxHeight)
    }
    function _computedWidth() {
        calculateWidth()
        return itemWidth + padding * 2
    }

    // openers work in window coords (visual size = logical * zoom), popup x/y wants the parent frame, mixing the two caused the deep-nested corner bug
    function _moveTo(winX, winY) {
        let p = parent ? parent.mapFromItem(null, winX, winY) : Qt.point(winX, winY)
        x = p.x
        y = p.y
    }

    function _obstacles() {
        return avoid.filter(item => item.visible).map(item => item.mapToItem(null, Qt.rect(0, 0, item.width, item.height)))
    }

    function _windowArea(win) {
        return Qt.rect(edgeGap, edgeGap, win.width - edgeGap * 2, win.height - edgeGap * 2)
    }

    function openAbove(anchorItem) {
        if (!anchorItem) { open(); return }
        let win = anchorItem.Window.window
        let z = Theme.uiScale
        let w = _computedWidth() * z
        let h = _computedHeight() * z
        let a = anchorItem.mapToItem(null, anchorItem.width / 2, 0)
        let nx = a.x - w / 2
        let ny = a.y - h - 4
        if (win) {
            if (nx < 4) nx = 4
            if (nx + w > win.width - 4) nx = win.width - w - 4
            if (ny < 4) ny = 4
        }
        _moveTo(nx, ny)
        open()
    }

    function openAtCursor(winX, winY) {
        let anchorItem = parent || null
        let win = anchorItem ? anchorItem.Window.window : null
        let z = Theme.uiScale
        let w = _computedWidth() * z
        let h = _computedHeight() * z
        let spot = Qt.rect(winX + 4, winY + 4, w, h)
        if (win) spot = Placement.nearestFree(spot, _windowArea(win), _obstacles(), avoidGap)
        _moveTo(spot.x, spot.y)
        open()
    }

    function openBeside(anchorItem, side) {
        if (!anchorItem || !parent) { open(); return }
        let win = anchorItem.Window.window
        let z = Theme.uiScale
        let h = _computedHeight() * z
        let dx = side === -1 ? -_computedWidth() - padding + 4 : anchorItem.width + padding - 4
        let a = anchorItem.mapToItem(null, dx, -padding)
        let ny = a.y
        if (win) {
            let overflow = ny + h - (win.height - 4)
            if (overflow > 0) ny -= overflow
        }
        _moveTo(a.x, Math.max(4, ny))
        open()
    }

    Timer {
        id: submenuOpenTimer
        interval: 150
        onTriggered: root._openSubmenu()
    }

    function _scheduleSubmenu(index, row) {
        _submenuAnchor = row
        if (_submenuIndex === index) return
        _submenuSide = 1
        _submenuIndex = index
        submenuOpenTimer.restart()
    }

    function _openSubmenuNow(index, row) {
        submenuOpenTimer.stop()
        _submenuIndex = index
        _submenuAnchor = row
        _openSubmenu()
    }

    function _closeSubmenu() {
        submenuOpenTimer.stop()
        _submenuIndex = -1
        if (_submenu && _submenu.visible) {
            _subCloseExpected = true
            if (visible && _submenu.activeFocus) contentItem.forceActiveFocus()
            _submenu.close()
        }
    }

    function _openSubmenu() {
        if (_submenuIndex < 0 || !_submenuAnchor || !items[_submenuIndex] || !items[_submenuIndex].submenu) return
        let sub = _ensureSubmenu()
        if (!sub) return
        const next = items[_submenuIndex].submenu
        if (sub.visible && sub.items !== next) {
            if (sub.activeFocus) contentItem.forceActiveFocus()
            sub.close()
        }
        sub.items = next
        sub.avoid = avoid
        let w = sub._computedWidth() * Theme.uiScale
        let h = sub._computedHeight() * Theme.uiScale
        let win = _submenuAnchor.Window.window
        let right = _submenuAnchor.mapToItem(null, _submenuAnchor.width + padding - 4, -padding)
        let spot = Qt.rect(right.x, right.y, w, h)
        if (win) spot.y = Placement.clampInto(spot, _windowArea(win)).y
        _submenuSide = !win || Placement.isFree(spot, _windowArea(win), _obstacles()) ? 1 : -1
        sub.openBeside(_submenuAnchor, _submenuSide)
    }

    function _ensureSubmenu() {
        if (_submenu) return _submenu
        let comp = Qt.createComponent("ContextMenu.qml")
        if (comp.status !== Component.Ready) {
            console.warn("ContextMenu: submenu component failed:", comp.errorString())
            return null
        }
        _submenu = comp.createObject(parent)
        _submenu.itemClicked.connect(function(action) {
            root.itemClicked(action)
            root.close()
        })
        _submenu.navigateBack.connect(root._closeSubmenu)
        return _submenu
    }

    Connections {
        target: root._submenu
        function onOpened() { root.closePolicy = Popup.NoAutoClose }
        function onClosed() {
            root.closePolicy = root._defaultClosePolicy
            root._submenuIndex = -1
            if (!root._subCloseExpected) root.close()
            root._subCloseExpected = false
        }
    }

    background: PopupSurface {}

    PopupZoom { target: root }

    PopupFocusReturn { popup: root }

    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.dur.sm; easing.type: Theme.ease.standard }
        NumberAnimation { property: "scale"; from: 0.95; to: 1; duration: Theme.dur.sm; easing.type: Theme.ease.standard }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Theme.dur.xs }
        NumberAnimation { property: "scale"; from: 1; to: 0.98; duration: Theme.dur.xs }
    }

    contentItem: Item {
        focus: true

        Keys.onPressed: (event) => {
            event.accepted = true
            switch (event.key) {
            case Qt.Key_Shift: root._shiftDown = true; break
            case Qt.Key_Down: root._moveKey(1); break
            case Qt.Key_Up: root._moveKey(-1); break
            case Qt.Key_Right:
                if (root._keyIndex >= 0 && root.items[root._keyIndex].submenu) root._activate(root._keyIndex, false)
                break
            case Qt.Key_Left: root.navigateBack(); break
            case Qt.Key_Backtab:
                event.accepted = Nav.isPadKey(event)
                if (event.accepted) root._shiftDown = !root._shiftDown
                break
            default:
                event.accepted = Nav.isActivate(event)
                if (event.accepted) root._activate(root._keyIndex, (event.modifiers & Qt.ShiftModifier) !== 0)
            }
        }
        Keys.onReleased: (event) => { if (event.key === Qt.Key_Shift) root._shiftDown = false }

        Flickable {
            id: menuFlick
            anchors.fill: parent
            contentWidth: width
            contentHeight: menuColumn.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height

            Column {
                id: menuColumn
                width: root.itemWidth

                Repeater {
                    id: itemRepeater
                    model: root.items

                    delegate: Loader {
                        id: itemLoader
                        required property var modelData
                        required property int index

                        sourceComponent: modelData.separator ? separatorComponent : menuItemComponent

                        Component {
                            id: menuItemComponent
                            Rectangle {
                                width: root.itemWidth
                                height: 32
                                radius: Theme.radius.sm
                                color: root._keyIndex === itemLoader.index && !itemLoader.modelData.disabled
                                    ? MenuItems.highlightColor(itemLoader.modelData, Theme)
                                    : "transparent"

                                Behavior on color {
                                    ColorAnimation { duration: Theme.dur.xs }
                                }

                                Text {
                                    id: itemText
                                    anchors.left: parent.left
                                    anchors.leftMargin: 12
                                    anchors.right: parent.right
                                    anchors.rightMargin: itemLoader.modelData.submenu ? 36 : 12
                                    anchors.verticalCenter: parent.verticalCenter
                                    elide: Text.ElideRight
                                    text: MenuItems.label(itemLoader.modelData, root._shiftDown && root._keyIndex === itemLoader.index)
                                    color: MenuItems.textColor(itemLoader.modelData, Theme)
                                    font.pixelSize: Theme.type.label.size
                                }

                                SvgIcon {
                                    visible: !!itemLoader.modelData.submenu
                                    anchors.right: parent.right
                                    anchors.rightMargin: 8
                                    anchors.verticalCenter: parent.verticalCenter
                                    name: "chevron_left"
                                    size: 16
                                    color: Theme.textMuted
                                    rotation: root._submenuIndex === itemLoader.index && root._submenuSide === -1 ? 0 : 180

                                    Behavior on rotation {
                                        NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard }
                                    }
                                }

                                MouseArea {
                                    id: hoverArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: itemLoader.modelData.disabled ? Qt.ArrowCursor : Qt.PointingHandCursor
                                    onEntered: root._hover(itemLoader.index, parent)
                                    onExited: if (!InputMode.keyboard && root._keyIndex === itemLoader.index) root._keyIndex = -1
                                    onPositionChanged: (mouse) => {
                                        root._hover(itemLoader.index, parent)
                                        root._shiftDown = (mouse.modifiers & Qt.ShiftModifier) !== 0
                                    }
                                    onClicked: (mouse) => root._activate(itemLoader.index, (mouse.modifiers & Qt.ShiftModifier) !== 0)
                                }

                                Tooltip {
                                    text: itemLoader.modelData.tooltip || ""
                                    tipVisible: text !== "" && hoverArea.containsMouse
                                }
                            }
                        }

                        Component {
                            id: separatorComponent
                            Rectangle {
                                width: root.itemWidth
                                height: 17
                                color: "transparent"

                                Rectangle {
                                    anchors.centerIn: parent
                                    width: parent.width - 24
                                    height: 1
                                    color: Theme.separator
                                }
                            }
                        }
                    }
                }
            }
        }

        ScrollEdgeFade {
            anchors.fill: parent
            anchors.margins: -root.padding
            flickable: menuFlick
            fade: false
        }
    }
}
