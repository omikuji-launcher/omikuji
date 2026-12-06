pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: card

    property bool focused: false
    property bool lit: false
    property string title: ""
    property url artSource: ""
    property string cardState: "uninstalled"
    property var download: null
    property bool repairable: false
    property real radius: Theme.radius.lg
    property real bleed: 28
    property alias viewTop: art.viewTop
    property alias viewBottom: art.viewBottom
    property alias fadeTop: art.fadeTop
    property alias fadeBottom: art.fadeBottom

    signal focusRequested()
    signal activated()

    readonly property var _pills: ({
        imported: { text: qsTr("Installed"), tone: Theme.accent },
        "needs-import": { text: qsTr("Import"), tone: Theme.warning }
    })
    readonly property var _pill: download ? null : _pills[cardState] || null

    readonly property var _actions: ({
        uninstalled: qsTr("Install"),
        available: qsTr("Install"),
        "needs-import": qsTr("Import"),
        imported: repairable ? qsTr("Repair") : ""
    })
    readonly property string _action: download ? "" : _actions[cardState]
    readonly property var hints: _action ? [{ button: "south", label: _action }] : []

    property bool _settled: false

    z: art.ring
    scale: focusSpring.value

    Component.onCompleted: Qt.callLater(() => card._settled = true)

    Spring {
        id: focusSpring
        animated: card._settled
        target: card.focused ? 1.05 : 1
    }

    ConsoleCardArt {
        id: art
        anchors.fill: parent
        lit: card.lit
        title: card.title
        bannerSource: card.artSource
        coverartSource: card.artSource
        radius: card.radius
        bleed: card.bleed
        scrim: 1
        brightness: card.cardState === "uninstalled" ? 0.6 : 1
    }

    Chip {
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.margins: Theme.space.md
        visible: card._pill !== null
        opacity: art.fadeAt(y + height / 2)
        filled: true
        radius: Theme.radius.sm
        fontSize: Theme.consoleType.micro.size
        text: card._pill ? card._pill.text : ""
        tone: card._pill ? card._pill.tone : Theme.accent
    }

    ShadowedText {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.leftMargin: Theme.space.lg
        anchors.rightMargin: Theme.space.lg
        anchors.bottomMargin: (progress.visible ? progress.panelHeight + Theme.space.xs : 0) + Theme.space.md
        text: card.title
        opacity: art.fadeAt(y + height / 2)
        color: Theme.text
        font.pixelSize: Theme.consoleType.headline.size
        font.weight: Theme.consoleType.headline.weight
        elide: Text.ElideRight
    }

    CardProgressOverlay {
        id: progress
        anchors.fill: parent
        visible: card.download !== null
        opacity: art.fadeAt(height - panelHeight / 2)
        textRole: Theme.consoleType.micro
        status: card.download ? card.download.status : ""
        progress: card.download ? card.download.progress : 0
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: card.focusRequested()
        onDoubleClicked: card.activated()
    }
}
