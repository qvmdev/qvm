#!/usr/bin/env bash
# Compiles the engine to WebAssembly and writes the browser package that the site imports.
set -euo pipefail
cd "$(dirname "$0")/.."

# A toolchain unpacked into .toolchain takes priority, if there is one.
if [[ -x .toolchain/cargo/bin/cargo ]]; then
  export RUSTUP_HOME="$PWD/.toolchain/rustup" CARGO_HOME="$PWD/.toolchain/cargo" PATH="$PWD/.toolchain/cargo/bin:$PATH"
fi

want=$(sed -n 's/^wasm-bindgen = "=\(.*\)"$/\1/p' crates/qvm-wasm/Cargo.toml)
have=$(wasm-bindgen --version 2>/dev/null | cut -d' ' -f2 || true)
if [[ "$have" != "$want" ]]; then
  echo "wasm-bindgen $want is needed (found: ${have:-none}). Install it with:" >&2
  echo "  cargo install wasm-bindgen-cli --version $want --locked" >&2
  exit 1
fi

# Panic messages carry source paths. Shorten them so that they name no one's home directory.
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/qvm"

# A separate directory lets this run at the same time as a native build.
export CARGO_TARGET_DIR="$PWD/target/wasm"
cargo build --release --locked -p qvm-wasm --target wasm32-unknown-unknown
wasm-bindgen target/wasm/wasm32-unknown-unknown/release/qvm_wasm.wasm \
  --target web --out-dir web/src/engine/pkg --out-name qvm
