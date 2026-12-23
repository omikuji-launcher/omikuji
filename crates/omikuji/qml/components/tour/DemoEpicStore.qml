pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

// a new gameModel call in EpicInstallDialog needs a copy in demoBridge or the demo dialog breaks at runtime
Item {
    id: root

    required property var stage

    ListModel {
        id: demoStore

        readonly property bool isLoggedIn: true
        readonly property bool isRefreshing: false
        readonly property bool toolReady: true
        readonly property bool toolInstalling: false
        readonly property string displayName: "TheHumbleMagicalWizardWhyIsThisNameSoLongPleaseMakeItStop9000"

        function refresh() {}
        function logout() {}
        function get_game_at(i) { return get(i) }
        function enqueue_install() { return "" }

        ListElement { title: "Wizard Goose"; appName: "demo-goose"; isInstalled: false; hasLibraryEntry: false; cardState: "uninstalled"; coverart: ""; banner: ""; installPath: "" }
        ListElement { title: "Honkers: Stair Chairs"; appName: "demo-honkers"; isInstalled: false; hasLibraryEntry: false; cardState: "uninstalled"; coverart: ""; banner: ""; installPath: "" }
        ListElement { title: "Moyu Café"; appName: "demo-moyu"; isInstalled: false; hasLibraryEntry: false; cardState: "uninstalled"; coverart: ""; banner: ""; installPath: "" }
    }

    DemoBridge {
        id: demoBridge
        gameModel: root.stage.gameModel

        signal game_details_result(string requestId, string payload)

        function epic_check_existing_install(app, path) {
            return app === "demo-moyu" ? JSON.stringify({ bytes: 18400000000 }) : "{}"
        }
        function epic_dir_has_game(exe, path) { return false }
        function installed_dlcs(app) { return "[]" }
        function fetch_epic_game_details(requestId, app) {}

        function fetch_epic_install_size(requestId, app) {
            replySize(requestId, {
                download: 2400000000,
                install: 3100000000,
                launchExe: "",
                dlcs: JSON.stringify(app === "demo-moyu" ? [] : [
                    { id: "demo-dlc-hats", title: "Goose Hats Pack" },
                    { id: "demo-dlc-honk", title: "Extra Honks" }
                ])
            })
        }
    }

    DemoPage {
        id: page
        stage: root.stage

        SpotlightTarget { key: "demo.store"; target: page }

        StoreLibraryBase {
            anchors.fill: parent
            iconName: "shield_moon"
            storeModel: demoStore
            cardZoom: root.stage.cardZoom
            cardStyle: root.stage.cardStyle
            cardSpacing: root.stage.cardSpacing
            cardFlow: root.stage.cardFlow
            cardSpotlightKeys: ({ "demo-goose": "demo.store.card", "demo-moyu": "demo.store.moyu" })
            controller: QtObject {
                property var activeDownloads: ({})
                function refresh() {}
                function activate(index) {
                    dialog.gameIndex = index
                    dialog.show()
                }
            }
        }
    }

    EpicInstallDialog {
        id: dialog
        gameModel: demoBridge
        epicModel: demoStore
        defaults: root.stage.defaults
        runnersVersion: root.stage.runnersVersion
        onCancelled: hide()
    }
}
