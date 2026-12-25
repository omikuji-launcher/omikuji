import QtQuick
import omikuji 1.0
import "../lib/CategoryFilter.js" as CF

IconButton {
    id: root

    required property var appSettings
    required property var gameModel
    property var avoid: []
    property bool tipOnRight: false

    property var categories: []
    readonly property var fallback: ({ kind: "all", value: "", icon: "sports_esports" })
    property var current: fallback

    readonly property bool useful: categories.length > 1

    size: 36
    rounded: true
    icon: current.icon

    function _load(key) {
        root.categories = JSON.parse(root.appSettings.categoriesJson()).filter(c => c.enabled)
        root.current = root.categories[CF.indexOfKey(root.categories, key)] || root.fallback
    }

    function _items() {
        const games = []
        for (let i = 0; i < root.gameModel.count; i++) games.push(root.gameModel.get_game(i))
        return root.categories.map((category, i) => {
            const recent = CF.computeRecent(category, root.gameModel)
            return {
                text: CategoryLabels.label(category),
                action: String(i),
                accent: category === root.current,
                disabled: !games.some(game => CF.accepts(category, game, root.appSettings.showHidden, recent))
            }
        })
    }

    Component.onCompleted: _load(CF.startKey(root.appSettings))

    onClicked: {
        if (Date.now() - menu.lastClosedAt < 150) return
        menu.items = root._items()
        const p = root.mapToItem(null, 0, 0)
        menu.openAtCursor(p.x, p.y)
    }

    Connections {
        target: root.appSettings
        function onCategoriesChanged() { root._load(CF.categoryKey(root.current)) }
    }

    Tooltip {
        text: CategoryLabels.label(root.current)
        tipVisible: root.lit && !menu.visible
        x: root.tipOnRight ? parent.width + Theme.space.lg : -width - Theme.space.lg
        y: (parent.height - height) / 2
    }

    ContextMenu {
        id: menu
        avoid: root.avoid
        onItemClicked: (action) => {
            root.current = root.categories[Number(action)]
            root.appSettings.applyLastCategory(CF.categoryKey(root.current))
        }
    }
}
