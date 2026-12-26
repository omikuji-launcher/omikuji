import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import mitsuki 1.0
import "components/lib/RunnerGrouping.js" as RG

ApplicationWindow {
    id: root

    width: 571
    height: 620
    minimumWidth: 420
    minimumHeight: 480
    visible: true
    title: qsTr("Run with Mitsuki")
    color: Theme.surface

    flags: Qt.Window

    property string exePath: ""
    property string runnerValue: ""
    property string prefixValue: ""
    property var games: []
    property string selectedId: ""
    property string searchText: ""
    property bool showLogs: false
    property bool following: false
    readonly property var gameModelRef: gameModel
    readonly property var appSettingsRef: appSettings

    property string targetLabel: ""
    readonly property var selectedGame: games.find(g => g.id === selectedId) || null
    readonly property var shownGames: {
        const q = searchText.trim().toLowerCase()
        return q ? games.filter(g => g.title.toLowerCase().includes(q)) : games
    }

    Component.onCompleted: {
        exePath = gameModel.run_exe_path()
        targetLabel = gameModel.run_target_label()
        prefixValue = defaults.getConfig()["wine.prefix"] || ""
        try { games = JSON.parse(gameModel.prefix_games_json()) }
        catch (e) { games = [] }
    }

    function run() {
        const index = gameModel.index_of_id(root.selectedId)
        const needsPrep = root.selectedGame
            ? gameModel.needs_prefix_prep(index)
            : gameModel.exe_needs_prefix_prep(root.exePath, root.runnerValue, root.prefixValue)
        const prepare = root.selectedGame
            ? () => gameModel.prepare_prefix(index)
            : () => gameModel.prepare_exe_prefix(root.exePath, root.runnerValue, root.prefixValue)
        if (needsPrep) prefixPrepDialog.start(prepare, root.launch)
        else root.launch()
    }

    function launch() {
        const ok = root.selectedGame
            ? gameModel.launch_exe_in_game(root.exePath, root.selectedId, root.showLogs)
            : gameModel.launch_exe(root.exePath, root.runnerValue, root.prefixValue, root.showLogs)
        if (!ok) return
        if (!root.showLogs) {
            gameModel.quit_now()
            return
        }
        root.following = true
        root.hide()
    }

    AppSettingsBridge {
        id: appSettings
        Component.onCompleted: Theme.bindSettings(appSettings)
    }

    GameModel { id: gameModel }

    DefaultsBridge { id: defaults }

    GamepadBridge {
        synthesizeKeys: true
        Component.onCompleted: start()
    }

    Timer {
        interval: 500
        repeat: true
        running: root.following
        onTriggered: gameModel.drain_game_log_events()
    }

    Instantiator {
        active: root.following
        delegate: GameLogsWindow {
            gameId: root.exePath
            gameName: root.targetLabel
            gameModel: root.gameModelRef
            appSettings: root.appSettingsRef
            savable: false
            onWindowClosed: root.gameModelRef.quit_now()
        }
    }

    FocusHalo {}

    Shortcut {
        sequence: "Escape"
        onActivated: gameModel.quit_now()
    }

    Item {
        id: content
        anchors.fill: parent

        Keys.onPressed: (event) => windowTrap.handleKey(event)

        FocusTrap {
            id: windowTrap
            host: null
            scope: content
            active: true
            sections: [gameList, runnerDropdown, prefixField, logsSwitch, actions]
        }

        MouseArea {
            anchors.fill: parent
            onClicked: forceActiveFocus()
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: Theme.space.xl
            spacing: Theme.space.lg

            Text {
                Layout.fillWidth: true
                text: root.targetLabel || qsTr("Run with Mitsuki")
                color: Theme.text
                font.pixelSize: Theme.type.title.size
                font.weight: Theme.type.title.weight
                elide: Text.ElideRight
            }

            ArtCheckList {
                id: gameList
                Layout.fillWidth: true
                Layout.fillHeight: true
                visible: root.games.length > 0
                title: qsTr("Use a game's settings")
                single: true
                fillHeight: true
                items: root.shownGames
                headerTrailing: M3TextField {
                    width: 200
                    fieldHeight: 32
                    placeholder: qsTr("Search games")
                    text: root.searchText
                    onTextEdited: (t) => root.searchText = t
                }
                checkedIds: root.selectedId ? [root.selectedId] : []
                onSelectionRequested: (ids) => root.selectedId = ids.length > 0 ? ids[0] : ""
            }

            M3Dropdown {
                id: runnerDropdown
                Layout.fillWidth: true
                label: qsTr("Runner")
                enabled: !root.selectedGame
                options: RG.groupRunners(JSON.parse(gameModel.list_runners()))
                currentIndex: {
                    const chosen = RG.indexOfValue(options, root.selectedGame ? root.selectedGame.runner : root.runnerValue)
                    if (chosen >= 0) return chosen
                    return RG.selectedIndex(options, defaults.getConfig()["wine.version"])
                }
                onSelected: (val) => root.runnerValue = val
                Component.onCompleted: root.runnerValue = currentValue
            }

            M3FileField {
                id: prefixField
                Layout.fillWidth: true
                label: qsTr("Prefix")
                placeholder: qsTr("new prefix (auto)")
                selectFolder: true
                enabled: !root.selectedGame
                gameModel: gameModel
                text: root.selectedGame ? root.selectedGame.prefix : root.prefixValue
                onTextEdited: (t) => root.prefixValue = t
                onAccepted: (p) => root.prefixValue = p
            }

            SwitchField {
                id: logsSwitch
                Layout.fillWidth: true
                label: qsTr("Show logs")
                checked: root.showLogs
                onToggled: (val) => root.showLogs = val
            }

            Item {
                Layout.fillHeight: root.games.length === 0
            }

            Row {
                id: actions
                Layout.alignment: Qt.AlignRight
                spacing: Theme.space.md

                M3Button {
                    text: qsTr("Close")
                    variant: "text"
                    onClicked: gameModel.quit_now()
                }

                M3Button {
                    text: qsTr("Run")
                    variant: "filled"
                    enabled: root.exePath !== "" && (root.selectedGame !== null || root.runnerValue !== "")
                    onClicked: root.run()
                }
            }
        }
    }

    PrefixPrepDialog {
        id: prefixPrepDialog
        anchors.fill: parent
        gameModel: root.gameModelRef
    }
}
