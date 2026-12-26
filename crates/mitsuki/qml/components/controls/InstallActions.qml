pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

Item {
    id: root

    property bool installed: false
    property bool busy: false

    signal installRequested()
    signal deleteRequested()

    implicitWidth: Math.max(Theme.scaled(132), installButton.implicitWidth, installedRow.implicitWidth, busyText.implicitWidth)
    implicitHeight: Theme.scaled(30)

    M3Button {
        id: installButton
        anchors.centerIn: parent
        visible: !root.installed && !root.busy
        text: qsTr("Install")
        variant: "filled"
        onClicked: root.installRequested()
    }

    Row {
        id: installedRow
        anchors.centerIn: parent
        visible: root.installed && !root.busy
        spacing: 8

        M3Button {
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Installed")
            variant: "tonal"
            enabled: false
            opacity: 0.75
        }

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "close"
            size: 28
            rounded: false
            danger: true
            onClicked: root.deleteRequested()
        }
    }

    Text {
        id: busyText
        anchors.centerIn: parent
        visible: root.busy
        text: qsTr("Working…")
        color: Theme.textMuted
        font.pixelSize: Theme.type.caption.size
    }
}
