import QtQuick
import QtQml.Models

DelegateModel {
    id: root

    property var accepts: () => true
    readonly property alias matched: matchedGroup

    signal refiltered()

    function refilter() {
        for (let i = 0; i < items.count; i++) {
            const item = items.get(i)
            item.inMatched = accepts(item.model)
        }
        refiltered()
    }

    groups: DelegateModelGroup {
        id: matchedGroup
        name: "matched"
    }
    filterOnGroup: "matched"
    items.onChanged: root.refilter()
}
