pragma Singleton

import QtQuick

QtObject {
    function _letters(south, east, west, north, lt, lb, rb, rightThumb) {
        return {
            south: { text: south }, east: { text: east }, west: { text: west }, north: { text: north },
            lt: { text: lt }, lb: { text: lb }, rb: { text: rb },
            right_thumb: { text: rightThumb }, dpad: { icon: "gamepad" }
        }
    }

    readonly property var _faces: ({
        "xbox": _letters("A", "B", "X", "Y", "LT", "LB", "RB", "RS"),
        "steam": _letters("A", "B", "X", "Y", "LT", "LB", "RB", "R3"),
        "nintendo": _letters("B", "A", "Y", "X", "ZL", "L", "R", "RS"),
        "ps": {
            south: { icon: "close" },
            east: { icon: "circle" },
            west: { icon: "square" },
            north: { icon: "change_history" },
            lt: { text: "L2" },
            lb: { text: "L1" },
            rb: { text: "R1" },
            right_thumb: { text: "R3" },
            dpad: { icon: "gamepad" }
        }
    })

    function glyph(kind, button) {
        return (_faces[kind] || _faces.xbox)[button] || {}
    }
}
