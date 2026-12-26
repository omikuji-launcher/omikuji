pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

SettingsSection {
    id: root

    property var gameModel: null
    property string gameId: ""

    property var history: null
    property string bannerId: ""
    property bool refreshing: false
    property string noteText: ""

    readonly property bool supported: history !== null
    readonly property var accounts: history ? history.accounts : []
    readonly property var banners: history ? history.banners : []
    readonly property int bannerIndex: Math.max(0, banners.findIndex(b => b.id === bannerId))
    readonly property var banner: banners.length > 0 ? banners[bannerIndex] : null

    label: qsTr("Pull history")
    icon: "history"

    function load(account) {
        history = gameModel && gameId !== "" ? JSON.parse(gameModel.pulls_history(gameId, account)) : null
        noteText = history ? history.error : ""
    }

    function refresh() {
        refreshing = true
        noteText = ""
        gameModel.refresh_pulls_history(gameId)
    }

    function pityLabel(pity) {
        if (!pity) return "-"
        return pity.exact ? String(pity.pulls) : pity.pulls + "+"
    }

    onGameIdChanged: { refreshing = false; load("") }
    Component.onCompleted: load("")

    readonly property Connections _refreshWatch: Connections {
        target: root.gameModel
        function onPullsHistoryRefreshed(gameId, account, error) {
            if (gameId !== root.gameId) return
            root.refreshing = false
            if (account !== "") root.load(account)
            else root.noteText = error !== "" ? error
                : qsTr("No link found. Open the pull history in the game, then refresh")
        }
    }

    action: M3Button {
        text: root.refreshing ? qsTr("Refreshing...") : qsTr("Refresh")
        icon: "sync"
        variant: "tonal"
        small: true
        enabled: !root.refreshing
        onClicked: root.refresh()
    }

    NoteChip {
        width: parent.width
        visible: root.noteText !== ""
        text: root.noteText
    }

    M3Dropdown {
        width: parent.width
        visible: root.accounts.length > 1
        label: qsTr("Account")
        options: root.accounts.map(id => ({ label: id, value: id }))
        currentIndex: root.history ? Math.max(0, root.accounts.indexOf(root.history.account)) : 0
        onSelected: (id) => root.load(id)
    }

    Item {
        width: parent.width
        height: bannerSelector.height
        visible: root.banner !== null

        Text {
            id: pityText
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: root.banner ? qsTr("Pity %1 / %2").arg(root.pityLabel(root.banner.pity)).arg(root.banner.hard_pity) : ""
            color: Theme.text
            font.pixelSize: Theme.type.title.size
            font.weight: Theme.type.title.weight
        }

        ChevronSelector {
            id: bannerSelector
            readonly property real sideWidth: Math.max(pityText.width, savedText.width) + Theme.space.md

            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.min(implicitWidth, parent.width - sideWidth * 2)
            options: root.banners.map(b => b.name)
            currentIndex: root.bannerIndex
            onSelected: (index) => root.bannerId = root.banners[index].id
        }

        Text {
            id: savedText
            anchors.right: parent.right
            anchors.baseline: pityText.baseline
            text: root.banner ? qsTr("Saved pulls: %1").arg(root.banner.rows.length) : ""
            color: Theme.textMuted
            font.pixelSize: Theme.type.label.size
        }
    }

    PullsTable {
        width: parent.width
        rows: root.banner ? root.banner.rows : []
        topRarity: root.banner ? root.banner.top_rarity : 0
        rarityColors: root.history ? root.history.rarity_colors : ({})
        rarityLabels: root.history ? root.history.rarity_labels : ({})
        pityLabel: root.pityLabel
        emptyText: qsTr("No pulls saved yet")
    }
}
