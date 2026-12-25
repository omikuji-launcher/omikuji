pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../lib/Fuzzy.js" as Fuzzy

Item {
    id: root

    property var tabs: []
    property Item pages: null
    property string query: ""

    property var _entries: []
    readonly property var results: query.trim() === "" ? [] : Fuzzy.rank(query, _entries)

    signal resultActivated(var entry)

    implicitHeight: results.length > 0 ? list.implicitHeight : emptyState.height

    function activateFirst() {
        if (results.length > 0) resultActivated(results[0])
    }

    function reindex() {
        const entries = tabs.map(tab => _entry(tab.kind, tab, null, "", null))
        for (const page of pages.children) {
            const tab = tabs.find(t => t.kind === page.kind)
            if (tab && page.item) _collect(page.item, tab, "", entries)
        }
        _entries = entries
    }

    function _entry(id, source, tab, section, target) {
        const place = [tab ? tab.label : "", section].filter(part => part !== "" && part !== source.label)
        return {
            label: source.label,
            place: place.join("  ·  "),
            icon: (tab || source).icon,
            kind: (tab || source).kind,
            target: target,
            fields: [
                { text: source.label, weight: 1 },
                { text: id, weight: 0.9 },
                { text: source.keywords, weight: 0.9 },
                { text: place.join(" "), weight: 0.6 },
                { text: source.description, weight: 0.4 }
            ].map(field => ({ text: Fuzzy.normalize(field.text), weight: field.weight }))
        }
    }

    function _collect(item, tab, section, entries) {
        for (const child of item.children) {
            if (!child.visible) continue
            if (child.settingId) entries.push(_entry(child.settingId, child, tab, section, child))
            _collect(child, tab, child instanceof SettingsSection ? child.label : section, entries)
        }
    }

    CardGroup {
        id: list
        visible: root.results.length > 0

        Repeater {
            model: root.results

            TileRow {
                id: resultRow
                required property var modelData

                width: parent.width
                icon: modelData.icon
                title: modelData.label
                subtitle: modelData.place
                onActivated: root.resultActivated(modelData)
            }
        }
    }

    EmptyState {
        id: emptyState
        width: parent.width
        height: Theme.scaled(240)
        visible: root.results.length === 0
        icon: "search"
        text: qsTr("nothing matches that")
    }
}
