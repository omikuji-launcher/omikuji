pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

// these toggles have side-effects beyond toml writes, so they call the model instead of updateField
Item {
    id: root

    property var config: ({})
    property var updateField: function(key, value) {}
    property var gameModel: null
    property string gameId: ""

    implicitHeight: content.height

    property var installedDlcs: []

    function refreshDlcs() {
        if (!gameModel || gameId === "") { installedDlcs = []; return }
        try { installedDlcs = JSON.parse(gameModel.installed_dlcs(gameId) || "[]") }
        catch (e) { installedDlcs = [] }
    }

    onGameIdChanged: refreshDlcs()
    Component.onCompleted: refreshDlcs()

    Connections {
        target: root.gameModel
        function onDraftRebased(gameId) {
            if (gameId === root.gameId) root.refreshDlcs()
        }
    }

    Column {
        id: content
        width: parent.width
        spacing: 20

        SettingsSection {
            label: "Epic Online Services"
            icon: "verified"
            width: parent.width

            SwitchField {
                width: parent.width
                label: "EOS Overlay"
                description: root.gameModel && root.gameModel.epic_overlay_is_installed()
                    ? qsTr("in-game overlay for friends, invites and achievements")
                    : qsTr("installs on first enable - one-time download")
                checked: root.config["source.eos_overlay"] === true
                onToggled: (val) => {
                    if (root.gameModel && root.gameId !== "") root.gameModel.epic_toggle_overlay(root.gameId, val)
                }
            }
        }

        SettingsSection {
            label: qsTr("Cloud Saves")
            icon: "sync"
            width: parent.width

            SwitchField {
                width: parent.width
                label: qsTr("Auto-sync")
                description: qsTr("Download before launch, upload after exit")
                checked: root.config["source.cloud_saves"] === true
                onToggled: (val) => {
                    if (root.gameModel && root.gameId !== "") root.gameModel.epic_set_cloud_saves(root.gameId, val)
                }
            }

            Column {
                width: parent.width
                spacing: 8
                visible: root.config["source.cloud_saves"] === true

                Text {
                    text: (root.config["source.save_path"] || "") === ""
                        ? qsTr("No save path detected yet - a toast will appear when discovery finishes, or enter one manually below.")
                        : qsTr("Save path: %1").arg(root.config["source.save_path"])
                    color: Theme.textMuted
                    font.pixelSize: Theme.type.caption.size
                    wrapMode: Text.WordWrap
                    width: parent.width
                }

                M3TextField {
                    label: qsTr("Save Path Override")
                    placeholder: qsTr("detected path (auto)")
                    text: root.config["source.save_path"] || ""
                    width: parent.width
                    onTextEdited: (t) => root.updateField("source.save_path", t)
                }

                M3Button {
                    text: qsTr("Open backups")
                    variant: "tonal"
                    icon: "folder"
                    visible: root.gameModel !== null && root.gameModel.has_save_backups(root.gameId)
                    onClicked: root.gameModel.open_save_backups(root.gameId)
                }
            }
        }

        SettingsSection {
            label: qsTr("DLC")
            icon: "layers"
            width: parent.width
            visible: root.installedDlcs.length > 0

            ArtCheckList {
                width: parent.width
                readOnly: true
                removable: true
                items: root.installedDlcs
                onRemoveRequested: (id) => root.gameModel.uninstall_dlc(root.gameId, id)
            }
        }
    }
}
