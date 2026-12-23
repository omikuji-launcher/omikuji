pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../lib/CategoryFilter.js" as CF
import "../lib/Nav.js" as Nav


FadePanel {
    id: root

    property var gameModel: null
    property var actions: null
    property bool active: false

    property string searchText: ""
    property string filterKind: "all"
    property string filterValue: ""
    property bool showHidden: false
    property bool dimHidden: false

    property real cardZoom: 1.0
    property int cardSpacing: 16
    property string cardFlow
    property string cardStyle: "normal"
    property bool cardElevation: false
    property int cardBaseWidth: 180
    property int cardBaseHeight: 240
    property string cardSort: "default"
    property bool cardPlayButton: false
    property bool doubleClickLaunches: false
    property string barStyle: "floating"
    property int barHeight: 56
    property bool barOpaque: false

    readonly property alias wineToolsAnchor: floatingBar.wineToolsAnchor
    readonly property alias actionBar: floatingBar

    signal gameRightClicked(int index, real winX, real winY)
    signal selectionChanged()
    signal settingsRequested(int index)
    signal downloadActivityClicked()
    signal wineToolsRequested()

    function handleActionKey(event) {
        if (!root.active || event.modifiers !== Qt.NoModifier) return false
        if (Nav.isVersionKey(event, root.Window.activeFocusItem)) {
            return root.selectionVisible
                && root.actions.cycleVersion({ kind: root.filterKind, value: root.filterValue }, root.showHidden)
        }
        switch (event.key) {
        case Qt.Key_E:
            if (!root.selectionVisible) return false
            root.settingsRequested(root.actions.selectedIndex)
            return true
        case Qt.Key_Q:
            if (!root.selectionVisible || !floatingBar.wineToolsAnchor.visible) return false
            root.wineToolsRequested()
            return true
        case Qt.Key_F:
        case Qt.Key_Menu:
            if (!root.actions || !root.actions.hasSelection || !root._passingGame(root.actions.selectedIndex)) return false
            return root._openCardMenu(root.actions.selectedIndex)
        }
        return false
    }

    readonly property bool reorderActive: gameGrid.reorderActive

    function liftCard(index) {
        return gameGrid.liftCard(index)
    }

    function _openCardMenu(index) {
        const card = gameGrid.cardAt(index)
        if (!card) return false
        const p = card.mapToItem(null, card.width / 2, card.height / 2)
        root.gameRightClicked(index, p.x, p.y)
        return true
    }

    // memoized top 10 by lastPlayed desc, recomputes when the model changes or kind flips to recent
    property var _recentIds: ({})

    function _recomputeRecent() {
        root._recentIds = CF.computeRecent(root.gameModel)
    }

    function _passingGame(index) {
        const game = root.gameModel ? root.gameModel.get_game(index) : null
        if (!game) return null
        return root.passes(index, game.name || "", game.hidden === true, game.favourite === true)
            ? game
            : null
    }

    property int modelRevision: 0

    readonly property bool selectionVisible: {
        root.modelRevision
        return root.actions !== null
            && root.actions.hasSelection
            && !root.actions.multiSelection
            && root._passingGame(root.actions.selectedIndex) !== null
    }

    function _visibleBetween(a, b) {
        let out = []
        for (let i = Math.min(a, b); i <= Math.max(a, b); i++) {
            if (root._passingGame(i)) out.push(i)
        }
        return out
    }

    function _selectWith(index, modifiers) {
        if (modifiers & Qt.ControlModifier) root.actions.toggleSelect(index)
        else if (modifiers & Qt.ShiftModifier && root.actions.selectedIndex >= 0)
            root.actions.selectRange(root._visibleBetween(root.actions.selectedIndex, index))
        else root.actions.select(index)
    }

    Connections {
        target: root.gameModel
        function onDataChanged() {
            root.modelRevision++
            root._recomputeEmpty()
        }
    }

    function drawPool(excluded) {
        let pool = []
        if (!root.gameModel) return pool
        for (let i = 0; i < root.gameModel.count; i++) {
            const game = root._passingGame(i)
            if (!game) continue
            if (excluded && excluded[game.gameId]) continue
            pool.push(i)
        }
        return pool
    }

    property bool filterEmpty: false

    function _recomputeEmpty() {
        if (!root.gameModel) {
            root.filterEmpty = false
            return
        }
        for (let i = 0; i < root.gameModel.count; i++) {
            if (root._passingGame(i)) {
                root.filterEmpty = false
                return
            }
        }
        root.filterEmpty = true
    }

    function _refreshDerived() {
        if (root.filterKind === "recent") root._recomputeRecent()
        root._recomputeEmpty()
    }

    function hiddenSplit(hidden) {
        return CF.hiddenSplit(root.filterKind, hidden, root.showHidden)
    }

    function passes(index, name, hidden, favourite) {
        if (!CF.cardMatches(root.gameModel, index, name, root.searchText)) return false
        if (root.hiddenSplit(hidden)) return false

        let verdict = CF.cardVerdict(root.filterKind, hidden, favourite)
        if (verdict !== null) return verdict
        if (!root.gameModel) return true

        let game = root.gameModel.get_game(index)
        if (!game) return false
        return CF.gameVerdict(root.filterKind, root.filterValue, game, root._recentIds)
    }

    function _clearBatch() {
        if (root.actions) root.actions.clearBatch()
    }

    onFilterKindChanged: {
        root._clearBatch()
        root._refreshDerived()
    }
    onFilterValueChanged: {
        root._clearBatch()
        root._recomputeEmpty()
    }
    onSearchTextChanged: root._recomputeEmpty()
    onShowHiddenChanged: root._recomputeEmpty()
    Component.onCompleted: root._refreshDerived()

    Connections {
        target: root.gameModel
        function onDataChanged() { root._refreshDerived() }
        function onRowsInserted() { root._refreshDerived() }
        function onRowsRemoved() { root._refreshDerived() }
    }

    shown: root.active

    SpotlightTarget { key: "library.view"; target: root }

    GameGrid {
        id: gameGrid
        anchors.fill: parent
        model: root.gameModel
        gameModel: root.gameModel
        view: root
        selectedIndex: root.actions ? root.actions.selectedIndex : -1
        cardZoom: root.cardZoom
        cardSpacing: root.cardSpacing
        cardElevation: root.cardElevation
        cardBaseWidth: root.cardBaseWidth
        cardBaseHeight: root.cardBaseHeight
        cardFlow: root.cardFlow
        cardStyle: root.cardStyle
        cardSort: root.cardSort
        cardPlayButton: root.cardPlayButton
        actions: root.actions
        dimHidden: root.dimHidden
        searchText: root.searchText
        onGameClicked: (index, modifiers) => {
            if (root.actions) root._selectWith(index, modifiers)
            root.selectionChanged()
        }
        onGameDoubleClicked: (index) => {
            if (root.doubleClickLaunches && root.actions) root.actions.play(index)
        }
        onGameRightClicked: (index, winX, winY) => root.gameRightClicked(index, winX, winY)
        onPlayRequested: (index) => { if (root.actions) root.actions.toggle(index) }
        onBackgroundClicked: {
            if (root.actions) root.actions.select(-1)
            root.selectionChanged()
        }
    }

    FloatingBar {
        id: floatingBar
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        barStyle: root.barStyle
        barHeight: root.barHeight
        barOpaque: root.barOpaque
        surfaceRadius: root.radius
        actions: root.actions
        selectedGame: root.actions ? root.actions.selectedGame : null
        hasSelection: root.selectionVisible
        isRunning: root.actions ? root.actions.isRunning : false
        isLaunching: root.actions ? root.actions.isLaunching : false
        runnerUpdating: root.actions ? root.actions.runnerUpdating : false
        downloadActivity: root.actions ? root.actions.downloadActivity : null
        onSettingsClicked: root.settingsRequested(root.actions ? root.actions.selectedIndex : -1)
        onDownloadActivityClicked: root.downloadActivityClicked()
        onWineToolsClicked: root.wineToolsRequested()
    }
}
