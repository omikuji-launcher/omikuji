pragma ComponentBehavior: Bound

import QtQuick
import QtQml
import QtQuick.Controls

import omikuji 1.0
import "components/lib/Omikuji.js" as Omikuji
import "components/lib/Format.js" as Format
import "components/lib/Nav.js" as Nav

/*
yes this is cursed. yes it works. we ballin
*/

ApplicationWindow {
    id: root

    width: 1060
    height: 640
    minimumWidth: 780
    minimumHeight: 500
    visible: !trayBridge.startHidden()
    title: "Omikuji"
    color: Theme.navBg

    flags: Qt.Window

    Connections {
        target: appSettings
        function onCardSortChanged() {
            gameModel.applySortMode(appSettings.cardSort)
        }
    }

    AppSettingsBridge {
        id: appSettings
        Component.onCompleted: {
            Theme.bindSettings(appSettings)
            Theme.uiScale = Qt.binding(() => root.uiScale)
            Theme.consoleActive = Qt.binding(() => root.consoleActive)
        }
        onShowTrayIconChanged: {
            trayBridge.setEnabled(showTrayIcon)
            if (showTrayIcon) root.pushTrayRecent()
        }
    }

    TrayBridge {
        id: trayBridge

        onShow_window_requested: root.showFromTray()
        onToggle_window_requested: root.toggleFromTray()
        onLaunch_game_requested: (gameId) => root.launchFromTray(gameId)
        onQuit_requested: root.quit()

        Component.onCompleted: {
            initThread()
            setIcon(":/qt/qml/omikuji/qml/icons/app.png")
            if (appSettings.showTrayIcon) {
                setEnabled(true)
                root.pushTrayRecent()
            }
        }
    }

    property var omikujiTied: ({})

    function omikujiDraw() {
        omikujiDialog.reveal(Omikuji.pick(root.shell.drawPool(root.omikujiTied)))
    }

    function openOmikujiDraw() {
        omikujiDialog.open()
        root.omikujiDraw()
    }

    function pushTrayRecent() {
        if (!appSettings.showTrayIcon) return
        let dated = []
        for (let i = 0; i < gameModel.count; i++) {
            let g = gameModel.get_game(i)
            if (!g) continue
            let ts = Date.parse(g.lastPlayed || "") || 0
            if (ts > 0) dated.push({ id: g.gameId, name: g.name, ts: ts })
        }
        dated.sort((a, b) => b.ts - a.ts)
        let out = []
        for (let i = 0; i < Math.min(10, dated.length); i++) {
            out.push({ id: dated[i].id, name: dated[i].name })
        }
        trayBridge.setRecentGames(JSON.stringify(out))
    }

    property bool hiddenForLaunch: false
    onVisibleChanged: if (visible) hiddenForLaunch = false

    function quit() {
        trayBridge.quitApp()
    }

    function showFromTray() {
        if (root.consoleActive) root.showFullScreen()
        else root.visible = true
        root.raise()
        root.requestActivate()
    }

    function toggleFromTray() {
        if (!root.visible) {
            showFromTray()
        } else if (!root.active) {
            root.raise()
            root.requestActivate()
        } else {
            root.visible = false
        }
    }

    signal libraryShown()

    function showLibrary() {
        root.currentView = "library"
        root.libraryShown()
    }

    function openStore(storeName) {
        root.currentView = storeName.toLowerCase()
    }

    function openDownloads() {
        root.currentView = "downloads"
    }

    function openGameSettings(index) {
        root.settingsGameIndex = index
        root.activeModal = "gameSettings"
    }

    function openGlobalSettings() {
        root.activeModal = "globalSettings"
    }

    function openGameMenu(index, winX, winY, onMove) {
        gameMenu.show(index, winX, winY, onMove)
    }

    function openGameSheet(index, onMove) {
        gameMenu.showSheet(index, onMove)
    }

    function openAddMenu() {
        addDialog.open()
    }

    function confirmCancelDownload(id, displayName) {
        cancelDownloadConfirm.message =
            qsTr("This will stop \"%1\" and delete the partially downloaded files.").arg(displayName)
        cancelDownloadConfirm.show(id)
    }

    function pauseDownload(id, displayName) {
        const atRisk = parseInt(downloadModel.partialBytes(id)) || 0
        if (atRisk === 0) {
            downloadModel.pause(id)
            return
        }
        pauseDownloadConfirm.message =
            qsTr("Nile cannot resume a partial file. Pausing \"%1\" throws away the %2 it is currently writing.").arg(displayName).arg(Format.formatBytesShort(atRisk))
        pauseDownloadConfirm.show(id)
    }

    readonly property var stores: [
        { name: "Steam", label: "Steam", icon: "steam", shown: appSettings.showSteam, model: steamModel, controller: steamController },
        { name: "Epic", label: "Epic Games", icon: "shield_moon", shown: appSettings.showEpic, model: epicModel, controller: epicController,
          login: {
              title: qsTr("Login to Epic Games"),
              description: qsTr("To sync your Epic library, you need to provide an authorization code from Epic's website."),
              tool: "Legendary",
              url: () => "https://legendary.gl/epiclogin"
          } },
        { name: "GOG", label: "GOG", icon: "gog", shown: appSettings.showGog, model: gogModel, controller: gogController,
          login: {
              title: qsTr("Login to GOG"),
              description: qsTr("To sync your GOG library, sign in on gog.com and paste the authorization code from the redirect URL."),
              tool: "gogdl",
              url: () => gogModel.get_login_url()
          } },
        { name: "Nile", label: qsTr("Amazon"), icon: "amazon", shown: appSettings.showNile, model: nileModel, controller: nileController,
          login: {
              title: qsTr("Login to Amazon Games"),
              description: qsTr("To sync your Amazon Games library, sign in on amazon.com. When the page finishes redirecting, paste the whole address bar contents here."),
              tool: "nile",
              url: () => nileModel.loginUrl
          } },
        { name: "HoYo", label: qsTr("Gachas"), icon: "local_activity", shown: appSettings.showGachas, model: gachaModel, controller: gachaController }
    ]
    readonly property var shownStores: stores.filter(s => s.shown)

    function storeFor(view) {
        return stores.find(s => s.name.toLowerCase() === view) || null
    }

    function openFirstStore() {
        if (shownStores.length > 0) openStore(shownStores[0].name)
    }

    readonly property var wineTools: [
        { text: qsTr("Configure (winecfg)"),    action: "winecfg" },
        { text: "Winetricks",                    action: "winetricks" },
        { text: qsTr("Registry (regedit)"),      action: "regedit" },
        { text: qsTr("Command Prompt (cmd)"),    action: "cmd" },
        { text: qsTr("File Explorer (explorer)"), action: "explorer" },
        { text: qsTr("Run EXE in prefix…"),      action: "run_exe" },
        { text: qsTr("Run wine command…"),       action: "run_command" },
        { text: qsTr("Kill wineserver"),         action: "killwineserver", danger: true }
    ]

    function runWineTool(action) {
        const game = gameActions.selectedGame
        if (!game || !game.gameId) return
        const gid = game.gameId
        const idx = gameActions.selectedIndex
        if (action === "run_exe") {
            runExePicker.open()
        } else if (action === "run_command") {
            const name = game.name || ""
            const prefixPath = game.prefixPath || ""
            root.withPrefix(idx, () => {
                gameRunCommandDialog.gameId = gid
                gameRunCommandDialog.show(name, prefixPath)
            })
        } else if (action === "killwineserver") {
            gameModel.run_wine_tool(gid, action)
        } else {
            root.withPrefix(idx, () => gameModel.run_wine_tool(gid, action))
        }
    }

    function launchFromTray(gameId) {
        if (!gameId) return
        for (let i = 0; i < gameModel.count; i++) {
            let g = gameModel.get_game(i)
            if (g && g.gameId === gameId) {
                gameActions.play(i)
                return
            }
        }
    }

    onClosing: (close) => {
        if (appSettings.showTrayIcon) {
            close.accepted = false
            root.visible = false
        }
    }

    DefaultsBridge { id: defaultsBridge }

    ComponentsBridge { id: componentsBridge }

    ArchiveManagerBridge { id: archiveManager }

    OfudaBridge { id: ofudaBridge }
    SavesBridge { id: savesBridge }

    ScriptsBridge { id: scriptsBridge }

    MigrationBridge { id: migrationBridge }
    PathsBridge { id: pathsBridge }

    property var archiveActiveInstalls: ({})

    // bumped on runner changes so consumers re-query witout restart
    property int runnersVersion: 0

    property var openLogs: []

    function openGameLogs(gameId, gameName) {
        if (!gameId) return
        for (let i = 0; i < openLogs.length; i++) {
            if (openLogs[i].gameId === gameId) return
        }
        let next = openLogs.slice()
        next.push({ gameId: gameId, gameName: gameName || gameId })
        openLogs = next
    }

    function closeGameLogs(gameId) {
        openLogs = openLogs.filter(w => w.gameId !== gameId)
    }

    function withPrefix(index, then) {
        if (gameModel.needs_prefix_prep(index))
            prefixPrepDialog.start(() => gameModel.prepare_prefix(index), then)
        else
            then()
    }

    readonly property string latestCategory: "runners_latest"
    property var latestToasts: ({})

    readonly property var updatingRunners: {
        let out = {}
        for (let source in root.latestToasts) out[source + "-Latest"] = true
        return out
    }

    function beginLatestToast(source, message) {
        if (root.latestToasts[source] !== undefined) return
        let next = Object.assign({}, root.latestToasts)
        next[source] = toastManager.showProgress("info", qsTr("Updating %1").arg(source), message)
        root.latestToasts = next
    }

    function endLatestToast(source) {
        let id = root.latestToasts[source]
        if (id === undefined) return
        toastManager.dismiss(id)
        let next = Object.assign({}, root.latestToasts)
        delete next[source]
        root.latestToasts = next
    }

    function installKey(category, source, tag) {
        return category + "/" + source + "/" + tag
    }

    function setInstallPhase(key, phase) {
        let next = Object.assign({}, root.archiveActiveInstalls)
        if (phase) next[key] = phase
        else delete next[key]
        root.archiveActiveInstalls = next
    }

    function isRunnerCategory(category) {
        return category === "runners" || category === root.latestCategory
    }

    property var latestToastMuted: ({})

    function latestToastMutedFor(source) {
        return root.latestToastMuted[source] === true
    }

    function unmuteLatestToast(source) {
        delete root.latestToastMuted[source]
    }

    Connections {
        target: archiveManager
        function onInstallStarted(category, source, tag) {
            root.setInstallPhase(root.installKey(category, source, tag), "starting")
            if (category !== root.latestCategory || root.latestToastMutedFor(source)) return
            root.beginLatestToast(source, qsTr("Starting download"))
        }
        function onInstallProgress(category, source, tag, phase, percent) {
            root.setInstallPhase(root.installKey(category, source, tag), phase)
            if (category !== root.latestCategory) return
            let id = root.latestToasts[source]
            if (id === undefined) return
            toastManager.update(id, phase === "extracting"
                ? qsTr("Extracting %1").arg(tag)
                : qsTr("Downloading %1").arg(tag), percent / 100.0)
        }
        function onInstallCompleted(category, source, tag, dir) {
            root.setInstallPhase(root.installKey(category, source, tag), "")
            if (root.isRunnerCategory(category)) root.runnersVersion++
            if (category !== root.latestCategory) return
            root.endLatestToast(source)
            if (!root.latestToastMutedFor(source))
                toastManager.show("success", qsTr("%1 updated").arg(source), tag)
            root.unmuteLatestToast(source)
        }
        function onInstallFailed(category, source, tag, err) {
            root.setInstallPhase(root.installKey(category, source, tag), "")
            if (category !== root.latestCategory) return
            root.endLatestToast(source)
            if (!root.latestToastMutedFor(source))
                toastManager.show("error", qsTr("Couldn't update %1").arg(source), err)
            root.unmuteLatestToast(source)
        }
    }

    Timer {
        interval: 500
        repeat: true
        running: true
        onTriggered: componentsBridge.drainEvents()
    }

    Timer {
        interval: 500
        repeat: true
        running: true
        onTriggered: archiveManager.drainEvents()
    }

    // 150ms so the window and toast manager are mounted before the first toast fires
    Timer {
        id: setupKickTimer
        interval: 150
        repeat: false
        running: true
        onTriggered: {
            if (pathsBridge.legacyRootPending()) configRootNotice.open()
            else root.rootReady()
        }
    }

    function rootReady() {
        appSettings.initWatcher()
        defaultsBridge.initWatcher()
        if (pathsBridge.seededThisRun()) xdgPathsDialog.show(null)
        else continueStartup()
    }

    function continueStartup() {
        let raw = gameModel.changelog_pending()
        let payload = null
        if (raw && raw.length > 0) {
            try { payload = JSON.parse(raw) } catch (e) { payload = null }
        }
        if (payload && payload.body && payload.body.length > 0) {
            changelogDialog.show(payload)
        } else {
            gameModel.mark_changelog_seen()
        }

        if (!appSettings.welcomeSeen) {
            welcomeDialog.show()
        }
    }

    Connections {
        target: componentsBridge
        function onComponentFailed(name, error) {
            toastManager.show("error", qsTr("%1 failed").arg(name), qsTr("Retry it from Settings > Components."))
        }
    }

    // qualified refs so delegate Components don't self-reference their own null proprty
    readonly property var gameModelRef: gameModel
    readonly property var downloadModelRef: downloadModel
    readonly property var appSettingsRef: appSettings
    readonly property var envSetsDialogRef: envSetsDialog
    readonly property var dllSetsDialogRef: dllSetsDialog
    property bool welcomeResumePending: false
    readonly property var componentsBridgeRef: componentsBridge
    readonly property var archiveManagerRef: archiveManager
    readonly property var ofudaBridgeRef: ofudaBridge
    readonly property var savesBridgeRef: savesBridge
    readonly property var scriptsBridgeRef: scriptsBridge
    readonly property var gamepadRef: gamepad
    readonly property var gameActionsRef: gameActions
    readonly property var categoriesControllerRef: categoriesController

    GameModel {
        id: gameModel

        onGame_stopped: (gameId) => {
            if (gameActions.selectedGame && gameActions.selectedGame.gameId === gameId) {
                gameActions.refreshRunState()
            }
            if (root.hiddenForLaunch) root.showFromTray()
        }

        onLaunchProceeding: () => {
            if (appSettings.minimizeOnLaunch) root.minimizeForLaunch()
        }

        onUpdates_queued: (epicCount, gogCount, nileCount, gachaCount) => {
            let total = epicCount + gogCount + nileCount + gachaCount
            if (total <= 0) return
            let bits = []
            if (epicCount > 0) bits.push(epicCount + " Epic")
            if (gogCount > 0) bits.push(gogCount + " GOG")
            if (nileCount > 0) bits.push(nileCount + " Amazon")
            if (gachaCount > 0) bits.push(qsTr("%n gacha(s)", "", gachaCount))
            toastManager.show("info", qsTr("Updates available"), qsTr("%1 queued in Downloads").arg(bits.join(" + ")))
        }

        onLatestRefreshQueued: (sources) => {
            let names = []
            try {
                names = JSON.parse(sources)
            } catch (e) {
                return
            }
            for (let i = 0; i < names.length; i++) {
                root.beginLatestToast(names[i], qsTr("Queued"))
            }
        }

        onLatestRefreshDone: (source) => root.endLatestToast(source)

        Component.onCompleted: {
            gameModel.scan_all_for_updates()
            gameModel.refreshLatestRunners()
            root.pushTrayRecent()
        }
    }

    Connections {
        target: gameModel
        function onDataChanged() { root.pushTrayRecent() }
        function onRowsInserted() { root.pushTrayRecent() }
        function onRowsRemoved() { root.pushTrayRecent() }
    }

    EpicModel { id: epicModel }

    GogModel { id: gogModel }

    NileModel { id: nileModel }

    GachaModel { id: gachaModel }

    SteamModel { id: steamModel }

    SteamController {
        id: steamController
        gameModel: gameModel
        steamModel: steamModel
    }

    DownloadModel {
        id: downloadModel
        onDownload_failed: (id, error) => console.warn("[downloads] failed:", id, error)
        onState_changed: gameActions.refreshDownloadActivity()
    }

    LibraryWatcher {
        id: libWatcher
        onChanged: {
            gameModel.refresh(gameActions.selectedIndex)
            gameActions.resyncSelection()
            gameActions.updateSelection()
        }
        Component.onCompleted: watch(gameModel.library_dir())
    }

    Connections {
        target: gameModel
        function onRowsMoved() { gameActions.resyncSelection() }
        function onRowsInserted() { gameActions.resyncSelection() }
        function onRowsRemoved() { gameActions.resyncSelection() }
    }


    Timer {
        interval: 250
        repeat: true
        running: true
        onTriggered: downloadModel.drain_events()
    }

    // set before switching to settings view; the Loader-mounted page binds to this
    property int settingsGameIndex: -1

    GameActions {
        id: gameActions
        gameModel: root.gameModelRef
        downloadModel: root.downloadModelRef
        updatingRunners: root.updatingRunners
        onDownloadInFlight: root.openDownloads()
        onComponentRequired: (index, skipUpdateCheck, missing) =>
            componentRequiredDialog.start(index, skipUpdateCheck, missing)
        onPrefixPrepRequired: (index, skipUpdateCheck) =>
            prefixPrepDialog.start(() => gameModel.prepare_prefix(index), () => gameActions.launch(index, skipUpdateCheck))
        onLaunchOptionRequired: (index, skipUpdateCheck) =>
            launchOptionDialog.start(index, (option) => gameActions.launch(index, skipUpdateCheck, option))
        onForceLaunched: {
            if (appSettings.minimizeOnLaunch) root.minimizeForLaunch()
        }
    }

    property string currentView: "library"
    property string activeModal: ""

    GamepadBridge {
        id: gamepad
        synthesizeKeys: true
        Component.onCompleted: start()
    }

    FocusHalo {}

    readonly property bool consoleLocked: appSettings.consoleLocked()
    readonly property string shellName: tourRunner.running ? "desktop" : consoleLocked ? "console" : appSettings.shell
    readonly property bool consoleActive: shellName === "console"
    property string windowedShell: "desktop"

    function _rememberWindowedShell() {
        if (appSettings.shell !== "console") root.windowedShell = appSettings.shell
    }

    Connections {
        target: appSettings
        function onShellChanged() { root._rememberWindowedShell() }
    }

    readonly property Item shell: shellLoader.item
    readonly property bool consoleOverlayShown: osk.shown || gameMenu.sheetShown

    function editText(item) {
        osk.open(item)
    }

    property var _offEditRequested: null
    Component.onDestruction: if (_offEditRequested) _offEditRequested()

    function _applyWindowMode() {
        if (root.consoleActive) root.showFullScreen()
        else root.showNormal()
    }

    onConsoleActiveChanged: root._applyWindowMode()
    Component.onCompleted: {
        root._rememberWindowedShell()
        if (!trayBridge.startHidden()) root._applyWindowMode()
        root._offEditRequested = Nav.onEditRequested(item => {
            if (!root.consoleActive) return false
            root.editText(item)
            return true
        })
    }

    function minimizeForLaunch() {
        root.shell.releaseForLaunch()
        if (root.visible) root.hiddenForLaunch = true
        root.visible = false
        root.releaseResources()
        gameModel.trim_heap()
    }

    Timer {
        id: libPollTimer
        interval: 500
        repeat: true
        running: true
        onTriggered: {
            gameModel.check_exited_games()
            gameActions.refreshRunState()
            gameModel.drain_notifications()
            gameModel.drain_launch_requests()
            gameModel.drain_update_notifications()
            gameModel.drain_errors()
            gameModel.drain_install_sizes()
            gameModel.drain_game_details()
            gameModel.drain_game_log_events()
        }
    }

    Connections {
        target: gameModel
        function onNotification(level, title, message) {
            toastManager.show(level, title, message)
        }
        function onUpdate_required(gameId, appId, displayName, fromVersion, toVersion, downloadSize, canDiff, deltaSupported, kind) {
            updateDialog.show({
                gameId: gameId,
                appId: appId,
                displayName: displayName,
                fromVersion: fromVersion,
                toVersion: toVersion,
                downloadBytes: parseInt(downloadSize, 10) || 0,
                canDiff: canDiff,
                deltaSupported: deltaSupported,
                kind: kind
            })
        }
        function onError_required(gameId, displayName, title, message, action) {
            errorDialog.show({
                gameId: gameId,
                displayName: displayName,
                title: title,
                message: message,
                action: action
            })
        }
    }

property real cardZoom: appSettings.cardZoom
    property string cardStyle: appSettings.cardStyle
    readonly property int cardBaseWidth: 180
    readonly property int cardBaseHeight: 240

    readonly property real consoleFit: Math.max(0.5, Math.min(width / 1920, height / 1080, 2.0))
    readonly property real zoom: consoleActive ? appSettings.consoleZoom
        : appSettings.uiScale > 0 ? appSettings.uiScale : 1.0
    property real uiScale: consoleActive ? consoleFit * zoom : zoom

    function applyZoom(value) {
        if (root.consoleActive) appSettings.applyConsoleZoom(value)
        else appSettings.applyUiScale(value)
    }

    Shortcut {
        sequences: ["Ctrl+Plus", "Ctrl+Shift+=", "Ctrl+=", "Ctrl+Up"]
        onActivated: root.applyZoom(root.zoom + 0.1)
    }
    Shortcut {
        sequences: ["Ctrl+-", "Ctrl+Shift+-", "Ctrl+Down"]
        onActivated: root.applyZoom(root.zoom - 0.1)
    }
    Shortcut {
        sequence: "Ctrl+0"
        onActivated: root.applyZoom(1.0)
    }
    Item {
        id: scaledRoot
        width: root.width / root.uiScale
        height: root.height / root.uiScale
        transform: Scale { xScale: root.uiScale; yScale: root.uiScale; origin.x: 0; origin.y: 0 }

    Loader {
        id: shellLoader
        anchors.fill: parent
        focus: true
        sourceComponent: ({ console: consoleShell, showcase: showcaseShell })[root.shellName] || desktopShell
    }

    Component {
        id: showcaseShell
        ShowcaseShell { app: root }
    }

    Component {
        id: desktopShell
        DesktopShell { app: root }
    }

    Component {
        id: consoleShell
        ConsoleShell { app: root }
    }

    EpicController {
        id: epicController
        gameModel: root.gameModelRef
        epicModel: epicModel
        downloadModel: downloadModel
        defaults: defaultsBridge
        runnersVersion: root.runnersVersion
        onInstallEnqueued: root.openDownloads()
    }

    GogController {
        id: gogController
        gameModel: root.gameModelRef
        gogModel: gogModel
        downloadModel: downloadModel
        defaults: defaultsBridge
        runnersVersion: root.runnersVersion
        onInstallEnqueued: root.openDownloads()
    }

    NileController {
        id: nileController
        gameModel: root.gameModelRef
        nileModel: nileModel
        downloadModel: downloadModel
        defaults: defaultsBridge
        runnersVersion: root.runnersVersion
        onInstallEnqueued: root.openDownloads()
    }

    GachaController {
        id: gachaController
        gameModel: root.gameModelRef
        gachaModel: gachaModel
        downloadModel: downloadModel
        defaults: defaultsBridge
        archiveManager: root.archiveManagerRef
        runnersVersion: root.runnersVersion
        onInstallEnqueued: root.openDownloads()
    }

    // hoisted to root so the dim backdrop covers the whole window
    ConfirmDialog {
        id: cancelDownloadConfirm
        anchors.fill: parent
        title: qsTr("Cancel download?")
        confirmText: qsTr("Cancel & delete")
        cancelText: qsTr("Keep")
        destructive: true
        onConfirmed: (id) => { if (downloadModel) downloadModel.cancel(id) }
    }

    ConfirmDialog {
        id: pauseDownloadConfirm
        anchors.fill: parent
        title: qsTr("Pause download?")
        confirmText: qsTr("Pause anyway")
        cancelText: qsTr("Keep downloading")
        destructive: true
        onConfirmed: (id) => { if (downloadModel) downloadModel.pause(id) }
    }

    ConfirmDialog {
        id: refetchMediaConfirm
        anchors.fill: parent
        title: qsTr("Refetch art from SGDB")
        message: qsTr("Replaces the cached banner, cover art, and icon with a fresh pull from SteamGridDB. Manual overrides you've set won't be touched.")
        confirmText: qsTr("Refetch")
        cancelText: qsTr("Cancel")
        onConfirmed: (id) => { if (id && gameModel) gameModel.refetch_media(id) }
    }

    ConfirmDialog {
        id: settingsConfirm
        anchors.fill: parent
        destructive: true
        onConfirmed: (onConfirm) => { if (onConfirm) onConfirm() }
    }

    ImagePreviewDialog {
        id: imagePreviewDialog
        anchors.fill: parent
        title: qsTr("Art preview")
    }

    MediaPickerDialog {
        id: mediaPickerDialog
        anchors.fill: parent
        gameModel: root.gameModelRef
    }

    DefaultsApplyDialog {
        id: defaultsApplyDialog
        anchors.fill: parent
        defaults: defaultsBridge
        gameModel: root.gameModelRef
    }

    SetsDialog {
        id: envSetsDialog
        libRead: () => appSettings.envSetsJson()
        libWrite: (j) => appSettings.applyEnvSetsJson(j)
        copyKey: "launch.env"
        syncKey: "launch.env_sets"
        keyPlaceholder: "VAR_NAME"
        valuePlaceholder: "value"
        titleText: qsTr("Environment sets")
        manageTitle: qsTr("Manage env sets")
    }

    SetsDialog {
        id: dllSetsDialog
        libRead: () => appSettings.dllSetsJson()
        libWrite: (j) => appSettings.applyDllSetsJson(j)
        copyKey: "wine.dll_overrides"
        syncKey: "wine.dll_override_sets"
        keyPlaceholder: "dll_name"
        valuePlaceholder: "n,b"
        titleText: qsTr("DLL override sets")
        manageTitle: qsTr("Manage DLL sets")
    }

    FontSizesDialog {
        id: fontSizesDialog
        appSettings: root.appSettingsRef
    }

    RadiiDialog {
        id: radiiDialog
        appSettings: root.appSettingsRef
    }

    TemplateVarsDialog {
        id: templateVarsDialog
        appSettings: root.appSettingsRef
        gameModel: root.gameModelRef
    }

    LogRulesDialog {
        id: logRulesDialog
        appSettings: root.appSettingsRef
        onColorPickRequested: (initial, onPicked) => colorPickerDialog.pick(initial, onPicked)
    }

    ColorPickerDialog {
        id: colorPickerDialog
    }

    CategoriesController {
        id: categoriesController
        appSettings: appSettings
        gameModel: gameModel
    }

    GameContextMenu {
        id: gameMenu
        gameModel: root.gameModelRef
        actions: root.gameActionsRef
        wineTools: root.wineTools
        wineToolsInMenu: root.shellName === "showcase"
        avoid: root.shell ? root.shell.menuObstacles : []
        controllerKind: gamepad.controllerKind
        onLogsRequested: (gid, gname) => root.openGameLogs(gid, gname)
        onConfigureRequested: (idx) => {
            gameActions.selectedIndex = idx
            root.openGameSettings(idx)
        }
        onCategoriesRequested: (ids) => categoriesController.showForGames(ids)
        onRemoveRequested: (idx) => {
            if (gameActions.selectedIndex === idx) gameActions.selectedIndex = -1
        }
        onWineToolRequested: (action) => root.runWineTool(action)
    }

    ArchiveManageDialog {
        id: archiveManageDialog
        anchors.fill: parent
        archiveManager: archiveManager
        activeInstalls: root.archiveActiveInstalls
        latestCategory: root.latestCategory
        onLatestInstallRequested: (sourceName) => {
            root.latestToastMuted[sourceName] = true
            archiveManager.installLatest(sourceName)
        }
        onVersionDeleted: (category, sourceName, tag) => {
            if (category === "runners") root.runnersVersion++
        }
        onEditSourceRequested: (category, sourceName) => {
            const source = archiveManageDialog.findSource(sourceName)
            if (!source) return
            archiveManageDialog.escEnabled = false
            archiveSourceDialog.showEdit(category, source)
        }

        onRemoveSourceRequested: (category, sourceName) => {
            removeSourceConfirm.message = qsTr("Removes \"%1\" from your sources. Installed versions stay on disk and keep working; adding a source with the same name picks them up again.").arg(sourceName)
            archiveManageDialog.escEnabled = false
            removeSourceConfirm.show({ category: category, source: sourceName })
        }
        onMoveToSteamRequested: (sourceName, tag) => {
            const dir = archiveManager.installedRunnerPath(sourceName, tag)
            steamMoveDialog.show(dir, tag, archiveManager.steamActionFor(dir))
        }
        onClosed: {
            if (!root.welcomeResumePending) return
            root.welcomeResumePending = false
            welcomeDialog.show()
        }
    }

    ArchiveSourceDialog {
        id: archiveSourceDialog
        anchors.fill: parent
        archiveManager: archiveManager
        onShownChanged: if (!shown) archiveManageDialog.escEnabled = true
    }

    FoundInstallsDialog {
        id: foundInstallsDialog
        anchors.fill: parent
        archiveManager: archiveManager
        onDeleteRequested: (category, name, dir) => {
            const err = archiveManager.deleteFoundAt(category, dir)
            if (err !== "") toastManager.show("error", qsTr("Couldn't delete %1").arg(name), err)
            else toastManager.show("success", qsTr("%1 deleted").arg(name), "")
            foundInstallsDialog.refresh()
            if (root.isRunnerCategory(category)) root.runnersVersion++
        }
        onSteamActionRequested: (name, dir, action) => steamMoveDialog.show(dir, name, action)
    }

    SteamMoveDialog {
        id: steamMoveDialog
        anchors.fill: parent
        archiveManager: archiveManager
        onLinksApplied: (name, error) => {
            if (error !== "") {
                toastManager.show("error", qsTr("Couldn't update Steam links"), error)
                return
            }
            foundInstallsDialog.refresh()
            root.runnersVersion++
            toastManager.show("success", qsTr("Steam links updated for %1").arg(name), qsTr("Restart Steam to see it."))
        }
    }

    Connections {
        target: archiveManager
        function onMoveToSteamDone(name, error) {
            if (error && error.length > 0) return
            root.runnersVersion++
            archiveManageDialog.refreshInstalled()
            foundInstallsDialog.refresh()
            toastManager.show("success", qsTr("%1 moved to Steam").arg(name), qsTr("Restart Steam to see it."))
        }
    }

    ConfirmDialog {
        id: removeSourceConfirm
        anchors.fill: parent
        destructive: true
        confirmText: qsTr("Remove")
        onConfirmed: (p) => {
            archiveManageDialog.escEnabled = true
            const err = archiveManager.removeSource(p.category, p.source)
            if (err === "") archiveManageDialog.hide()
            else toastManager.show("error", qsTr("Couldn't remove source"), err)
        }
        onCancelled: archiveManageDialog.escEnabled = true
    }

    Instantiator {
        model: root.openLogs
        active: true
        asynchronous: false
        delegate: GameLogsWindow {
            required property var modelData
            gameId: modelData.gameId
            gameName: modelData.gameName
            gameModel: root.gameModelRef
            appSettings: root.appSettingsRef
            onWindowClosed: root.closeGameLogs(gameId)
        }
    }

    UpdateAvailableDialog {
        id: updateDialog
        anchors.fill: parent
        function reportQueued(newId, title) {
            if (newId && newId.length > 0) {
                toastManager.show("info", title, updateDialog.displayName)
            } else {
                toastManager.show("error", qsTr("Update failed"), qsTr("Could not enqueue update"))
            }
        }
        onUpdateRequested: (gid, aid, fromV) => reportQueued(gameModel.enqueue_game_update(gid, fromV), qsTr("Update queued"))
        onPreDownloadRequested: (gid, fromV, toV) => reportQueued(gameModel.enqueue_game_predownload(gid, fromV, toV), qsTr("Pre-download queued"))
        onPreDownloadDismissed: (gid, version) => gameModel.dismiss_predownload(gid, version)
        onRunAnywayRequested: (gid) => {
            let idx = gameModel.index_of_id(gid)
            if (idx >= 0) gameActions.play(idx, true)
        }
    }

    ChangelogDialog {
        id: changelogDialog
        anchors.fill: parent
        onDismissed: gameModel.mark_changelog_seen()
    }

    OmikujiDrawDialog {
        id: omikujiDialog
        anchors.fill: parent
        gameModel: root.gameModelRef
        onRedrawRequested: root.omikujiDraw()
        onTieRequested: (gameId) => {
            let tied = root.omikujiTied
            tied[gameId] = true
            root.omikujiTied = tied
        }
        onPlayRequested: (index) => {
            gameActions.selectedIndex = index
            gameActions.play(index)
        }
    }

    WelcomeDialog {
        id: welcomeDialog
        anchors.fill: parent
        appSettings: root.appSettingsRef
        componentsBridge: root.componentsBridgeRef
        archiveManager: root.archiveManagerRef
        onUmuInstallRequested: toastManager.show(
            "info",
            qsTr("Installing umu-run"),
            qsTr("See Downloads for progress.")
        )
        onTourRequested: if (!tourRunner.isDone(essentialsTour.tourId)) tourRunner.start(essentialsTour)
        onManageRequested: (category, source, kind) => {
            root.welcomeResumePending = true
            welcomeDialog.close()
            archiveManageDialog.show(category, source, kind, true)
        }
    }

    ErrorDialog {
        id: errorDialog
        anchors.fill: parent
        onActionRequested: (act, gid) => {
            if (act === "open_game_settings") {
                let idx = gameModel.index_of_id(gid)
                if (idx >= 0) root.openGameSettings(idx)
            } else if (act === "open_global_settings") {
                root.openGlobalSettings()
            } else if (act === "open_epic_store") {
                root.openStore("Epic")
            }
        }
    }

    PrefixCreateDialog {
        id: prefixCreateDialog
        anchors.fill: parent
        gameModel: root.gameModelRef
        ofudaBridge: root.ofudaBridgeRef
        defaults: defaultsBridge
    }

    AddDialog {
        id: addDialog
        anchors.fill: parent
        onAddGameChosen: root.activeModal = "addGame"
        onInstallScriptChosen: scriptBrowserDialog.show()
    }

    ScriptBrowserDialog {
        id: scriptBrowserDialog
        anchors.fill: parent
        scriptsBridge: root.scriptsBridgeRef
        onScriptChosen: (path) => scriptRunDialog.show(path)
    }

    ScriptRunDialog {
        id: scriptRunDialog
        anchors.fill: parent
        scriptsBridge: root.scriptsBridgeRef
        gameModel: root.gameModelRef
        ofudaBridge: root.ofudaBridgeRef
        defaults: defaultsBridge
        onInstalled: (gameId, gameName) => toastManager.show("success", qsTr("Game added"), gameName)
    }

    ComponentRequiredDialog {
        id: componentRequiredDialog
        anchors.fill: parent
        componentsBridge: root.componentsBridgeRef
        onLaunchReady: (idx, skip) => gameActions.play(idx, skip)
    }

    PrefixPrepDialog {
        id: prefixPrepDialog
        anchors.fill: parent
        gameModel: root.gameModelRef
    }

    LaunchOptionDialog {
        id: launchOptionDialog
        anchors.fill: parent
        gameModel: root.gameModelRef
    }

    MigrationDialog {
        id: migrationDialog
        anchors.fill: parent
        bridge: migrationBridge
        Component.onCompleted: if (migrationBridge.pending()) start()
    }

    ConfirmDialog {
        id: schemaMigrationDialog
        anchors.fill: parent
        title: qsTr("Translation layers changed")
        maxWidth: 620
        message: qsTr("Until now, Proton switched DXVK, VKD3D and NVAPI on by itself, even when these toggles were off. That has changed. Off now really means off.\n\nSo %n Proton game(s) would start running on Wine's own Direct3D instead of what they use today. Turning those toggles back on keeps them exactly as they are.\n\nEach one is set to Built-in, so it uses the DLLs the runner already ships. Nothing is downloaded and no files are replaced.\n\nWould you like Omikuji to migrate these games for you? They'll behave like they did before if you let it migrate.", "", migrationBridge.schemaPending())
        confirmText: qsTr("Update games")
        cancelText: qsTr("Not now")
        onConfirmed: migrationBridge.runSchema()
        Component.onCompleted: if (!migrationBridge.pending() && migrationBridge.schemaPending() > 0) show(null)
    }

    ConfigRootNoticeDialog {
        id: configRootNotice
        anchors.fill: parent
        bridge: pathsBridge
        onUnderstood: {
            pathsBridge.adoptRoot()
            root.rootReady()
        }
    }

    ConfirmDialog {
        id: xdgPathsDialog
        anchors.fill: parent
        title: qsTr("Use XDG folders?")
        maxWidth: 520
        message: qsTr("Do you want Omikuji to use XDG compliant paths? Otherwise the cache and logs stay under %1.").arg(pathsBridge.dataDir())
        confirmText: qsTr("Yes")
        cancelText: qsTr("No")
        onConfirmed: {
            const err = pathsBridge.useXdgPaths()
            if (err === "") {
                pathsBridge.restartApp()
                return
            }
            toastManager.show("error", qsTr("Couldn't save the folder layout"), err)
            root.continueStartup()
        }
        onCancelled: root.continueStartup()
    }

    PrefixDetailDialog {
        id: prefixDetailDialog
        anchors.fill: parent
        ofudaBridge: root.ofudaBridgeRef
        onDeleteRequested: (p) => {
            const n = (p.games || []).length
            deletePrefixConfirm.message = n > 0
                ? qsTr("This deletes the prefix and everything in it. %n game(s) use it, and it won't be recoverable.", "", n)
                : qsTr("This deletes the prefix and everything in it. It won't be recoverable.")
            prefixDetailDialog.escEnabled = false
            deletePrefixConfirm.show(p)
        }
        onRunCommandRequested: (p) => {
            prefixDetailDialog.escEnabled = false
            ofudaRunCommandDialog.prefix = p
            ofudaRunCommandDialog.show("", p.path || "")
        }
        onSavesRequested: (p) => prefixSavesDialog.show(p)
    }

    PrefixSavesDialog {
        id: prefixSavesDialog
        anchors.fill: parent
        savesBridge: root.savesBridgeRef
        onToastRequested: (level, title, message) => toastManager.show(level, title, message)
        onForgetRequested: (game, snapshot, label) => {
            forgetSnapshotConfirm.message = qsTr("This deletes the %1 snapshot of %2. It won't be recoverable.").arg(label).arg(game)
            forgetSnapshotConfirm.show({ game: game, snapshot: snapshot })
        }
        onForgetSelectedRequested: (count) => {
            forgetSelectedConfirm.message = qsTr("This deletes every snapshot of %n game(s). It won't be recoverable.", "", count)
            forgetSelectedConfirm.show(null)
        }
    }

    ConfirmDialog {
        id: forgetSelectedConfirm
        anchors.fill: parent
        title: qsTr("Delete selected backups?")
        confirmText: qsTr("Delete")
        cancelText: qsTr("Cancel")
        destructive: true
        onConfirmed: prefixSavesDialog.forgetSelected()
    }

    ConfirmDialog {
        id: forgetSnapshotConfirm
        anchors.fill: parent
        title: qsTr("Delete snapshot?")
        confirmText: qsTr("Delete")
        cancelText: qsTr("Cancel")
        destructive: true
        onConfirmed: (p) => prefixSavesDialog.forget(p.game, p.snapshot)
    }

    ConfirmDialog {
        id: deletePrefixConfirm
        anchors.fill: parent
        title: qsTr("Delete prefix?")
        confirmText: qsTr("Delete")
        cancelText: qsTr("Cancel")
        destructive: true
        onConfirmed: (p) => {
            if (ofudaBridge && p) ofudaBridge.deletePrefix(p.path)
            prefixDetailDialog.escEnabled = true
            prefixDetailDialog.close()
        }
        onCancelled: prefixDetailDialog.escEnabled = true
    }

    RunCommandDialog {
        id: ofudaRunCommandDialog
        anchors.fill: parent
        property var prefix: ({})
        running: ofudaBridge.commandRunning
        onSubmitted: (cmd) => ofudaBridge.runCommand(prefix.path || "", prefix.runner || "", cmd)
        onShownChanged: if (!shown) prefixDetailDialog.escEnabled = true

        Connections {
            target: ofudaBridge
            function onCommandOutput(line) { ofudaRunCommandDialog.appendLine(line) }
            function onCommandFinished(ok, error) { ofudaRunCommandDialog.commandDone(ok, error) }
        }
    }

    RunCommandDialog {
        id: gameRunCommandDialog
        anchors.fill: parent
        property string gameId: ""
        expander: (t) => gameModel.expandGameVars(gameId, t)
        running: gameModel.wineCommandRunning
        onSubmitted: (cmd) => gameModel.run_wine_command(gameId, cmd)

        Connections {
            target: gameModel
            function onWineCommandOutput(line) { gameRunCommandDialog.appendLine(line) }
            function onWineCommandFinished(ok, error) { gameRunCommandDialog.commandDone(ok, error) }
        }
    }

    FilePicker {
        id: runExePicker
        title: qsTr("Select EXE to run in prefix")
        startFolder: "/home"
        onPicked: (path) => {
            if (gameActions.selectedGame && gameActions.selectedGame.gameId) {
                let gid = gameActions.selectedGame.gameId
                root.withPrefix(gameActions.selectedIndex, () => gameModel.run_wine_exe(gid, path))
            }
        }
    }

    SettingsModal {
        id: gameSettingsModal
        shown: root.activeModal === "gameSettings"
        sizeKey: "game_settings"
        onCloseRequested: { if (pageItem) pageItem.closeAction(); root.activeModal = "" }
        pageComponent: Component {
            GameSettingsPage {
                gameModel: root.gameModelRef
                downloadModel: root.downloadModelRef
                viewportHeight: gameSettingsModal.viewportHeight
                runnersVersion: root.runnersVersion
                gameIndex: root.settingsGameIndex
                envSetsDialog: root.envSetsDialogRef
                dllSetsDialog: root.dllSetsDialogRef
                onSaveRequested: (idx) => root.activeModal = ""
                onSaveAndPlayRequested: (idx) => {
                    root.activeModal = ""
                    gameActions.play(idx)
                }
                onRefetchMediaRequested: (gid) => refetchMediaConfirm.show(gid)
                onPreviewImageRequested: (src, caption) => imagePreviewDialog.show(src, caption)
                onPickMediaRequested: (gid, kind) => mediaPickerDialog.show(gid, kind)
                onConfirmRequested: (title, message, confirmText, onConfirm) => {
                    settingsConfirm.title = title
                    settingsConfirm.message = message
                    settingsConfirm.confirmText = confirmText
                    settingsConfirm.show(onConfirm)
                }
            }
        }
    }

    SettingsModal {
        id: addGameModal
        shown: root.activeModal === "addGame"
        sizeKey: "add_game"
        onCloseRequested: { if (pageItem) pageItem.closeAction(); root.activeModal = "" }
        pageComponent: Component {
            AddGamePage {
                gameModel: root.gameModelRef
                runnersVersion: root.runnersVersion
                envSetsDialog: root.envSetsDialogRef
                dllSetsDialog: root.dllSetsDialogRef
                onPreviewImageRequested: (src, caption) => imagePreviewDialog.show(src, caption)
                onGameCreated: (gameId) => {
                    root.activeModal = ""
                    for (let i = 0; i < gameModel.count; i++) {
                        let g = gameModel.get_game(i)
                        if (g && g["gameId"] === gameId) {
                            gameActions.selectedIndex = i
                            break
                        }
                    }
                }
                onGameCreatedAndPlay: (gameId) => {
                    root.activeModal = ""
                    for (let i = 0; i < gameModel.count; i++) {
                        let g = gameModel.get_game(i)
                        if (g && g["gameId"] === gameId) {
                            gameActions.selectedIndex = i
                            gameActions.play(i)
                            break
                        }
                    }
                }
            }
        }
    }

    SettingsModal {
        id: globalSettingsModal
        shown: root.activeModal === "globalSettings"
        sizeKey: "global_settings"
        onCloseRequested: root.activeModal = ""
        pageComponent: Component {
            GlobalSettingsPage {
                appSettings: root.appSettingsRef
                componentsBridge: root.componentsBridgeRef
                archiveManager: root.archiveManagerRef
                ofudaBridge: root.ofudaBridgeRef
                savesBridge: root.savesBridgeRef
                defaults: defaultsBridge
                gameModel: root.gameModelRef
                activeInstalls: root.archiveActiveInstalls
                onManageRequested: (category, source, kind) => {
                    archiveManageDialog.show(category, source, kind)
                }
                onAddSourceRequested: (category) => archiveSourceDialog.show(category)
                onManageFoundRequested: (category) => foundInstallsDialog.show(category)
                onManageSetsRequested: (kind) => {
                    if (kind === "vars") templateVarsDialog.open()
                    else (kind === "dll" ? dllSetsDialog : envSetsDialog).openManage()
                }
                onManageFontSizesRequested: fontSizesDialog.open()
                onManageRadiiRequested: radiiDialog.open()
                onColorPickRequested: (initial, onPicked) => colorPickerDialog.pick(initial, onPicked)
                onManageLogRulesRequested: logRulesDialog.show()
                onCategoryAddRequested: categoriesController.showAdd()
                onCategoryEditRequested: (idx, entry) => categoriesController.showEdit(idx, entry)
                onCategoryDeleteRequested: (idx, entry) => categoriesController.showDelete(idx, entry)
                onDefaultsApplyToExistingRequested: defaultsApplyDialog.show()
                onPrefixOpenRequested: (p) => prefixDetailDialog.show(p)
                onPrefixSavesRequested: (p) => prefixSavesDialog.show(p)
                onPrefixCreateRequested: prefixCreateDialog.show()
                onTourRequested: {
                    root.activeModal = ""
                    root.showLibrary()
                    tourRunner.start(essentialsTour)
                }
            }
        }
    }

    // above every dialog so it can point inside them, below toasts
    Tour {
        id: tourRunner
        z: 2500
        appSettings: root.appSettingsRef
    }

    EssentialsTour {
        id: essentialsTour
        app: root
        tour: tourRunner
    }

    // the tour's fake pages, under their install dialogs (2000) and the tour
    Loader {
        anchors.fill: parent
        z: 1900
        active: tourRunner.demo !== ""
        sourceComponent: DemoStage {
            demo: tourRunner.demo
            pageArea: root.shell.pageArea
            gameModel: root.gameModelRef
            defaults: defaultsBridge
            runnersVersion: root.runnersVersion
            cardZoom: root.cardZoom
            cardStyle: root.cardStyle
            cardSpacing: appSettings.cardSpacing
            cardFlow: appSettings.cardFlow
        }
    }

    ConsoleOsk {
        id: osk
        controllerKind: gamepad.controllerKind
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 32
        z: 99000
        opacity: shown ? 1 : 0
        visible: opacity > 0.01
        scale: shown ? 1 : 0.92
        Behavior on opacity { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }
        Behavior on scale { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }
    }

    // z:1000 so it overlays all panels, dropdowns, and dialogs
    ToastManager {
        id: toastManager
        anchors.fill: parent
        z: 99999
    }

    }
}

// TODO might just really need to spend a week just on un-spaghettifying the whole qml. just sayin