pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

Item {
    id: root

    required property var stage

    readonly property var versions: [
        { label: "Global", tint: "#1c1428" },
        { label: "China", tint: "#3a1620" }
    ]
    property int shownVersion: 0

    readonly property string _versionPrefix: "version:"

    readonly property var _menuItems: [
        { text: qsTr("Play"), disabled: true },
        {
            text: qsTr("Versions"),
            submenu: root.versions.map((version, i) => ({
                text: version.label,
                action: root._versionPrefix + i,
                accent: i === root.shownVersion
            })).concat([{ separator: true }, { text: qsTr("Unmerge"), disabled: true }])
        },
        { text: qsTr("Configure"), disabled: true },
        { text: qsTr("Remove"), disabled: true }
    ]

    ListModel {
        id: demoGames

        ListElement {
            name: "Honkers: Stair Chairs"; gameId: "demo-honkers"; runnerType: "wine"; runner: ""
            coverart: ""; banner: ""; color: ""; hidden: false; favourite: false
        }
    }

    DemoPage {
        stage: root.stage

        CardGrid {
            id: grid
            anchors.fill: parent
            model: demoGames
            cardZoom: root.stage.cardZoom
            cardSpacing: root.stage.cardSpacing
            cardFlow: root.stage.cardFlow

            delegate: GameCard {
                id: gameCard

                required property int index
                required property string name
                required property string gameId
                required property string coverart
                required property string banner
                required property string color
                required property string runnerType
                required property string runner
                required property bool hidden
                required property bool favourite
                readonly property string version: root.versions[root.shownVersion].label

                width: grid.cardWidth
                height: styledHeight
                cardStyle: root.stage.cardStyle
                placeholderTint: root.versions[root.shownVersion].tint
                onRightClicked: (winX, winY) => menu.openAtCursor(winX, winY)

                SpotlightTarget {
                    key: "demo.library.card"
                    target: gameCard
                    activate: () => {
                        const center = gameCard.mapToItem(null, gameCard.width / 2, gameCard.height / 2)
                        menu.openAtCursor(center.x, center.y)
                    }
                }

                SpotlightTarget {
                    key: root.shownVersion > 0 ? "demo.library.switched" : ""
                    target: gameCard
                }
            }
        }
    }

    ContextMenu {
        id: menu
        items: root._menuItems
        onItemClicked: (action) => root.shownVersion = Number(action.slice(root._versionPrefix.length))
    }
}
