#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ASSETS="${1:-$ROOT/../omikuji-assets}"
PORT="${PORT:-8377}"
OUT="$ROOT/target/assets"

CONTRACT="patch.'https://github.com/omikuji-launcher/omikuji'.omikuji-module.path='$ROOT/crates/omikuji-module'"
LOCK="$ASSETS/modules/Cargo.lock"
SAVED_LOCK="$(mktemp)"
cp "$LOCK" "$SAVED_LOCK"
trap 'mv "$SAVED_LOCK" "$LOCK"' EXIT
(cd "$ASSETS/modules" && cargo build --release --target wasm32-unknown-unknown --config "$CONTRACT")
mv "$SAVED_LOCK" "$LOCK"
trap - EXIT

(cd "$ASSETS/tools/shmwrap" && cargo build --release --target x86_64-pc-windows-gnu)

rm -rf "$OUT"
mkdir -p "$OUT/modules" "$OUT/tools"
cp -r "$ASSETS/gacha" "$ASSETS/runtime" "$OUT/"
cp "$ASSETS"/modules/target/wasm32-unknown-unknown/release/*.wasm "$OUT/modules/"
cp "$ASSETS/tools/shmwrap/target/x86_64-pc-windows-gnu/release/shmwrap.exe" "$OUT/tools/"

LOCAL="fetch_url = \"http://127.0.0.1:$PORT\""
SETTINGS="${OMIKUJI_ROOT:-${XDG_CONFIG_HOME:-$HOME/.config}/omikuji}/settings.toml"
if [[ -z "${OMIKUJI_ROOT:-}" && ! -f "$SETTINGS" ]]; then
    SETTINGS="${XDG_DATA_HOME:-$HOME/.local/share}/omikuji/settings.toml"
fi

in_assets() {
    LOCAL="$LOCAL" ORIGINAL="${ORIGINAL:-}" awk '
        BEGIN { local = ENVIRON["LOCAL"]; original = ENVIRON["ORIGINAL"] }
        /^\[/ { inside = $0 == "[assets]" }
        '"$1" "$SETTINGS"
}

edit_assets() {
    local edited
    edited="$(in_assets "$1 { print }")"
    printf '%s\n' "$edited" > "$SETTINGS"
}

use_local() {
    edit_assets 'inside && $0 == original { print "#" original; print local; next }'
}

restore() {
    edit_assets 'inside && $0 == "#" original { next } inside && $0 == local { print original; next }'
    echo
    echo "restored $SETTINGS, restart omikuji"
}

ORIGINAL=""
if [[ -f "$SETTINGS" ]]; then
    ORIGINAL="$(in_assets 'inside && /^fetch_url/ { print; exit }')"
    if [[ "$ORIGINAL" == "$LOCAL" ]]; then
        ORIGINAL="$(in_assets 'inside && /^#fetch_url/ && $0 != "#" local { print substr($0, 2); exit }')"
    fi
fi

echo
if [[ -n "$ORIGINAL" ]]; then
    trap restore EXIT
    use_local
    echo "$SETTINGS uses the local assets until this stops, restart omikuji"
else
    echo "set this in settings.toml and restart omikuji:"
    echo
    echo "[assets]"
    echo "$LOCAL"
fi
echo
python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$OUT"
