pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

DialogCard {
    id: root

    property var bridge: null

    signal understood()

    maxWidth: 560
    escEnabled: false
    title: qsTr("Settings folder moved")
    titleType: Theme.type.headline

    readonly property string rootDir: bridge ? bridge.rootDir() : ""
    readonly property string oldDir: bridge ? bridge.dataDir() : ""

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

    actions: CountdownButton {
        label: qsTr("I understood")
        counting: root.shown
        onClicked: {
            root.close()
            root.understood()
        }
    }
}
