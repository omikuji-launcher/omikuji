pragma ComponentBehavior: Bound

import QtQuick
import QtQml.Models
import omikuji 1.0
import "../lib/CategoryFilter.js" as CF
import "../lib/Nav.js" as Nav
import "../lib/RunnerGrouping.js" as RG

Item {
    id: row

    property var gameModelRef
    property var appSettingsRef
    property var actions
    property string searchText: ""
    property string controllerKind: ""

    readonly property url focusedBanner: listView.currentItem ? listView.currentItem.bannerSource : ""
    readonly property Item list: listView

    readonly property real sideMargin: 64
    readonly property real cardHeight: 370
    readonly property real restingWidth: cardHeight * 2 / 3
    readonly property real grownWidth: cardHeight * 920 / 430
    readonly property real cardGap: 14
    readonly property real cardBleed: 28

    implicitHeight: cardHeight + 220

    signal escapePressed()
    signal optionsRequested()

    property var _categories: [{ kind: "all", value: "", name: qsTr("Library") }]
    property int _categoryIndex: 0
    property var _recentIds: ({})

    readonly property var _currentCategory: _categories[_categoryIndex] || { kind: "all", value: "", name: qsTr("Library") }

    onSearchTextChanged: _restart()
    Component.onCompleted: {
        _loadCategories(CF.startKey(appSettingsRef))
        Qt.callLater(_settleCamera)
    }

    function _selectCurrent() {
        const id = listView.currentItem ? listView.currentItem.gameId : ""
        actions.select(id === "" ? -1 : gameModelRef.index_of_id(id))
    }

    function _loadCategories(key) {
        let arr = []
        if (appSettingsRef) {
            try { arr = JSON.parse(appSettingsRef.categoriesJson()) } catch (e) { arr = [] }
        }
        let enabled = arr.filter(c => c.enabled !== false)
        if (enabled.length === 0) {
            enabled = [{ kind: "all", value: "", name: qsTr("Library") }]
        }
        _categories = enabled
        _categoryIndex = CF.indexOfKey(_categories, key)
        _refilter()
    }

    function _matches(g) {
        return CF.cardMatches(gameModelRef, g.index, g.name, searchText)
            && CF.accepts(_currentCategory, g, appSettingsRef.showHidden, _recentIds)
    }

    function matchedIds() {
        const out = []
        for (let i = 0; i < matchedGroup.count; i++) out.push(matchedGroup.get(i).model.gameId)
        return out
    }

    function _viewIndexOf(id) {
        for (let i = 0; i < matchedGroup.count; i++) {
            if (matchedGroup.get(i).model.gameId === id) return i
        }
        return -1
    }

    function _refilter() {
        if (!gameModelRef) return
        if (_currentCategory.kind === "recent") _recentIds = CF.computeRecent(gameModelRef)
        const all = filtered.items
        for (let i = 0; i < all.count; i++) {
            const item = all.get(i)
            item.inMatched = _matches(item.model)
        }
        if (listView.currentIndex < 0 && listView.count > 0) {
            listView.currentIndex = Math.max(0, _viewIndexOf(actions ? actions.selectedGameId : ""))
            Qt.callLater(_settleCamera)
        }
    }

    function _restart() {
        _refilter()
        listView.currentIndex = listView.count > 0 ? 0 : -1
        Qt.callLater(_settleCamera)
    }

    function _selectCategory(i) {
        if (i < 0 || i >= _categories.length || i === _categoryIndex) return
        _categoryIndex = i
        appSettingsRef.applyLastCategory(CF.categoryKey(_currentCategory))
        _restart()
    }
    function stepCategory(delta) {
        _selectCategory((_categoryIndex + delta + _categories.length) % _categories.length)
    }

    readonly property bool reorderActive: appSettingsRef.cardSort === "custom" && searchText === ""
    readonly property bool reordering: keyReorder.lifted
    property string _liftedId: ""

    function liftFocused() {
        if (!reorderActive || !listView.currentItem) return
        _liftedId = listView.currentItem.gameId
        listView.forceActiveFocus()
        keyReorder.lift()
    }

    function _commitMove() {
        const target = listView.currentItem.gameId
        actions.select(gameModelRef.index_of_id(_liftedId))
        gameModelRef.moveGames(_liftedId, gameModelRef.index_of_id(target))
        gameModelRef.commitOrder()
    }

    KeyReorder {
        id: keyReorder
        index: listView.currentIndex
        count: listView.count
        rowStep: 0
        horizontal: true
        onMoveRequested: (from, to) => listView.currentIndex = to
        onCommitted: row._commitMove()
    }

    readonly property bool canCycleVersion: actions.nextVersion(_currentCategory, appSettingsRef.showHidden) !== ""

    function toggleFocused() {
        if (actions.selectedIndex >= 0) actions.toggle(actions.selectedIndex)
    }

    function focusList() { listView.forceActiveFocus() }

    Connections {
        target: row.gameModelRef
        function onDataChanged() { row._refilter() }
    }

    Connections {
        target: row.appSettingsRef
        ignoreUnknownSignals: true
        function onCategoriesChanged() { row._loadCategories(CF.categoryKey(row._currentCategory)) }
        function onShowHiddenChanged() { row._refilter() }
    }

    Spring {
        id: cameraShift
        onStepped: row._placeCamera()
    }

    function _placeCamera() {
        const item = listView.currentItem
        listView.contentX = (item ? item.x : 0) - sideMargin + cameraShift.value
    }

    function _holdFocusedOnScreen() {
        const item = listView.currentItem
        if (item) cameraShift.value = listView.contentX - item.x + sideMargin
        Qt.callLater(_placeCamera)
    }

    function _settleCamera() {
        cameraShift.snap()
        _placeCamera()
    }

    Connections {
        target: listView.currentItem
        function onXChanged() { row._placeCamera() }
    }

    ConsoleTabRow {
        id: categoryBar
        x: row.sideMargin
        labels: row._categories.map(c => CategoryLabels.label(c) || qsTr("Library"))
        currentIndex: row._categoryIndex
        controllerKind: row.controllerKind
        onTabClicked: (index) => row._selectCategory(index)
    }

    ListView {
        id: listView
        anchors.top: categoryBar.bottom
        anchors.topMargin: 28
        anchors.left: parent.left
        anchors.right: parent.right
        height: row.cardHeight

        readonly property bool navigable: visible
        function navSecondary() { row.optionsRequested() }

        orientation: ListView.Horizontal
        model: filtered
        spacing: row.cardGap
        clip: false
        interactive: false
        keyNavigationEnabled: false
        currentIndex: -1
        highlightFollowsCurrentItem: false
        leftMargin: row.sideMargin
        rightMargin: width
        displayMarginBeginning: row.cardBleed
        displayMarginEnd: row.cardBleed

        focus: true

        Keys.onShortcutOverride: (event) => keyReorder.handleShortcutOverride(event)
        onActiveFocusChanged: if (!activeFocus) keyReorder.drop(false)
        Keys.onPressed: (event) => {
            if (keyReorder.lifted) {
                keyReorder.handleKey(event)
                return
            }
            if (Nav.isVersionKey(event, listView)) {
                event.accepted = row.actions.cycleVersion(row._currentCategory, row.appSettingsRef.showHidden)
                return
            }
            event.accepted = true
            switch (event.key) {
            case Qt.Key_Left: listView.decrementCurrentIndex(); break
            case Qt.Key_Right: listView.incrementCurrentIndex(); break
            case Qt.Key_Up: row.stepCategory(-1); break
            case Qt.Key_Down: row.stepCategory(1); break
            case Qt.Key_Return:
            case Qt.Key_Enter: row.toggleFocused(); break
            case Qt.Key_Escape: row.escapePressed(); break
            default: event.accepted = false
            }
        }

        onCurrentItemChanged: {
            row._holdFocusedOnScreen()
            row._selectCurrent()
        }

    }

    DelegateModel {
        id: filtered
        model: row.gameModelRef
        groups: DelegateModelGroup {
            id: matchedGroup
            name: "matched"
        }
        filterOnGroup: "matched"
        items.onChanged: row._refilter()

        delegate: ConsoleCard {
            id: cardDelegate
            required property var model

            readonly property int viewIndex: DelegateModel.matchedIndex
            readonly property string gameId: model.gameId
            readonly property string playtimeHours: model.playtime.toFixed(1)
            readonly property string lastPlayedDate: model.lastPlayed
            readonly property string runnerType: model.runnerType
            readonly property string runnerLabel: model.runner
            readonly property string version: model.version

            height: row.cardHeight
            restingWidth: row.restingWidth
            grownWidth: row.grownWidth
            bleed: row.cardBleed
            title: model.name
            bannerSource: model.banner
            coverartSource: model.coverart
            tint: model.color.length > 0 ? model.color : Theme.accent
            focused: ListView.isCurrentItem
            lit: focused && listView.activeFocus
            brightness: row.reordering && row._liftedId === gameId ? 0.4 : 1

            onFocusRequested: {
                listView.currentIndex = cardDelegate.viewIndex
                listView.forceActiveFocus()
            }
            onLaunchRequested: {
                listView.currentIndex = cardDelegate.viewIndex
                listView.forceActiveFocus()
                row.toggleFocused()
            }
        }
    }

    Rectangle {
        readonly property Item target: row.reordering && keyReorder.index !== keyReorder.liftedFrom ? listView.currentItem : null
        readonly property real edge: !target ? 0
            : keyReorder.index > keyReorder.liftedFrom ? target.x + target.width + row.cardGap / 2
            : target.x - row.cardGap / 2

        visible: target !== null
        x: listView.x + edge - listView.contentX - width / 2
        y: listView.y - row.cardBleed
        width: 4
        height: row.cardHeight + row.cardBleed * 2
        radius: Theme.radius.pill
        color: Theme.accent
    }

    Column {
        anchors.top: listView.bottom
        anchors.topMargin: 36
        anchors.left: parent.left
        anchors.leftMargin: row.sideMargin
        spacing: 10

        opacity: listView.count > 0 ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }

        ShadowedText {
            text: listView.currentItem ? listView.currentItem.title : ""
            color: Theme.accent
            font.pixelSize: Theme.consoleType.hero.size
            font.weight: Theme.consoleType.hero.weight
        }

        Row {
            spacing: 18

            ShadowedText {
                text: listView.currentItem ? listView.currentItem.version : ""
                color: Theme.text
                font.pixelSize: Theme.consoleType.subtitle.size
                font.weight: Font.DemiBold
                visible: text.length > 0
            }

            ShadowedText {
                text: {
                    const h = listView.currentItem ? listView.currentItem.playtimeHours : ""
                    return h !== "" ? qsTr("%1 hrs").arg(h) : ""
                }
                color: Theme.text
                font.pixelSize: Theme.consoleType.subtitle.size
                font.weight: Font.DemiBold
                visible: text.length > 0
            }

            ShadowedText {
                text: {
                    const d = listView.currentItem ? listView.currentItem.lastPlayedDate : ""
                    return d !== "" ? qsTr("Last played %1").arg(d) : qsTr("Never played")
                }
                color: Theme.textMuted
                font.pixelSize: Theme.consoleType.subtitle.size
                font.weight: Font.Medium
            }
        }

        Row {
            spacing: Theme.space.sm
            visible: runnerText.text !== ""

            SvgIcon {
                anchors.verticalCenter: parent.verticalCenter
                name: listView.currentItem ? RG.runnerIcon(listView.currentItem.runnerType) : ""
                size: Theme.consoleType.subtitle.size
                color: Theme.textMuted
            }

            ShadowedText {
                id: runnerText
                anchors.verticalCenter: parent.verticalCenter
                text: listView.currentItem ? listView.currentItem.runnerLabel : ""
                color: Theme.textMuted
                font.pixelSize: Theme.consoleType.label.size
                font.weight: Font.Medium
            }
        }
    }
}
