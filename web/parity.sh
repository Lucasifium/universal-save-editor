#!/usr/bin/env bash
# Checks that the browser version handles saves as the desktop one does: builds both sides,
# runs every file given through each, and lists the files where the two answers differ.
# Needs Node and what web/build.sh needs.
#   web/parity.sh <save>...      (or: web/parity.sh @list.txt, one path per line)
set -euo pipefail
if [[ $# -eq 1 && $1 == @* ]]; then mapfile -t files < "${1#@}"; else files=("$@"); fi
[[ ${#files[@]} -gt 0 ]] || { echo "usage: web/parity.sh <save>... | @list.txt" >&2; exit 2; }
for i in "${!files[@]}"; do files[i]=$(realpath "${files[i]}"); done
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-target}"
out="$target/parity"
mkdir -p "$out"
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
cargo build -p universal_save_editor --release --features parity --bin parity
cargo rustc -p universal_save_editor --release --features parity --lib --crate-type cdylib --target wasm32-unknown-unknown
wasm-bindgen --target nodejs --no-typescript --out-dir "$out/pkg" "$target/wasm32-unknown-unknown/release/universal_save_editor.wasm"
: > "$out/desktop.txt"
for f in "${files[@]}"; do
  line=$(timeout 300 "$target/release/parity" "$f") || line="crash"
  printf '%s\t%s\n' "$line" "$f" >> "$out/desktop.txt"
done
# In small batches: Node is slow to give a finished module's memory back.
: > "$out/browser.txt"
for ((i = 0; i < ${#files[@]}; i += 8)); do
  node web/parity.js "$out/pkg" "${files[@]:i:8}" >> "$out/browser.txt" || true
done
python3 -I - "$out" <<'PY'
import sys
out = sys.argv[1]
desktop = [l.rstrip("\n").split("\t") for l in open(out + "/desktop.txt", encoding="utf-8")]
browser = [l.rstrip("\n").split("\t") for l in open(out + "/browser.txt", encoding="utf-8")]
by_file = {b[-1]: b for b in browser}
differ = [(d, by_file.get(d[-1], ["no answer"])) for d in desktop if by_file.get(d[-1], [""])[0] != d[0]]
for d, b in differ:
    print(f"{d[-1]}\n  desktop: {d[0]}\n  browser: {b[0]}")
print(f"{len(desktop)} files, {len(differ)} differ ({len(browser)} browser lines)")
PY
