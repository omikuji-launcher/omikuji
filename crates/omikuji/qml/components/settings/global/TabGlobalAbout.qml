pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import QtQuick.Controls
import "../../lib/Format.js" as Format

Item {
    id: root

    property var gameModel: null

    signal tourRequested()

    readonly property string appVersion: gameModel ? gameModel.app_version() : ""
    readonly property string sessionLogPath: gameModel ? gameModel.session_log_path() : ""
    readonly property string repoUrl: "https://github.com/omikuji-launcher/omikuji"
    readonly property string assetsRepoUrl: "https://github.com/omikuji-launcher/omikuji-assets"
    readonly property string docsUrl: "https://omikuji-launcher.github.io/omikuji/"

    property real logsSize: 0

    implicitHeight: content.height

    function refreshLogsSize() {
        if (gameModel) logsSize = gameModel.logs_size()
    }

    function _load() {
        if (!gameModel) return
        sysText.text = gameModel.system_info()
        refreshLogsSize()
    }
    onGameModelChanged: _load()
    Component.onCompleted: _load()

    Column {
        id: content
        width: parent.width
        spacing: Theme.space.xxl

        SettingsSection {
            label: "Omikuji"
            width: parent.width

            Column {
                width: parent.width
                spacing: 6

                Text {
                    text: qsTr("QtQuick based game launcher for Linux.")
                    color: Theme.text
                    font.pixelSize: Theme.type.subtitle.size
                }
                Text {
                    text: qsTr("Version %1").arg(root.appVersion)
                    color: Theme.textMuted
                    font.pixelSize: Theme.type.label.size
                    font.family: Theme.mono
                }
            }
        }

        SettingsSection {
            label: qsTr("Tour")
            width: parent.width

            SettingsRow {
                settingId: "guided_tour"
                label: qsTr("Guided tour")
                description: qsTr("A quick walk through the library, adding a game and the stores")
                labelWidth: 200
                contentRightMargin: 0

                M3Button {
                    text: qsTr("Start")
                    variant: "tonal"
                    onClicked: root.tourRequested()
                }
            }
        }

        SettingsSection {
            label: qsTr("Logs")
            width: parent.width

            SettingsRow {
                settingId: "session_log"
                label: qsTr("Session log")
                description: qsTr("Everything Omikuji logged since it started")
                labelWidth: 200
                contentRightMargin: 0

                M3Button {
                    text: qsTr("Open")
                    variant: "tonal"
                    enabled: root.sessionLogPath !== ""
                    onClicked: Qt.openUrlExternally("file://" + root.sessionLogPath)
                }
            }

            SettingsRow {
                settingId: "clear_logs"
                label: qsTr("Clear logs")
                description: qsTr("%1 on disk. Logs still being written are kept").arg(Format.formatBytes(root.logsSize))
                labelWidth: 200
                contentRightMargin: 0

                M3Button {
                    text: qsTr("Clear")
                    variant: "tonal"
                    enabled: root.gameModel !== null
                    onClicked: {
                        root.gameModel.clear_closed_logs()
                        root.refreshLogsSize()
                    }
                }
            }
        }

        SettingsSection {
            settingId: "license"
            label: qsTr("License")
            width: parent.width

            Text {
                text: qsTr("GPL-3.0-or-later. Omikuji is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.")
                color: Theme.textSubtle
                font.pixelSize: Theme.type.caption.size
                width: parent.width
                wrapMode: Text.WordWrap
                lineHeight: 1.4
            }
        }

        SettingsSection {
            settingId: "links"
            label: qsTr("Links")
            width: parent.width

            Column {
                width: parent.width
                spacing: 10

                Repeater {
                    model: [
                        { label: qsTr("Source"), url: root.repoUrl },
                        { label: qsTr("Assets"), url: root.assetsRepoUrl },
                        { label: qsTr("Docs"), url: root.docsUrl }
                    ]

                    Row {
                        id: linkRow
                        required property var modelData
                        width: parent.width
                        spacing: 12
                        Text {
                            text: linkRow.modelData.label
                            color: Theme.textMuted
                            font.pixelSize: Theme.type.label.size
                            width: 80
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            text: "<a href='" + linkRow.modelData.url + "' style='color:" + Theme.accent + "'>" + linkRow.modelData.url + "</a>"
                            color: Theme.accent
                            font.pixelSize: Theme.type.label.size
                            font.family: Theme.mono
                            textFormat: Text.RichText
                            onLinkActivated: (link) => Qt.openUrlExternally(link)
                            anchors.verticalCenter: parent.verticalCenter
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                        }
                    }
                }
            }
        }

        SettingsSection {
            settingId: "system_info"
            label: qsTr("System")
            width: parent.width

            Column {
                width: parent.width
                spacing: 10

                TextArea {
                    id: sysText
                    width: parent.width
                    readOnly: true
                    activeFocusOnTab: false
                    wrapMode: TextArea.Wrap
                    selectByMouse: true
                    color: Theme.text
                    font.family: Theme.mono
                    font.pixelSize: Theme.type.label.size
                    leftPadding: 12
                    rightPadding: 12
                    topPadding: 10
                    bottomPadding: 10
                    text: ""

                    background: FieldSurface {}
                }

                M3Button {
                    text: qsTr("Copy")
                    variant: "tonal"
                    onClicked: Clipboard.copy(sysText.text)
                }
            }
        }
    }
}
