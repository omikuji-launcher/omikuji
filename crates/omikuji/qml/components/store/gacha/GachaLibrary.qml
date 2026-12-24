pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../../lib/CategoryFilter.js" as CF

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
    property var cardSpotlightKeys: ({})

    signal backClicked()

    readonly property bool busy: storeModel !== null && (storeModel.isFetching || storeModel.isRefreshing)

    Component.onCompleted: if (controller) controller.refresh()
    onVisibleChanged: if (visible && controller) controller.refresh()

    ModelRowCount {
        id: rows
        model: root.storeModel
    }

    // hardcoded per-prefix tints until manifest schema gets a color field (i will probably forget to add this 100%)
    function cardTintFor(prefix) {
        switch (prefix) {
            case "genshin":   return "#1a2540"
            case "star-rail": return "#1c1428"
            case "zzz":       return "#141e28"
            case "endfield":  return "#1a1f14"
            case "wuwa":      return "#0f2a28"
            case "pgr":       return "#1f0f1c"
            default:          return "#1a1a2e"
        }
    }

    CardGrid {
        id: cardGrid
        anchors.fill: parent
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
                id: gachaCard
                required property var modelData
                required property int index

                width: cardGrid.cardWidth
                height: styledHeight
                cardStyle: root.cardStyle
                elevation: root.cardElevation

                title: modelData.title
                imageSource: modelData.coverart
                placeholderTint: root.cardTintFor(modelData.appIdPrefix)
                letter: modelData.letter
                letterFontSize: 64
                letterColor: Qt.rgba(1, 1, 1, 0.3)
                leftIconName: "local_activity"
                leftIconSize: 20
                clickable: false
                cardVisible: CF.nameMatches(modelData.title, root.searchText)

                function primaryAction() {
                    root.controller.activate(index, modelData)
                }

                SpotlightTarget {
                    key: root.cardSpotlightKeys[gachaCard.modelData.appName] || ""
                    target: gachaCard
                    activate: () => gachaCard.primaryAction()
                }

                actionComponent: Component {
                    StoreCardAction {
                        icon: "add"
                        onClicked: gachaCard.primaryAction()
                    }
                }
            }
        }
    }

    DelayedFlag {
        id: loadingShown
        source: root.busy && rows.count === 0
    }

    LoadingSpirit {
        anchors.centerIn: parent
        spiritWidth: Math.round(Math.min(root.width * 0.34, 280))
        text: qsTr("Loading gachas")
        visible: loadingShown.value
        running: visible
        z: 90
    }

    EmptyState {
        anchors.fill: parent
        visible: !root.busy && rows.count === 0
        z: 90
        icon: "local_activity"
        text: qsTr("Couldn't load gachas")
        hint: qsTr("Check your connection and reopen this page")
    }
}
