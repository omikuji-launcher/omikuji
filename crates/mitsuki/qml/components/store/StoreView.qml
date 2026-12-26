pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

Loader {
    id: view

    required property var app
    required property string store
    property string searchText: ""
    property bool bannerCards: false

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
        stretchCards: () => view.bannerCards,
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
        id: bannerCard
        BannerStoreCard {
            controller: view.entry.controller
            searchText: view.searchText
            localCover: view.item?.localCover ?? null
        }
    }

    Component {
        id: steamPage
        SteamLibrary {
            gameModel: view.app.gameModelRef
            storeModel: view.entry.model
            controller: view.entry.controller
            cardDelegate: view.bannerCards ? bannerCard : null
            cardBaseWidth: view.bannerCards ? 300 : 180
        }
    }

    Component {
        id: accountPage
        StoreLibraryBase {
            storeModel: view.entry.model
            controller: view.entry.controller
            cardDelegate: view.bannerCards ? bannerCard : null
            cardBaseWidth: view.bannerCards ? 300 : 180
            iconName: view.entry.icon
            login: view.entry.login
        }
    }

    Component {
        id: gachaPage
        GachaLibrary {
            storeModel: view.entry.model
            controller: view.entry.controller
            cardDelegate: view.bannerCards ? bannerCard : null
            cardBaseWidth: view.bannerCards ? 300 : 180
        }
    }
}
