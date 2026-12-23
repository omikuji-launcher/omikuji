pragma ComponentBehavior: Bound

import QtQuick

import omikuji 1.0
import "../lib/Nav.js" as Nav
import "../lib/PlayState.js" as PlayState

Item {
    id: root

    required property var app

    readonly property Item pageArea: cardRow
    readonly property var menuObstacles: []

    readonly property var appSettings: app.appSettingsRef
    readonly property var actions: app.gameActionsRef
    readonly property var downloadModel: app.downloadModelRef
    readonly property string background: appSettings.consoleBackground || "wave"
    readonly property string page: {
        if (app.currentView === "downloads") return "downloads"
        return app.storeFor(app.currentView) ? "store" : "library"
    }
    readonly property string backdrop: !appSettings.consoleShaderBackgrounds ? "plain"
        : page === "store" ? "starfall"
        : background
    readonly property bool proceduralBackdrop: backdrop !== "hero" && backdrop !== "plain"
    readonly property Item pageItem: ({ library: cardRow, downloads: downloadsPage, store: storePage })[page]
    readonly property Item focusOwner: Nav.navigableOwner(root.Window.activeFocusItem, root)
    readonly property bool inTopBar: Nav.contains(topBar, root.Window.activeFocusItem)

    readonly property var launchHint: {
        switch (actions.playState) {
        case PlayState.Launching: return { button: "south", label: qsTr("Starting"), tone: "muted" }
        case PlayState.Stop: return { button: "south", label: qsTr("Stop"), tone: "danger" }
        case PlayState.Activity: return {
            button: "south",
            label: actions.downloadActivity.kind === "update" ? qsTr("Updating") : qsTr("Installing")
        }
        }
        return { button: "south", label: qsTr("Launch"), tone: actions.hasSelection ? "" : "muted" }
    }

    readonly property bool canGoBack: !app.consoleLocked || inTopBar || topBar.searchExpanded || page !== "library"
    readonly property var backHint: canGoBack ? [{ button: "east", label: qsTr("Back") }] : []
    readonly property var versionHint: cardRow.canCycleVersion ? [{ button: "right_thumb", label: qsTr("Version") }] : []
    readonly property bool overlayShown: app.consoleOverlayShown || quickSettings.shown || storePage.sheetShown
    readonly property real hintInset: hintBar.height + hintBar.anchors.bottomMargin * 2

    readonly property var hints: {
        if (focusOwner === cardRow.list && cardRow.reordering) {
            return [{ button: "south", label: qsTr("Drop") }, { button: "east", label: qsTr("Cancel") }, { button: "dpad", label: qsTr("Move") }]
        }
        if (focusOwner === cardRow.list) {
            return [launchHint, ...backHint, { button: "west", label: qsTr("Options"), tone: actions.hasSelection ? "" : "muted" },
                ...versionHint, { button: "north", label: qsTr("Menu") }, { button: "dpad", label: qsTr("Navigate") }]
        }
        const own = focusOwner && focusOwner.hints ? focusOwner.hints : []
        return own.concat(backHint)
    }

    function drawPool(tied) {
        return cardRow.matchedIds()
            .filter(id => !tied || !tied[id])
            .map(id => root.app.gameModelRef.index_of_id(id))
    }

    function releaseForLaunch() {}

    function _focusContent() {
        switch (root.page) {
        case "library":
            root._pageOpener = null
            cardRow.focusList()
            break
        case "store": storePage.focusContent(); break
        default: if (!Nav.focusFirst(downloadsPage)) downloadsPage.forceActiveFocus()
        }
    }

    property Item _pageOpener: null

    function _openPage(open) {
        root._pageOpener = root.inTopBar ? root.focusOwner : null
        open()
    }

    function _closePage() {
        const opener = root._pageOpener
        root.app.showLibrary()
        Qt.callLater(Nav.focusFirst, opener)
    }

    function _openSearch() {
        if (root.page === "downloads") root.app.showLibrary()
        topBar.openSearch()
        Qt.callLater(root.app.editText, topBar.searchInput)
    }

    function _closeSearch() {
        if (topBar.searchExpanded) topBar.toggleSearch()
        root._focusContent()
    }

    function _back() {
        if (root.inTopBar) root._focusContent()
        else if (topBar.searchExpanded) root._closeSearch()
        else if (root.page !== "library") root._closePage()
        else if (!root.app.consoleLocked) root.appSettings.applyShell(root.app.windowedShell)
    }

    function _secondary() {
        const owner = root.focusOwner
        if (!owner || typeof owner.navSecondary !== "function") return false
        owner.navSecondary()
        return true
    }

    function _cycle(step) {
        if (root.page === "library") cardRow.stepCategory(step)
        else if (root.page === "store") storePage.step(step)
        else return false
        return true
    }

    Keys.onPressed: (event) => {
        const step = Nav.tabCycleStep(event)
        event.accepted = true
        if (step !== 0) event.accepted = root._cycle(step)
        else if (event.key === Qt.Key_F) Nav.focusFirst(topBar)
        else if (event.key === Qt.Key_E) root.app.openGlobalSettings()
        else if (event.key === Qt.Key_Escape) root._back()
        else if (event.key === Qt.Key_Down && root.inTopBar) root._focusContent()
        else if (event.key === Qt.Key_Q && Nav.isPadKey(event)) event.accepted = root._secondary()
        else trap.handleKey(event)
    }

    FocusTrap {
        id: trap
        host: null
        scope: root
        active: true
        sections: [topBar, root.pageItem]
    }

    Component.onCompleted: Qt.callLater(root._focusContent)

    Connections {
        target: root.app
        function onCurrentViewChanged() {
            trap.reset()
            Qt.callLater(root._focusContent)
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: root.page !== "downloads"
        color: Theme.surface
    }

    ShaderEffect {
        id: shaderBackground
        anchors.fill: parent
        visible: root.proceduralBackdrop && root.page !== "downloads"

        property real time: 0
        property size resolution: Qt.size(width, height)
        property color accentColor: Theme.accent
        property color baseColor: Theme.surface
        property color coreColor: Theme.coreTone(Theme.accent)
        property real moyuSize: 40
        property real period: 6.5

        fragmentShader: root.proceduralBackdrop
            ? "qrc:/qt/qml/omikuji/qml/components/consolemode/shaders/" + root.backdrop + ".frag.qsb"
            : ""

        NumberAnimation on time {
            from: 0
            to: 1000000
            duration: 1000000000
            loops: Animation.Infinite
            running: root.visible && shaderBackground.visible
            paused: !root.Window.active
        }
    }

    Item {
        id: heroBackground
        anchors.fill: parent
        visible: root.backdrop === "hero" && root.page !== "downloads"

        Image {
            id: heroImage
            anchors.fill: parent
            source: root.backdrop === "hero" ? cardRow.focusedBanner : ""
            asynchronous: true
            cache: true
            visible: false
        }

        ShaderEffect {
            anchors.fill: parent
            property variant src: heroImage
            property point cropScale: {
                const art = heroImage.implicitWidth / Math.max(heroImage.implicitHeight, 1)
                const view = width / Math.max(height, 1)
                return art > view ? Qt.point(view / art, 1) : Qt.point(1, art / view)
            }
            fragmentShader: root.backdrop === "hero"
                ? "qrc:/qt/qml/omikuji/qml/components/consolemode/shaders/hero.frag.qsb"
                : ""
            visible: heroImage.status === Image.Ready
        }
    }

    ConsoleCardRow {
        id: cardRow
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: 110
        visible: root.page === "library"
        gameModelRef: root.app.gameModelRef
        appSettingsRef: root.appSettings
        controllerKind: root.app.gamepadRef.controllerKind
        actions: root.actions
        searchText: topBar.searchText

        onEscapePressed: root._back()
        onOptionsRequested: if (root.actions.hasSelection) root.app.openGameSheet(root.actions.selectedIndex,
            cardRow.reorderActive ? () => cardRow.liftFocused() : null)
    }

    ConsoleDownloadsPage {
        id: downloadsPage
        anchors.fill: parent
        visible: root.page === "downloads"
        downloadModel: root.downloadModel
        gameModel: root.app.gameModelRef
        bottomInset: root.hintInset
        onPauseRequested: (id, displayName) => root.app.pauseDownload(id, displayName)
        onCancelRequested: (id, displayName) => root.app.confirmCancelDownload(id, displayName)
    }

    ConsoleStorePage {
        id: storePage
        anchors.fill: parent
        visible: root.page === "store"
        app: root.app
        bottomInset: root.hintInset
        searchText: topBar.searchText
    }

    ConsoleTopBar {
        id: topBar
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.topMargin: 28
        anchors.rightMargin: 36
        downloadsActive: root.downloadModel.activeCount > 0

        onSearchClicked: root._openSearch()
        onDownloadsClicked: root._openPage(root.app.openDownloads)
        onStoreClicked: root._openPage(root.app.openFirstStore)
        storesAvailable: root.app.shownStores.length > 0
        drawAvailable: root.page === "library"
        onSearchSubmitted: root._focusContent()
        onSearchClosed: Nav.focusFirst(topBar.searchButton)
        onAppIconClicked: root.app.openGlobalSettings()
        onQuickSettingsClicked: quickSettings.open()
        onAddClicked: root.app.openAddMenu()
        onDrawClicked: root.app.openOmikujiDraw()
    }

    ConsoleQuickSettings {
        id: quickSettings
        anchors.fill: parent
        z: 10
        appSettings: root.appSettings
        controllerKind: root.app.gamepadRef.controllerKind
        canQuit: root.app.consoleLocked
        onQuitRequested: root.app.quit()
    }

    ConsoleHintBar {
        id: hintBar
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottomMargin: 28
        controllerKind: root.app.gamepadRef.controllerKind
        visible: !root.overlayShown
        hints: root.hints
    }
}
