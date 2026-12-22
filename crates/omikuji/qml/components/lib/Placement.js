.pragma library

function overlaps(a, b) {
    return a.x < b.x + b.width && b.x < a.x + a.width
        && a.y < b.y + b.height && b.y < a.y + a.height
}

function isFree(rect, bounds, obstacles) {
    return rect.x >= bounds.x && rect.x + rect.width <= bounds.x + bounds.width
        && rect.y >= bounds.y && rect.y + rect.height <= bounds.y + bounds.height
        && !obstacles.some(o => overlaps(rect, o))
}

function clampInto(rect, bounds) {
    const x = Math.min(rect.x, bounds.x + bounds.width - rect.width)
    const y = Math.min(rect.y, bounds.y + bounds.height - rect.height)
    return Qt.rect(Math.max(bounds.x, x), Math.max(bounds.y, y), rect.width, rect.height)
}

function nearestFree(rect, bounds, obstacles, gap) {
    const start = clampInto(rect, bounds)
    const xs = [start.x]
    const ys = [start.y]
    for (const o of obstacles) {
        xs.push(o.x - gap - rect.width, o.x + o.width + gap)
        ys.push(o.y - gap - rect.height, o.y + o.height + gap)
    }
    let best = null
    let bestDistance = Infinity
    for (const x of xs) {
        for (const y of ys) {
            const spot = Qt.rect(x, y, rect.width, rect.height)
            const distance = Math.hypot(x - start.x, y - start.y)
            if (distance >= bestDistance || !isFree(spot, bounds, obstacles)) continue
            best = spot
            bestDistance = distance
        }
    }
    return best || start
}
