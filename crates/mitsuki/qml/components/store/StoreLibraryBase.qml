pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

import mitsuki 1.0
import "../lib/CategoryFilter.js" as CF

Item {
    id: root

    property var storeModel: null
    property var controller: null
    property real cardZoom: 1.0
    property string cardStyle: "normal"
    property int cardSpacing: 16
    property bool cardElevation: false
    property string searchText: ""
    property string cardFlow
    property Component cardDelegate: null
    property int cardBaseWidth: 180
    property bool stretchCards: false
    readonly property var activeDownloads: controller ? controller.activeDownloads : ({})

    property string iconName: ""
    property var login: null
    property var cardSpotlightKeys: ({})

    signal backClicked()

    function _maybeRefresh() {
        if (controller) controller.refresh()
    }
    Component.onCompleted: _maybeRefresh()
    onVisibleChanged: if (visible) _maybeRefresh()

    readonly property int rowCount: rows.count
    readonly property bool hasRows: rowCount > 0

    ModelRowCount {
        id: rows
        model: root.storeModel
    }

    // the grid stays mounted so cached cards paint during live refresh; overlays sit on top (z:90)
    readonly property bool isLoggedIn: storeModel && storeModel.isLoggedIn
    readonly property bool isRefreshing: storeModel && storeModel.isRefreshing === true
    readonly property bool gridReady: gridLoader.status === Loader.Ready

    Loader {
        id: gridLoader
        anchors.fill: parent
        asynchronous: true
        active: root.isLoggedIn && (root.hasRows || !root.isRefreshing)
        opacity: root.gridReady ? 1 : 0
        visible: opacity > 0
        sourceComponent: gridComponent

        Behavior on opacity {
            NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard }
        }
    }

    Component {
        id: gridComponent

        CardGrid {
            id: cardGrid
            model: root.storeModel
            cardZoom: root.cardZoom
            cardBaseWidth: root.cardBaseWidth
            stretchCards: root.stretchCards
            cardSpacing: root.cardSpacing
            cardFlow: root.cardFlow

            headerComponent: Component {
                RowLayout {
                    id: accountRow
                    anchors.fill: parent
                    spacing: 8

                    SpotlightTarget { key: "store.account"; target: accountRow }

                    Text {
                        text: qsTr("Logged in as: %1").arg(root.storeModel ? root.storeModel.displayName : "")
                        color: Theme.textMuted
                        font.pixelSize: Theme.type.label.size
                    }

                    Item { Layout.fillWidth: true }

                    Text {
                        text: qsTr("Games found") + "  ·  " + root.rowCount
                        color: Theme.textMuted
                        font.pixelSize: Theme.type.label.size
                    }

                    IconButton {
                        icon: "sync"
                        size: 32
                        onClicked: root.storeModel.refresh()
                    }

                    IconButton {
                        icon: "logout"
                        size: 32
                        onClicked: root.storeModel.logout()
                    }
                }
            }

            delegate: root.cardDelegate || tileCard

            Component {
                id: tileCard

                BaseCard {
                    id: storeCard
                    required property var modelData
                    required property int index

                    width: cardGrid.cardWidth
                    height: styledHeight
                    cardStyle: root.cardStyle
                    elevation: root.cardElevation

                    property bool isInstalled: modelData.isInstalled
                    property bool isDownloading: root.activeDownloads[modelData.downloadKey] !== undefined
                    property string cardState: modelData.cardState

                    title: modelData.title
                    imageSource: modelData.coverart || ""
                    imageOpacity: isInstalled ? 1.0 : 0.6
                    leftIconName: root.iconName
                    leftIconSize: 20
                    selected: isInstalled
                    clickable: false
                    cardVisible: CF.nameMatches(modelData.title, root.searchText)

                    function primaryAction() {
                        if (!isDownloading) root.controller.activate(index, modelData)
                    }

                    actionComponent: Component {
                        StoreCardAction {
                            icon: {
                                if (storeCard.cardState === "uninstalled") return "add"
                                if (storeCard.cardState === "needs-import") return "download"
                                return "bookmark_check"
                            }
                            visible: !storeCard.isDownloading
                            onClicked: storeCard.primaryAction()
                        }
                    }

                    overlayComponent: isDownloading ? progressOverlay : null

                    SpotlightTarget {
                        key: root.cardSpotlightKeys[storeCard.modelData.appName] || ""
                        target: storeCard
                        activate: () => storeCard.primaryAction()
                    }

                    Component {
                        id: progressOverlay

                        CardProgressOverlay {
                            readonly property var download: root.activeDownloads[storeCard.modelData.downloadKey]
                            bannerArea: storeCard.bannerArea
                            bottomInset: storeCard.overlayBottomInset
                            status: download ? download.status : ""
                            progress: download ? download.progress : 0
                        }
                    }
                }
            }
        }
    }

    DelayedFlag {
        id: loadingShown
        source: root.isLoggedIn && (!root.gridReady || root.isRefreshing && !root.hasRows)
    }

    Item {
        id: loadingOverlay
        anchors.fill: parent
        visible: loadingShown.value
        z: 90

        LoadingSpirit {
            anchors.centerIn: parent
            spiritWidth: Math.round(Math.min(loadingOverlay.width * 0.34, 280))
            text: qsTr("Loading library")
            running: loadingOverlay.visible
        }
    }

    Item {
        id: emptyOverlay
        anchors.fill: parent
        visible: root.isLoggedIn && root.gridReady && !root.isRefreshing && !root.hasRows
        z: 90

        EmptyState {
            anchors.fill: parent
            icon: root.iconName
            text: qsTr("No games in this store")
        }
    }

    StoreLoginOverlay {
        visible: root.login !== null && root.storeModel && !root.storeModel.isLoggedIn
        iconName: root.iconName
        title: root.login ? root.login.title : ""
        description: root.login ? root.login.description : ""
        loginUrl: root.login ? root.login.url() : ""
        toolName: root.login ? root.login.tool : ""
        toolReady: root.storeModel && root.storeModel.toolReady
        toolInstalling: root.storeModel && root.storeModel.toolInstalling
        onLoginRequested: (code) => root.storeModel.login(code)
        onInstallToolRequested: root.storeModel.install_tools()
    }
}
