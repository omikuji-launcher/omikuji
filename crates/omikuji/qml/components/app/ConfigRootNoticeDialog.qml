pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

DialogCard {
    id: root

    property var bridge: null
    property int countdown: 5

    signal understood()

    maxWidth: 560
    escEnabled: false
    title: qsTr("Settings folder moved")
    titleType: Theme.type.headline

    Timer {
        interval: 1000
        repeat: true
        running: root.shown && root.countdown > 0
        onTriggered: root.countdown--
    }

    readonly property string rootDir: bridge ? bridge.rootDir() : ""
    readonly property string oldDir: bridge ? bridge.dataDir() : ""

    component Paragraph: Text {
        width: parent.width
        color: Theme.text
        font.pixelSize: Theme.type.body.size
        wrapMode: Text.Wrap
    }

    body: Column {
        width: parent.width
        spacing: Theme.space.sm

        Paragraph {
            text: qsTr("Omikuji now keeps its settings in %1 instead of %2. Yours are still in the old folder, so Omikuji is running with default settings.\n\nTo keep them, close Omikuji and either move settings.toml, app.toml, defaults.toml and components.toml into the new folder\nor set the environment variable:")
                .arg(root.rootDir).arg(root.oldDir)
        }

        PathText {
            width: parent.width
            text: "OMIKUJI_ROOT=\"" + root.oldDir + "\""
        }

        Paragraph {
            topPadding: Theme.space.sm
            text: qsTr("Your library, prefixes and runners are intact, make sure your new config matches the paths you previously used.")
        }
    }

    footerLeft: M3Button {
        text: qsTr("Close Omikuji")
        variant: "tonal"
        danger: true
        onClicked: Qt.quit()
    }

    actions: M3Button {
        text: root.countdown > 0 ? qsTr("I understood (%1)").arg(root.countdown) : qsTr("I understood")
        variant: "filled"
        enabled: root.countdown === 0
        onClicked: {
            root.close()
            root.understood()
        }
    }
}
