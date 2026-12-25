import QtQuick
import omikuji 1.0
import "../../lib/Nav.js" as Nav

Item {
    id: root

    property var appSettings: null

    readonly property int rowLabelWidth: 200
    readonly property bool consoleLocked: appSettings ? appSettings.consoleLocked() : false
    readonly property string shell: consoleLocked ? "console" : appSettings ? appSettings.shell : "desktop"
    readonly property bool desktopShell: shell === "desktop"
    readonly property bool showcaseShell: shell === "showcase"
    readonly property bool consoleShell: shell === "console"

    implicitHeight: content.height

    signal categoryAddRequested()
    signal categoryEditRequested(int index, var entry)
    signal categoryDeleteRequested(int index, var entry)
    signal manageLogRulesRequested()

    // swallow our own eho so the ListModel doesnt tear down mid-toggle / mid-drag
    property bool _selfApplying: false

    property var _languageOptions: [{ label: qsTr("System default"), value: "system" }, { label: "English", value: "en" }]
    readonly property var _consoleBackgrounds: ConsoleBackgrounds.options()

    function _buildLanguageOptions() {
        let opts = [
            { label: qsTr("System default"), value: "system" },
            { label: "English", value: "en" }
        ]
        if (!appSettings) return opts
        let extra = []
        try { extra = JSON.parse(appSettings.availableLanguagesJson()) } catch (e) { extra = [] }
        for (let i = 0; i < extra.length; i++)
            opts.push({ label: extra[i].name, value: extra[i].code })
        return opts
    }

    function _refreshLanguageOptions() { _languageOptions = _buildLanguageOptions() }

    ListModel { id: categoriesModel }
    property var _categoryEntries: []

    SmoothScroll {
        id: pageScroller
        Component.onCompleted: flick = Nav.scrollParent(root)
    }

    function _loadCategories() {
        if (!appSettings) return
        let arr = []
        try { arr = JSON.parse(appSettings.categoriesJson()) } catch (e) { arr = [] }
        root._categoryEntries = arr
        categoriesModel.clear()
        for (let i = 0; i < arr.length; i++) {
            let c = arr[i]
            categoriesModel.append({
                enabled: c.enabled !== false,
                name: c.name || "",
                icon: c.icon || "",
                kind: c.kind || "tag",
                value: c.value || "",
                auto_name: c.auto_name === true,
                sourceIndex: i
            })
        }
    }

    function _categoryEntry(index) {
        const row = categoriesModel.get(index)
        return Object.assign({}, root._categoryEntries[row.sourceIndex], { enabled: row.enabled })
    }

    function _persistFromModel() {
        if (!appSettings) return
        let arr = []
        for (let i = 0; i < categoriesModel.count; i++) arr.push(root._categoryEntry(i))
        root._selfApplying = true
        appSettings.applyCategoriesJson(JSON.stringify(arr))
        root._selfApplying = false
    }

    function _setCategoryEnabled(index, value) {
        categoriesModel.setProperty(index, "enabled", value)
        _persistFromModel()
    }

    onAppSettingsChanged: { _loadCategories(); _refreshLanguageOptions() }
    Component.onCompleted: { _loadCategories(); _refreshLanguageOptions() }

    Connections {
        target: appSettings
        function onCategoriesChanged() {
            if (root._selfApplying) return
            root._loadCategories()
        }
    }

    Column {
        id: content
        width: parent.width
        spacing: Theme.space.xxl

        SettingsSection {
            label: qsTr("Language")
            width: parent.width

            SettingsRow {
                settingId: "language"
                label: qsTr("Language")
                description: qsTr("Restart to apply")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3Dropdown {
                    width: Theme.scaled(220)
                    options: root._languageOptions
                    currentIndex: {
                        let cur = appSettings ? appSettings.language : "system"
                        let opts = root._languageOptions
                        for (let i = 0; i < opts.length; i++)
                            if (opts[i].value === cur) return i
                        return 0
                    }
                    onSelected: (value) => appSettings.applyLanguage(value)
                }
            }
        }

        SettingsSection {
            label: qsTr("Display")
            width: parent.width

            SettingsRow {
                visible: !root.consoleLocked
                settingId: "interface"
                keywords: Shells.options().map(o => o.label).join(" ")
                label: qsTr("Interface")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3Dropdown {
                    width: Theme.scaled(200)
                    options: Shells.options()
                    currentIndex: Shells.indexOf(root.shell)
                    onSelected: (value) => appSettings.applyShell(value)
                }
            }

            SettingsRow {
                visible: root.showcaseShell
                settingId: "showcase_layout"
                label: qsTr("Layout")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3Dropdown {
                    width: Theme.scaled(200)
                    options: ShowcaseLayouts.options()
                    currentIndex: Math.max(0, options.findIndex(o => o.value === (appSettings ? appSettings.showcaseLayout : "floating")))
                    onSelected: (value) => appSettings.applyShowcaseLayout(value)
                }
            }

            SettingsRow {
                visible: root.showcaseShell
                settingId: "news_size"
                label: qsTr("News size")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3SpinBox {
                    from: 70
                    to: 200
                    stepSize: 5
                    value: appSettings ? Math.round(appSettings.showcaseNewsZoom * 100) : 100
                    onMoved: (val) => appSettings.applyShowcaseNewsZoom(val / 100)
                }
            }

            SettingsRow {
                visible: root.showcaseShell
                settingId: "frosted_panels"
                label: qsTr("Frosted panels")
                description: qsTr("Blur the background behind panels")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.showcaseFrostedPanels : true
                    onToggled: (val) => appSettings.applyShowcaseFrostedPanels(val)
                }
            }

            SettingsRow {
                visible: root.showcaseShell
                settingId: "window_buttons"
                label: qsTr("Window buttons")
                description: qsTr("Minimize and close")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.showcaseWindowButtons : true
                    onToggled: (val) => appSettings.applyShowcaseWindowButtons(val)
                }
            }

            SettingsRow {
                visible: root.consoleShell
                settingId: "console_zoom"
                label: qsTr("Console zoom")
                description: "Ctrl +, Ctrl -"
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3SpinBox {
                    from: 70
                    to: 200
                    stepSize: 5
                    value: appSettings ? Math.round(appSettings.consoleZoom * 100) : 100
                    onMoved: (val) => appSettings.applyConsoleZoom(val / 100)
                }
            }

            SettingsRow {
                visible: root.consoleShell
                settingId: "shader_backgrounds"
                label: qsTr("Shader backgrounds")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.consoleShaderBackgrounds : true
                    onToggled: (val) => appSettings.applyConsoleShaderBackgrounds(val)
                }
            }

            SettingsRow {
                visible: root.consoleShell
                settingId: "console_background"
                label: qsTr("Background")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3Dropdown {
                    width: Theme.scaled(200)
                    enabled: appSettings ? appSettings.consoleShaderBackgrounds : true
                    options: root._consoleBackgrounds
                    currentIndex: Math.max(0, root._consoleBackgrounds.findIndex(o => o.value === (appSettings ? appSettings.consoleBackground : "")))
                    onSelected: (value) => appSettings.applyConsoleBackground(value)
                }
            }

            SettingsRow {
                visible: !root.consoleShell
                settingId: "ui_zoom"
                keywords: qsTr("scale")
                label: qsTr("UI zoom")
                description: "Ctrl +, Ctrl -"
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3SpinBox {
                    from: 70
                    to: 200
                    stepSize: 5
                    value: appSettings ? Math.round((root.showcaseShell ? appSettings.showcaseZoom : appSettings.uiScale) * 100) : 100
                    onMoved: (val) => root.showcaseShell ? appSettings.applyShowcaseZoom(val / 100) : appSettings.applyUiScale(val / 100)
                }
            }

            SettingsRow {
                visible: !root.consoleShell
                settingId: "card_size"
                label: qsTr("Card size")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3SpinBox {
                    from: 25
                    to: 400
                    stepSize: 5
                    value: appSettings ? Math.round(appSettings.cardZoom * 100) : 100
                    onMoved: (val) => appSettings.applyCardZoom(val / 100)
                }
            }

            SettingsRow {
                visible: !root.consoleShell
                settingId: "card_spacing"
                label: qsTr("Card spacing")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3SpinBox {
                    from: 0
                    to: 200
                    stepSize: 2
                    value: appSettings ? appSettings.cardSpacing : 16
                    onMoved: (val) => appSettings.applyCardSpacing(val)
                }
            }

            SettingsRow {
                visible: root.desktopShell
                settingId: "card_shadow"
                label: qsTr("Card shadow")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.cardElevation : true
                    onToggled: (val) => appSettings.applyCardElevation(val)
                }
            }

            SettingsRow {
                visible: !root.consoleShell
                settingId: "card_flow"
                keywords: qsTr("center align")
                label: qsTr("Card flow")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3Dropdown {
                    width: Theme.scaled(200)
                    options: [
                        { label: qsTr("Left"),   value: "left" },
                        { label: qsTr("Center"), value: "center" },
                        { label: qsTr("Right"),  value: "right" }
                    ]
                    currentIndex: {
                        let v = appSettings ? appSettings.cardFlow : ""
                        if (v === "center") return 1
                        if (v === "right") return 2
                        return 0
                    }
                    onSelected: (value) => appSettings.applyCardFlow(value)
                }
            }

            SettingsRow {
                settingId: "library_sort"
                keywords: qsTr("order")
                label: qsTr("Library sort")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3Dropdown {
                    width: Theme.scaled(200)
                    options: [
                        { label: qsTr("Date added"), value: "default" },
                        { label: qsTr("Name A-Z"),   value: "a-z" },
                        { label: qsTr("Name Z-A"),   value: "z-a" },
                        { label: qsTr("Custom"),     value: "custom" }
                    ]
                    currentIndex: Math.max(0, options.findIndex(o => o.value === (appSettings ? appSettings.cardSort : "default")))
                    onSelected: (value) => appSettings.applyCardSort(value)
                }
            }

            SettingsRow {
                visible: root.desktopShell
                settingId: "card_style"
                label: qsTr("Card style")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3Dropdown {
                    width: Theme.scaled(200)
                    options: CardStyles.options()
                    currentIndex: Math.max(0, options.findIndex(o => o.value === (appSettings ? appSettings.cardStyle : "normal")))
                    onSelected: (value) => appSettings.applyCardStyle(value)
                }
            }

            SettingsRow {
                visible: root.desktopShell
                settingId: "action_bar_style"
                label: qsTr("Action bar style")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3Dropdown {
                    width: Theme.scaled(200)
                    options: FloatingBarStyles.options()
                    currentIndex: Math.max(0, options.findIndex(o => o.value === (appSettings ? appSettings.floatingBarStyle : "floating")))
                    onSelected: (value) => appSettings.applyFloatingBarStyle(value)
                }
            }

            SettingsRow {
                visible: root.desktopShell
                settingId: "action_bar_height"
                label: qsTr("Action bar height")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3SpinBox {
                    from: 44
                    to: 120
                    stepSize: 2
                    value: appSettings ? appSettings.floatingBarHeight : 56
                    onMoved: (val) => appSettings.applyFloatingBarHeight(val)
                }
            }

            SettingsRow {
                visible: root.desktopShell
                settingId: "opaque_action_bar"
                keywords: qsTr("transparency")
                label: qsTr("Opaque action bar")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.floatingBarOpaque : false
                    onToggled: (val) => appSettings.applyFloatingBarOpaque(val)
                }
            }

            SettingsRow {
                visible: root.desktopShell
                settingId: "card_play_button"
                label: qsTr("Play button on cards")
                description: qsTr("Show a play button on a library card while hovering it")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.cardPlayButton : false
                    onToggled: (val) => appSettings.applyCardPlayButton(val)
                }
            }

            SettingsRow {
                settingId: "show_hidden_games"
                label: qsTr("Show hidden games")
                description: qsTr("Keep games marked as hidden visible in the library")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.showHidden : false
                    onToggled: (val) => appSettings.applyShowHidden(val)
                }
            }

            SettingsRow {
                visible: root.desktopShell
                settingId: "dim_hidden_games"
                label: qsTr("Dim hidden games")
                description: qsTr("Fade hidden games so they stand out while shown")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.dimHidden : false
                    onToggled: (val) => appSettings.applyDimHidden(val)
                }
            }

            SettingsRow {
                settingId: "muted_icons"
                label: qsTr("Muted icons")
                description: qsTr("Dim icons to ~55% instead of full contrast")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.mutedIcons : false
                    onToggled: (val) => appSettings.applyMutedIcons(val)
                }
            }

            SettingsRow {
                settingId: "filled_icons"
                label: qsTr("Filled icons")
                description: qsTr("Use the filled Material Symbols variants")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.filledIcons : false
                    onToggled: (val) => appSettings.applyFilledIcons(val)
                }
            }

            SettingsRow {
                settingId: "reduced_motion"
                keywords: qsTr("animations")
                label: qsTr("Reduced motion")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.reducedMotion : false
                    onToggled: (val) => appSettings.applyReducedMotion(val)
                }
            }

            SettingsRow {
                settingId: "progress_style"
                label: qsTr("Progress style")
                labelWidth: root.rowLabelWidth
                width: parent.width
                contentRightMargin: 74

                M3Dropdown {
                    width: Theme.scaled(200)
                    options: ProgressStyles.options()
                    currentIndex: Math.max(0, options.findIndex(o => o.value === (appSettings ? appSettings.progressStyle : "rope")))
                    onSelected: (value) => appSettings.applyProgressStyle(value)
                }
            }

            SettingsRow {
                settingId: "muted_logs"
                label: qsTr("Muted text for output logs")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.mutedLogs : false
                    onToggled: (val) => appSettings.applyMutedLogs(val)
                }
            }

            SettingsRow {
                settingId: "highlight_logs"
                label: qsTr("Highlight logs")
                description: qsTr("Color error, fixme and warning lines in log output")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.highlightLogs : true
                    onToggled: (val) => appSettings.applyHighlightLogs(val)
                }
            }

            M3Button {
                small: true
                variant: "tonal"
                text: qsTr("Manage colors")
                visible: appSettings ? appSettings.highlightLogs : false
                onClicked: root.manageLogRulesRequested()
            }
        }

        SettingsSection {
            visible: root.desktopShell
            label: qsTr("Interaction")
            width: parent.width

            SettingsRow {
                settingId: "double_click_to_launch"
                label: qsTr("Double-click card to launch")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.doubleClickLaunches : false
                    onToggled: (val) => appSettings.applyDoubleClickLaunches(val)
                }
            }
        }

        SettingsSection {
            settingId: "library_categories"
            label: qsTr("Library categories")
            width: parent.width

            ListView {
                id: categoriesList
                keyNavigationEnabled: false
                currentIndex: -1
                width: parent.width
                height: contentHeight
                model: categoriesModel
                interactive: false
                spacing: 0

                moveDisplaced: Transition {
                    NumberAnimation { properties: "y"; duration: Theme.dur.lg; easing.type: Theme.ease.standard }
                }

                delegate: Item {
                    id: wrapper
                    required property int index
                    required property var model
                    required property string name
                    required property string icon
                    required property string kind
                    required property string value

                    width: ListView.view.width
                    height: 52

                    Behavior on y {
                        NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard }
                    }

                    Item {
                        id: rowBody
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        height: 52

                        scale: dragArea.raised ? 1.02 : 1.0
                        opacity: dragArea.raised ? 0.92 : 1.0
                        z: dragArea.raised ? 2 : 0
                        Behavior on scale { NumberAnimation { duration: Theme.dur.sm } }
                        Behavior on opacity { NumberAnimation { duration: Theme.dur.sm } }

                        states: State {
                            when: dragArea.held
                            ParentChange { target: rowBody; parent: categoriesList }
                            AnchorChanges {
                                target: rowBody
                                anchors.left: undefined
                                anchors.right: undefined
                                anchors.verticalCenter: undefined
                            }
                        }

                        Row {
                            anchors.left: parent.left
                            anchors.leftMargin: 12
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 14

                            SvgIcon {
                                id: gripIcon
                                anchors.verticalCenter: parent.verticalCenter
                                name: "drag_indicator"
                                size: 20
                                color: dragArea.raised || dragArea.containsMouse ? Theme.iconHover : Theme.icon
                            }

                            SvgIcon {
                                name: wrapper.icon
                                size: 20
                                color: Theme.icon
                                anchors.verticalCenter: parent.verticalCenter
                            }

                            Column {
                                spacing: 2
                                anchors.verticalCenter: parent.verticalCenter

                                Text {
                                    text: CategoryLabels.label(wrapper)
                                    color: Theme.text
                                    font.pixelSize: Theme.type.subtitle.size
                                }
                                Text {
                                    text: CategoryLabels.subtitle(wrapper)
                                    color: Theme.textSubtle
                                    font.pixelSize: Theme.type.caption.size
                                }
                            }
                        }

                        Row {
                            anchors.right: parent.right
                            anchors.rightMargin: 98
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8

                            IconButton {
                                icon: "tune"
                                size: 32
                                onClicked: root.categoryEditRequested(wrapper.index, root._categoryEntry(wrapper.index))
                            }
                            IconButton {
                                icon: "close"
                                size: 32
                                danger: true
                                onClicked: root.categoryDeleteRequested(wrapper.index, root._categoryEntry(wrapper.index))
                            }
                            Item {
                                width: 44
                                height: 32
                                M3Switch {
                                    anchors.centerIn: parent
                                    checked: wrapper.model.enabled
                                    onToggled: (v) => root._setCategoryEnabled(wrapper.index, v)
                                }
                            }
                        }
                    }

                    MouseArea {
                        id: dragArea
                        property bool held: false
                        readonly property bool raised: held || keyReorder.lifted

                        readonly property bool navigable: true
                        readonly property real navRingRadius: Theme.radius.sm
                        function navRectItem() { return gripIcon }
                        function navActivate() { keyReorder.lift() }

                        KeyReorder {
                            id: keyReorder
                            index: wrapper.index
                            count: categoriesModel.count
                            onMoveRequested: (from, to) => {
                                pageScroller.revealItem(categoriesList.itemAtIndex(to), 8)
                                categoriesModel.move(from, to, 1)
                            }
                            onCommitted: root._persistFromModel()
                        }

                        Keys.onShortcutOverride: (event) => keyReorder.handleShortcutOverride(event)
                        Keys.onPressed: (event) => keyReorder.handleKey(event)
                        onActiveFocusChanged: if (!activeFocus) keyReorder.drop(false)

                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        width: 44

                        hoverEnabled: true
                        cursorShape: held ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                        pressAndHoldInterval: 150

                        drag.target: held ? rowBody : undefined
                        drag.axis: Drag.YAxis

                        onPressAndHold: held = true
                        onPositionChanged: {
                            if (!held) return
                            const slot = Math.max(0, Math.min(categoriesModel.count - 1, Math.floor((rowBody.y + rowBody.height / 2) / wrapper.height)))
                            if (slot !== wrapper.index) categoriesModel.move(wrapper.index, slot, 1)
                        }
                        onReleased: {
                            if (held) root._persistFromModel()
                            held = false
                        }
                    }
                }
            }

            M3Button {
                text: qsTr("Add category")
                variant: "tonal"
                icon: "add"
                onClicked: root.categoryAddRequested()
            }
        }

        SettingsSection {
            label: qsTr("Store tabs")
            width: parent.width

            SettingsRow {
                settingId: "steam_tab"
                label: "Steam"
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.showSteam : true
                    onToggled: (val) => appSettings.applyShowSteam(val)
                }
            }

            SettingsRow {
                settingId: "epic_tab"
                label: "Epic Games"
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.showEpic : true
                    onToggled: (val) => appSettings.applyShowEpic(val)
                }
            }

            SettingsRow {
                settingId: "gog_tab"
                label: "GOG"
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.showGog : true
                    onToggled: (val) => appSettings.applyShowGog(val)
                }
            }

            SettingsRow {
                settingId: "amazon_tab"
                label: qsTr("Amazon")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.showNile : true
                    onToggled: (val) => appSettings.applyShowNile(val)
                }
            }

            SettingsRow {
                settingId: "gachas_tab"
                label: qsTr("Gachas")
                labelWidth: root.rowLabelWidth
                width: parent.width
                M3Switch {
                    checked: appSettings ? appSettings.showGachas : true
                    onToggled: (val) => appSettings.applyShowGachas(val)
                }
            }
        }
    }
}
