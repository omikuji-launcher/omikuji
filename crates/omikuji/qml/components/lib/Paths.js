.pragma library

function folderName(name) {
    // i firmly believe not a single fucking game world wide has only these characters but you may never know
    return (name || "").replace(/[\\/:*?"<>|]/g, "").trim() || "Game"
}

function join(base, name) {
    const root = (base || "").trim().replace(/\/+$/, "")
    return root === "" ? "" : root + "/" + folderName(name)
}

function _parseBytes(raw) {
    const bytes = parseInt(raw)
    return isNaN(bytes) ? -1 : bytes
}

function freeBytes(gameModel, path) {
    return _parseBytes(gameModel.disk_free_space(path))
}

function totalBytes(gameModel, path) {
    return _parseBytes(gameModel.disk_total_space(path))
}

function hasSpace(freeBytes, neededBytes, resuming) {
    if (freeBytes < 0 || neededBytes < 0) return false
    return resuming || freeBytes >= neededBytes
}
