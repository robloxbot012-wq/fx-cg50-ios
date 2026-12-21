# Build WASM
cargo build -p cg50-wasm --target wasm32-unknown-unknown --release

# Build PWA
node web/scripts/build.mjs --require-wasm