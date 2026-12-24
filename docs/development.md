# Development

## Layout

| Path | Contents |
| --- | --- |
| `crates/qvm-core` | The engine: assembler, machine, ledger, signatures, receipts and timing |
| `crates/qvm-cli` | The `qvm` command |
| `crates/qvm-wasm` | Browser bindings |
| `web` | This site |
| `examples` | Contracts, each with a scenario |
| `docs` | These pages |

The command line, the playground and the tests all use the same `Sandbox` type in `qvm-core`.

## Run the site

The compiled engine is included in `web/src/engine/pkg`, so you only need Node 22.12 or later:

```
cd web
npm install
npm run dev
```

## Change the engine

This needs Rust 1.90 or later, the WebAssembly target and `wasm-bindgen`:

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
scripts/build-wasm.sh
```

Run the script after every change to the engine, or the site will go on using the old one.

## Tests

```
cargo test --workspace      # engine, cryptography and command line
cd web
npm test                    # the WebAssembly build, and OpenSSL
npm run build
npm run e2e                 # the site, in Chrome
```

`npm test` compares ML-DSA with OpenSSL when Node is new enough to include it, and says so when it skips. `npm run e2e` needs Google Chrome.

If you change the instruction table, update its page with `cargo run -p qvm-cli -- isa > docs/instructions.md`. A test fails until you do.

## Add an example

Put `name.qvm` and `name.json` in `examples`, add a test to `crates/qvm-core/tests/examples.rs`, and add the name to the list in `web/src/examples.ts`. The first comment line becomes its title.

## Licence

Apache-2.0.
