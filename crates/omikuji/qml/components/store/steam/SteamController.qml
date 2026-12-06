import QtQuick

QtObject {
    id: ctrl

    property var gameModel: null
    property var steamModel: null

    property var activeDownloads: ({})
    readonly property bool repairable: false

    function activate(index, game) {
        if (game.cardState === "imported") return
        if (!ctrl.gameModel.steam_import_game(game.appName, game.title)) return
        ctrl.refresh()
    }

    function refresh() {
        ctrl.steamModel.refresh()
        ctrl.gameModel.steam_sync_playtime()
    }
}
