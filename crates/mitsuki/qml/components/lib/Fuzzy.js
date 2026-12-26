.pragma library

const WORD_START = 1
const INSIDE_WORD = 0.8
const ONE_TYPO = 0.5
const TWO_TYPOS = 0.4

function normalize(text) {
    return String(text || "")
        .normalize("NFKD")
        .replace(/[\u0300-\u036f]/g, "")
        .toLowerCase()
        .replace(/[\s_.\-\/]+/g, " ")
        .trim()
}

function _allowedTypos(token) {
    return token.length < 4 ? 0 : token.length < 8 ? 1 : 2
}

function _startsWord(text, i) {
    return i === 0 || text[i - 1] === " " || text.charCodeAt(i) > 0x2fff
}

function _prefixDistance(token, text) {
    let beforeLast = []
    let last = Array.from({ length: text.length + 1 }, (_, j) => j)
    for (let i = 1; i <= token.length; i++) {
        const row = [i]
        for (let j = 1; j <= text.length; j++) {
            const cost = token[i - 1] === text[j - 1] ? 0 : 1
            row[j] = Math.min(last[j] + 1, row[j - 1] + 1, last[j - 1] + cost)
            if (i > 1 && j > 1 && token[i - 1] === text[j - 2] && token[i - 2] === text[j - 1])
                row[j] = Math.min(row[j], beforeLast[j - 2] + 1)
        }
        beforeLast = last
        last = row
    }
    return Math.min(...last)
}

function _typos(token, text, allowed) {
    let best = Infinity
    for (let i = 0; i < text.length; i++) {
        if (text[i] !== token[0] || !_startsWord(text, i)) continue
        best = Math.min(best, _prefixDistance(token, text.slice(i, i + token.length + allowed)))
    }
    return best
}

function _exactScore(token, text) {
    if ((" " + text).includes(" " + token)) return WORD_START
    return text.includes(token) ? INSIDE_WORD : 0
}

function _typoScore(token, text) {
    const allowed = _allowedTypos(token)
    const typos = allowed > 0 ? _typos(token, text, allowed) : Infinity
    if (typos > allowed) return 0
    return typos === 1 ? ONE_TYPO : TWO_TYPOS
}

function _matcherFor(token, entries) {
    const exact = entries.some(entry => entry.fields.some(f => f.text.includes(token)))
    const scoreText = exact ? _exactScore : _typoScore
    return fields => Math.max(...fields.map(f => f.weight * scoreText(token, f.text)))
}

function _score(matchers, fields) {
    const scores = matchers.map(match => match(fields))
    return scores.includes(0) ? 0 : scores.reduce((sum, s) => sum + s, 0) / scores.length
}

function rank(query, entries) {
    const matchers = normalize(query).split(" ").map(token => _matcherFor(token, entries))
    return entries
        .map((entry, order) => ({ entry: entry, order: order, score: _score(matchers, entry.fields) }))
        .filter(hit => hit.score > 0)
        .sort((a, b) => b.score - a.score || a.order - b.order)
        .map(hit => hit.entry)
}
