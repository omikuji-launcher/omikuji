import QtQuick
import mitsuki 1.0

Item {
    id: quick

    required property var appSettings
    property string controllerKind: "xbox"
    property bool canQuit: false

    readonly property bool shown: sheet.shown
    readonly property var zoomPercents: [70, 80, 90, 100, 110, 125, 150, 175, 200]

    signal quitRequested()

    function open() {
        sheet.open(quick._items)
    }

    function _percent(value) {
        return qsTr("%1%").arg(value)
    }

    function _choice(label, options, current, action) {
        const picked = options.find(o => o.value === current)
        return {
            text: label,
            detail: picked ? picked.label : "",
            submenu: options.map(o => ({ text: o.label, action: action, value: o.value, checked: o.value === current, keepOpen: true }))
        }
    }

    function _items() {
        const s = quick.appSettings
        const zooms = quick.zoomPercents.map(p => ({ label: quick._percent(p), value: p }))
        return [
            quick._choice(qsTr("Sort by"), CardSorts.options(), s.cardSort, "sort"),
            { text: qsTr("Show hidden games"), action: "show_hidden", toggle: true, checked: s.showHidden, keepOpen: true },
            { text: qsTr("Shader backgrounds"), action: "shader_backgrounds", toggle: true, checked: s.consoleShaderBackgrounds, keepOpen: true },
            Object.assign(quick._choice(qsTr("Background"), ConsoleBackgrounds.options(), s.consoleBackground || "wave", "background"),
                { disabled: !s.consoleShaderBackgrounds }),
            quick._choice(qsTr("Zoom"), zooms, Math.round(s.consoleZoom * 100), "zoom"),
            ...(quick.canQuit ? [{ separator: true }, { text: qsTr("Quit"), action: "quit", danger: true }] : [])
        ]
    }

    ConsoleActionSheet {
        id: sheet
        anchors.fill: parent
        controllerKind: quick.controllerKind
        onItemClicked: (action, value) => {
            const s = quick.appSettings
            switch (action) {
            case "sort": s.applyCardSort(value); break
            case "show_hidden": s.applyShowHidden(!s.showHidden); break
            case "shader_backgrounds": s.applyConsoleShaderBackgrounds(!s.consoleShaderBackgrounds); break
            case "background": s.applyConsoleBackground(value); break
            case "zoom": s.applyConsoleZoom(value / 100); break
            case "quit": quick.quitRequested(); break
            }
        }
    }
}
