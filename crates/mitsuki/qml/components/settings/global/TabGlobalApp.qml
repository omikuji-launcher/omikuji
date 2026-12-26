import QtQuick
import mitsuki 1.0

Item {
    id: root

    property var appSettings: null

    readonly property int rowLabelWidth: 200

    implicitHeight: content.height

    component SpinRow: SettingsRow {
        id: spinRow

        property real from: 0
        property real to: 128
        property real stepSize: 1
        property real value: 0
        property int decimals: 0
        property string zeroPlaceholder: ""
        property string suffix: ""

        signal moved(real value)

        labelWidth: root.rowLabelWidth
        contentRightMargin: 74

        M3SpinBox {
            from: spinRow.from
            to: spinRow.to
            stepSize: spinRow.stepSize
            value: spinRow.value
            decimals: spinRow.decimals
            zeroPlaceholder: spinRow.zeroPlaceholder
            suffix: spinRow.suffix
            onMoved: (val) => spinRow.moved(val)
        }
    }

    component KeyRow: SettingsRow {
        id: keyRow

        required property string kind
        property string placeholder: qsTr("Not set")

        settingId: kind + "_api_key"
        labelWidth: root.rowLabelWidth
        width: parent.width

        M3TextField {
            width: keyRow.width - Theme.scaled(keyRow.labelWidth + keyRow.contentRightMargin) - Theme.space.xl
            secret: true
            expandHint: false
            placeholder: keyRow.placeholder
            text: root.appSettings ? root.appSettings.apiKey(keyRow.kind) : ""
            onTextEdited: (t) => root.appSettings.setApiKey(keyRow.kind, t)
        }
    }

    Column {
        id: content
        width: parent.width
        spacing: Theme.space.xxl

        SettingsSection {
            label: qsTr("Window")
            width: parent.width

            SettingsRow {
                settingId: "hide_while_playing"
                keywords: qsTr("minimize")
                label: qsTr("Hide while playing")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.minimizeOnLaunch : false
                    onToggled: (val) => appSettings.applyMinimizeOnLaunch(val)
                }
            }

            SettingsRow {
                settingId: "show_tray_icon"
                label: qsTr("Show tray icon")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.showTrayIcon : false
                    onToggled: (val) => appSettings.applyShowTrayIcon(val)
                }
            }

            SettingsRow {
                settingId: "remember_category"
                label: qsTr("Remember last selected category on start")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.rememberCategory : false
                    onToggled: (val) => appSettings.applyRememberCategory(val)
                }
            }
        }

        SettingsSection {
            label: qsTr("Shortcuts for new games")
            width: parent.width

            SettingsRow {
                settingId: "desktop_shortcut"
                label: qsTr("Desktop")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.desktopShortcutOnAdd : false
                    onToggled: (val) => appSettings.applyDesktopShortcutOnAdd(val)
                }
            }

            SettingsRow {
                settingId: "app_menu_shortcut"
                label: qsTr("App menu")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.menuShortcutOnAdd : false
                    onToggled: (val) => appSettings.applyMenuShortcutOnAdd(val)
                }
            }

            SettingsRow {
                settingId: "steam_shortcut"
                label: qsTr("Steam")
                description: qsTr("Shows up after Steam restarts")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.steamShortcutOnAdd : false
                    onToggled: (val) => appSettings.applySteamShortcutOnAdd(val)
                }
            }
        }

        SettingsSection {
            label: qsTr("Runners")
            width: parent.width

            SettingsRow {
                settingId: "ignore_steam_runners"
                label: qsTr("Ignore Steam runners")
                description: qsTr("Runners found in Steam's folders")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.ignoreSteamRunners : false
                    onToggled: (val) => appSettings.applyIgnoreSteamRunners(val)
                }
            }
        }

        SettingsSection {
            label: qsTr("Saves")
            width: parent.width

            SettingsRow {
                settingId: "snapshots_kept"
                keywords: qsTr("backups")
                label: qsTr("Snapshots kept per game")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74
                M3SpinBox {
                    from: 1
                    to: 20
                    value: appSettings ? appSettings.snapshotsKept : 10
                    onMoved: (val) => appSettings.applySnapshotsKept(val)
                }
            }
        }

        SettingsSection {
            label: qsTr("Playtime")
            width: parent.width

            SettingsRow {
                settingId: "sync_playtime"
                label: qsTr("Sync with Epic and GOG")
                description: qsTr("Keeps playtime in sync with your accounts")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.syncPlaytime : true
                    onToggled: (val) => appSettings.applySyncPlaytime(val)
                }
            }
        }

        SettingsSection {
            label: qsTr("Updates")
            width: parent.width

            SettingsRow {
                settingId: "epic_updates_on_launch"
                label: qsTr("Check EG games updates on run")
                description: qsTr("Might slowdown start times for Epic games")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.autoCheckEpicUpdatesOnLaunch : false
                    onToggled: (val) => appSettings.applyAutoCheckEpicUpdatesOnLaunch(val)
                }
            }

            SettingsRow {
                settingId: "gog_updates_on_launch"
                label: qsTr("Check GOG games updates on run")
                description: qsTr("Might slowdown start times for GOG games")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.autoCheckGogUpdatesOnLaunch : false
                    onToggled: (val) => appSettings.applyAutoCheckGogUpdatesOnLaunch(val)
                }
            }

            SettingsRow {
                settingId: "updates_on_app_launch"
                label: qsTr("Check for updates on app launch")
                description: qsTr("Queues updates in the downloads page on startup")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.autoCheckUpdatesOnBoot : false
                    onToggled: (val) => appSettings.applyAutoCheckUpdatesOnBoot(val)
                }
            }

            SettingsRow {
                visible: appSettings ? appSettings.autoCheckUpdatesOnBoot : false
                settingId: "queue_predownloads"
                label: qsTr("Queue pre-downloads for Gachas on app launch")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.autoQueuePredownloadsOnBoot : false
                    onToggled: (val) => appSettings.applyAutoQueuePredownloadsOnBoot(val)
                }
            }
        }

        SettingsSection {
            label: qsTr("Discord")
            width: parent.width

            SettingsRow {
                settingId: "discord_app_name"
                label: qsTr("Show app name in Discord RPC")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.discordShowLauncher : true
                    onToggled: (val) => appSettings.applyDiscordShowLauncher(val)
                }
            }
        }

        SettingsSection {
            label: qsTr("API keys")
            hint: qsTr("Saved to settings.toml, changes apply after a restart")
            width: parent.width

            KeyRow {
                kind: "sgdb"
                label: qsTr("SteamGridDB")
                description: qsTr("Fetches banners, covers and icons")
                placeholder: qsTr("Using the built-in key")
            }

            KeyRow {
                kind: "steam"
                label: qsTr("Steam Web API")
                description: qsTr("Imports playtime for Steam games")
            }

            KeyRow {
                kind: "github"
                label: qsTr("GitHub token")
                description: qsTr("Raises the rate limit when checking for updates")
            }
        }

        SettingsSection {
            label: qsTr("Downloads")
            width: parent.width

            SpinRow {
                settingId: "bandwidth_limit"
                keywords: qsTr("speed")
                label: qsTr("Bandwidth limit")
                description: qsTr("Applies to every download, whatever the source")
                width: parent.width
                from: 0
                to: 1000
                stepSize: 0.5
                decimals: 2
                suffix: "MB/s"
                zeroPlaceholder: qsTr("Unlimited")
                value: appSettings ? appSettings.bandwidthMbPerSec : 0
                onMoved: (val) => appSettings.applyBandwidthMbPerSec(val)
            }

            SettingsRow {
                settingId: "download_notifications"
                label: qsTr("Notify when a download finishes")
                description: qsTr("Sends a desktop notification")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.notifyOnDownloadComplete : true
                    onToggled: (val) => appSettings.applyNotifyOnDownloadComplete(val)
                }
            }
        }

        SettingsSection {
            label: qsTr("Epic downloads")
            width: parent.width

            SpinRow {
                settingId: "epic_download_workers"
                label: qsTr("Download workers")
                description: qsTr("Auto lets legendary pick, which is min(2 x CPUs, 16)")
                width: parent.width
                from: 0
                to: 128
                zeroPlaceholder: qsTr("Auto")
                value: appSettings ? appSettings.epicWorkers : 0
                onMoved: (val) => appSettings.applyEpicWorkers(Math.round(val))
            }

            SpinRow {
                settingId: "epic_shared_memory"
                label: qsTr("Shared memory")
                description: qsTr("Buffer the workers download into, 1024 when auto")
                width: parent.width
                from: 0
                to: 16384
                stepSize: 256
                suffix: "MiB"
                zeroPlaceholder: qsTr("Auto")
                value: appSettings ? appSettings.epicSharedMemoryMb : 0
                onMoved: (val) => appSettings.applyEpicSharedMemoryMb(Math.round(val))
            }
        }

        SettingsSection {
            label: qsTr("GOG downloads")
            width: parent.width

            SpinRow {
                settingId: "gog_download_workers"
                label: qsTr("Download workers")
                description: qsTr("Auto lets gogdl pick")
                width: parent.width
                from: 0
                to: 128
                zeroPlaceholder: qsTr("Auto")
                value: appSettings ? appSettings.gogWorkers : 0
                onMoved: (val) => appSettings.applyGogWorkers(Math.round(val))
            }
        }

        SettingsSection {
            label: qsTr("Gacha downloads")
            width: parent.width

            SpinRow {
                settingId: "gacha_max_connections"
                label: qsTr("Max connections")
                description: qsTr("How many files download at the same time")
                width: parent.width
                from: 1
                to: 128
                value: appSettings ? appSettings.gachaConnections : 32
                onMoved: (val) => appSettings.applyGachaConnections(Math.round(val))
            }

            SpinRow {
                settingId: "gacha_patch_threads"
                label: qsTr("Patch threads")
                description: qsTr("Patches applied at once after an update")
                width: parent.width
                from: 1
                to: 32
                value: appSettings ? appSettings.gachaPatchThreads : 4
                onMoved: (val) => appSettings.applyGachaPatchThreads(Math.round(val))
            }
        }

        SettingsSection {
            label: qsTr("Resources")
            width: parent.width

            SettingsRow {
                settingId: "unload_store_tabs"
                keywords: qsTr("memory ram")
                label: qsTr("Unload store tabs")
                description: qsTr("After 15s idle")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.unloadStorePages : true
                    onToggled: (val) => appSettings.applyUnloadStorePages(val)
                }
            }

            SettingsRow {
                settingId: "save_game_logs"
                label: qsTr("Save game logs to disk")
                description: qsTr("Written to cache/logs/games/")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.saveGameLogs : true
                    onToggled: (val) => appSettings.applySaveGameLogs(val)
                }
            }

            SettingsRow {
                settingId: "log_files_kept"
                label: qsTr("Log files kept per game (also applies to app logs)")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74
                M3SpinBox {
                    from: 1
                    to: 10
                    value: appSettings ? appSettings.logsKept : 3
                    onMoved: (val) => appSettings.applyLogsKept(val)
                }
            }
        }
    }
}
