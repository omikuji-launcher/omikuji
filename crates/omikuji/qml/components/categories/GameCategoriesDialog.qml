pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import QtQuick.Layouts

DialogCard {
    sizeKey: "game_categories"
    id: root

    property var gameModel: null
    property var appSettings: null
    property var gameIds: []
    property string gameName: ""

    property var tagCategories: []
    property var sharedTags: []
    property var selectedTags: []

    signal requestNewCategory()

    maxWidth: 440
    title: qsTr("Categories")

    function _gameOf(id) {
        return gameModel.get_game(gameModel.index_of_id(id))
    }

    function _tagsOf(id) {
        const g = root._gameOf(id)
        try { return JSON.parse((g && g.categories) || "[]") }
        catch (e) { return [] }
    }

    function show(ids) {
        if (!gameModel || ids.length === 0) return
        const tagLists = ids.map(id => root._tagsOf(id))
        root.gameIds = ids
        root.gameName = ids.length === 1
            ? (root._gameOf(ids[0]).name || "")
            : qsTr("%n game(s)", "", ids.length)
        root.sharedTags = tagLists[0].filter(tag => tagLists.every(tags => tags.indexOf(tag) >= 0))
        root.selectedTags = root.sharedTags.slice()
        _loadCategories()
        open()
    }

    function hide() { close() }

    function _loadCategories() {
        if (!appSettings) { root.tagCategories = []; return }
        let all = []
        try { all = JSON.parse(appSettings.categoriesJson()) } catch (e) { all = [] }
        let tags = []
        for (let i = 0; i < all.length; i++) {
            if (all[i].kind === "tag") tags.push(all[i])
        }
        root.tagCategories = tags
    }

    function _toggleTag(value) {
        let current = root.selectedTags.slice()
        let idx = current.indexOf(value)
        if (idx === -1) current.push(value)
        else current.splice(idx, 1)
        root.selectedTags = current
    }

    function _save() {
        if (!gameModel) return
        const added = root.selectedTags.filter(tag => root.sharedTags.indexOf(tag) < 0)
        const removed = root.sharedTags.filter(tag => root.selectedTags.indexOf(tag) < 0)
        for (const id of root.gameIds) {
            const tags = root._tagsOf(id).filter(tag => removed.indexOf(tag) < 0)
            for (const tag of added) {
                if (tags.indexOf(tag) < 0) tags.push(tag)
            }
            gameModel.update_game_field(gameModel.index_of_id(id),"meta.categories", JSON.stringify(tags))
            gameModel.save_game(id)
        }
        close()
    }

    onCloseRequested: root.close()

    Connections {
        target: root.appSettings
        function onCategoriesChanged() {
            if (root.shown) root._loadCategories()
        }
    }

    body: ColumnLayout {
        width: parent.width
        spacing: Theme.space.sm

        Text {
            Layout.fillWidth: true
            text: root.gameName
            color: Theme.textMuted
            font.pixelSize: Theme.type.caption.size
            elide: Text.ElideRight
            visible: text.length > 0
        }

        Text {
            Layout.fillWidth: true
            text: qsTr("No tag categories yet. Create one to start tagging.")
            color: Theme.textSubtle
            font.pixelSize: Theme.type.caption.size
            wrapMode: Text.Wrap
            visible: root.tagCategories.length === 0
        }

        Flickable {
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(tagList.height, 320)
            contentHeight: tagList.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            visible: root.tagCategories.length > 0

            Column {
                id: tagList
                width: parent.width
                spacing: 4

                Repeater {
                    model: root.tagCategories

                    CheckRow {
                        required property var modelData

                        width: parent.width
                        icon: modelData.icon
                        text: modelData.name
                        checked: root.selectedTags.indexOf(modelData.value) !== -1
                        onToggled: root._toggleTag(modelData.value)
                    }
                }
            }
        }

    }

    footerLeft: M3Button {
        text: qsTr("New category")
        variant: "tonal"
        icon: "add"
        onClicked: root.requestNewCategory()
    }

    actions: Row {
        spacing: Theme.space.sm

        M3Button {
            text: qsTr("Cancel")
            variant: "text"
            onClicked: root.close()
        }

        M3Button {
            text: qsTr("Save")
            variant: "filled"
            onClicked: root._save()
        }
    }
}
