import QtQuick

Item {
    id: ctrl

    anchors.fill: parent
    z: 900

    property var gameModel: null
    property var gogModel: null
    property var downloadModel: null
    property var defaults: null
    property int runnersVersion: 0

    property var activeDownloads: ({})
    readonly property bool repairable: true

    signal installEnqueued()

    function syncDownloads() {
        if (!ctrl.downloadModel) {
            ctrl.activeDownloads = ({})
            return
        }
        try { ctrl.activeDownloads = JSON.parse(ctrl.downloadModel.source_state_json("gog")) || ({}) }
        catch (e) { ctrl.activeDownloads = ({}) }
    }

    Component.onCompleted: syncDownloads()
    onDownloadModelChanged: syncDownloads()

    function activate(index) {
        dialog.gameIndex = index
        dialog.show()
    }

    function refresh() {
        ctrl.gogModel.refresh_tools()
        if (ctrl.gogModel.isLoggedIn) ctrl.gogModel.refresh()
    }

    GogInstallDialog {
        id: dialog
        anchors.fill: parent
        gameModel: ctrl.gameModel
        gogModel: ctrl.gogModel
        runnersVersion: ctrl.runnersVersion
        defaults: ctrl.defaults
        onCancelled: hide()
        onInstallEnqueued: (id) => {
            hide()
            ctrl.installEnqueued()
        }
    }

    Connections {
        target: ctrl.downloadModel
        function onState_changed() { ctrl.syncDownloads() }
        function onInstall_created(id, source, appId, displayName, installPath, prefixPath, runnerVersion, dlcs) {
            if (source !== "gog" || !ctrl.gameModel) return
            let newId = ctrl.gameModel.gog_import_after_install(appId, displayName, prefixPath, runnerVersion, dlcs)
            if (!newId) return
            ctrl.gameModel.syncPlaytime()
            if (ctrl.gogModel) ctrl.gogModel.refresh()
        }
    }
}
