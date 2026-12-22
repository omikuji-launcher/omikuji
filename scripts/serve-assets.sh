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

echo
echo "set this in settings.toml and restart omikuji:"
echo
echo "[assets]"
echo "fetch_url = \"http://127.0.0.1:$PORT\""
echo
exec python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$OUT"
