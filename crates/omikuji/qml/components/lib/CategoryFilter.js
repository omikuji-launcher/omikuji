.pragma library
.import "RunnerGrouping.js" as RG

var RECENT_LIMIT = 10

function nameMatches(name, search) {
    var q = (search || "").trim().toLowerCase()
    return q === "" || (name || "").toLowerCase().indexOf(q) !== -1
}

function hiddenSplit(kind, hidden, showHidden) {
    if (showHidden) return false
    return kind === "hidden" ? !hidden : hidden
}

function cardVerdict(kind, hidden, favourite) {
    switch (kind) {
    case "all":       return true
    case "favourite": return favourite === true
    case "hidden":    return hidden === true
    }
    return null
}

function gameVerdict(kind, value, game, recentIds) {
    switch (kind) {
    case "recent": return recentIds[game.gameId] === true
    case "runner": return RG.runnerBucket(game.runnerType) === value
    case "tag":    return hasTag(tagsOf(game), value)
    default:       return true
    }
}

function accepts(category, game, showHidden, recentIds) {
    if (hiddenSplit(category.kind, game.hidden === true, showHidden)) return false
    var verdict = cardVerdict(category.kind, game.hidden === true, game.favourite === true)
    return verdict !== null ? verdict : gameVerdict(category.kind, category.value || "", game, recentIds)
}

function categoryKey(category) {
    return category.kind + ":" + (category.value || "")
}

function indexOfKey(categories, key) {
    return Math.max(0, categories.findIndex(c => categoryKey(c) === key))
}

function startKey(settings) {
    return settings.rememberCategory ? settings.lastCategory : ""
}

function tagsOf(game) {
    try { return JSON.parse(game.categories || "[]") } catch (e) { return [] }
}

function hasTag(tags, tag) {
    const wanted = tag.toLowerCase()
    return tags.some(t => t.toLowerCase() === wanted)
}

function computeRecent(model) {
    var dated = []
    if (!model) return ({})
    for (var i = 0; i < model.count; i++) {
        var g = model.get_game(i)
        if (!g) continue
        var ts = Date.parse(g.lastPlayed || "") || 0
        if (ts > 0) dated.push({ id: g.gameId, ts: ts })
    }
    dated.sort(function (a, b) { return b.ts - a.ts })
    var out = {}
    for (var j = 0; j < Math.min(RECENT_LIMIT, dated.length); j++) out[dated[j].id] = true
    return out
}
