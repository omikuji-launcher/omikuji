pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../lib/Nav.js" as Nav

Item {
    id: page

    required property var app
    property real sideMargin: 64
    property real bottomInset: 0
    property string searchText: ""

    readonly property var stores: app.shownStores
    readonly property int currentIndex: stores.findIndex(s => s.name.toLowerCase() === app.currentView)

    function step(delta) {
        if (stores.length === 0) return
        const next = (Math.max(currentIndex, 0) + delta + stores.length) % stores.length
        app.openStore(stores[next].name)
    }

    function focusContent() {
        focusRetry.attempts = 0
        _tryFocus()
    }

    function _tryFocus() {
        if (page._loginShown) {
            Nav.focusFirst(loginPanel)
            return
        }
        const owner = Nav.focusFirst(view)
        if (owner === null) {
            page.forceActiveFocus()
            if (page.visible && focusRetry.attempts < 40) {
                focusRetry.attempts++
                focusRetry.restart()
            }
            return
        }
        const first = typeof owner.navRectItem === "function" ? owner.navRectItem() : null
        if (first && typeof owner.navEnter === "function") owner.navEnter(first)
    }

    Timer {
        id: focusRetry
        property int attempts: 0
        interval: 50
        onTriggered: page._tryFocus()
    }

    ConsoleTabRow {
        id: tabs
        x: page.sideMargin
        y: 110
        labels: page.stores.map(s => s.label)
        currentIndex: page.currentIndex
        controllerKind: page.app.gamepadRef.controllerKind
        onTabClicked: (index) => page.app.openStore(page.stores[index].name)
    }

    ConsoleStoreGrid {
        id: view
        anchors.top: tabs.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.leftMargin: page.sideMargin - bleed
        anchors.rightMargin: page.sideMargin - bleed
        anchors.bottomMargin: page.bottomInset
        entry: page._entry
        searchText: page.searchText
        extraHints: page._accountActive ? [{ button: "west", label: qsTr("Account") }] : []
        onSecondaryRequested: page._openAccount()
    }

    readonly property var _entry: currentIndex >= 0 ? stores[currentIndex] : null
    readonly property var _model: view.storeModel
    readonly property bool _busy: _model !== null && (_model.isRefreshing || _model.isFetching === true)
    readonly property bool _hasAccount: _entry !== null && _entry.login !== undefined && _model !== null
    readonly property bool _loginShown: _hasAccount && !_model.isLoggedIn

    on_LoginShownChanged: if (visible) Qt.callLater(page.focusContent)

    readonly property bool _accountActive: _hasAccount && _model.isLoggedIn
    readonly property bool sheetShown: accountSheet.shown

    ShadowedText {
        anchors.right: parent.right
        anchors.rightMargin: page.sideMargin
        anchors.verticalCenter: tabs.verticalCenter
        visible: page._accountActive
        text: page._model ? qsTr("%1  ·  %n game(s)", "", view.count).arg(page._model.displayName) : ""
        color: Theme.textMuted
        font.pixelSize: Theme.consoleType.label.size
    }

    ConsoleActionSheet {
        id: accountSheet
        anchors.fill: parent
        z: 10
        controllerKind: page.app.gamepadRef.controllerKind
        onItemClicked: (action) => {
            if (action === "refresh") page._model.refresh()
            else if (action === "logout") page._model.logout()
        }
    }

    function _openAccount() {
        if (!page._accountActive) return
        accountSheet.open(() => [
            { text: qsTr("Refresh"), action: "refresh" },
            { text: qsTr("Log out"), action: "logout", danger: true }
        ])
    }

    ConsoleStoreLogin {
        id: loginPanel
        anchors.centerIn: view
        width: Math.min(view.width - page.sideMargin * 2, 720)
        visible: page._loginShown
        entry: page._entry
    }

    LoadingSpirit {
        anchors.centerIn: view
        visible: view.count === 0 && page._busy
        running: visible
    }

    ShadowedText {
        anchors.centerIn: view
        visible: view.count === 0 && !page._busy && !page._loginShown
        text: qsTr("No games found")
        color: Theme.textMuted
        font.pixelSize: Theme.consoleType.title.size
        font.weight: Theme.consoleType.title.weight
    }
}
