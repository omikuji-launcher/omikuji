pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

import "../../lib/Format.js" as Format
import "../../lib/RunnerGrouping.js" as RG

Item {
    id: root

    property var config: ({})
    property var gameModel: null
    property var downloadModel: null
    property string gameId: ""

    property var groups: []
    property var checkedIds: []
    property var controls: []
    property var selection: ({})
    property var sizes: ({})
    property string errorText: ""

    readonly property var packs: [].concat(...groups.map(g => g.packs))
    readonly property var downloading: packs.filter(p => p.downloading).map(p => p.id)
    readonly property var choiceControls: controls.filter(c => c.kind === "choice")
    readonly property var toggleControls: controls.filter(c => c.kind === "toggle")

    implicitHeight: content.height

    function asItem(pack, downloadBytes) {
        return { id: pack.id, title: pack.label, short: pack.short, downloadBytes: downloadBytes }
    }

    function installedSubtitle(item) {
        const pack = packs.find(p => p.id === item.id)
        return [
            item.downloadBytes > 0 ? Format.formatBytesShort(item.downloadBytes) : "",
            pack && pack.downloaded_by_game ? qsTr("Downloaded by the game") : ""
        ].filter(part => part !== "")
    }

    function refresh() {
        if (!gameModel || gameId === "") { groups = []; return }
        try { groups = JSON.parse(gameModel.gacha_packs(gameId) || "[]") }
        catch (e) { groups = [] }
        checkedIds = checkedIds.filter(id => packs.some(p => p.id === id && !p.installed && !p.downloading))
        refreshControls()
    }

    function refreshControls() {
        let next = []
        if (gameModel) {
            try { next = JSON.parse(gameModel.gacha_launch_controls() || "[]") }
            catch (e) { next = [] }
        }
        let picked = {}
        for (const c of next) picked[c.id] = c.selected
        selection = picked
        if (controlsShape(next) !== controlsShape(controls)) controls = next
    }

    function controlsShape(list) {
        return JSON.stringify(list.map(c => [c.id, c.label, c.kind, c.choices]))
    }

    function select(controlId, choiceId) {
        errorText = gameModel.select_gacha_launch_choice(controlId, choiceId)
    }

    function choiceOptions(control) {
        const options = [{ label: qsTr("None"), value: "" }]
            .concat(control.choices.filter(c => c.available).map(c => ({ label: c.label, value: c.id })))
        return RG.withUnresolved(options, root.selection[control.id], { tint: Theme.error, missingLabel: qsTr("not installed") })
    }

    function check(ids, among) {
        checkedIds = checkedIds.filter(id => !among.includes(id)).concat(ids)
    }

    function install(ids) {
        for (const id of ids) gameModel.add_gacha_pack(gameId, id)
        check([], ids)
        refresh()
    }

    signal confirmRequested(string title, string message, string confirmText, var onConfirm)

    function requestRemove(id) {
        let removal = {}
        try { removal = JSON.parse(gameModel.gacha_pack_removal(id) || "{}") || {} }
        catch (e) { removal = {} }
        if (!removal.active) { remove(id); return }
        const pack = packs.find(p => p.id === id)
        root.confirmRequested(
            qsTr("Remove %1?").arg(pack ? pack.label : id),
            removal.fallback
                ? qsTr("Active pack switches to %1").arg(removal.fallback)
                : qsTr("No other pack is installed to switch to"),
            qsTr("Remove"),
            () => root.remove(id))
    }

    function remove(id) {
        errorText = gameModel.remove_gacha_pack(gameId, id)
        refresh()
    }

    function fetchSizes() {
        sizes = ({})
        if (gameModel && gameId !== "") gameModel.fetch_gacha_pack_sizes(gameId)
    }

    onGameIdChanged: { refresh(); fetchSizes() }
    onConfigChanged: refreshControls()
    Component.onCompleted: { refresh(); fetchSizes() }

    Connections {
        target: root.gameModel
        function onPackSizesReady(gameId, payload) {
            if (gameId !== root.gameId) return
            try { root.sizes = JSON.parse(payload || "{}") || {} }
            catch (e) { root.sizes = ({}) }
        }
    }

    Connections {
        target: root.downloadModel
        function onDownload_completed(id, source, appId) {
            if (appId === root.config["source.app_id"]) root.refresh()
        }
        function onDownload_failed() { root.refresh() }
        function onRowsRemoved() { root.refresh() }
    }

    Column {
        id: content
        width: parent.width
        spacing: 20

        SettingsSection {
            label: qsTr("Launch")
            icon: "tune"
            width: parent.width
            visible: root.controls.length > 0

            Column {
                width: parent.width
                spacing: Theme.space.md

                Repeater {
                    model: root.choiceControls

                    M3Dropdown {
                        required property var modelData
                        width: parent.width
                        label: modelData.label
                        options: root.choiceOptions(modelData)
                        currentIndex: Math.max(0, RG.indexOfValue(options, root.selection[modelData.id] || ""))
                        onSelected: (v) => root.select(modelData.id, v)
                    }
                }

                Repeater {
                    model: root.toggleControls

                    SwitchField {
                        required property var modelData
                        width: parent.width
                        label: modelData.label
                        description: modelData.choices[0].description
                        checked: !!root.selection[modelData.id]
                        onToggled: (val) => root.select(modelData.id, val ? modelData.id : "")
                    }
                }
            }
        }

        Repeater {
            model: root.groups

            SettingsSection {
                id: group
                required property var modelData
                readonly property var installed: modelData.packs.filter(p => p.installed).map(p => root.asItem(p, p.disk_bytes))
                readonly property var available: modelData.packs.filter(p => !p.installed).map(p => root.asItem(p, root.sizes[p.id] || 0))
                readonly property var checkedIds: root.checkedIds.filter(id => available.some(p => p.id === id))

                visible: modelData.packs.length > 0
                label: PackLabels.section(modelData.kind)
                icon: "layers"
                width: parent.width

                Column {
                    width: parent.width
                    spacing: Theme.space.md

                    ArtCheckList {
                        width: parent.width
                        visible: group.installed.length > 0
                        title: qsTr("Installed")
                        readOnly: true
                        removable: !group.modelData.exclusive
                        items: group.installed
                        subtitleFor: root.installedSubtitle
                        onRemoveRequested: (id) => root.requestRemove(id)
                    }

                    ArtCheckList {
                        width: parent.width
                        visible: group.available.length > 0
                        title: qsTr("Available")
                        single: group.modelData.exclusive
                        items: group.available
                        checkedIds: group.checkedIds
                        lockedIds: root.downloading
                        lockedHint: qsTr("Already downloading. Check the Downloads tab")
                        onSelectionRequested: (ids) => root.check(ids, group.available.map(p => p.id))
                    }

                    M3Button {
                        visible: group.available.length > 0
                        enabled: group.checkedIds.length > 0
                        text: qsTr("Install selected")
                        variant: "tonal"
                        onClicked: root.install(group.checkedIds)
                    }
                }
            }
        }

        PullsHistorySection {
            width: parent.width
            visible: supported
            gameModel: root.gameModel
            gameId: root.gameId
        }

        NoteChip {
            width: parent.width
            visible: root.errorText !== ""
            text: root.errorText
        }
    }
}
