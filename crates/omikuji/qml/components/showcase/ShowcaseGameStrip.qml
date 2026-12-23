pragma ComponentBehavior: Bound

import QtQuick
import QtQml.Models
import omikuji 1.0
import "../lib/CategoryFilter.js" as CF
import "../lib/Nav.js" as Nav

ShowcasePanel {
    id: root

    required property var gameModel
    required property var actions
    required property var appSettings
    property var menuObstacles: []
    property real availableHeight: 0
    property int maxTiles: 8

    readonly property int tileSize: 48
    readonly property int step: tileSize + list.spacing
    readonly property int shownTiles: Math.max(0, Math.min(list.count, maxTiles,
        Math.floor((availableHeight - padding * 2 - list.y - addButton.height) / step)))
    readonly property bool reorderActive: appSettings.cardSort === "custom"
    readonly property string currentBanner: list.currentItem ? list.currentItem.banner : ""
    readonly property string currentBackground: list.currentItem ? list.currentItem.background : ""

    signal addClicked()
    signal menuRequested(int index, real x, real y)

    width: tileSize + padding * 2
    height: list.y + list.height + addButton.anchors.topMargin + addButton.height + padding * 2

    function matchedIds() {
        const out = []
        for (let i = 0; i < filtered.matched.count; i++) out.push(filtered.matched.get(i).model.gameId)
        return out
    }

    function focusList() { list.forceActiveFocus() }

    function liftCurrent() {
        if (root.reorderActive && list.currentItem) root._lift(list.currentItem)
    }

    property Item _held: null
    property var _group: []
    property int _dropIndex: -1
    property bool _dragging: false
    property real _grabY: 0
    property real _pointerY: 0
    readonly property real _scrolled: list.contentY - list.originY

    function _lift(tile) {
        root._held = tile
        root._group = root._batched(tile.gameId) ? root.actions.selectedIdsInOrder() : [tile.gameId]
        root._dropIndex = tile.viewIndex
        list.forceActiveFocus()
        keyReorder.lift()
    }

    function _startDrag(tile, grabY) {
        root._grabY = grabY
        root._pointerY = list.mapFromItem(tile, 0, grabY).y
        root._lift(tile)
        root._dragging = true
    }

    function _dragTo(pointerY) {
        root._pointerY = pointerY
        const y = Math.max(0, Math.min(list.height - 1, pointerY)) + root._scrolled
        root._dropIndex = Math.max(0, Math.min(list.count - 1, Math.floor(y / root.step)))
    }

    function _groupedBefore(viewIndex) {
        return root.matchedIds().slice(0, viewIndex).filter(id => root._group.includes(id)).length
    }

    function _commitMove() {
        const target = root.matchedIds()[root._dropIndex]
        if (root._group.includes(target)) return
        const at = root.gameModel.index_of_id(target)
        const before = root._groupedBefore(root._dropIndex)
        root.gameModel.moveGames(root._group.join(","), before === 0 ? at : at - before + 1)
        root.gameModel.commitOrder()
    }

    KeyReorder {
        id: keyReorder
        index: root._dropIndex
        count: list.count
        onMoveRequested: (from, to) => {
            root._dropIndex = to
            list.positionViewAtIndex(to, ListView.Contain)
        }
        onCommitted: root._commitMove()
        onLiftedChanged: if (!lifted) root._dragging = false
    }

    FrameAnimation {
        readonly property int direction: root._pointerY < 0 ? -1 : root._pointerY > list.height ? 1 : 0

        running: root._dragging && direction !== 0
        onTriggered: {
            const end = Math.max(0, list.contentHeight - list.height)
            list.contentY = list.originY + Math.max(0, Math.min(end, root._scrolled + direction * root.step * 5 * frameTime))
            root._dragTo(root._pointerY)
        }
    }

    property var _recentIds: ({})

    function _refilter() {
        if (categoryButton.current.kind === "recent") root._recentIds = CF.computeRecent(root.gameModel)
        filtered.refilter()
    }

    function _select(viewIndex) {
        root.actions.select(root.gameModel.index_of_id(root.matchedIds()[viewIndex]))
    }

    function cycleVersion() {
        return list.count > 0 && root.actions.cycleVersion(categoryButton.current, root.appSettings.showHidden)
    }

    function _batched(gameId) {
        return root.actions.multiSelection && root.actions.selectedIds[gameId] === true
    }

    function _selectWith(viewIndex, modifiers) {
        const ids = root.matchedIds()
        const indexOf = id => root.gameModel.index_of_id(id)
        if (modifiers & Qt.ControlModifier) {
            if (root._batched(ids[viewIndex])) root.actions.toggleSelect(indexOf(ids[viewIndex]))
            else root.actions.selectRange(root.actions.selectedIdsInOrder().concat(ids[viewIndex]).map(indexOf))
        } else if (modifiers & Qt.ShiftModifier) {
            const from = Math.min(list.currentIndex, viewIndex)
            const to = Math.max(list.currentIndex, viewIndex)
            root.actions.selectRange(ids.slice(from, to + 1).map(indexOf))
        } else {
            root._select(viewIndex)
        }
    }

    function _syncCurrent() {
        const at = root.matchedIds().indexOf(root.actions.selectedGameId)
        if (at >= 0) list.currentIndex = at
        else if (list.count > 0) root._select(0)
    }

    function _openMenu(tile) {
        const p = tile.mapToItem(null, 0, tile.height / 2)
        root.menuRequested(root.gameModel.index_of_id(tile.gameId), p.x, p.y)
    }

    Connections {
        target: root.appSettings
        function onShowHiddenChanged() { filtered.refilter() }
    }

    Connections {
        target: root.gameModel
        function onDataChanged() { root._refilter() }
    }

    Connections {
        target: root.actions
        function onSelectedGameIdChanged() { Qt.callLater(root._syncCurrent) }
    }

    FilteredModel {
        id: filtered
        model: root.gameModel
        accepts: game => CF.accepts(categoryButton.current, game, root.appSettings.showHidden, root._recentIds)
        onRefiltered: Qt.callLater(root._syncCurrent)

        delegate: Item {
            id: tile

            required property var model
            readonly property int viewIndex: DelegateModel.matchedIndex
            readonly property string gameId: model.gameId
            readonly property string banner: model.banner
            readonly property string background: model.showcaseBackground
            readonly property bool held: keyReorder.lifted && root._group.includes(gameId)
            readonly property bool batched: root._batched(gameId)
            readonly property bool lit: !held && (ListView.isCurrentItem || batched || area.containsMouse)

            width: list.width
            height: root.tileSize

            IconTile {
                anchors.fill: parent
                radius: Theme.radius.md
                source: tile.model.icon
                cache: false
                monogram: tile.model.name
                scale: tile.lit ? 1 : 0.86
                opacity: tile.lit ? 1 : tile.held ? 0.4 : 0.75

                Behavior on scale { NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard } }
                Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }
            }

            Rectangle {
                anchors.fill: parent
                visible: tile.batched && !tile.held
                radius: Theme.radius.md
                color: "transparent"
                border.width: 2
                border.color: Theme.accent
            }

            MouseArea {
                id: area
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: tile.held ? Qt.ClosedHandCursor : Qt.PointingHandCursor
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                preventStealing: tile.held
                onPressAndHold: (mouse) => {
                    if (root.reorderActive && mouse.button === Qt.LeftButton) root._startDrag(tile, mouse.y)
                }
                onPositionChanged: (mouse) => {
                    if (tile.held && root._dragging) root._dragTo(mapToItem(list, 0, mouse.y).y)
                }
                onReleased: keyReorder.drop(true)
                onCanceled: keyReorder.drop(false)
                onClicked: (mouse) => {
                    if (mouse.wasHeld && root.reorderActive) return
                    if (mouse.button === Qt.LeftButton) {
                        root._selectWith(tile.viewIndex, mouse.modifiers)
                        return
                    }
                    if (!tile.batched) root._select(tile.viewIndex)
                    root._openMenu(tile)
                }
            }

            Tooltip {
                text: [tile.model.name, tile.model.version].filter(part => part !== "").join(" · ")
                tipVisible: area.containsMouse && !keyReorder.lifted
                x: -width - root.padding * 2
                y: (parent.height - height) / 2
            }
        }
    }

    ListView {
        id: list
        y: categoryButton.visible ? categoryButton.height + Theme.space.sm : 0
        width: parent.width
        height: root.shownTiles > 0 ? root.shownTiles * root.step - spacing : 0
        spacing: Theme.space.sm
        clip: true
        model: filtered
        currentIndex: -1
        keyNavigationEnabled: false
        boundsBehavior: Flickable.StopAtBounds
        highlightMoveDuration: Theme.dur.xl
        cacheBuffer: root._dragging ? contentHeight : height

        readonly property bool navigable: count > 0
        readonly property real navRingRadius: Theme.radius.md
        function navRectItem() { return currentItem }
        function navActivate() { root.actions.toggle(root.actions.selectedIndex) }
        function navMenu() {
            root._openMenu(currentItem)
            return true
        }

        Keys.onShortcutOverride: (event) => keyReorder.handleShortcutOverride(event)
        onActiveFocusChanged: if (!activeFocus) keyReorder.drop(false)
        Keys.onPressed: (event) => {
            if (keyReorder.lifted) {
                keyReorder.handleKey(event)
                return
            }
            if (event.key === Qt.Key_Escape && root.actions.multiSelection) {
                root.actions.clearBatch()
                event.accepted = true
                return
            }
            const step = event.key === Qt.Key_Down ? 1 : event.key === Qt.Key_Up ? -1 : 0
            const next = currentIndex + step
            event.accepted = step !== 0 && (next >= 0 || categoryButton.visible)
            if (!event.accepted) return
            if (next < 0) Nav.focusFirst(categoryButton)
            else if (next < count) root._select(next)
            else Nav.focusFirst(addButton)
        }
    }

    ShowcaseCategoryButton {
        id: categoryButton
        anchors.horizontalCenter: parent.horizontalCenter
        visible: useful
        appSettings: root.appSettings
        gameModel: root.gameModel
        avoid: root.menuObstacles
        onCurrentChanged: {
            root.actions.clearBatch()
            root._refilter()
        }
    }

    Rectangle {
        readonly property Item tile: list.currentItem

        visible: tile !== null && y + height > list.y && y < list.y + list.height
        x: -root.padding
        y: tile ? list.y + tile.y - list.contentY + (tile.height - height) / 2 : 0
        width: 3
        height: root.tileSize / 2
        radius: width / 2
        color: Theme.accent

        Behavior on y {
            enabled: !list.moving && !root._dragging
            NumberAnimation { duration: Theme.dur.xl; easing.type: Theme.ease.standard }
        }
    }

    Rectangle {
        readonly property int gapIndex: root._dropIndex + (root._groupedBefore(root._dropIndex) > 0 ? 1 : 0)
        readonly property real edge: gapIndex * root.step - root._scrolled

        visible: keyReorder.lifted && !root._group.includes(root.matchedIds()[root._dropIndex])
        y: list.y + Math.max(0, Math.min(list.height + list.spacing, edge)) - list.spacing / 2 - height / 2
        width: parent.width
        height: 4
        radius: height / 2
        color: Theme.accent
    }

    IconTile {
        visible: root._dragging
        y: list.y + Math.max(0, Math.min(list.height - height, root._pointerY - root._grabY))
        z: 1
        width: root.tileSize
        height: root.tileSize
        radius: Theme.radius.md
        source: root._dragging ? root._held.model.icon : ""
        cache: false
        monogram: root._dragging ? root._held.model.name : ""

        CountBadge {
            visible: root._group.length > 1
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.margins: -Theme.space.xs
            count: root._group.length - 1
        }
    }

    IconButton {
        id: addButton
        anchors.top: list.bottom
        anchors.topMargin: list.height > 0 ? Theme.space.sm : 0
        anchors.horizontalCenter: parent.horizontalCenter
        icon: "add"
        size: 36
        rounded: true
        tooltip: qsTr("Add")
        onClicked: root.addClicked()
    }
}
