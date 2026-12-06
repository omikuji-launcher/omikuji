pragma ComponentBehavior: Bound

import QtQuick
import QtQml.Models
import omikuji 1.0
import "../lib/CategoryFilter.js" as CF

GridView {
    id: grid

    property var entry: null
    property string searchText: ""
    property int columns: 3
    property real gap: 28
    property real bleed: 28

    readonly property var storeModel: entry ? entry.model : null
    readonly property var controller: entry ? entry.controller : null
    readonly property var downloads: controller ? controller.activeDownloads : ({})

    readonly property real fadeLength: cellHeight / 3
    property real fadeTop: atYBeginning ? 0 : fadeLength
    property real fadeBottom: atYEnd ? 0 : fadeLength
    Behavior on fadeTop { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }
    Behavior on fadeBottom { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }

    property var extraHints: []

    signal secondaryRequested()

    readonly property bool navigable: visible && count > 0
    readonly property var hints: (currentItem ? currentItem.hints : []).concat(extraHints)

    function navSecondary() { secondaryRequested() }
    function navRectItem() { return currentItem }
    function navEnter(cell) { currentIndex = cell.viewIndex }
    function navActivate() {
        const cell = currentItem
        if (cell && cell.download === null) controller.activate(cell.sourceRow, cell.model)
    }

    function _refresh() {
        if (visible && controller) controller.refresh()
    }

    function _refilter() {
        const all = filtered.items
        for (let i = 0; i < all.count; i++) {
            const item = all.get(i)
            item.inMatched = CF.nameMatches(item.model.title, grid.searchText)
        }
    }

    onControllerChanged: {
        currentIndex = 0
        _refresh()
    }
    onVisibleChanged: _refresh()
    onSearchTextChanged: {
        _refilter()
        currentIndex = 0
    }

    // since its a bit expensive using the search mechanism of what the desktop uses and SortFilterProxyModel seems still in preview and between 6.10 and 6.12 it changed,
    // a DelegateModel with this filter might be the only nice option i can get in mind
    model: DelegateModel {
        id: filtered
        model: grid.storeModel
        groups: DelegateModelGroup { name: "matched" }
        filterOnGroup: "matched"
        items.onChanged: grid._refilter()

        delegate: Item {
            id: cell

            required property var model

            readonly property int viewIndex: DelegateModel.matchedIndex
            readonly property int sourceRow: DelegateModel.itemsIndex
            readonly property var hints: card.hints
            readonly property var download: card.download

            width: grid.cellWidth
            height: grid.cellHeight
            z: GridView.isCurrentItem ? 1 : 0

            ConsoleStoreCard {
                id: card
                anchors.centerIn: parent
                width: parent.width - grid.gap
                height: parent.height - grid.gap
                bleed: grid.bleed
                title: cell.model.title
                artSource: cell.model.banner || cell.model.coverart
                cardState: cell.model.cardState
                download: grid.downloads[cell.model.downloadKey] || null
                repairable: grid.controller.repairable
                viewTop: grid.contentY - cell.y - y
                viewBottom: viewTop + grid.height
                fadeTop: grid.fadeTop
                fadeBottom: grid.fadeBottom
                focused: cell.GridView.isCurrentItem
                lit: focused && grid.activeFocus

                onFocusRequested: {
                    grid.currentIndex = cell.viewIndex
                    grid.forceActiveFocus()
                }
                onActivated: {
                    grid.currentIndex = cell.viewIndex
                    grid.navActivate()
                }
            }
        }
    }

    cellWidth: (width - leftMargin - rightMargin) / columns
    cellHeight: (cellWidth - gap) * 9 / 16 + gap
    leftMargin: bleed
    rightMargin: bleed
    topMargin: bleed
    bottomMargin: bleed
    focus: true
    keyNavigationEnabled: true
    boundsBehavior: Flickable.StopAtBounds
    highlightRangeMode: GridView.ApplyRange
    preferredHighlightBegin: fadeLength
    preferredHighlightEnd: height - fadeLength
    highlightMoveDuration: Theme.dur.xl
}
