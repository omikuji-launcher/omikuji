pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls

import omikuji 1.0
import "../lib/Nav.js" as Nav

Item {
    id: root

    required property var app

    readonly property Item pageArea: contentArea

    readonly property var appSettings: app.appSettingsRef
    readonly property var gameModel: app.gameModelRef
    readonly property var gameActions: app.gameActionsRef

    readonly property string currentViewLabel: {
        if (app.currentView === "downloads") return qsTr("Downloads")
        const store = app.storeFor(app.currentView)
        if (store) return store.label
        return navTabs.tabs[navTabs.currentIndex]?.label || ""
    }

    readonly property bool storeView: app.storeFor(app.currentView) !== null

    function drawPool(tied) {
        return libraryView.drawPool(tied)
    }

    function releaseForLaunch() {
        for (let i = 0; i < storePanels.count; i++) storePanels.itemAt(i).keepAlive = false
    }

    function _focusContent() {
        if (!windowTrap.onTop) return
        windowTrap.reset()
        contentArea.forceActiveFocus()
    }

    function _syncNav() {
        const store = app.storeFor(app.currentView)
        navTabs.currentStore = store ? store.name : ""
        navTabs.currentBottom = app.currentView === "downloads" ? "downloads" : ""
    }

    Connections {
        target: root.app
        function onCurrentViewChanged() {
            root._syncNav()
            topBar.searchText = ""
            topBar.defocusSearch()
            Qt.callLater(root._focusContent)
        }
        function onLibraryShown() { navTabs.currentIndex = 0 }
    }


    Shortcut {
        sequence: StandardKey.Find
        enabled: OverlayStack.top === null
        onActivated: topBar.focusSearch()
    }

    FocusTrap {
        id: windowTrap
        host: null
        scope: root
        active: true
        sections: [navTabs, topBar, contentArea, libraryView.actionBar]
    }

    function _openFocusedMenu(event) {
        if (event.key !== Qt.Key_F && event.key !== Qt.Key_Menu) return false
        const owner = Nav.navigableOwner(Window.activeFocusItem, root)
        return !!owner && typeof owner.navMenu === "function" && owner.navMenu() === true
    }

    Keys.onPressed: (event) => {
        if (!windowTrap.onTop) {
            event.accepted = false
            return
        }
        const step = Nav.tabCycleStep(event)
        if (step !== 0) navTabs.cycle(step)
        event.accepted = step !== 0 || root._openFocusedMenu(event) || libraryView.handleActionKey(event)
        if (!event.accepted) windowTrap.handleKey(event)
    }

    MouseArea {
        anchors.fill: parent
        onClicked: forceActiveFocus()
    }

    NavTabs {
        id: navTabs
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        // above dropdown popups (z 50) so in-panel dropdowns dont bleed over the nav
        z: 100

        width: root.appSettings.navCollapsed ? 0 : root.appSettings.navWidth
        onWidthRequested: (v) => {
            if (v === 0) {
                root.appSettings.applyNavCollapsed(true)
            } else {
                if (root.appSettings.navCollapsed) root.appSettings.applyNavCollapsed(false)
                root.appSettings.applyNavWidth(v)
            }
        }

        downloadCount: root.app.downloadModelRef.activeCount
        headerLabel: root.currentViewLabel

        appSettings: root.appSettings

        storeDefs: root.app.stores

        onCategoryMenuRequested: (sourceIndex, x, y) => categoryMenu.show(sourceIndex, x, y)
        onStoreSelected: (storeName) => root.app.openStore(storeName)
        onTabSelected: root.app.currentView = "library"
        onDownloadsClicked: root.app.openDownloads()
        onSettingsClicked: root.app.openGlobalSettings()
    }

    MouseArea {
        id: navExpander
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: 6
        z: 150
        visible: root.appSettings.navCollapsed
        enabled: visible
        cursorShape: Qt.SizeHorCursor
        hoverEnabled: true

        property real pressStartX: 0
        property bool didDrag: false

        onPressed: (mouse) => {
            pressStartX = mouse.x
            didDrag = false
        }
        onPositionChanged: (mouse) => {
            if (!pressed) return
            if (!didDrag && Math.abs(mouse.x - pressStartX) > 4) didDrag = true
            if (!didDrag) return
            if (mouse.x < 20) return
            root.appSettings.applyNavCollapsed(false)
            const target = Math.max(navTabs.minWidth, Math.min(navTabs.maxWidth, mouse.x))
            root.appSettings.applyNavWidth(target)
        }
        onReleased: (mouse) => {
            if (!didDrag) root.appSettings.applyNavCollapsed(false)
        }

        Rectangle {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: 2
            color: Theme.accent
            opacity: navExpander.pressed ? 0.7 : (navExpander.containsMouse ? 0.35 : 0)
            Behavior on opacity { NumberAnimation { duration: Theme.dur.sm } }
        }
    }

    TopBar {
        id: topBar
        anchors.top: parent.top
        anchors.left: navTabs.right
        anchors.right: parent.right
        z: 100
        onSearchDismissed: {
            defocusSearch()
            root._focusContent()
        }

        readonly property bool inLibrary: root.app.currentView === "library"

        currentTabLabel: root.currentViewLabel
        showTitle: root.appSettings.navCollapsed || navTabs.iconOnly
        leftInset: navTabs.width

        showAddButton: inLibrary
        showDrawButton: inLibrary
        showSearch: inLibrary || root.storeView
        showDisplayOptions: inLibrary || root.storeView
        zoomValue: root.appSettings.cardZoom
        spacingValue: root.appSettings.cardSpacing
        sortValue: root.appSettings.cardSort
        showSort: inLibrary
        showHiddenValue: root.appSettings.showHidden
        showHiddenOption: inLibrary
        cardStyleValue: root.appSettings.cardStyle
        cardPlayButtonValue: root.appSettings.cardPlayButton
        showCardPlayButton: inLibrary

        onAddClicked: root.app.openAddMenu()
        onConsoleModeClicked: root.appSettings.applyConsoleActive(true)
        onDrawClicked: root.app.openOmikujiDraw()
        onZoomMoved: (v) => root.appSettings.applyCardZoom(v)
        onSpacingMoved: (v) => root.appSettings.applyCardSpacing(v)
        onSortSelected: (v) => root.appSettings.applyCardSort(v)
        onShowHiddenToggled: (v) => root.appSettings.applyShowHidden(v)
        onCardStyleSelected: (v) => root.appSettings.applyCardStyle(v)
        onCardPlayButtonToggled: (v) => root.appSettings.applyCardPlayButton(v)
    }

    Item {
        id: contentArea
        anchors.top: topBar.bottom
        anchors.left: navTabs.right
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        Component.onCompleted: forceActiveFocus()

        GameLibraryView {
            id: libraryView
            gameModel: root.gameModel
            actions: root.gameActions
            active: root.app.currentView === "library"
            searchText: topBar.searchText
            filterKind: navTabs.tabs[navTabs.currentIndex]?.kind || "all"
            filterValue: navTabs.tabs[navTabs.currentIndex]?.value || ""
            showHidden: root.appSettings.showHidden
            dimHidden: root.appSettings.dimHidden
            cardZoom: root.app.cardZoom
            cardSpacing: root.appSettings.cardSpacing
            cardElevation: root.appSettings.cardElevation
            cardBaseWidth: root.app.cardBaseWidth
            cardBaseHeight: root.app.cardBaseHeight
            cardFlow: root.appSettings.cardFlow
            cardStyle: root.app.cardStyle
            cardSort: root.appSettings.cardSort
            cardPlayButton: root.appSettings.cardPlayButton
            doubleClickLaunches: root.appSettings.doubleClickLaunches
            barStyle: root.appSettings.floatingBarStyle
            barHeight: root.appSettings.floatingBarHeight
            barOpaque: root.appSettings.floatingBarOpaque
            onSelectionChanged: topBar.defocusSearch()
            onGameRightClicked: (index, winX, winY) => root.app.openGameMenu(index, winX, winY,
                libraryView.reorderActive ? idx => libraryView.liftCard(idx) : null)
            onSettingsRequested: (index) => root.app.openGameSettings(index)
            onDownloadActivityClicked: root.app.openDownloads()
            onWineToolsRequested: {
                if (!root.gameActions.selectedGame || !root.gameActions.selectedGame.gameId) return
                if (Date.now() - wineToolsMenu.lastClosedAt < 150) return
                wineToolsMenu.openAbove(libraryView.wineToolsAnchor)
            }
        }

        Repeater {
            id: storePanels
            model: root.app.stores.length

            StorePanel {
                id: storePanel
                required property int index
                viewName: root.app.stores[index].name.toLowerCase()
                currentView: root.app.currentView
                unloadIdle: root.appSettings.unloadStorePages
                onIdleUnloaded: root.gameModel.trim_heap()
                sourceComponent: StoreView {
                    app: root.app
                    store: storePanel.viewName
                    searchText: topBar.searchText
                }
            }
        }

        FadePanel {
            id: downloadsPanel
            shown: root.app.currentView === "downloads"

            DownloadsPage {
                anchors.fill: parent
                downloadModel: root.app.downloadModelRef
                pageVisible: root.app.currentView === "downloads"
                onCancelRequested: (id, displayName) => root.app.confirmCancelDownload(id, displayName)
                onPauseRequested: (id, displayName) => root.app.pauseDownload(id, displayName)
            }
        }
    }

    CategoryContextMenu {
        id: categoryMenu
        appSettings: root.appSettings
        onAddRequested: root.app.categoriesControllerRef.showAdd()
        onEditRequested: (idx, entry) => root.app.categoriesControllerRef.showEdit(idx, entry)
        onDeleteRequested: (idx, entry) => root.app.categoriesControllerRef.showDelete(idx, entry)
        onHideRequested: (idx) => root.app.categoriesControllerRef.setEnabled(idx, false)
        onMoveRequested: (idx) => navTabs.liftCategory(idx)
    }

    ContextMenu {
        id: wineToolsMenu
        items: root.app.wineTools
        onItemClicked: (action) => root.app.runWineTool(action)
    }
}
