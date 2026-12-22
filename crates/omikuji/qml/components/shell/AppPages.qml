pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: root

    required property var app
    property string searchText: ""
    property bool bannerCards: false

    function releaseForLaunch() {
        for (let i = 0; i < storePanels.count; i++) storePanels.itemAt(i).keepAlive = false
    }

    Repeater {
        id: storePanels
        model: root.app.stores.length

        StorePanel {
            id: storePanel
            required property int index
            viewName: root.app.stores[index].name.toLowerCase()
            currentView: root.app.currentView
            unloadIdle: root.app.appSettingsRef.unloadStorePages
            onIdleUnloaded: root.app.gameModelRef.trim_heap()
            sourceComponent: StoreView {
                app: root.app
                store: storePanel.viewName
                searchText: root.searchText
                bannerCards: root.bannerCards
            }
        }
    }

    FadePanel {
        shown: root.app.currentView === "downloads"

        DownloadsPage {
            anchors.fill: parent
            downloadModel: root.app.downloadModelRef
            pageVisible: root.app.currentView === "downloads"
            onCancelRequested: (id, displayName) => root.app.confirmCancelDownload(id, displayName)
            onPauseRequested: (id, displayName) => root.app.pauseDownload(id, displayName)
        }
    }
}
