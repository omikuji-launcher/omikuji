pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0
import "../lib/Artwork.js" as Artwork

M3FileField {
    id: root

    property string kind: ""
    property string gameId: ""
    property var config: ({})
    property var updateField: function(key, value) {}

    readonly property string configKey: "meta." + kind
    readonly property bool canMove: kind === "showcase_background"
    property string resolved: ""

    function refreshResolved() {
        resolved = gameModel ? gameModel.resolve_media(gameId, text, kind) : ""
    }

    onTextChanged: refreshResolved()
    onGameIdChanged: refreshResolved()
    onGameModelChanged: refreshResolved()
    Component.onCompleted: refreshResolved()

    Connections {
        target: root.gameModel
        function onMediaChanged(gameId) {
            if (gameId === root.gameId) root.refreshResolved()
        }
    }

    placeholder: canMove
        ? qsTr("image, gif or video for the Showcase interface")
        : qsTr("fetched from SteamGridDB (auto)")
    filter: canMove ? Artwork.movingFilter() : Artwork.stillFilter()
    text: config[configKey] || ""
    expandWith: gameModel ? (t) => gameModel.expandGlobalVars(t) : null

    signal previewRequested(string source, string caption)
    signal pickRequested(string kind)

    onTextEdited: (t) => root.updateField(root.configKey, t)

    trailingActions: [
        FieldButton {
            icon: "search"
            tooltip: qsTr("Search on SGDB")
            blocked: root.gameId === ""
            onClicked: root.pickRequested(root.kind)
        },
        FieldButton {
            icon: "image"
            tooltip: qsTr("Preview image")
            blocked: root.resolved === "" || Artwork.isVideo(root.resolved)
            onClicked: root.previewRequested(root.resolved, root.resolved)
        },
        FieldButton {
            icon: "delete"
            tooltip: qsTr("Remove downloaded art")
            visible: root.canMove && root.text === "" && root.resolved !== ""
            onClicked: root.gameModel.removeMedia(root.gameId, root.kind)
        }
    ]
}
