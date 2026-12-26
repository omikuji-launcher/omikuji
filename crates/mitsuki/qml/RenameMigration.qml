import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import mitsuki 1.0

ApplicationWindow {
    id: root

    width: 640
    height: 520
    minimumWidth: 520
    minimumHeight: 420
    visible: true
    title: qsTr("Omikuji is now Mitsuki")
    color: Theme.surface

    property string phase: "ask"
    property string step: "folders"
    property bool resuming: false
    property bool foldersMoved: true
    property var blockers: []
    property var left: []

    readonly property string oldRootVar: migration.oldRootVar()
    readonly property var changes: [
        qsTr("The data, config, cache and log folders get the new name"),
        qsTr("Paths saved in your settings and library"),
        qsTr("Links inside your wine prefixes, Steam's included"),
        qsTr("Desktop entries, icons and the .exe association"),
        qsTr("Steam shortcuts, and runners linked to Steam")
    ]

    function blockerText(blocker) {
        switch (blocker.kind) {
        case "steam_running": return qsTr("Steam is open. Close it, or it'll overwrite the shortcuts.")
        case "target_exists": return qsTr("%1 already exists. Move it somewhere else first.").arg(blocker.detail)
        default: return qsTr("%1 is still running. Close it first.").arg(blocker.detail)
        }
    }

    function stepText(step) {
        switch (step) {
        case "folders": return qsTr("Moving the folders")
        case "settings": return qsTr("Updating settings and library")
        case "prefixes": return qsTr("Fixing the prefixes")
        case "desktop": return qsTr("Updating desktop entries")
        case "steam": return qsTr("Updating Steam")
        default: return qsTr("Cleaning up")
        }
    }

    function checkBlockers() {
        blockers = JSON.parse(migration.blockersJson())
    }

    function start() {
        phase = "moving"
        migration.start()
    }

    Component.onCompleted: {
        resuming = migration.resuming()
        if (resuming) start()
    }

    // closing halfway is safe but there's no reason to let it happen by accident
    onClosing: (close) => close.accepted = root.phase !== "moving"

    AppSettingsBridge {
        id: appSettings
        Component.onCompleted: Theme.bindSettings(appSettings)
    }

    GamepadBridge {
        synthesizeKeys: true
        Component.onCompleted: start()
    }

    RenameMigrationBridge {
        id: migration
        onStepped: (step) => root.step = step
        onFinished: (leftJson) => {
            root.left = JSON.parse(leftJson)
            root.foldersMoved = migration.foldersMoved()
            if (root.foldersMoved && (root.resuming || root.left.length === 0)) migration.openMitsuki()
            else root.phase = "leftovers"
        }
    }

    Timer {
        interval: 2000
        repeat: true
        triggeredOnStart: true
        running: root.phase === "ask"
        onTriggered: root.checkBlockers()
    }

    FocusHalo {}

    component Bullets: Column {
        id: bullets
        property var items: []
        property color color: Theme.text
        width: parent.width
        spacing: Theme.space.xs
        Repeater {
            model: bullets.items
            Paragraph {
                required property string modelData
                width: bullets.width
                color: bullets.color
                text: "•  " + modelData
            }
        }
    }

    Item {
        id: content
        anchors.fill: parent

        Keys.onPressed: (event) => windowTrap.handleKey(event)

        FocusTrap {
            id: windowTrap
            host: null
            scope: content
            active: true
            sections: [actions]
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: Theme.space.xl
            spacing: Theme.space.lg

            RowLayout {
                Layout.fillWidth: true
                spacing: Theme.space.md
                Item {
                    implicitWidth: spirit.implicitWidth * spirit.scale
                    implicitHeight: spirit.implicitHeight * spirit.scale
                    BriefcaseSpirit {
                        id: spirit
                        scale: 0.45
                        transformOrigin: Item.TopLeft
                    }
                }
                Text {
                    Layout.fillWidth: true
                    text: {
                        if (root.phase !== "leftovers") return qsTr("Omikuji is now Mitsuki!")
                        return root.foldersMoved ? qsTr("Almost everything moved") : qsTr("Couldn't move the folders")
                    }
                    color: Theme.text
                    font.pixelSize: Theme.type.headline.size
                    font.weight: Font.DemiBold
                    wrapMode: Text.Wrap
                }
            }

            Flickable {
                id: flick
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentHeight: sheet.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ThinScrollBar {}

                Column {
                    id: sheet
                    width: flick.width
                    spacing: Theme.space.md

                    Paragraph {
                        visible: root.phase === "ask"
                        text: qsTr("Your stuff still lives under the old name, so it has to move. It's quite some work, here's everything that changes:")
                    }
                    Bullets {
                        visible: root.phase === "ask"
                        items: root.changes
                    }
                    Paragraph {
                        visible: root.phase === "ask"
                        text: qsTr("Your installed games stay where they are.\n\nIf you'd rather do it yourself, Mitsuki won't open until the old folder is gone.")
                    }
                    Paragraph {
                        visible: root.phase === "ask" && root.oldRootVar !== ""
                        color: Theme.warning
                        text: qsTr("You're using OMIKUJI_ROOT. Remember to rename it to MITSUKI_ROOT, with the new path in it.")
                    }
                    Bullets {
                        visible: root.phase === "ask" && root.blockers.length > 0
                        color: Theme.error
                        items: root.blockers.map(root.blockerText)
                    }

                    Paragraph {
                        visible: root.phase === "moving"
                        text: root.stepText(root.step) + "…"
                    }

                    Paragraph {
                        visible: root.phase === "leftovers"
                        text: root.foldersMoved
                            ? qsTr("These couldn't be updated. The old folder stays as a link so they keep working, and Mitsuki tries again on every launch:")
                            : qsTr("Mitsuki can't open until this is fixed:")
                    }
                    Bullets {
                        visible: root.phase === "leftovers"
                        items: root.left
                    }
                }
            }

            RowLayout {
                id: actions
                Layout.fillWidth: true
                visible: root.phase !== "moving"

                M3Button {
                    visible: root.phase === "ask"
                    text: qsTr("I'll do it myself")
                    danger: true
                    onClicked: Qt.quit()
                }
                Item { Layout.fillWidth: true }
                M3Button {
                    text: {
                        if (root.phase === "ask") return qsTr("I trust you <3")
                        return root.foldersMoved ? qsTr("Open Mitsuki") : qsTr("Close")
                    }
                    enabled: root.phase !== "ask" || root.blockers.length === 0
                    onClicked: {
                        if (root.phase !== "ask") {
                            if (root.foldersMoved) migration.openMitsuki()
                            else Qt.quit()
                            return
                        }
                        root.checkBlockers()
                        if (root.blockers.length > 0) return
                        root.start()
                    }
                }
            }
        }
    }
}
