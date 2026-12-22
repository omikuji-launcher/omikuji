pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../lib/Format.js" as Format
import "../lib/PlayState.js" as PlayState


Item {
    id: root

    property var actions: null
    property int playState: root.actions ? root.actions.playState : PlayState.Play
    property var activity: root.actions ? root.actions.downloadActivity : null
    property bool runnerUpdating: root.actions ? root.actions.runnerUpdating : false
    property bool suppressAnim: false

    property int index: root.actions ? root.actions.selectedIndex : -1
    property string gameId: root.actions ? root.actions.selectedGameId : ""
    property bool iconOnly: false
    property real restingWidth: root.iconOnly ? 40 : 100
    property real activityWidth: root.iconOnly ? 40 : 150

    signal activityClicked()

    readonly property bool hasActivity: root.activity !== null && root.activity !== undefined

    component ButtonSlot: Item {
        id: slot

        property int forState: -1

        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: root.restingWidth
        height: 40
        opacity: root.playState === slot.forState ? 1 : 0
        visible: opacity > 0.001

        Behavior on opacity {
            enabled: !root.suppressAnim
            NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard }
        }
    }

    width: root.playState === PlayState.Activity ? root.activityWidth : root.restingWidth
    height: 40

    Behavior on width {
        NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard }
    }

    ButtonSlot {
        forState: PlayState.Launching

        M3Button {
            anchors.fill: parent
            variant: "filled"
            enabled: false
            icon: root.iconOnly ? "schedule" : ""
            text: root.iconOnly ? "" : qsTr("Starting")
        }
    }

    ButtonSlot {
        forState: PlayState.Stop

        M3Button {
            anchors.fill: parent
            variant: "filled"
            danger: true
            icon: root.iconOnly ? "skull" : ""
            text: root.iconOnly ? "" : qsTr("Stop")
            onClicked: {
                if (root.actions) root.actions.stop(root.gameId)
            }
        }
    }

    ButtonSlot {
        forState: PlayState.Activity
        width: parent.width

        Squircle {
            anchors.fill: parent
            radius: Theme.radius.lg
            fillColor: Theme.alpha(Theme.text, 0.08)

            // no width Behavior, it raced the opacity fade and painted outside the rounded bounds (XDDDDDDDDDDDDDDZ))IS)D(ISDJ(SJD))
            clip: true
            Rectangle {
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.margins: 1
                radius: 11
                width: {
                    if (!root.hasActivity) return 0
                    let pct = (root.activity.progress || 0) / 100
                    return Math.max(0, Math.min((parent.width - 2) * pct, parent.width - 2))
                }
                color: Theme.alpha(Theme.accent, 0.15)
            }

            Row {
                anchors.centerIn: parent
                spacing: 6

                SvgIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: "schedule"
                    size: 14
                    color: Theme.accent
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !root.iconOnly
                    text: Format.activityLabel(root.activity)
                    color: Theme.text
                    font.pixelSize: Theme.type.micro.size
                    font.weight: Font.DemiBold
                }
            }

            PressArea {
                anchors.fill: parent
                hoverEnabled: true
                ringRadius: parent.radius
                onActivated: root.activityClicked()
            }
        }
    }

    ButtonSlot {
        forState: PlayState.Play

        M3Button {
            anchors.fill: parent
            variant: "filled"
            enabled: !root.runnerUpdating
            icon: root.iconOnly ? "play_arrow" : ""
            text: root.iconOnly ? "" : qsTr("Play")
            onClicked: {
                if (root.actions) root.actions.play(root.index)
            }
        }
    }
}
