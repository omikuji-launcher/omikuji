pragma Singleton
import QtQuick

QtObject {
    id: theme

    property SystemPalette active: SystemPalette { colorGroup: SystemPalette.Active }
    property SystemPalette inactive: SystemPalette { colorGroup: SystemPalette.Inactive }

    property bool followSystemColors: true
    readonly property bool systemColorsAvailable: Application.styleHints.colorScheme !== Qt.ColorScheme.Unknown
    property bool followSystemFont: true
    property string fontFamily: ""
    property string monoFamily: ""
    property string logsFamily: ""
    readonly property string mono: monoFamily !== "" ? monoFamily : "monospace"
    readonly property string logs: logsFamily !== "" ? logsFamily : "monospace"
    property var overrides: ({})

    function _resolve(token, system, fallback) {
        if (followSystemColors) return systemColorsAvailable ? system : fallback
        var v = overrides[token]
        return v ? v : fallback
    }

    function readable(c) {
        return Qt.hsla(Math.max(0, c.hslHue), c.hslSaturation,
            bg.hslLightness > 0.5 ? Math.min(c.hslLightness, 0.38) : Math.max(c.hslLightness, 0.72), 1)
    }

    readonly property color _accentResolved: _resolve("accent", active.highlight, "#bdc2ff")
    readonly property color _secondaryResolved: _resolve("secondary", accent, accent)

    property color accent: readable(_accentResolved)
    property color accentText: _resolve("accentText", active.highlightedText, "#1d2678")
    property color accentOn: accent.hslLightness > 0.5 ? "#000000" : "#ffffff"
    property color secondary: readable(_secondaryResolved)

    property color bg: _resolve("bg", active.base, "#111111")
    property color bgAlt: Qt.darker(bg, 1.1)
    property color surface: _resolve("surface", active.base, "#111111")
    property color surfaceBorder: Qt.rgba(text.r, text.g, text.b, 0.08)

    property color text: _resolve("text", active.windowText, "#c5c6c6")
    property real dimmedTextOpacity: 0.55
    property color textMuted: Qt.rgba(text.r, text.g, text.b, dimmedTextOpacity)
    property color textSubtle: Qt.rgba(text.r, text.g, text.b, dimmedTextOpacity * 0.35 / 0.55)
    property color textFaint: Qt.rgba(text.r, text.g, text.b, dimmedTextOpacity * 0.2 / 0.55)

    property color navBg: bg
    property color navSeparator: Qt.rgba(text.r, text.g, text.b, 0.06)

    readonly property color _cardBgDerived: Qt.lighter(surface, 1.08)
    property color cardBg: _resolve("cardBg", _cardBgDerived, _cardBgDerived)
    readonly property color consolePanel: Qt.darker(surface, 1.45)
    property color cardBorder: "transparent"
    property color cardBorderHover: Qt.rgba(text.r, text.g, text.b, 0.12)

    readonly property int keyDepth: 3
    function keyFace(tone) { return mix(surface, tone, 0.15) }
    function keyEdge(face) { return Qt.darker(face, 1.55) }

    readonly property color scrim: Qt.rgba(0, 0, 0, 0.55)
    readonly property color shadow: Qt.rgba(0, 0, 0, 0.45)

    property color barBg: Qt.rgba(bg.r, bg.g, bg.b, 0.92)
    property color barBorder: Qt.rgba(text.r, text.g, text.b, 0.08)

    property bool mutedIcons: false
    property bool filledIcons: false
    property bool reducedMotion: false
    property bool inlineLiterals: true
    property string progressStyle: "rope"
    property real uiScale: 1.0
    property color icon: Qt.rgba(text.r, text.g, text.b, mutedIcons ? 0.55 : 0.92)
    property color iconHover: Qt.rgba(text.r, text.g, text.b, mutedIcons ? 0.9 : 1.0)
    property bool mutedLogs: false
    property color logText: mutedLogs ? textMuted : text

    property color separator: Qt.rgba(text.r, text.g, text.b, 0.06)
    property color dot: Qt.rgba(text.r, text.g, text.b, 0.15)

    property color popup: Qt.hsla(bg.hslHue, bg.hslSaturation, bg.hslLightness, 1.0)

    property color tooltipBg: text
    property color tooltipText: bg

    property color error: _resolve("error", bg.hslLightness > 0.5 ? "#d32f2f" : "#ef5350", "#ef5350")
    property color success: _resolve("success", bg.hslLightness > 0.5 ? "#388e3c" : "#66bb6a", "#66bb6a")
    property color warning: _resolve("warning", bg.hslLightness > 0.5 ? "#f57c00" : "#ffa726", "#ffa726")

    function alpha(c, a) { return Qt.rgba(c.r, c.g, c.b, a) }
    function mix(a, b, t) {
        return Qt.rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
    }
    function coreTone(c) {
        return Qt.hsla(c.hslHue, Math.min(1, c.hslSaturation * 2.4), Math.min(1, c.hslLightness * 1.10), 1)
    }
    function resolveColor(v) {
        const t = theme[v]
        return (t !== undefined && String(t).startsWith("#")) ? String(t) : v
    }

    property color outline: alpha(text, 0.12)
    property color outlineStrong: alpha(text, 0.24)
    property color stateHover: alpha(text, 0.06)
    property color statePressed: alpha(text, 0.11)

    property color fieldBg: alpha(text, 0.06)
    property color fieldBgFocus: alpha(text, 0.09)
    readonly property color fieldLip: alpha(text, 0.03)

    property var fontSizes: ({})
    readonly property var fontDefaults: ({ micro: 12, caption: 12, label: 14, body: 14, subtitle: 16, title: 16, headline: 18, display: 22 })
    function _fontPx(role) {
        var v = fontSizes[role]
        return v > 0 ? v : fontDefaults[role]
    }

    readonly property var fontWeights: ({
        micro: Font.Medium, caption: Font.Normal, label: Font.Medium, body: Font.Normal,
        subtitle: Font.Medium, title: Font.DemiBold, headline: Font.DemiBold, display: Font.DemiBold
    })
    function _typeRole(role, factor) {
        return { size: Math.round(_fontPx(role) * factor), weight: fontWeights[role] }
    }

    property bool consoleActive: false
    readonly property real controlScale: consoleActive ? 1.2 : 1
    function scaled(px) { return Math.round(px * controlScale) }

    property var radiusOverrides: ({})
    readonly property var radiusDefaults: ({ xs: 6, sm: 8, md: 12, lg: 16, xl: 22, xxl: 28, pill: 999 })
    function _radPx(role) {
        var v = radiusOverrides[role]
        if (v !== undefined) return v
        return radiusDefaults[role]
    }

    readonly property QtObject radius: QtObject {
        readonly property int xs: theme._radPx("xs")
        readonly property int sm: theme._radPx("sm")
        readonly property int md: theme._radPx("md")
        readonly property int lg: theme._radPx("lg")
        readonly property int xl: theme._radPx("xl")
        readonly property int xxl: theme._radPx("xxl")
        readonly property int pill: theme._radPx("pill")
    }

    readonly property QtObject space: QtObject {
        readonly property int xs: 4
        readonly property int sm: 8
        readonly property int md: 12
        readonly property int lg: 16
        readonly property int xl: 24
        readonly property int xxl: 32
    }

    readonly property QtObject dur: QtObject {
        readonly property int xs: theme.motion(90)
        readonly property int sm: theme.motion(120)
        readonly property int md: theme.motion(140)
        readonly property int lg: theme.motion(180)
        readonly property int xl: theme.motion(220)
        readonly property int xxl: theme.motion(340)
    }

    function motion(ms) { return reducedMotion ? 0 : ms }

    readonly property QtObject ease: QtObject {
        readonly property int standard: Easing.OutCubic
        readonly property int emphasized: Easing.OutBack
        readonly property real overshoot: 1.15
    }

    readonly property QtObject spring: QtObject {
        readonly property real stiffness: 210
        readonly property real damping: 24
    }

    readonly property QtObject type: QtObject {
        readonly property var display: theme._typeRole("display", theme.controlScale)
        readonly property var headline: theme._typeRole("headline", theme.controlScale)
        readonly property var title: theme._typeRole("title", theme.controlScale)
        readonly property var subtitle: theme._typeRole("subtitle", theme.controlScale)
        readonly property var body: theme._typeRole("body", theme.controlScale)
        readonly property var label: theme._typeRole("label", theme.controlScale)
        readonly property var caption: theme._typeRole("caption", theme.controlScale)
        readonly property var micro: theme._typeRole("micro", theme.controlScale)
    }

    readonly property real consoleTypeFactor: 1.4

    function layerTextureSize(width, height, devicePixelRatio) {
        const scale = uiScale * devicePixelRatio
        return Qt.size(Math.ceil(width * scale), Math.ceil(height * scale))
    }

    readonly property QtObject consoleType: QtObject {
        readonly property var hero: ({ size: Math.round(theme._fontPx("display") * 1.5 * theme.consoleTypeFactor), weight: Font.Bold })
        readonly property var display: theme._typeRole("display", theme.consoleTypeFactor)
        readonly property var headline: theme._typeRole("headline", theme.consoleTypeFactor)
        readonly property var title: theme._typeRole("title", theme.consoleTypeFactor)
        readonly property var subtitle: theme._typeRole("subtitle", theme.consoleTypeFactor)
        readonly property var body: theme._typeRole("body", theme.consoleTypeFactor)
        readonly property var label: theme._typeRole("label", theme.consoleTypeFactor)
        readonly property var caption: theme._typeRole("caption", theme.consoleTypeFactor)
        readonly property var micro: theme._typeRole("micro", theme.consoleTypeFactor)
    }

    property QtObject _settings: null

    readonly property string _sharedColors: Object.entries({ bg, text, accent, accent_text: accentOn, error })
        .map(([name, color]) => `${name}=${alpha(color, 1)}`).join(",")
    on_SharedColorsChanged: _shareColors()
    function _shareColors() { if (_settings) _settings.shareColors(_sharedColors) }

    function bindSettings(s) {
        mutedIcons = Qt.binding(() => s.mutedIcons)
        mutedLogs = Qt.binding(() => s.mutedLogs)
        dimmedTextOpacity = Qt.binding(() => s.dimmedTextOpacity)
        filledIcons = Qt.binding(() => s.filledIcons)
        reducedMotion = Qt.binding(() => s.reducedMotion)
        inlineLiterals = Qt.binding(() => s.inlineLiterals)
        progressStyle = Qt.binding(() => s.progressStyle)
        followSystemColors = Qt.binding(() => s.followSystemColors)
        followSystemFont = Qt.binding(() => s.followSystemFont)
        fontFamily = Qt.binding(() => s.fontFamily)
        monoFamily = Qt.binding(() => s.fontFamilyMono)
        logsFamily = Qt.binding(() => s.fontFamilyLogs)
        _settings = s
        _loadOverrides()
        _loadFontSizes()
        _loadRadiusOverrides()
        _shareColors()
    }

    function _loadOverrides() { overrides = JSON.parse(_settings.overridesJson()) }
    function _loadFontSizes() { fontSizes = JSON.parse(_settings.fontSizesJson()) }
    function _loadRadiusOverrides() { radiusOverrides = JSON.parse(_settings.radiusOverridesJson()) }

    readonly property Connections _settingsWatch: Connections {
        target: theme._settings
        function onThemeChanged() { theme._loadOverrides() }
        function onFontSizesChanged() { theme._loadFontSizes() }
        function onRadiusOverridesChanged() { theme._loadRadiusOverrides() }
    }
}
