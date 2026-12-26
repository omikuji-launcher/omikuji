import QtQuick
import mitsuki 1.0
import "../lib/Nav.js" as Nav

// every knob is a live apply* call, no save/cancel flow
Item {
    id: root

    property var appSettings: null
    property var componentsBridge: null
    property var archiveManager: null
    property var ofudaBridge: null
    property var savesBridge: null
    property var defaults: null
    property var gameModel: null
    property var activeInstalls: ({})

    // bubbles to Main.qml which owns teh dialog, full-window dim needs a root-level sibling
    signal manageRequested(string category, string source, string kind)
    signal addSourceRequested(string category)
    signal manageFoundRequested(string category)

    signal categoryAddRequested()
    signal categoryEditRequested(int index, var entry)
    signal categoryDeleteRequested(int index, var entry)
    signal manageLogRulesRequested()

    signal defaultsApplyToExistingRequested()
    signal manageSetsRequested(string kind)
    signal manageFontSizesRequested()
    signal manageRadiiRequested()
    signal colorPickRequested(color initial, var onPicked)

    signal prefixOpenRequested(var prefix)
    signal prefixSavesRequested(var prefix)
    signal prefixCreateRequested()
    signal tourRequested()

    readonly property string modalTitle: qsTr("Settings")
    readonly property string modalSubtitle: ""
    readonly property string primaryLabel: ""
    readonly property string secondaryLabel: ""
    readonly property bool primaryEnabled: false
    readonly property bool secondaryEnabled: false

    function primaryAction() {}
    function secondaryAction() {}
    function closeAction() {}

    property var tabs: [
        { label: qsTr("App"),        kind: "app",        icon: "dataset" },
        { label: qsTr("Interface"),  kind: "ui",         icon: "tune" },
        { label: qsTr("Defaults"),   kind: "defaults",   icon: "settings" },
        { label: qsTr("Presets"),    kind: "presets",    icon: "view_list" },
        { label: qsTr("Components"), kind: "components", icon: "layers", keywords: qsTr("runners wine proton layers dxvk runtime") },
        { label: "Ofuda",            kind: "ofuda",      icon: "ofuda",  keywords: qsTr("prefixes saves backups") },
        { label: qsTr("Theme"),      kind: "theme",      icon: "imagesmode", pinned: true },
        { label: qsTr("About"),      kind: "about",      icon: "verified",   pinned: true }
    ]
    property int currentTabIndex: 0
    readonly property string currentKind:
        tabs[currentTabIndex] ? tabs[currentTabIndex].kind : "app"

    readonly property bool searchable: true
    property string searchText: ""
    property bool searchFocused: false
    readonly property bool searching: searchText.trim() !== ""
    readonly property bool indexing: searchFocused || searching
    readonly property Item currentTab: Array.from(tabStack.children).find(tab => tab.kind === currentKind) || null

    implicitHeight: searching ? search.implicitHeight : currentTab ? currentTab.implicitHeight : 0

    onIndexingChanged: Qt.callLater(search.reindex)
    onSearchTextChanged: scroller.flick.contentY = 0

    function activateFirstResult() {
        search.activateFirst()
    }

    function openResult(entry) {
        const target = entry.target
        currentTabIndex = tabs.findIndex(tab => tab.kind === entry.kind)
        searchText = ""
        root.forceActiveFocus()
        if (target) Qt.callLater(_showSetting, target)
    }

    function _showSetting(target) {
        const spot = target.mapToItem(root, 0, 0)
        blink.x = spot.x - Theme.space.sm
        blink.y = spot.y - Theme.space.sm
        blink.width = target.width + Theme.space.sm * 2
        blink.height = target.height + Theme.space.sm * 2
        blinkAnimation.restart()
        scroller.revealItem(target, scroller.flick.height / 3)
        if (InputMode.keyboard) Nav.focusFirst(target)
    }

    component Tab: Loader {
        required property string kind
        property bool preloads: true
        readonly property bool current: root.currentKind === kind
        readonly property bool shown: current && !root.searching

        width: parent.width
        active: current || (preloads && root.indexing)
        asynchronous: !current
        visible: active
        enabled: shown
        opacity: shown ? 1 : 0
        onLoaded: if (root.indexing) Qt.callLater(search.reindex)
    }

    SmoothScroll {
        id: scroller
        Component.onCompleted: flick = Nav.scrollParent(root)
    }

    Rectangle {
        id: blink
        radius: Theme.radius.md
        color: Theme.alpha(Theme.accent, 0.2)
        opacity: 0

        SequentialAnimation {
            id: blinkAnimation
            loops: 2
            NumberAnimation { target: blink; property: "opacity"; to: 1; duration: Theme.dur.xl }
            NumberAnimation { target: blink; property: "opacity"; to: 0; duration: Theme.dur.xxl }
        }
    }

    SettingsSearch {
        id: search
        width: parent.width
        visible: root.searching
        tabs: root.tabs
        pages: tabStack
        query: root.searchText
        onResultActivated: (entry) => root.openResult(entry)
    }

    Item {
        id: tabStack
        width: parent.width

        Tab {
            kind: "components"
            preloads: false
            sourceComponent: TabGlobalComponents {
                componentsBridge: root.componentsBridge
                archiveManager: root.archiveManager
                activeInstalls: root.activeInstalls
                onManageRequested: (category, source, kind) => root.manageRequested(category, source, kind)
                onAddSourceRequested: (category) => root.addSourceRequested(category)
                onManageFoundRequested: (category) => root.manageFoundRequested(category)
            }
        }

        Tab {
            kind: "ofuda"
            preloads: false
            sourceComponent: TabGlobalOfuda {
                ofudaBridge: root.ofudaBridge
                savesBridge: root.savesBridge
                appSettings: root.appSettings
                onOpenRequested: (prefix) => root.prefixOpenRequested(prefix)
                onSavesRequested: (prefix) => root.prefixSavesRequested(prefix)
                onCreateRequested: root.prefixCreateRequested()
            }
        }

        Tab {
            kind: "defaults"
            sourceComponent: TabGlobalDefaults {
                defaults: root.defaults
                gameModel: root.gameModel
                appSettings: root.appSettings
                onApplyToExistingRequested: root.defaultsApplyToExistingRequested()
            }
        }

        Tab {
            kind: "presets"
            sourceComponent: TabGlobalPresets {
                onManageSetsRequested: (kind) => root.manageSetsRequested(kind)
            }
        }

        Tab {
            kind: "ui"
            sourceComponent: TabGlobalUi {
                appSettings: root.appSettings
                onCategoryAddRequested: root.categoryAddRequested()
                onCategoryEditRequested: (index, entry) => root.categoryEditRequested(index, entry)
                onCategoryDeleteRequested: (index, entry) => root.categoryDeleteRequested(index, entry)
                onManageLogRulesRequested: root.manageLogRulesRequested()
            }
        }

        Tab {
            kind: "app"
            sourceComponent: TabGlobalApp {
                appSettings: root.appSettings
            }
        }

        Tab {
            kind: "theme"
            sourceComponent: TabGlobalTheme {
                appSettings: root.appSettings
                onManageFontSizesRequested: root.manageFontSizesRequested()
                onManageRadiiRequested: root.manageRadiiRequested()
                onColorPickRequested: (initial, onPicked) => root.colorPickRequested(initial, onPicked)
            }
        }

        Tab {
            kind: "about"
            sourceComponent: TabGlobalAbout {
                gameModel: root.gameModel
                onTourRequested: root.tourRequested()
            }
        }
    }
}
