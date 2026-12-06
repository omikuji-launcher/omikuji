import QtQuick

Item {
    id: ctrl

    anchors.fill: parent
    z: 900

    property var gameModel: null
    property var gachaModel: null
    property var downloadModel: null
    property var defaults: null
    property var archiveManager: null
    property int runnersVersion: 0

    property var activeDownloads: ({})
    readonly property bool repairable: false

    signal installEnqueued()

    function activate(index, game) {
        dialog.manifestId = game.appName
        dialog.show()
    }

    function refresh() {
        ctrl.gachaModel.refresh()
        ctrl.gachaModel.ensure()
    }

    GachaInstallDialog {
        id: dialog
        anchors.fill: parent
        gameModel: ctrl.gameModel
        downloadModel: ctrl.downloadModel
        runnersVersion: ctrl.runnersVersion
        defaults: ctrl.defaults
        archiveManager: ctrl.archiveManager
        onCancelled: hide()
        onInstallEnqueued: (id) => {
            hide()
            ctrl.installEnqueued()
        }
        onImported: (gameId) => hide()
    }

    Connections {
        target: ctrl.downloadModel
        function onDownload_completed(id, source, appId, displayName, installPath, prefixPath, runnerVersion, dlcs, optionsCsv, packsCsv) {
            if (!ctrl.gameModel) return
            if (["hoyo", "endfield", "kuro", "yostar"].indexOf(source) === -1) return
            let raw = ctrl.gameModel.gacha_manifest_for_app_id(appId)
            if (!raw || raw.length === 0) {
                console.warn("[gacha] no manifest for", source, "app_id:", appId)
                return
            }
            let m = null
            try { m = JSON.parse(raw) } catch (e) { m = null }
            if (m) {
                ctrl.gameModel.gacha_import_after_install(
                    m.manifest_id, m.edition_id,
                    installPath, runnerVersion, prefixPath, optionsCsv, packsCsv
                )
            }
        }
    }
}
