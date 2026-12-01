pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../lib/Format.js" as Format

DialogCard {
    id: root
    sizeKey: "prefix_saves"

    property var savesBridge: null
    property var prefix: ({})
    property var found: []
    property var backups: []
    property var backUpIds: []
    property var restoreIds: []
    property var chosenSnapshot: ({})
    property string searchText: ""
    property bool listingFound: false
    property bool listingBackups: false
    property bool working: false
    property string job: ""
    property real startedAt: 0
    property real listStartedAt: 0
    property string progressGame: ""
    property real progressValue: 0

    readonly property int minLoadingMs: 1000
    readonly property int listRows: 6
    readonly property bool ready: savesBridge !== null && savesBridge.toolReady
    readonly property bool restoring: currentTab === 1
    readonly property bool targetsHome: prefix.kind === "native"
    readonly property var jobToasts: ({
        backUp: { done: qsTr("Saves backed up"), failed: qsTr("Couldn't back up saves") },
        restore: { done: qsTr("Saves restored"), failed: qsTr("Couldn't restore saves") },
        forget: { done: qsTr("Snapshot deleted"), failed: qsTr("Couldn't delete the snapshot") },
        forgetSelected: { done: qsTr("Backups deleted"), failed: qsTr("Couldn't delete the backups") }
    })

    signal forgetRequested(string game, string snapshot, string label)
    signal forgetSelectedRequested(int count)
    signal toastRequested(string level, string title, string message)

    maxWidth: 600
    resizableHeight: false
    title: qsTr("Saves")
    tabs: ready ? [
        { icon: "save", label: qsTr("Back up"), body: backUpTab },
        { icon: "history", label: qsTr("Restore"), body: restoreTab }
    ] : []
    body: installGate

    function show(p) {
        prefix = p
        errorText = ""
        searchText = ""
        savesBridge.refreshTool()
        open()
        refresh()
    }

    function refresh() {
        if (!ready) return
        listingFound = true
        listingBackups = true
        listStartedAt = Date.now()
        savesBridge.listSaves(prefix.kind || "", prefix.path || "")
        savesBridge.listBackups()
    }

    function asItems(entries) {
        const query = searchText.trim().toLowerCase()
        return entries
            .filter(entry => !query || entry.name.toLowerCase().includes(query))
            .map(entry => Object.assign({ id: entry.name, title: entry.name }, entry))
    }

    function snapshotFor(entry) {
        return chosenSnapshot[entry.name] || entry.snapshots[entry.snapshots.length - 1].id
    }

    function timeLabel(date) {
        return Qt.formatDateTime(date, "yyyy-MM-dd hh:mm")
    }

    function snapshotLabel(snapshot) {
        return timeLabel(new Date(snapshot.created)) + "  ·  " + Format.formatBytes(snapshot.size)
    }

    function savesCaption(entry) {
        return [
            qsTr("%n file(s)", "", entry.files),
            Format.formatBytes(entry.size),
            timeLabel(new Date(entry.modified * 1000))
        ]
    }

    function start(kind) {
        errorText = ""
        progressGame = ""
        progressValue = 0
        job = kind
        startedAt = Date.now()
        working = true
    }

    function settle(ok, error) {
        working = false
        const toast = jobToasts[job]
        toastRequested(ok ? "success" : "error", ok ? toast.done : toast.failed, error)
        refresh()
    }

    function forget(game, snapshot) {
        start("forget")
        savesBridge.forget(JSON.stringify([game]), snapshot)
    }

    function forgetSelected() {
        start("forgetSelected")
        savesBridge.forget(JSON.stringify(restoreIds), "")
    }

    function runPrimary() {
        if (restoring) {
            const picks = restoreIds.map(name => ({
                game: name,
                snapshot: snapshotFor(backups.find(entry => entry.name === name))
            }))
            start("restore")
            savesBridge.restore(prefix.kind || "", prefix.path || "", JSON.stringify(picks))
        } else {
            start("backUp")
            savesBridge.backUp(prefix.kind || "", prefix.path || "", JSON.stringify(backUpIds))
        }
    }

    onReadyChanged: if (shown && ready) refresh()
    onCloseRequested: if (!working) close()

    // ehm this is to make it less ugly and snappy because im a lazy fuck
    component HoldTimer: Timer {
        property var apply: null

        function after(since, fn) {
            apply = fn
            interval = Math.max(0, root.minLoadingMs - (Date.now() - since))
            restart()
        }

        onTriggered: apply()
    }

    HoldTimer { id: settleHold }
    HoldTimer { id: foundHold }
    HoldTimer { id: backupsHold }

    Connections {
        target: root.savesBridge
        enabled: root.shown

        function onSavesListed(path, json, error) {
            if (path !== (root.prefix.path || "")) return
            foundHold.after(root.listStartedAt, () => {
                root.listingFound = false
                root.found = JSON.parse(json)
                root.backUpIds = root.found.map(entry => entry.name)
                if (error !== "") root.errorText = error
            })
        }

        function onBackupsListed(json, error) {
            backupsHold.after(root.listStartedAt, () => {
                root.listingBackups = false
                root.backups = JSON.parse(json).filter(entry => entry.native === root.targetsHome)
                root.restoreIds = []
                root.chosenSnapshot = ({})
                if (error !== "") root.errorText = error
            })
        }

        function onProgress(game, done, total) {
            if (!root.working) return
            root.progressGame = game
            root.progressValue = total > 0 ? done / total : 0
        }

        function onToolInstallFailed(error) {
            root.toastRequested("error", qsTr("Couldn't install %1").arg("noisette"), error)
        }

        function onFinished(ok, error) {
            if (!root.working) return
            root.progressValue = 1
            settleHold.after(root.startedAt, () => root.settle(ok, error))
        }
    }

    component StatusText: Text {
        width: parent.width
        color: Theme.textMuted
        font.pixelSize: Theme.type.body.size
        wrapMode: Text.WordWrap
    }

    component SearchField: M3TextField {
        width: 240
        fieldHeight: 32
        placeholder: qsTr("Search games")
        text: root.searchText
        onTextEdited: (t) => root.searchText = t
    }

    component SavesList: Column {
        id: savesList
        required property bool listing
        required property var entries
        required property var checkedIds
        required property string emptyText
        property var subtitleFor
        property Component rowTrailing: null

        signal selectionRequested(var ids)

        width: parent.width
        spacing: Theme.space.sm

        StatusText {
            visible: savesList.listing || savesList.entries.length === 0
            text: savesList.listing ? qsTr("Loading…") : savesList.emptyText
        }

        ArtCheckList {
            width: parent.width
            visible: !savesList.listing && savesList.entries.length > 0
            artVisible: false
            checkAllVisible: true
            visibleRows: root.listRows
            items: root.asItems(savesList.entries)
            checkedIds: savesList.checkedIds
            subtitleFor: savesList.subtitleFor
            rowTrailing: savesList.rowTrailing
            emptyIcon: "search"
            emptyText: qsTr("nothing matches that")
            headerLeading: SearchField {}
            onSelectionRequested: (ids) => {
                if (!root.working) savesList.selectionRequested(ids)
            }
        }
    }

    Component {
        id: installGate

        Column {
            width: parent.width
            topPadding: Theme.space.lg
            bottomPadding: Theme.space.lg
            spacing: Theme.space.lg

            SvgIcon {
                anchors.horizontalCenter: parent.horizontalCenter
                name: "save"
                size: 40
                color: Theme.icon
            }

            Text {
                width: parent.width
                text: qsTr("Save backups need noisette.")
                color: Theme.text
                font.pixelSize: Theme.type.subtitle.size
                font.weight: Theme.type.subtitle.weight
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
            }

            M3Button {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 200
                text: root.savesBridge && root.savesBridge.toolInstalling ? qsTr("Installing %1...").arg("noisette") : qsTr("Install %1").arg("noisette")
                variant: "tonal"
                enabled: root.savesBridge !== null && !root.savesBridge.toolInstalling
                onClicked: root.savesBridge.installTool()
            }
        }
    }

    Component {
        id: backUpTab

        SavesList {
            listing: root.listingFound
            entries: root.found
            checkedIds: root.backUpIds
            emptyText: root.targetsHome ? qsTr("No saves found in your home.") : qsTr("No saves found in this prefix.")
            subtitleFor: entry => root.savesCaption(entry)
            onSelectionRequested: (ids) => root.backUpIds = ids
        }
    }

    Component {
        id: restoreTab

        SavesList {
            listing: root.listingBackups
            entries: root.backups
            checkedIds: root.restoreIds
            emptyText: qsTr("No backups yet.")
            subtitleFor: entry => qsTr("%n snapshot(s)", "", entry.snapshots.length)
            rowTrailing: snapshotPicker
            onSelectionRequested: (ids) => root.restoreIds = ids
        }
    }

    Component {
        id: snapshotPicker

        Row {
            id: picker
            property var entry: ({ name: "", snapshots: [] })

            readonly property var newestFirst: entry.snapshots.slice().reverse()
            readonly property string chosenId: entry.snapshots.length > 0 ? root.snapshotFor(entry) : ""
            readonly property int chosenIndex: Math.max(0, newestFirst.findIndex(snapshot => snapshot.id === chosenId))

            spacing: Theme.space.sm

            M3Dropdown {
                width: 210
                fieldHeight: 32
                options: picker.newestFirst.map(snapshot => ({ label: root.snapshotLabel(snapshot), value: snapshot.id }))
                currentIndex: picker.chosenIndex
                onSelected: (id) => {
                    const next = Object.assign({}, root.chosenSnapshot)
                    next[picker.entry.name] = id
                    root.chosenSnapshot = next
                }
            }

            IconButton {
                anchors.verticalCenter: parent.verticalCenter
                icon: "delete"
                size: 32
                squircle: true
                danger: true
                tooltip: qsTr("Delete snapshot")
                blocked: root.working
                onClicked: root.forgetRequested(
                    picker.entry.name,
                    picker.chosenId,
                    root.snapshotLabel(picker.newestFirst[picker.chosenIndex]))
            }
        }
    }

    footerLeft: Item {
        implicitWidth: 240
        implicitHeight: 36

        Column {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: root.working
            spacing: Theme.space.xs

            Text {
                width: parent.width
                text: root.progressGame !== "" ? root.progressGame : qsTr("Starting…")
                color: Theme.textMuted
                font.pixelSize: Theme.type.caption.size
                elide: Text.ElideRight
            }

            LinearProgress {
                width: parent.width
                value: root.progressValue
            }
        }

        M3Button {
            anchors.verticalCenter: parent.verticalCenter
            visible: !root.working && root.restoring && root.restoreIds.length >= 2
            text: qsTr("Delete selected")
            variant: "tonal"
            danger: true
            onClicked: root.forgetSelectedRequested(root.restoreIds.length)
        }
    }

    actions: Row {
        spacing: Theme.space.sm

        M3Button {
            text: qsTr("Close")
            variant: "tonal"
            enabled: !root.working
            onClicked: root.close()
        }

        M3Button {
            visible: root.ready
            text: root.restoring
                ? (root.working ? qsTr("Restoring…") : qsTr("Restore"))
                : (root.working ? qsTr("Backing up…") : qsTr("Back up"))
            variant: "filled"
            enabled: !root.working && (root.restoring ? root.restoreIds : root.backUpIds).length > 0
            onClicked: root.runPrimary()
        }
    }
}
