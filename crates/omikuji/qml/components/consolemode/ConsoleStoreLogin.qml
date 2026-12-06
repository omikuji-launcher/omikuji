import QtQuick
import omikuji 1.0

Column {
    id: panel

    required property var entry
    readonly property var storeModel: entry ? entry.model : null
    readonly property var login: entry ? entry.login : null
    readonly property bool toolReady: !!storeModel && storeModel.toolReady

    spacing: Theme.space.xl

    SvgIcon {
        anchors.horizontalCenter: parent.horizontalCenter
        name: panel.entry ? panel.entry.icon : ""
        size: Theme.consoleType.hero.size
        color: Theme.text
    }

    ShadowedText {
        anchors.horizontalCenter: parent.horizontalCenter
        text: panel.login ? panel.login.title : ""
        color: Theme.text
        font.pixelSize: Theme.consoleType.headline.size
        font.weight: Theme.consoleType.headline.weight
    }

    ShadowedText {
        width: parent.width
        text: panel.login ? panel.login.description : ""
        color: Theme.textMuted
        font.pixelSize: Theme.consoleType.body.size
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
    }

    ConsoleButton {
        anchors.horizontalCenter: parent.horizontalCenter
        visible: panel.toolReady
        text: qsTr("Open login page")
        onClicked: Qt.openUrlExternally(panel.login.url())
    }

    M3TextField {
        id: codeField
        width: parent.width
        visible: panel.toolReady
        placeholder: qsTr("Paste authorization code here...")
        onTextEdited: (t) => codeField.text = t
        onAccepted: loginButton.clicked()
    }

    ConsoleButton {
        id: loginButton
        anchors.horizontalCenter: parent.horizontalCenter
        visible: panel.toolReady
        enabled: codeField.text.length > 0
        text: qsTr("Login")
        onClicked: {
            panel.storeModel.login(codeField.text)
            codeField.text = ""
        }
    }

    ShadowedText {
        width: parent.width
        visible: !panel.toolReady
        text: panel.storeModel && panel.storeModel.toolInstalling
            ? qsTr("Installing %1...").arg(panel.login.tool)
            : qsTr("No %1 found. Install it to log in.").arg(panel.login ? panel.login.tool : "")
        color: Theme.textMuted
        font.pixelSize: Theme.consoleType.body.size
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
    }

    ConsoleButton {
        anchors.horizontalCenter: parent.horizontalCenter
        visible: !panel.toolReady
        enabled: !!panel.storeModel && !panel.storeModel.toolInstalling
        text: qsTr("Install %1").arg(panel.login ? panel.login.tool : "")
        onClicked: panel.storeModel.install_tools()
    }
}
