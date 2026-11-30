import QtQuick
import QtQuick.Effects
import omikuji 1.0

Item {
    id: root

    component CardGhost: ShaderEffectSource {
        readonly property int bleed: 2
        anchors.fill: parent
        anchors.margins: -bleed
        sourceRect: Qt.rect(-bleed, -bleed, width, height)
        textureSize: Qt.size(width * 2, height * 2)
        mipmap: true
    }

    property alias model: cardGrid.model
    property int selectedIndex: -1
    property real cardZoom: 1.0
    property int cardSpacing: 16
    property string cardFlow
    property string cardStyle: "normal"
    property bool cardElevation: false
    property int cardBaseWidth: 180
    property int cardBaseHeight: 240
    property string searchText: ""
    property string filterKind: "all"
    property string cardSort: "default"
    property bool dimHidden: false
    property var gameModel: null
    property var view: null
    property var actions: null
    property bool cardPlayButton: false

    readonly property bool reorderActive: cardSort === "custom" && searchText === "" && filterKind === "all"
    readonly property var reorderKeys: ["omikuji/card"]

    signal gameClicked(int index, int modifiers)
    signal gameDoubleClicked(int index)
    signal gameRightClicked(int index, real winX, real winY)
    signal backgroundClicked()
    signal playRequested(int index)

    onSelectedIndexChanged: cardGrid.keyIndex = selectedIndex

    function cardAt(index) {
        return cardGrid.itemAt(index)
    }

    function liftCard(index) {
        const card = cardGrid.itemAt(index)
        if (!card || !cardGrid.liftAt(index)) return false
        root._groupFor(card)
        return true
    }

    function _keyCursorTo(index) {
        if (!cardGrid.reorderLifted) return
        cardGrid.keyIndex = index
        const card = cardGrid.itemAt(index)
        root._markDrop(card && dragProxy.group.indexOf(card.gameId) < 0 ? card : null)
    }

    function _endKeyLift() {
        if (cardGrid.reorderLifted || dragProxy.dragCard) return
        root._clearDrag()
        cardGrid.keyIndex = root.selectedIndex
    }

    Keys.onPressed: (event) => {
        if (event.key !== Qt.Key_Escape) return
        if (dragProxy.dragging) {
            event.accepted = true
            root._cancelReorder()
        } else if (selectedIndex >= 0) {
            event.accepted = true
            backgroundClicked()
        }
    }

    EmptyState {
        anchors.fill: parent
        visible: root.gameModel && root.gameModel.count === 0
        art: "qrc:/qt/qml/omikuji/qml/icons/dino.png"
        artSize: Math.round(Math.min(root.width * 0.5, 480))
        textSize: Theme.type.display.size
        hintSize: Theme.type.subtitle.size
        text: qsTr("nothing here yet")
        hint: qsTr("pick a store on the left to install games, or add one yourself with the + button up top")
    }

    Component {
        id: curiousSpirit
        CuriousSpirit {}
    }

    EmptyState {
        readonly property bool searching: root.searchText !== ""

        anchors.fill: parent
        visible: root.gameModel && root.gameModel.count > 0 && !!root.view && root.view.filterEmpty
        icon: searching ? "search" : ""
        artComponent: searching ? null : curiousSpirit
        artSize: 72
        textSize: Theme.type.title.size
        hintSize: Theme.type.body.size
        text: searching ? qsTr("nothing matches that") : qsTr("well, this looks like a desert")
        hint: searching
            ? qsTr("try fewer letters, or clear the search to get the library back")
            : qsTr("no game in your library fits this category yet")
    }

    CardGrid {
        id: cardGrid
        anchors.fill: parent
        cardZoom: root.cardZoom
        cardSpacing: root.cardSpacing
        cardFlow: root.cardFlow
        cardBaseWidth: root.cardBaseWidth
        cardBaseHeight: root.cardBaseHeight
        keyIndex: root.selectedIndex
        reorderEnabled: root.reorderActive
        onBackgroundClicked: root.backgroundClicked()
        onKeyNavMoved: (index, modifiers) => root.gameClicked(index, modifiers & Qt.ShiftModifier)
        onKeyNavActivated: (index) => root.playRequested(index)
        onReorderMoveRequested: (from, to) => root._keyCursorTo(to)
        onReorderCommitted: {
            if (root._applyDrop()) root.gameModel.commitOrder()
        }
        onReorderLiftedChanged: if (!reorderLifted) Qt.callLater(root._endKeyLift)

        delegate: GameCard {
            id: cardDelegate

            required property int index
            required property string name
            required property string gameId
            required property string coverart
            required property string banner
            required property string color
            required property string runnerType
            required property string runner
            required property bool hidden
            required property bool favourite

            width: cardGrid.cardWidth
            height: styledHeight

            elevation: root.cardElevation && dragProxy.dragCard !== cardDelegate
            cardStyle: root.cardStyle
            actions: root.actions
            showPlayButton: root.cardPlayButton
            selected: root.actions ? root.actions.selectedIds[gameId] === true : index === root.selectedIndex
            dimmed: (root.dimHidden && hidden) || dragProxy.group.indexOf(gameId) >= 0
            cardVisible: !root.view || root.view.passes(index, name, hidden, favourite)
            animateVisibility: !root.view || !root.view.hiddenSplit(hidden)
            reorderable: root.reorderActive
            onClicked: (modifiers) => {
                cardGrid.focusIndex(index)
                root.gameClicked(index, modifiers)
            }
            onDoubleClicked: root.gameDoubleClicked(index)
            onRightClicked: (winX, winY) => root.gameRightClicked(index, winX, winY)
            onReorderStarted: (grabX, grabY) => root._startReorder(cardDelegate, grabX, grabY)
            onReorderMoved: (winX, winY) => root._trackReorder(winX, winY)
            onReorderEnded: root._endReorder()

            DropArea {
                anchors.fill: parent
                enabled: root.reorderActive && !cardDelegate.reordering
                keys: root.reorderKeys
                onEntered: root._markDrop(dragProxy.group.indexOf(cardDelegate.gameId) >= 0 ? null : cardDelegate)
                onExited: if (dragProxy.dropCard === cardDelegate) root._markDrop(null)
            }
        }
    }

    function _cardFor(gameId) {
        for (let i = 0; i < root.gameModel.count; i++) {
            const card = cardGrid.itemAt(i)
            if (card && card.gameId === gameId) return card
        }
        return null
    }

    function _groupFor(card) {
        const ids = root.actions && root.actions.selectedIds[card.gameId] ? root.actions.selectedIdsInOrder() : []
        if (ids.length < 2 && root.actions && root.actions.multiSelection) root.actions.select(card.index)
        dragProxy.group = ids.length > 1 ? ids : [card.gameId]
        const stack = dragProxy.group
            .slice(0, 3)
            .map(id => root._cardFor(id))
            .filter(stacked => stacked !== null)
        dragProxy.lead = stack.length > 0 ? stack[0] : null
        dragProxy.peeks = stack.slice(1)
    }

    function _groupedBefore(index) {
        let count = 0
        for (let i = 0; i < index; i++) {
            if (dragProxy.group.indexOf(root.actions.idAt(i)) >= 0) count++
        }
        return count
    }

    function _markDrop(card) {
        dragProxy.dropCard = card
        if (!card) return
        const p = card.mapToItem(dragOverlay, 0, 0)
        const gap = root.cardSpacing / 2
        const before = root._groupedBefore(card.index) === 0
        dropMarker.x = (before ? p.x - gap : p.x + card.width + gap) - dropMarker.width / 2
        dropMarker.y = p.y
        dropMarker.height = card.height
    }

    function _cancelReorder() {
        dragProxy.commitValid = false
        root._snapBack()
    }

    function _applyDrop() {
        const target = dragProxy.dropCard
        if (!target) return false
        const before = root._groupedBefore(target.index)
        root.gameModel.moveGames(dragProxy.groupCsv, before === 0 ? target.index : target.index - before + 1)
        return true
    }

    function _drop() {
        if (!root._applyDrop()) {
            root._cancelReorder()
            return
        }
        dragProxy.commitValid = true
        fadeAnim.start()
    }

    function _snapBack() {
        let slot = dragProxy.dragCard.mapToItem(dragOverlay, 0, 0)
        snapX.to = slot.x
        snapY.to = slot.y
        snapAnim.start()
    }

    function _clearDrag() {
        let commit = dragProxy.commitValid
        dragProxy.commitValid = false
        dragProxy.dragCard = null
        dragProxy.dropCard = null
        dragProxy.group = []
        dragProxy.lead = null
        dragProxy.peeks = []
        dragProxy.opacity = 1
        if (commit) root.gameModel.commitOrder()
    }

    function _startReorder(card, grabX, grabY) {
        snapAnim.stop()
        fadeAnim.stop()
        root._groupFor(card)
        dragProxy.grabX = grabX
        dragProxy.grabY = grabY
        let p = card.mapToItem(dragOverlay, grabX, grabY)
        dragProxy.x = p.x - grabX
        dragProxy.y = p.y - grabY
        dragProxy.dragCard = card
        dragProxy.scale = 1.05
    }

    function _trackReorder(winX, winY) {
        if (!dragProxy.dragging) return
        let p = dragOverlay.mapFromItem(null, winX, winY)
        dragProxy.x = Math.round(p.x - dragProxy.grabX)
        dragProxy.y = Math.round(p.y - dragProxy.grabY)
    }

    function _endReorder() {
        if (!dragProxy.dragging) return
        let cx = dragProxy.x + dragProxy.grabX
        let cy = dragProxy.y + dragProxy.grabY
        let valid = cx >= 0 && cx <= dragOverlay.width && cy >= 0 && cy <= dragOverlay.height
        if (valid) root._drop()
        else root._cancelReorder()
    }

    SequentialAnimation {
        id: snapAnim
        ParallelAnimation {
            NumberAnimation { id: snapX; target: dragProxy; property: "x"; duration: Theme.dur.md; easing.type: Theme.ease.standard }
            NumberAnimation { id: snapY; target: dragProxy; property: "y"; duration: Theme.dur.md; easing.type: Theme.ease.standard }
            NumberAnimation { target: dragProxy; property: "scale"; to: 1.0; duration: Theme.dur.md; easing.type: Theme.ease.standard }
        }
        ScriptAction { script: root._clearDrag() }
    }

    SequentialAnimation {
        id: fadeAnim
        ParallelAnimation {
            NumberAnimation { target: dragProxy; property: "opacity"; to: 0; duration: Theme.dur.md; easing.type: Theme.ease.standard }
            NumberAnimation { target: dragProxy; property: "scale"; to: 0.9; duration: Theme.dur.md; easing.type: Theme.ease.standard }
        }
        ScriptAction { script: root._clearDrag() }
    }

    Item {
        id: dragOverlay
        anchors.fill: parent
        z: 10
        visible: dragProxy.group.length > 0

        HoverHandler {
            enabled: dragProxy.dragCard !== null
            cursorShape: Qt.ClosedHandCursor
        }

        Rectangle {
            id: dropMarker
            visible: dragProxy.dropCard !== null
            width: 4
            radius: Theme.radius.pill
            color: Theme.accent
        }

        Item {
            id: dragProxy
            visible: dragCard !== null
            property Item dragCard: null
            property Item dropCard: null
            property var group: []
            property Item lead: null
            property var peeks: []
            readonly property bool grouped: group.length > 1
            readonly property string groupCsv: group.join(",")
            property bool commitValid: false
            property real grabX: 0
            property real grabY: 0
            width: dragCard ? dragCard.width : 0
            height: dragCard ? dragCard.height : 0
            Behavior on scale { NumberAnimation { duration: Theme.dur.sm; easing.type: Theme.ease.standard } }
            readonly property bool dragging: dragCard !== null && !snapAnim.running && !fadeAnim.running
            Drag.active: dragging
            Drag.keys: root.reorderKeys
            Drag.hotSpot.x: grabX
            Drag.hotSpot.y: grabY

            Repeater {
                model: dragProxy.peeks
                delegate: Item {
                    id: peek
                    required property Item modelData
                    required property int index
                    width: dragProxy.width
                    height: dragProxy.height
                    x: (index + 1) * Theme.space.sm
                    y: (index + 1) * Theme.space.xs
                    rotation: (index + 1) * 4
                    z: -1 - index

                    CardGhost {
                        sourceItem: peek.modelData
                    }
                }
            }

            RectangularShadow {
                anchors.fill: parent
                offset.y: 10
                blur: 24
                radius: Theme.radius.lg
                color: Qt.rgba(0, 0, 0, 0.4)
            }

            CardGhost {
                sourceItem: dragProxy.lead
            }

            Rectangle {
                visible: dragProxy.grouped
                anchors.top: parent.top
                anchors.right: parent.right
                anchors.margins: -Theme.space.sm
                height: groupCount.implicitHeight + Theme.space.xs * 2
                width: Math.max(height, groupCount.implicitWidth + Theme.space.md)
                radius: Theme.radius.pill
                color: Theme.accent

                Text {
                    id: groupCount
                    anchors.centerIn: parent
                    text: "+" + (dragProxy.group.length - 1)
                    color: Theme.accentText
                    font.pixelSize: Theme.type.label.size
                    font.weight: Theme.type.label.weight
                }
            }
        }
    }
}
