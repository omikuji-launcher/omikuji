.pragma library

function selectable(item) {
    return !!item && !item.separator && !item.disabled
}

function step(items, from, direction) {
    let i = from !== -1 ? from : (direction > 0 ? -1 : items.length)
    for (let c = 0; c < items.length; c++) {
        i = ((i + direction) % items.length + items.length) % items.length
        if (selectable(items[i])) return i
    }
    return from
}

function label(item, shifted) {
    return shifted && item.shiftText ? item.shiftText : item.text
}

function action(item, shifted) {
    if (shifted && item.shiftAction) return item.shiftAction
    return item.action || item.text.toLowerCase().replace(/ /g, "_")
}

function hasShift(items) {
    return items.some(item => !!item.shiftAction)
}

function checkIcon(item) {
    if (item.checked === undefined) return ""
    if (item.toggle) return item.checked ? "check_box_fill" : "check_box_outline_blank"
    return item.checked ? "check" : ""
}

function textColor(item, theme) {
    if (item.disabled) return theme.textSubtle
    if (item.danger) return theme.error
    if (item.accent) return theme.accent
    if (item.secondary) return theme.secondary
    return theme.text
}

function highlightColor(item, theme) {
    if (item.danger) return theme.alpha(theme.error, 0.18)
    if (item.accent) return theme.alpha(theme.accent, 0.18)
    if (item.secondary) return theme.alpha(theme.secondary, 0.18)
    return theme.alpha(theme.text, 0.14)
}
