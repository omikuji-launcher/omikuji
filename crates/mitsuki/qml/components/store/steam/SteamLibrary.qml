pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0
import "../../lib/CategoryFilter.js" as CF

Item {
    id: root

    property var gameModel: null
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

    signal backClicked()

    readonly property bool refreshing: storeModel !== null && storeModel.isRefreshing

    function localCover(appName) {
        const path = gameModel ? gameModel.steam_local_library_image(appName) : ""
        return path ? "file://" + path : ""
    }

    Component.onCompleted: if (controller) controller.refresh()
    onVisibleChanged: if (visible && controller) controller.refresh()

    ModelRowCount {
        id: rows
        model: root.storeModel
    }

    // z:10 so it sits above the CardGrid's empty Flow during load
    LoadingSpirit {
        anchors.centerIn: parent
        visible: root.refreshing && rows.count === 0
        running: visible
        text: qsTr("Loading Steam games")
        z: 10
    }

    Text {
        anchors.centerIn: parent
        text: qsTr("No Steam games found")
        color: Theme.textFaint
        font.pixelSize: Theme.type.label.size
        visible: !root.refreshing && rows.count === 0
        z: 10
    }

    CardGrid {
        id: cardGrid
        anchors.fill: parent
        visible: rows.count > 0
        model: root.storeModel
        cardZoom: root.cardZoom
        cardBaseWidth: root.cardBaseWidth
        stretchCards: root.stretchCards
        cardSpacing: root.cardSpacing
        cardFlow: root.cardFlow

        delegate: root.cardDelegate || tileCard

        Component {
            id: tileCard

            BaseCard {
                id: steamCard
                required property var modelData
                required property int index

                readonly property bool imported: modelData.cardState === "imported"

                width: cardGrid.cardWidth
                height: styledHeight
                cardStyle: root.cardStyle
                elevation: root.cardElevation

                title: modelData.title
                imageSource: modelData.coverart
                imageFallback: root.localCover(modelData.appName)
                leftIconName: "steam"
                leftIconSize: 20
                selected: imported
                selectedBgTint: Theme.alpha(Theme.accent, 0.05)
                clickable: false
                cardVisible: CF.nameMatches(modelData.title, root.searchText)

                function primaryAction() {
                    root.controller.activate(index, modelData)
                }

                actionComponent: Component {
                    StoreCardAction {
                        icon: steamCard.imported ? "bookmark_check" : "add"
                        primary: !steamCard.imported
                        onClicked: steamCard.primaryAction()
                    }
                }
            }
        }
    }
}
