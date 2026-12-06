pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Loader {
    id: view

    required property var app
    required property string store
    property string searchText: ""

    readonly property var _settings: app.appSettingsRef
    readonly property var entry: app.storeFor(store)

    sourceComponent: ({
        steam: steamPage,
        epic: accountPage,
        gog: accountPage,
        nile: accountPage,
        hoyo: gachaPage
    })[store] || null

    readonly property var _shared: ({
        cardZoom: () => view.app.cardZoom,
        cardStyle: () => view.app.cardStyle,
        cardSpacing: () => view._settings.cardSpacing,
        cardElevation: () => view._settings.cardElevation,
        cardFlow: () => view._settings.cardFlow,
        searchText: () => view.searchText
    })

    onLoaded: {
        for (const name in view._shared) view.item[name] = Qt.binding(view._shared[name])
    }

    Connections {
        target: view.item
        ignoreUnknownSignals: true
        function onBackClicked() { view.app.showLibrary() }
    }

    Component {
        id: steamPage
        SteamLibrary {
            gameModel: view.app.gameModelRef
            storeModel: view.entry.model
            controller: view.entry.controller
        }
    }

    Component {
        id: accountPage
        StoreLibraryBase {
            storeModel: view.entry.model
            controller: view.entry.controller
            iconName: view.entry.icon
            login: view.entry.login
        }
    }

    Component {
        id: gachaPage
        GachaLibrary {
            storeModel: view.entry.model
            controller: view.entry.controller
        }
    }
}
