.pragma library
.import "RunnerGrouping.js" as RG

var RECENT_LIMIT = 10

function nameMatches(name, search) {
    var q = (search || "").trim().toLowerCase()
    return q === "" || (name || "").toLowerCase().indexOf(q) !== -1
}

function cardMatches(model, index, name, search) {
    return nameMatches(name, search) || (!!model && model.versionNamed(index, search))
}

function hiddenSplit(kind, hidden, showHidden) {
    if (showHidden) return false
    return kind === "hidden" ? !hidden : hidden
}

function kindVerdict(kind, hidden, favourite) {
    switch (kind) {
    case "all":       return true
    case "favourite": return favourite === true
    case "hidden":    return hidden === true
    }
    return null
}

function cardVerdict(category, hidden, favourite) {
    const verdict = kindVerdict(category.kind, hidden, favourite)
    return verdict && excludedTags(category).length > 0 ? null : verdict
}

function gameVerdict(category, game, recentIds) {
    if (isExcluded(category, game)) return false
    switch (category.kind) {
    case "recent": return recentIds[game.gameId] === true
    case "runner": return RG.runnerBucket(game.runnerType) === category.value
    case "tag":    return hasTag(tagsOf(game), category.value || "")
    default:       return true
    }
}

function accepts(category, game, showHidden, recentIds) {
    if (hiddenSplit(category.kind, game.hidden === true, showHidden)) return false
    var verdict = cardVerdict(category, game.hidden === true, game.favourite === true)
    return verdict !== null ? verdict : gameVerdict(category, game, recentIds)
}

function acceptsVersion(category, model, index, version, showHidden) {
    return accepts(category, version, showHidden, computeRecent(category, model, index, version))
}

function excludedTags(category) {
    return category.exclude || []
}

function isExcluded(category, game) {
    const excluded = excludedTags(category)
    return excluded.length > 0 && tagsOf(game).some(tag => hasTag(excluded, tag))
}

function parseTags(text) {
    return text.split(",").map(tag => tag.trim()).filter(tag => tag !== "")
}

function categoryKey(category) {
    return [category.kind, category.value || ""].concat(excludedTags(category)).join(":")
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

function computeRecent(category, model, swappedIndex, swappedGame) {
    var dated = []
    if (!model || category.kind !== "recent") return ({})
    for (var i = 0; i < model.count; i++) {
        var g = i === swappedIndex ? swappedGame : model.get_game(i)
        if (!g || isExcluded(category, g)) continue
        var ts = Date.parse(g.lastPlayed || "") || 0
        if (ts > 0) dated.push({ id: g.gameId, ts: ts })
    }
    dated.sort(function (a, b) { return b.ts - a.ts })
    var out = {}
    for (var j = 0; j < Math.min(RECENT_LIMIT, dated.length); j++) out[dated[j].id] = true
    return out
}
