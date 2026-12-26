pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

DialogCard {
    id: root

    readonly property string orgUrl: "https://github.com/mitsuki-launcher"

    signal understood()

    maxWidth: 640
    escEnabled: false
    title: qsTr("Omikuji will change name!")
    titleType: Theme.type.headline

    body: Column {
        width: parent.width
        spacing: Theme.space.md

        Paragraph {
            text: qsTr("Omikuji will be renamed to Mitsuki in an upcoming release (eheh). It'll affect packages and config folders too! Everything will migrate automatically where possible, just by changing names and such, so your stuff is safe and sound.")
        }

        Paragraph {
            text: qsTr("If you use other tools to download or update Omikuji, don't forget to point them to the new name once it's out! If you're using the AUR version, it'll be called mitsuki-bin!")
        }

        Paragraph {
            text: qsTr("The repo will also move to the new org at %1").arg("<a href='" + root.orgUrl + "'>" + root.orgUrl + "</a>")
            textFormat: Text.StyledText
            linkColor: Theme.accent
            onLinkActivated: (link) => Qt.openUrlExternally(link)
            HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
        }
    }

    actions: CountdownButton {
        label: qsTr("I understood")
        seconds: 10
        counting: root.shown
        onClicked: {
            root.close()
            root.understood()
        }
    }
}
