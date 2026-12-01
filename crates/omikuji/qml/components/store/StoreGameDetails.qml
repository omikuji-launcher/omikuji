pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import QtQuick.Layouts

ColumnLayout {
    id: root

    property var details: null
    property string kind: "about"
    property string title: ""

    readonly property var reqs: details && details.reqs ? details.reqs : []
    readonly property string description: details && details.description ? details.description : ""
    readonly property bool hasRec: reqs.some(r => r.recommended && r.recommended !== "")
    readonly property bool empty: kind === "about" && description === ""

    spacing: Theme.space.md

    component InfoCard: ColumnLayout {
        id: infoCard
        default property alias content: infoColumn.data
        property string heading: ""
        property int padY: Theme.space.lg

        Layout.fillWidth: true
        spacing: Theme.space.sm

        CheckAllHeader {
            Layout.fillWidth: true
            visible: infoCard.heading !== ""
            title: infoCard.heading
            checkAllVisible: false
        }

        Squircle {
            id: surface
            Layout.fillWidth: true
            implicitHeight: infoColumn.implicitHeight + infoCard.padY * 2
            radius: Theme.radius.md
            fillColor: Theme.alpha(Theme.text, 0.04)

            ColumnLayout {
                id: infoColumn
                x: Theme.space.lg
                y: infoCard.padY
                width: surface.width - Theme.space.lg * 2
                spacing: Theme.space.md
            }
        }
    }

    component ReqCard: InfoCard {
        id: reqCard
        property string field

        Repeater {
            model: root.reqs.filter(r => r[reqCard.field] && r[reqCard.field] !== "")

            ColumnLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 2

                Text {
                    text: parent.modelData.title
                    color: Theme.textSubtle
                    font.pixelSize: Theme.type.caption.size
                }
                Text {
                    Layout.fillWidth: true
                    text: parent.modelData[reqCard.field]
                    color: Theme.text
                    font.pixelSize: Theme.type.body.size
                    wrapMode: Text.WordWrap
                }
            }
        }
    }

    InfoCard {
        visible: root.kind === "about" && root.title !== ""
        padY: Theme.space.md

        RowLayout {
            Layout.fillWidth: true
            spacing: Theme.space.md

            Text {
                Layout.fillWidth: true
                text: qsTr("Look it up on ProtonDB")
                color: Theme.text
                font.pixelSize: Theme.type.body.size
                elide: Text.ElideRight
            }

            IconButton {
                size: 36
                icon: "open_in_new"
                squircle: true
                tonal: true
                onClicked: Qt.openUrlExternally(
                    "https://www.protondb.com/search?q=" + encodeURIComponent(root.title))
            }
        }
    }

    Text {
        visible: root.empty
        Layout.fillWidth: true
        text: root.details === null ? qsTr("Loading…") : qsTr("No description")
        color: Theme.textSubtle
        font.pixelSize: Theme.type.body.size
    }

    InfoCard {
        visible: root.kind === "about" && !root.empty
        heading: qsTr("Description")

        Text {
            Layout.fillWidth: true
            text: root.description
            color: Theme.text
            font.pixelSize: Theme.type.body.size
            lineHeight: 1.2
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
        }
    }

    ReqCard {
        visible: root.kind === "reqs"
        heading: qsTr("Minimum")
        field: "minimum"
    }

    ReqCard {
        visible: root.kind === "reqs" && root.hasRec
        heading: qsTr("Recommended")
        field: "recommended"
    }
}
