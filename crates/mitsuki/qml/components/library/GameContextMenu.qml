import QtQuick
import mitsuki 1.0
import "../lib/PlayState.js" as PlayState
import "../lib/RunnerGrouping.js" as RG

Item {
    id: ctrl
    anchors.fill: parent
    z: 2000

    property var gameModel: null
    property var actions: null
    property var wineTools: []
    property bool wineToolsInMenu: false
    property string controllerKind: "xbox"
    property alias avoid: menu.avoid

    readonly property bool sheetShown: sheet.shown

    signal logsRequested(string gameId, string gameName)
    signal configureRequested(int index)
    signal categoriesRequested(var gameIds)
    signal removeRequested(int index)
    signal wineToolRequested(string action)
    signal gachaActionRequested(int index, string gameId, string action)

    property int currentGameIndex: -1
    property var targetIds: []
    property var prefixes: []

    property var _onMove: null
    property int _pendingIndex: -1
    property real _pendingX: 0
    property real _pendingY: 0

    function show(index, x, y, onMove) {
        ctrl._onMove = onMove || null
        ctrl._pendingIndex = index
        ctrl._pendingX = x
        ctrl._pendingY = y
        if (InputMode.keyboard && !menu.opened) {
            menu.openFor(index, x, y)
            return
        }
        menu.close()
        delayTimer.start()
    }

    function showSheet(index, onMove) {
        ctrl._onMove = onMove || null
        const game = ctrl._prepare(index)
        if (!game) return
        const items = ctrl._withWineTools(ctrl._itemsFor(index, game), game)
        sheet.open(() => items)
    }

    function _prepare(index) {
        if (!ctrl.gameModel) return null
        const game = ctrl.gameModel.get_game(index)
        if (!game) return null

        const acts = ctrl.actions
        const bulk = acts !== null && acts.multiSelection && acts.selectedIds[game.gameId] === true
        if (acts !== null && acts.multiSelection && !bulk) acts.select(index)
        ctrl.targetIds = bulk ? acts.selectedIdsInOrder() : [game.gameId]
        try { ctrl.prefixes = JSON.parse(ctrl.gameModel.prefixesFor(ctrl.targetIds.join(",")) || "[]") }
        catch (e) { ctrl.prefixes = [] }
        ctrl.currentGameIndex = index
        return game
    }

    function _itemsFor(index, game) {
        return ctrl.targetIds.length > 1 ? ctrl._bulkItems() : ctrl._singleItems(index, game)
    }

    function _withWineTools(items, game) {
        if (ctrl.targetIds.length > 1 || !RG.usesPrefix(game.runnerType)) return items
        const at = items.findIndex(item => item.action === "configure") + 1
        return items.slice(0, at)
            .concat([{ text: qsTr("Wine tools"), submenu: ctrl.wineTools }])
            .concat(items.slice(at))
    }

    readonly property string _versionPrefix: "version:"

    function _versionItems(index) {
        const versions = JSON.parse(ctrl.gameModel.versionsJson(index))
        if (versions.length === 0) return []
        const picks = versions.map(v => ({
            text: ctrl.gameModel.is_running(ctrl.gameModel.index_of_id(v.id)) ? qsTr("%1 (running)").arg(v.label) : v.label,
            action: ctrl._versionPrefix + v.id,
            checked: v.shown,
            accent: v.shown
        }))
        return [{
            text: qsTr("Versions"),
            submenu: picks.concat([{ separator: true }, { text: qsTr("Unmerge"), action: "unmerge" }])
        }]
    }

    readonly property string _gachaActionPrefix: "gacha_action:"

    function _gachaActionItems(gameId) {
        return JSON.parse(ctrl.gameModel.gacha_actions(gameId)).map(a => ({
            text: a.label,
            action: ctrl._gachaActionPrefix + a.id,
            accent: a.color === "accent",
            secondary: a.color === "secondary",
            danger: a.color === "error",
            disabled: a.busy
        }))
    }

    function _reselect(id) {
        if (ctrl.actions) ctrl.actions.reselect(ctrl.gameModel.index_of_id(id))
    }

    function _remove(ids, index, withPrefix) {
        const cards = ctrl.gameModel.count
        ctrl.gameModel.removeGames(ids, withPrefix)
        if (ctrl.gameModel.count < cards) ctrl.removeRequested(index)
        else if (ctrl.actions) ctrl.actions.reselect(index)
    }

    function playItem(state) {
        switch (state) {
            case PlayState.Launching: return { text: qsTr("Starting"), disabled: true }
            case PlayState.Stop: return { text: qsTr("Stop"), action: "stop", danger: true }
            default: return { text: qsTr("Play"), action: "play" }
        }
    }

    function _shortcutKinds() {
        return [
            { action: "desktop_shortcut", has: "has_desktop_shortcut", create: "create_desktop_shortcut", remove: "remove_desktop_shortcut",
              one: [qsTr("Create desktop shortcut"), qsTr("Remove desktop shortcut")],
              many: [qsTr("Create desktop shortcuts"), qsTr("Remove desktop shortcuts")] },
            { action: "menu_shortcut", has: "has_menu_shortcut", create: "create_menu_shortcut", remove: "remove_menu_shortcut",
              one: [qsTr("Create application menu shortcut"), qsTr("Remove application menu shortcut")],
              many: [qsTr("Create application menu shortcuts"), qsTr("Remove application menu shortcuts")] },
            { action: "steam_shortcut", has: "has_steam_shortcut", create: "create_steam_shortcut", remove: "remove_steam_shortcut",
              available: "steam_shortcut_available",
              one: [qsTr("Create Steam shortcut"), qsTr("Remove Steam shortcut")],
              many: [qsTr("Create Steam shortcuts"), qsTr("Remove Steam shortcuts")] }
        ]
    }

    function _targets() {
        return ctrl.targetIds
            .map(id => ({ id: id, index: ctrl.gameModel.index_of_id(id) }))
            .filter(t => t.index >= 0)
            .map(t => ({ id: t.id, index: t.index, game: ctrl.gameModel.get_game(t.index) }))
    }

    function _shortcutTargets(kind) {
        return ctrl._targets().filter(t => !kind.available || ctrl.gameModel[kind.available](t.index))
    }

    function _shortcutItem(kind, many) {
        const targets = ctrl._shortcutTargets(kind)
        if (targets.length === 0) return null
        const lacking = targets.some(t => !ctrl.gameModel[kind.has](t.index))
        const texts = many ? kind.many : kind.one
        return { text: lacking ? texts[0] : texts[1], action: kind.action }
    }

    function _applyShortcut(kind) {
        const targets = ctrl._shortcutTargets(kind)
        const lacking = targets.filter(t => !ctrl.gameModel[kind.has](t.index))
        if (lacking.length > 0) lacking.forEach(t => ctrl.gameModel[kind.create](t.index))
        else targets.forEach(t => ctrl.gameModel[kind.remove](t.index))
    }

    function _setFlag(field, key) {
        const targets = ctrl._targets()
        const value = targets.some(t => !t.game[key])
        for (const t of targets) {
            ctrl.gameModel.update_game_field(t.index, field, value ? "true" : "false")
            ctrl.gameModel.save_game(t.id)
        }
    }

    function _sharedItems(many) {
        const targets = ctrl._targets()
        const anyUnfav = targets.some(t => !t.game.favourite)
        const anyShown = targets.some(t => !t.game.hidden)
        return {
            categories: { text: qsTr("Categories"), action: "categories" },
            favorite: { text: anyUnfav ? qsTr("Add to favorites") : qsTr("Remove from favorites"), action: "favorite" },
            hide: { text: anyShown ? qsTr("Hide") : qsTr("Unhide"), action: "hide" },
            shortcuts: { text: qsTr("Shortcuts"), submenu: ctrl._shortcutKinds().map(kind => ctrl._shortcutItem(kind, many)).filter(item => item !== null) }
        }
    }

    function _removeItem(text) {
        let item = { text: text, action: "remove", danger: true }
        if (ctrl.prefixes.length > 0) {
            item.shiftText = ctrl.targetIds.length === 1 ? qsTr("Remove + prefix") : qsTr("Remove + prefixes")
            item.shiftAction = "remove_prefix"
        }
        return item
    }

    function _singleItems(index, game) {
        const shared = ctrl._sharedItems(false)
        const isEpic = game.sourceKind === "epic" && game.sourceAppId && game.sourceAppId.length > 0
        const isGog = game.sourceKind === "gog" && game.sourceAppId && game.sourceAppId.length > 0
        const isNile = game.sourceKind === "nile" && game.sourceAppId && game.sourceAppId.length > 0
        const isGacha = game.sourceKind === "gacha" && game.sourceAppId && game.sourceAppId.length > 0
        const hasLogs = ctrl.gameModel.has_logs_folder(index)
        const logs = [
            { text: qsTr("Show window"), action: "logs" },
            { text: qsTr("Open folder"), action: "logs_folder", disabled: !hasLogs, tooltip: hasLogs ? "" : qsTr("No logs on disk for this game yet") }
        ]

        let built = [
            ctrl.playItem(ctrl.actions ? ctrl.actions.playStateAt(index) : PlayState.Play),
            ...ctrl._versionItems(index),
            { text: qsTr("Logs"), submenu: logs },
            { text: qsTr("Configure"), action: "configure" },
            shared.categories,
            shared.favorite,
            shared.hide,
            shared.shortcuts
        ]
        if (InputMode.keyboard && ctrl._onMove) {
            built.push({ text: qsTr("Move"), action: "move" })
        }
        const manage = [
            { text: qsTr("Browse files"), action: "browse" },
            { text: qsTr("Duplicate"), action: "duplicate" }
        ]
        if (isEpic || isGog || isNile || isGacha) {
            manage.push({ text: qsTr("Check for updates"), action: "check_update", accent: true })
        }
        if (ctrl.gameModel.game_supports_repair(game.gameId)) {
            manage.push({ text: qsTr("Repair"), action: "repair", accent: true })
        }
        if (isGacha) manage.push(...ctrl._gachaActionItems(game.gameId))
        if (isEpic) {
            manage.push({ text: qsTr("Uninstall (Epic Games)"), action: "uninstall_store", danger: true })
        } else if (isGog) {
            manage.push({ text: qsTr("Uninstall (GOG)"), action: "uninstall_store", danger: true })
        } else if (isNile) {
            manage.push({ text: qsTr("Uninstall (Amazon)"), action: "uninstall_store", danger: true })
        }
        built.push({ text: qsTr("Manage"), submenu: manage, accent: true })
        built.push(ctrl._removeItem(qsTr("Remove")))
        return built
    }

    function _bulkItems() {
        const shared = ctrl._sharedItems(true)
        let built = [{ text: qsTr("Merge"), action: "merge" }, shared.favorite, shared.hide, shared.categories, shared.shortcuts]
        if (InputMode.keyboard && ctrl._onMove) {
            built.push({ text: qsTr("Move"), action: "move" })
        }
        built.push(ctrl._removeItem(qsTr("Remove %n game(s)", "", ctrl.targetIds.length)))
        return built
    }

    function _confirmRemoveWithPrefixes() {
        const count = ctrl.targetIds.length
        const outside = ctrl.prefixes.reduce((sum, p) => sum + p.outside, 0)
        if (count === 1) {
            const g = ctrl._targets()[0].game
            const nm = (g && g.name) ? g.name : qsTr("this game")
            removeWithPrefixConfirm.title = qsTr("Remove %1 + prefix?").arg(nm)
            removeWithPrefixConfirm.message = outside > 0
                ? qsTr("This removes %1 and deletes its prefix. %n other game(s) use this prefix and will lose it too. It won't be recoverable.", "", outside).arg(nm)
                : qsTr("This removes %1 and deletes its prefix. It won't be recoverable.").arg(nm)
        } else {
            removeWithPrefixConfirm.title = qsTr("Remove %n game(s) + prefixes?", "", count)
            removeWithPrefixConfirm.message = [
                qsTr("This removes %n game(s) and deletes their prefixes.", "", count),
                outside > 0 ? qsTr("%n other game(s) use them and will lose them too.", "", outside) : "",
                qsTr("It won't be recoverable.")
            ].filter(part => part !== "").join(" ")
        }
        removeWithPrefixConfirm.detail = ctrl.prefixes.map(p => p.path).join("\n")
        removeWithPrefixConfirm.show({ ids: ctrl.targetIds.join(","), idx: ctrl.currentGameIndex })
    }

    Timer {
        id: delayTimer
        interval: 100
        onTriggered: menu.openFor(ctrl._pendingIndex, ctrl._pendingX, ctrl._pendingY)
    }

    ContextMenu {
        id: menu

        function openFor(index, winX, winY) {
            const game = ctrl._prepare(index)
            if (!game) return
            const gameItems = ctrl._itemsFor(index, game)
            items = ctrl.wineToolsInMenu ? ctrl._withWineTools(gameItems, game) : gameItems
            openAtCursor(winX, winY)
        }

        onItemClicked: (action) => ctrl._dispatch(action)
    }

    ConsoleActionSheet {
        id: sheet
        anchors.fill: parent
        controllerKind: ctrl.controllerKind
        onItemClicked: (action) => ctrl._dispatch(action)
    }

    function _dispatch(action) {
        const idx = ctrl.currentGameIndex
        if (idx < 0 || !ctrl.gameModel) return

        if (ctrl.wineTools.some(tool => tool.action === action)) {
            ctrl.wineToolRequested(action)
            return
        }

        const shortcut = ctrl._shortcutKinds().find(kind => kind.action === action)
        if (shortcut) {
            ctrl._applyShortcut(shortcut)
            return
        }

        const g = ctrl.gameModel.get_game(idx)
        const gid = g && g.gameId ? g.gameId : ""

        if (action.startsWith(ctrl._versionPrefix)) {
            const id = action.slice(ctrl._versionPrefix.length)
            ctrl.gameModel.showVersion(id)
            ctrl._reselect(id)
            return
        }

        if (action.startsWith(ctrl._gachaActionPrefix)) {
            ctrl.gachaActionRequested(idx, gid, action.slice(ctrl._gachaActionPrefix.length))
            return
        }

        switch (action) {
            case "merge":
                ctrl.gameModel.mergeGames(ctrl.targetIds.join(","), gid)
                ctrl._reselect(gid)
                break
            case "unmerge":
                ctrl.gameModel.unmergeGames(gid)
                ctrl._reselect(gid)
                break
            case "play":
                if (ctrl.actions) ctrl.actions.play(idx)
                break
            case "stop":
                if (ctrl.actions && gid) ctrl.actions.stop(gid)
                break
            case "logs":
                if (gid) ctrl.logsRequested(gid, g.name || gid)
                break
            case "logs_folder":
                ctrl.gameModel.open_logs_folder(idx)
                break
            case "move":
                if (ctrl._onMove) ctrl._onMove(idx)
                break
            case "configure":
                ctrl.configureRequested(idx)
                break
            case "categories":
                ctrl.categoriesRequested(ctrl.targetIds)
                break
            case "browse":
                ctrl.gameModel.browse_files(idx)
                break
            case "favorite":
                ctrl._setFlag("meta.favourite", "favourite")
                break
            case "hide":
                ctrl._setFlag("meta.hidden", "hidden")
                break
            case "duplicate":
                ctrl.gameModel.duplicate_game(idx)
                break
            case "remove":
                ctrl._remove(ctrl.targetIds.join(","), idx, false)
                break
            case "remove_prefix":
                ctrl._confirmRemoveWithPrefixes()
                break
            case "uninstall_store":
                if (!gid) break
                uninstallConfirm.title = qsTr("Uninstall %1?").arg(g.name || qsTr("this game"))
                uninstallConfirm.message = g.sourceKind === "epic"
                    ? qsTr("Legendary will delete the game files from disk. This cannot be undone.")
                    : qsTr("The game files will be deleted from disk. This cannot be undone.")
                uninstallConfirm.show({ id: gid })
                break
            case "check_update":
                if (gid) ctrl.gameModel.check_game_update(gid)
                break
            case "repair":
                if (gid) ctrl.gameModel.enqueue_game_repair(gid)
                break
        }
    }

    ConfirmDialog {
        id: uninstallConfirm
        anchors.fill: parent
        confirmText: qsTr("Uninstall")
        cancelText: qsTr("Keep")
        destructive: true
        onConfirmed: (payload) => {
            if (payload && payload.id && ctrl.gameModel) ctrl.gameModel.uninstall_store_game(payload.id)
        }
    }

    ConfirmDialog {
        id: removeWithPrefixConfirm
        anchors.fill: parent
        confirmText: qsTr("Remove + delete")
        cancelText: qsTr("Cancel")
        destructive: true
        onConfirmed: (payload) => {
            if (payload && ctrl.gameModel) ctrl._remove(payload.ids, payload.idx, true)
        }
    }
}
