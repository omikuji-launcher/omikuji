pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

DialogCard {
    id: root

    property string gameId: ""
    property string option: ""
    property string side: "local"
    property var saves: []

    signal keepRequested(string gameId, string option, string side)

    sizeKey: "save_conflict"
    maxWidth: 420
    title: qsTr("Which save do you want to keep?")

    function show(gameId_, option_, localSecs, cloudSecs) {
        gameId = gameId_
        option = option_
        saves = [
            { id: "local", title: qsTr("This computer"), secs: localSecs },
            { id: "cloud", title: qsTr("Epic cloud"), secs: cloudSecs }
        ]
        side = cloudSecs > localSecs ? "cloud" : "local"
        open()
    }

    onCloseRequested: close()

    body: Column {
        width: parent.width
        spacing: Theme.space.md

        Text {
            width: parent.width
            text: qsTr("Your local save and the one in the cloud are different. Picking the cloud one backs up your local save first.")
            color: Theme.textMuted
            font.pixelSize: Theme.type.body.size
            wrapMode: Text.Wrap
        }

        ArtCheckList {
            width: parent.width
            single: true
            artVisible: false
            items: root.saves
            subtitleFor: save => Qt.formatDateTime(new Date(save.secs * 1000), "yyyy-MM-dd hh:mm")
            checkedIds: [root.side]
            onSelectionRequested: (ids) => { if (ids.length > 0) root.side = ids[0] }
        }
    }

    actions: Row {
        spacing: Theme.space.sm

        M3Button {
            text: qsTr("Cancel")
            variant: "text"
            onClicked: root.close()
        }
        M3Button {
            text: qsTr("Play")
            variant: "filled"
            onClicked: { root.keepRequested(root.gameId, root.option, root.side); root.close() }
        }
    }
}
