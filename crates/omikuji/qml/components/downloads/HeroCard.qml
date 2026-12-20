import QtQuick
import omikuji 1.0
import QtQuick.Layouts
import "../lib/Format.js" as Format

Item {
    id: hero

    required property string id
    required property string source
    required property string displayName
    required property string banner
    required property string status
    required property string kind
    required property real progress
    required property real speed
    required property real bytesDownloaded
    required property real bytesTotal

    property var downloadModel: null
    property bool pageVisible: true

    signal cancelRequested(string id, string displayName)
    signal pauseRequested(string id, string displayName)

    readonly property real designWidth: 1000
    readonly property real shrink: width > 0 ? Math.min(1, width / designWidth) : 1
    implicitHeight: Math.round(196 * shrink)

    readonly property bool isUninterruptible: status === "Extracting"
    readonly property bool isPaused: status === "Paused"
    readonly property bool isVerifying: status === "Verifying"

    DownloadStats {
        id: stats
        downloadModel: hero.downloadModel
        running: hero.visible && hero.pageVisible
        fallbackSpeed: hero.speed
        bytesLeft: hero.bytesTotal - hero.bytesDownloaded
    }

    component StatCell: ColumnLayout {
        property string label
        property string value
        property real minWidth: 0
        Layout.minimumWidth: minWidth
        spacing: 2
        CapsLabel { text: parent.label }
        Text {
            text: parent.value
            color: Theme.text
            font.pixelSize: Theme.type.subtitle.size
            font.weight: Font.DemiBold
        }
    }

    Squircle {
        anchors.fill: parent
        radius: Theme.radius.xl
        smoothing: 0.75
        fillColor: Theme.cardBg
    }

    Item {
        width: Math.max(hero.width, hero.designWidth)
        height: 196
        scale: hero.shrink
        transformOrigin: Item.TopLeft

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: Theme.space.lg
            anchors.bottomMargin: Theme.space.md
            spacing: Theme.space.md

            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: Theme.space.lg

                BannerThumb {
                    Layout.preferredWidth: 218
                    Layout.fillHeight: true
                    source: hero.banner
                    cornerRadius: Theme.radius.md
                    fallbackFrom: hero.displayName
                    fallbackTextSize: 34
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Theme.space.sm

                        Text {
                            text: hero.displayName
                            color: Theme.text
                            font.pixelSize: Theme.type.headline.size
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                            Layout.maximumWidth: Math.ceil(implicitWidth)
                        }

                        KindChip { kind: hero.kind }

                        Item { Layout.fillWidth: true }

                        IconButton {
                            id: pauseBtn
                            icon: hero.isPaused ? "play_arrow" : "pause"
                            size: 36
                            blocked: hero.isUninterruptible
                            onClicked: {
                                if (!hero.downloadModel) return
                                if (hero.isPaused) hero.downloadModel.resume(hero.id)
                                else hero.pauseRequested(hero.id, hero.displayName)
                            }

                            Tooltip {
                                text: qsTr("don't you dare.")
                                tipVisible: pauseBtn.hovered && hero.isUninterruptible
                            }
                        }

                        IconButton {
                            icon: "close"
                            size: 36
                            danger: true
                            onClicked: hero.cancelRequested(hero.id, hero.displayName)
                        }
                    }

                    Text {
                        text: DownloadStatusLabels.label(hero.status)
                        color: hero.isUninterruptible ? Theme.warning : Theme.textMuted
                        font.pixelSize: Theme.type.label.size
                    }

                    Item { Layout.fillHeight: true }

                    RowLayout {
                        spacing: Theme.space.xxl

                        StatCell {
                            label: qsTr("Progress")
                            minWidth: 64
                            value: Math.round(hero.progress) + "%"
                        }
                        StatCell {
                            label: qsTr("ETA")
                            minWidth: 96
                            value: !hero.isUninterruptible && !hero.isPaused && stats.etaSeconds >= 0
                                ? Format.formatEta(stats.etaSeconds)
                                : "—"
                        }
                        StatCell {
                            label: hero.isVerifying ? qsTr("Verified") : qsTr("Downloaded")
                            minWidth: 190
                            value: hero.bytesTotal > 0
                                ? Format.formatBytes(hero.bytesDownloaded) + " / " + Format.formatBytes(hero.bytesTotal)
                                : (hero.bytesDownloaded > 0 ? Format.formatBytes(hero.bytesDownloaded) : "—")
                        }
                    }
                }

                Item {
                    Layout.preferredWidth: 248
                    Layout.fillHeight: true

                    Squircle {
                        anchors.fill: parent
                        radius: Theme.radius.md
                        smoothing: 0.75
                        fillColor: Theme.alpha(Theme.text, 0.04)
                    }

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: Theme.space.md
                        spacing: 4

                        RowLayout {
                            Layout.fillWidth: true

                            ColumnLayout {
                                spacing: 0
                                Text {
                                    text: hero.isPaused ? "—" : Format.formatSpeed(stats.netBps)
                                    color: Theme.text
                                    font.pixelSize: Theme.type.subtitle.size
                                    font.weight: Font.DemiBold
                                }
                                CapsLabel { text: qsTr("Net"); size: 9 }
                            }

                            Item { Layout.fillWidth: true }

                            ColumnLayout {
                                spacing: 0
                                Text {
                                    Layout.alignment: Qt.AlignRight
                                    text: hero.isPaused ? "—" : Format.formatSpeed(stats.diskBps)
                                    color: Theme.textMuted
                                    font.pixelSize: Theme.type.subtitle.size
                                    font.weight: Font.DemiBold
                                }
                                CapsLabel {
                                    Layout.alignment: Qt.AlignRight
                                    text: qsTr("Disk")
                                    size: 9
                                }
                            }
                        }

                        Sparkline {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            samples: stats.netSamples
                            samples2: stats.diskSamples
                        }
                    }
                }
            }

            LinearProgress {
                Layout.fillWidth: true
                Layout.topMargin: Theme.space.xs
                value: Math.max(0, Math.min(1, hero.progress / 100.0))
                paused: hero.isPaused
                animate: hero.pageVisible
            }

            NoteChip {
                Layout.fillWidth: true
                Layout.topMargin: Theme.space.xs
                visible: hero.source === "nile"
                text: qsTr("Nile cannot resume a partial file, so stopping throws away whatever it is currently writing. Only finished files are kept. Stop at your own risk.")
            }
        }
    }
}
