.pragma library

function withSelected(baseBytes, dlcs, selectedIds, lockedIds, field) {
    if (baseBytes < 0) return baseBytes
    return dlcs
        .filter(d => selectedIds.indexOf(d.id) !== -1 && lockedIds.indexOf(d.id) === -1)
        .reduce((sum, d) => sum + (d[field] || 0), baseBytes)
}
