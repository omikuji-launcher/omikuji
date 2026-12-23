pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

// a new gameModel call in GachaInstallDialog needs a copy in demoBridge or the demo dialog breaks at runtime
Item {
    id: root

    required property var stage

    ListModel {
        id: demoStore

        readonly property bool isFetching: false
        readonly property bool isRefreshing: false

        ListElement { title: "Honkers: Stair Chairs"; appName: "demo-honkers"; appIdPrefix: "star-rail"; letter: "H"; coverart: "" }
    }

    DemoBridge {
        id: demoBridge
        gameModel: root.stage.gameModel

        function get_gacha_manifest(id) {
            return JSON.stringify({
                display_name: demoStore.get(0).title,
                app_id_prefix: "demo-honkers",
                editions: [
                    { id: "china", label: "China", uses_temp_dir: false },
                    { id: "global", label: "Global", uses_temp_dir: false }
                ]
            })
        }
        function gacha_display_name(id, edition) { return demoStore.get(0).title }
        function gacha_pack_picker(id, edition) { return "null" }
        function gacha_detect_edition(id, path) { return "" }
        function gacha_check_existing_install(id, edition, path, temp) { return "{}" }
        function gachaOtherEdition(appId) { return "demo-honkers" }
        function fetch_gacha_install_size(requestId, id, edition, packs) {
            replySize(requestId, { download: 2400000000, install: 3100000000 })
        }
    }

    QtObject {
        id: demoDownloads
        function enqueue_gacha() { return "" }
    }

    DemoPage {
        stage: root.stage

        GachaLibrary {
            anchors.fill: parent
            storeModel: demoStore
            cardZoom: root.stage.cardZoom
            cardStyle: root.stage.cardStyle
            cardSpacing: root.stage.cardSpacing
            cardFlow: root.stage.cardFlow
            cardSpotlightKeys: ({ "demo-honkers": "demo.gacha.card" })
            controller: QtObject {
                function refresh() {}
                function activate(index) { dialog.show() }
            }
        }
    }

    GachaInstallDialog {
        id: dialog
        anchors.fill: parent
        manifestId: "demo-honkers"
        gameModel: demoBridge
        downloadModel: demoDownloads
        defaults: root.stage.defaults
        runnersVersion: root.stage.runnersVersion
        onCancelled: hide()
    }
}
