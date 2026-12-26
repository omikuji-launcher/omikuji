pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0
import "../lib/Format.js" as Format
import "../lib/Paths.js" as Paths

Rectangle {
    id: root

    property var gameModel: null
    property string path: ""
    property real freeBytes: -1
    property real installBytes: -1
    property real downloadBytes: -1
    property real presentBytes: 0
    property real neededBytes: Math.max(0, installBytes - presentBytes)
    property bool calculating: false
    property bool unavailable: false
    property string note: ""
    property color noteColor: Theme.text

    readonly property bool spaceKnown: freeBytes >= 0
    readonly property bool fits: neededBytes <= freeBytes
    readonly property real totalBytes: gameModel && spaceKnown ? Paths.totalBytes(gameModel, path.trim()) : 0

    function _size(bytes) {
        return Format.formatBytesShort(bytes) || "0 MB"
    }

    function _headline() {
        if (note !== "") return note
        if (calculating) return qsTr("Calculating size…")
        if (unavailable) return qsTr("Size unavailable")
        if (installBytes === 0) return qsTr("Size unknown")
        return installBytes > 0 ? qsTr("%1 install").arg(_size(installBytes)) : ""
    }

    function _verdict() {
        if (!spaceKnown || neededBytes <= 0) return ""
        return fits
            ? qsTr("%1 left after").arg(_size(freeBytes - neededBytes))
            : qsTr("%1 short").arg(_size(neededBytes - freeBytes))
    }

    visible: headline.leading !== "" || spaceKnown
    implicitHeight: content.implicitHeight + Theme.space.sm * 2
    radius: Theme.radius.md
    color: Theme.cardBg

    component InfoRow: Item {
        id: row

        property alias leading: leadingText.text
        property alias trailing: trailingText.text
        property color leadingColor: Theme.textMuted
        property color trailingColor: Theme.textMuted

        width: parent.width
        height: Math.max(leadingText.implicitHeight, trailingText.implicitHeight)
        visible: leading !== "" || trailing !== ""

        Text {
            id: leadingText
            anchors.left: parent.left
            anchors.right: trailingText.left
            anchors.rightMargin: Theme.space.sm
            color: row.leadingColor
            font.pixelSize: Theme.type.body.size
            elide: Text.ElideRight
        }
        Text {
            id: trailingText
            anchors.right: parent.right
            color: row.trailingColor
            font.pixelSize: Theme.type.body.size
        }
    }

    component SlideAnimation: NumberAnimation {
        duration: Theme.dur.xxl
        easing.type: Theme.ease.standard
    }

    Column {
        id: content
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.margins: Theme.space.md
        // yes, + 1. i might be mental unwell but it looked weird
        spacing: Theme.space.xs + 1

        InfoRow {
            id: headline
            leading: root._headline()
            leadingColor: root.note !== "" ? root.noteColor : Theme.text
            trailing: root._verdict()
            trailingColor: root.fits ? Theme.text : Theme.error
        }

        Item {
            id: bar

            readonly property real gap: 2
            readonly property real minShare: Math.min(1, (height + gap) / Math.max(1, width))
            readonly property real neededTarget: root.totalBytes > 0 && root.neededBytes > 0
                ? Math.max(minShare, Math.min(root.neededBytes, root.freeBytes) / root.totalBytes)
                : 0
            readonly property real usedTarget: root.totalBytes > 0
                ? Math.min(1 - root.freeBytes / root.totalBytes, 1 - neededTarget)
                : 0
            property real neededShare: neededTarget
            property real usedShare: usedTarget

            width: parent.width
            height: Theme.scaled(6)
            visible: root.totalBytes > 0

            Behavior on neededShare { SlideAnimation {} }
            Behavior on usedShare { SlideAnimation {} }

            Rectangle {
                anchors.fill: parent
                radius: height / 2
                color: Theme.alpha(Theme.text, 0.08)
            }
            Rectangle {
                id: used
                width: bar.width * bar.usedShare
                height: parent.height
                radius: height / 2
                color: Theme.alpha(Theme.text, 0.45)
            }
            Rectangle {
                anchors.left: used.right
                anchors.leftMargin: bar.gap
                width: Math.max(0, bar.width * bar.neededShare - bar.gap)
                height: parent.height
                radius: height / 2
                color: root.fits ? Theme.accent : Theme.error

                Behavior on color {
                    enabled: bar.neededShare > 0
                    ColorAnimation { duration: Theme.dur.xxl }
                }
            }
        }

        InfoRow {
            leading: root.downloadBytes > 0 ? qsTr("%1 download").arg(root._size(root.downloadBytes)) : ""
            trailing: root.spaceKnown ? qsTr("%1 free").arg(root._size(root.freeBytes)) : ""
        }
    }
}
