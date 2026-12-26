pragma ComponentBehavior: Bound

import QtQuick
import "../lib/CategoryFilter.js" as CF
import "../lib/PlayState.js" as PlayState


QtObject {
    id: root

    property var gameModel: null
    property var downloadModel: null
    property var updatingRunners: ({})

    property int selectedIndex: -1
    property var selectedGame: null
    property string selectedGameId: ""
    property var selectedIds: ({})
    readonly property int selectionCount: Object.keys(root.selectedIds).length
    readonly property bool multiSelection: root.selectionCount > 1
    property bool isRunning: false
    property bool isLaunching: false
    property bool anyRunning: false
    property var downloadActivity: null

    readonly property bool hasSelection: root.selectionValid()
    readonly property bool hasActivity:
        root.downloadActivity !== null && root.downloadActivity !== undefined
    readonly property bool runnerUpdating:
        root.selectedGame !== null && root.updatingRunners[root.selectedGame.runner] === true

    readonly property int playState:
        PlayState.stateFor(root.isLaunching, root.isRunning, root.hasActivity)

    signal downloadInFlight()
    signal componentRequired(int index, bool skipUpdateCheck, string missing)
    signal prefixPrepRequired(int index, bool skipUpdateCheck)
    signal launchOptionRequired(int index, bool skipUpdateCheck)
    signal forceLaunched(int index)

    function idAt(index) {
        const game = root.gameModel ? root.gameModel.get_game(index) : null
        return game ? (game["gameId"] || "") : ""
    }

    function select(index) {
        const id = root.idAt(index)
        root.selectedIds = id !== "" ? { [id]: true } : {}
        root.selectedIndex = index
    }

    function toggleSelect(index) {
        const id = root.idAt(index)
        if (id === "") return
        let ids = Object.assign({}, root.selectedIds)
        if (ids[id]) {
            delete ids[id]
            root.selectedIds = ids
            if (index === root.selectedIndex) root.resyncPrimary()
            return
        }
        ids[id] = true
        root.selectedIds = ids
        root.selectedIndex = index
    }

    function selectRange(indices) {
        let ids = {}
        for (const i of indices) {
            const id = root.idAt(i)
            if (id !== "") ids[id] = true
        }
        root.selectedIds = ids
    }

    function clearBatch() {
        if (root.multiSelection) root.select(root.selectedIndex)
    }

    function selectedIdsInOrder() {
        return Object.keys(root.selectedIds)
            .map(id => ({ id: id, at: root.gameModel.index_of_id(id) }))
            .filter(entry => entry.at >= 0)
            .sort((a, b) => a.at - b.at)
            .map(entry => entry.id)
    }

    function resyncPrimary() {
        const order = root.selectedIdsInOrder()
        root.selectedGameId = order.length > 0 ? order[0] : ""
        root.resyncSelection()
    }

    function selectionValid() {
        return root.gameModel !== null
            && root.selectedIndex >= 0
            && root.selectedIndex < root.gameModel.count
    }

    function playStateAt(index) {
        if (root.gameModel === null || index < 0 || index >= root.gameModel.count) return PlayState.Play
        return PlayState.stateFor(root.gameModel.is_launching(index), root.gameModel.is_running(index), false)
    }

    function refreshRunState() {
        let valid = root.selectionValid()
        root.isRunning = valid && root.gameModel.is_running(root.selectedIndex)
        root.isLaunching = valid && root.gameModel.is_launching(root.selectedIndex)
        root.anyRunning = root.gameModel !== null && root.gameModel.is_any_running()
    }

    function resyncSelection() {
        root._pruneSelectedIds()
        root.selectedIndex = root.selectedGameId === "" ? -1 : root.gameModel.index_of_id(root.selectedGameId)
    }

    function updateSelection() {
        if (!root.selectionValid()) {
            root.selectedGame = null
            return
        }
        let game = root.gameModel.get_game(root.selectedIndex)
        root.selectedGame = {
            name: game["name"],
            playtime: game["playtime"] || 0,
            lastPlayed: game["lastPlayed"] || "",
            runner: game["runner"] || "",
            runnerType: game["runnerType"] || "",
            gameId: game["gameId"] || "",
            sourceAppId: game["sourceAppId"] || "",
            prefixPath: game["prefixPath"] || ""
        }
        root.refreshDownloadActivity()
    }

    function refreshDownloadActivity() {
        if (!root.selectedGame || !root.selectedGame.gameId) {
            root.downloadActivity = null
            return
        }
        let raw = root.downloadModel.active_for_game_id(root.selectedGame.gameId)
        if (!raw || raw.length === 0) {
            root.downloadActivity = null
            return
        }
        try {
            root.downloadActivity = JSON.parse(raw)
        } catch (e) {
            console.warn("active_for_game_id returned bad json:", raw)
            root.downloadActivity = null
        }
    }

    // redirects to downloads if an install is in flight, launching mid-patch would read files teh patcher is rewriting
    function play(index, forceSkipUpdateCheck = false) {
        if (root.gameModel === null || index < 0 || index >= root.gameModel.count) return false
        let game = root.gameModel.get_game(index)
        let gid = game ? (game["gameId"] || "") : ""
        if (gid.length > 0) {
            let raw = root.downloadModel.active_for_game_id(gid)
            if (raw && raw.length > 0) {
                root.downloadInFlight()
                return false
            }
        }
        let missing = root.gameModel.missing_component(index)
        if (missing.length > 0) {
            root.componentRequired(index, forceSkipUpdateCheck, missing)
            return true
        }
        if (root.gameModel.needs_prefix_prep(index)) {
            root.prefixPrepRequired(index, forceSkipUpdateCheck)
            return true
        }
        return root.launch(index, forceSkipUpdateCheck)
    }

    function launch(index, forceSkipUpdateCheck, option = "") {
        if (option === "" && root.gameModel.launch_choice_missing(index)) {
            root.launchOptionRequired(index, forceSkipUpdateCheck)
            return true
        }
        if (forceSkipUpdateCheck) {
            if (!root.gameModel.launch_game_force(index, option)) return false
            root.isLaunching = true
            root.forceLaunched(index)
            return true
        }
        if (!root.gameModel.launch_game(index, option)) return false
        root.isLaunching = true
        return true
    }

    function launchKeepingSave(index, option, side) {
        if (!root.gameModel.launch_keeping_save(index, option, side)) return false
        root.isLaunching = true
        root.forceLaunched(index)
        return true
    }

    function stop(gameId = "") {
        let id = gameId.length > 0 ? gameId : root.selectedGameId
        if (id.length === 0) return false
        return root.gameModel.stop_game(id)
    }

    function toggle(index) {
        switch (root.playStateAt(index)) {
        case PlayState.Play: return root.play(index)
        case PlayState.Stop: return root.stop(root.gameModel.get_game(index)["gameId"] || "")
        }
        return false
    }

    function _pruneSelectedIds() {
        const present = root.selectedIdsInOrder()
        if (present.length === root.selectionCount) return
        let ids = {}
        for (const id of present) ids[id] = true
        root.selectedIds = ids
    }

    function reselect(index) {
        root.select(index)
        root._adoptSelection()
    }

    function nextVersion(category, showHidden) {
        if (!root.selectedGame || root.multiSelection) return ""
        const versions = JSON.parse(root.gameModel.versionsJson(root.selectedIndex))
        const shown = versions.findIndex(version => version.shown)
        const next = versions.slice(shown + 1).concat(versions.slice(0, Math.max(0, shown))).find(version => {
            const game = root.gameModel.get_game(root.gameModel.index_of_id(version.id))
            return CF.acceptsVersion(category, root.gameModel, root.selectedIndex, game, showHidden)
        })
        return next ? next.id : ""
    }

    function cycleVersion(category, showHidden) {
        const id = root.nextVersion(category, showHidden)
        if (id === "") return false
        root.gameModel.showVersion(id)
        root.reselect(root.gameModel.index_of_id(id))
        return true
    }

    onSelectedIndexChanged: root._adoptSelection()

    function _adoptSelection() {
        let game = root.selectionValid() ? root.gameModel.get_game(root.selectedIndex) : null
        root.selectedGameId = (game && game["gameId"]) ? game["gameId"] : ""
        if (root.selectedGameId === "") root.selectedIds = {}
        else if (!root.selectedIds[root.selectedGameId]) root.selectedIds = { [root.selectedGameId]: true }
        root.refreshRunState()
        root.updateSelection()
    }

    property Timer launchPoll: Timer {
        interval: 60
        repeat: true
        running: root.isLaunching
        onTriggered: root.refreshRunState()
    }
}
