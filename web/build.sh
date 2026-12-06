#!/bin/sh
# Build lang0 for the browser: TWO wasm files next to index.html.
#   lang0.wasm        core (run, check, echo, clock, seed)            <- measured by scripts/budgets.py
#   lang0-tools.wasm  tools (to_python, format), loaded lazily by lang0.js (loadTools)
# Needs: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")/../lang0"
T=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/lang0.wasm
# no local paths (the Windows user name) inside the wasm files: scripts/wasm_flags.py
export CARGO_ENCODED_RUSTFLAGS="$(python ../scripts/wasm_flags.py)"
# core module: opt-level z: with the VM inside, "s" is over the gzip budget (390 of 380 KB); z is 354, and the VM on z is 5-9x faster than the tree interpreter on s
cargo rustc --release --lib --crate-type cdylib --target wasm32-unknown-unknown -- -C opt-level=z -C link-arg=-zstack-size=16777216
cp "$T" ../web/lang0.wasm
cargo rustc --release --lib --crate-type cdylib --target wasm32-unknown-unknown --features wasm-tools -- -C opt-level=z -C link-arg=-zstack-size=16777216
cp "$T" ../web/lang0-tools.wasm
# publish module: the core plus `packs` (add_module) and `lawha` (drawing commands without text): embedded by the editor's
# «انشر» in the exported page, and loaded by the editor for programs that use «لوحة»
cargo rustc --release --lib --crate-type cdylib --target wasm32-unknown-unknown --features packs,lawha -- -C opt-level=z -C link-arg=-zstack-size=16777216
cp "$T" ../web/lang0-publish.wasm
ls -l ../web/lang0.wasm ../web/lang0-tools.wasm ../web/lang0-publish.wasm
# serve:  python -m http.server 8800 --directory ../web
