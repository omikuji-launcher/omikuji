import QtQuick

Item {
    id: root

    required property var gameModel
    property string gameId: ""
    property string language: "system"

    property bool animated: true

    property string background: ""
    property string video: ""
    property var banners: []
    property var tabs: []

    readonly property string locale: (language === "system" ? Qt.locale() : Qt.locale(language)).name

    function _show() {
        const saved = JSON.parse(root.gameModel.gacha_showcase(root.gameId, root.locale))
        root.background = saved.background ? saved.background.image : ""
        root.video = root.animated && saved.background ? saved.background.video || "" : ""
        root.banners = saved.news.banners
        root.tabs = saved.news.tabs
        if (root.animated && root.video === "") root.gameModel.fetch_gacha_video(root.gameId, root.locale)
    }

    function _reload() {
        root._show()
        root.gameModel.refresh_gacha_showcase(root.gameId, root.locale)
    }

    onGameIdChanged: Qt.callLater(root._reload)
    onLocaleChanged: Qt.callLater(root._reload)
    onAnimatedChanged: Qt.callLater(root._reload)

    Connections {
        target: root.gameModel
        function onShowcaseChanged(gameId) {
            if (gameId === root.gameId) root._show()
        }
    }
}
