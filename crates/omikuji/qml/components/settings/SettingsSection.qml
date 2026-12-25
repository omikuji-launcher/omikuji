import QtQuick
import omikuji 1.0

Item {
    id: root

    property string settingId: ""
    property string keywords: ""
    property string icon: ""
    property string label: ""
    property string hint: ""
    property Component action: null
    default property alias content: sectionContent.children

    implicitWidth: parent ? parent.width : 400
    implicitHeight: header.height + 16 + sectionContent.height

    Item {
        id: header
        width: parent.width
        height: actionLoader.active ? Math.max(Theme.scaled(28), actionLoader.height) : Theme.scaled(28)

        Text {
            id: headerLabel
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: root.label
            color: Theme.textMuted
            font.pixelSize: Theme.type.micro.size
            font.weight: Font.DemiBold
            font.capitalization: Font.AllUppercase
            font.letterSpacing: 0.6
        }

        InfoHint {
            id: headerHint
            visible: root.hint !== ""
            width: visible ? implicitWidth : 0
            anchors.left: headerLabel.right
            anchors.leftMargin: visible ? 6 : 0
            anchors.verticalCenter: parent.verticalCenter
            text: root.hint
        }

        Rectangle {
            anchors.left: headerHint.right
            anchors.leftMargin: 12
            anchors.right: actionLoader.active ? actionLoader.left : parent.right
            anchors.rightMargin: actionLoader.active ? 12 : 0
            anchors.verticalCenter: parent.verticalCenter
            height: 1
            color: Theme.separator
        }

        Loader {
            id: actionLoader
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            active: root.action !== null
            sourceComponent: root.action
        }
    }

    Column {
        id: sectionContent
        anchors.top: header.bottom
        anchors.topMargin: 16
        anchors.left: parent.left
        anchors.right: parent.right
        spacing: 16
    }
}
