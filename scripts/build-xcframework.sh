#!/bin/bash
set -euo pipefail

# Build cg50-ffi staticlib for iOS device and simulator
cargo build --release -p cg50-ffi --target aarch64-apple-ios
cargo build --release -p cg50-ffi --target aarch64-apple-ios-sim

# Recreate XCFramework idempotently with C headers and modulemap
rm -rf ios/Frameworks/Cg50Core.xcframework
mkdir -p ios/Frameworks
xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/release/libcg50_ffi.a \
    -headers crates/cg50-ffi/include \
    -library target/aarch64-apple-ios-sim/release/libcg50_ffi.a \
    -headers crates/cg50-ffi/include \
    -output ios/Frameworks/Cg50Core.xcframework

echo "XCFramework created at ios/Frameworks/Cg50Core.xcframework"