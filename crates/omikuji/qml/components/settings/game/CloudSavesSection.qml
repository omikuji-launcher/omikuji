pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

SettingsSection {
    id: root

    property var config: ({})
    property var gameModel: null
    property string gameId: ""
    readonly property bool syncing: root.config["source.cloud_saves"] === true

    label: qsTr("Cloud Saves")
    icon: "sync"

    SwitchField {
        width: parent.width
        label: qsTr("Auto-sync")
        description: qsTr("Download before launch, upload after exit")
        checked: root.syncing
        onToggled: (val) => {
            if (root.gameModel && root.gameId !== "") root.gameModel.set_cloud_saves(root.gameId, val)
        }
    }

    M3Button {
        text: qsTr("Open backups")
        variant: "tonal"
        icon: "folder"
        visible: root.gameModel !== null && root.gameModel.has_save_backups(root.gameId)
        onClicked: root.gameModel.open_save_backups(root.gameId)
    }
}
