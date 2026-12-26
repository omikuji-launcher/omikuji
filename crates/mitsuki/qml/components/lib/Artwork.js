.pragma library

const STILLS = ["png", "jpg", "jpeg"]
const ANIMATIONS = ["gif", "webp"]
const VIDEOS = ["mp4", "webm", "mkv", "mov"]

function _extension(file) {
    return file.slice(file.lastIndexOf(".") + 1).toLowerCase()
}

function isAnimation(file) {
    return ANIMATIONS.includes(_extension(file))
}

function isVideo(file) {
    return VIDEOS.includes(_extension(file))
}

function _filter(extensions) {
    return extensions.map(e => "*." + e).join(" ")
}

function stillFilter() {
    return _filter([...STILLS, "webp"])
}

function movingFilter() {
    return _filter([...STILLS, ...ANIMATIONS, ...VIDEOS])
}
