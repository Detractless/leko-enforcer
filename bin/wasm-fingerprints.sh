#!/usr/bin/env bash
# wasm-fingerprints.sh <work dir> <models dir>: build the web module (simd128) around the base engine and around the new one, print
# each plan's fingerprint from node, and fail unless base and new agree on every plan of both models.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
work=$1
models=$2
mkdir -p "$work"
for e in base new; do
  ws=$work/ws-$e
  rm -rf "$ws"
  mkdir -p "$ws/crates/engine"
  cp "$here/web/Cargo.toml" "$ws/"
  cp -r "$here/web/crates/core" "$here/web/crates/wasm" "$ws/crates/"
  cp -r "$here/$e/src" "$ws/crates/engine/src"
  cp "$here/web/engine.toml" "$ws/crates/engine/Cargo.toml"
  (cd "$ws" && RUSTFLAGS="-C target-feature=+simd128,+bulk-memory" cargo build --release --offline -p alkove-wasm --target wasm32-unknown-unknown 2>&1 | tail -2)
  ls -l "$ws/target/wasm32-unknown-unknown/release/alkove_wasm.wasm" | awk -v e="$e" '{print "ALK_WASM " e " module bytes " $5}'
done
fail=0
for m in focus timbre; do
  for e in base new; do
    node "$here/web/crates/wasm/fingerprint.mjs" "$work/ws-$e/target/wasm32-unknown-unknown/release/alkove_wasm.wasm" "$models/alkove-$m-1.alk" 20 > "$work/fp-$e-$m.txt"
    sed "s/^/ALK_WASM $e /" "$work/fp-$e-$m.txt"
  done
  b=$(grep -o 'fingerprint [0-9a-f]*' "$work/fp-base-$m.txt" | tr '\n' ' ')
  n=$(grep -o 'fingerprint [0-9a-f]*' "$work/fp-new-$m.txt" | tr '\n' ' ')
  if [ -n "$b" ] && [ "$b" = "$n" ]; then
    echo "ALK_WASM $m base vs new: fingerprints EQUAL ($n)"
  else
    echo "ALK_WASM $m base vs new: fingerprints DIFFER (base $b new $n)"
    fail=1
  fi
done
exit $fail
