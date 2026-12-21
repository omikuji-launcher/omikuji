#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ASSETS="${1:-$ROOT/../omikuji-assets}"
PORT="${PORT:-8377}"
OUT="$ROOT/target/assets"

(cd "$ASSETS/modules" && cargo build --release --target wasm32-unknown-unknown)

rm -rf "$OUT"
mkdir -p "$OUT/modules"
cp -r "$ASSETS/gacha" "$ASSETS/runtime" "$OUT/"
cp "$ASSETS"/modules/target/wasm32-unknown-unknown/release/*.wasm "$OUT/modules/"

echo
echo "set this in settings.toml and restart omikuji:"
echo
echo "[assets]"
echo "fetch_url = \"http://127.0.0.1:$PORT\""
echo
exec python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$OUT"
