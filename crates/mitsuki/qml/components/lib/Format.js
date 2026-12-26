.pragma library

const KB = 1000
const MB = KB * 1000
const GB = MB * 1000

function formatBytes(b) {
    if (b >= GB) return (b / GB).toFixed(2) + " GB"
    if (b >= MB) return (b / MB).toFixed(1) + " MB"
    if (b >= KB) return (b / KB).toFixed(1) + " KB"
    return Math.round(b) + " B"
}

function formatSpeed(b) {
    return formatBytes(b) + "/s"
}

function formatBytesShort(bytes) {
    if (bytes <= 0) return ""
    if (bytes >= GB) return (bytes / GB).toFixed(1) + " GB"
    return (bytes / MB).toFixed(0) + " MB"
}

function formatEta(secs) {
    if (!isFinite(secs) || secs <= 0) return "?"
    if (secs >= 3600) return Math.floor(secs / 3600) + "h " + Math.floor((secs % 3600) / 60) + "m"
    if (secs >= 60) return Math.floor(secs / 60) + "m " + Math.floor(secs % 60) + "s"
    return Math.floor(secs) + "s"
}

function formatPlaytime(hours) {
    const minutes = Math.round(hours * 60)
    return minutes >= 60 ? Math.floor(minutes / 60) + "h " + (minutes % 60) + "m" : minutes + "m"
}

function escapeHtml(raw) {
    return String(raw)
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
}

function backticksToRichText(raw, color, family) {
    if (!raw) return ""
    let hex = Qt.colorEqual(color, "transparent")
        ? "#888"
        : "#" + Math.round(color.r * 255).toString(16).padStart(2, "0")
              + Math.round(color.g * 255).toString(16).padStart(2, "0")
              + Math.round(color.b * 255).toString(16).padStart(2, "0")
    return escapeHtml(raw).replace(/`([^`]+)`/g, function(_m, p1) {
        return '<span style="color:' + hex + '; font-family:' + family + '">' + p1 + '</span>'
    })
}

function activityLabel(activity) {
    if (!activity) return ""
    const pct = Math.round(activity.progress || 0)
    const kindWord = activity.kind === "update" ? qsTr("Updating") : qsTr("Installing")
    switch (activity.status) {
    case "Paused": return qsTr("Paused")
    case "Queued": return qsTr("%1 · Queued").arg(kindWord)
    case "Verifying": return qsTr("Verifying · %1%").arg(pct)
    case "Extracting": return qsTr("Extracting")
    case "Patching": return qsTr("Patching")
    default: return qsTr("%1 · %2%").arg(kindWord).arg(pct)
    }
}
