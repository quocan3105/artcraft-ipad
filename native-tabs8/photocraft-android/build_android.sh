#!/usr/bin/env bash
set -euo pipefail
APP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
NDK_HOME="${ANDROID_NDK_HOME:-${ANDROID_HOME:-/opt/android-sdk}/ndk/28.2.13676358}"
TOOLCHAIN="$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CC_aarch64_linux_android="$TOOLCHAIN/aarch64-linux-android31-clang"
export AR_aarch64_linux_android="$TOOLCHAIN/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TOOLCHAIN/aarch64-linux-android31-clang"

echo "==> [PhotoCraft S8] Running Rust unit tests..."
cargo test --manifest-path "$APP_DIR/rust/Cargo.toml"

echo "==> [PhotoCraft S8] Building Rust wgpu Vulkan engine (arm64-v8a / Snapdragon 8 Gen 1)..."
cargo build --manifest-path "$APP_DIR/rust/Cargo.toml" --release --target aarch64-linux-android

JNILIBS="$APP_DIR/android/app/src/main/jniLibs/arm64-v8a"
mkdir -p "$JNILIBS"
cp "$APP_DIR/rust/target/aarch64-linux-android/release/libphotocraft_vulkan.so" "$JNILIBS/"
ls -lh "$JNILIBS/libphotocraft_vulkan.so"

echo "==> [PhotoCraft S8] Building Flutter ARM64 Release APK..."
(cd "$APP_DIR" && flutter pub get && flutter build apk --release --target-platform android-arm64)
ls -lh "$APP_DIR/build/app/outputs/flutter-apk/app-release.apk"
