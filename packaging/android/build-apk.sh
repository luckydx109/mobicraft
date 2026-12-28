#!/usr/bin/env bash
# Build and sign Mobicraft's APK (arm64) on Linux, without Gradle.
#
#   packaging/android/build-apk.sh [out.apk]
#
# Needs: ANDROID_HOME with an NDK, build-tools and a platform; a JDK; the Rust target
# aarch64-linux-android. Signing: MOBICRAFT_KEYSTORE (a .jks file) and MOBICRAFT_KEYSTORE_PASS;
# the key's alias is `mobicraft`. Keep that file: Android only updates an installed app with an
# APK signed by the same key. VERSION_CODE must grow with every APK handed out.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT="$(realpath -m "${1:-$ROOT/Mobicraft.apk}")"
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
: "${MOBICRAFT_KEYSTORE:?set MOBICRAFT_KEYSTORE to the signing key file}"
: "${MOBICRAFT_KEYSTORE_PASS:?set MOBICRAFT_KEYSTORE_PASS}"
VERSION_CODE="${VERSION_CODE:-1}"
VERSION_NAME="${VERSION_NAME:-0.1.$VERSION_CODE}"
newest() { find "$1" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -1; }
NDK="${ANDROID_NDK_HOME:-$(newest "$ANDROID_HOME/ndk")}"
TOOLS="$(newest "$ANDROID_HOME/build-tools")"
JAR="$(newest "$ANDROID_HOME/platforms")/android.jar"
BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
APP="$ROOT/apps/effectcraft-android/app/src/main"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

cd "$ROOT"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$BIN/aarch64-linux-android26-clang"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_AR="$BIN/llvm-ar"
export CC_aarch64_linux_android="$BIN/aarch64-linux-android26-clang"
export AR_aarch64_linux_android="$BIN/llvm-ar"
cargo build --locked --package effectcraft --lib --target aarch64-linux-android --profile android
SO="$TARGET/aarch64-linux-android/android/libeffectcraft.so"

mkdir -p "$TMP/classes" "$TMP/dex" "$TMP/apk/lib/arm64-v8a"
find "$APP/java" -name '*.java' > "$TMP/sources"
javac -nowarn -source 8 -target 8 -bootclasspath "$JAR" -d "$TMP/classes" "@$TMP/sources"
find "$TMP/classes" -name '*.class' > "$TMP/class-list"
"$TOOLS/d8" --release --lib "$JAR" --min-api 26 --output "$TMP/dex" "@$TMP/class-list"

"$TOOLS/aapt2" compile --dir "$APP/res" -o "$TMP/res.zip"
"$TOOLS/aapt2" link -I "$JAR" --manifest "$APP/AndroidManifest.xml" --min-sdk-version 26 --target-sdk-version 34 \
  --version-code "$VERSION_CODE" --version-name "$VERSION_NAME" --replace-version -o "$TMP/apk/base.apk" "$TMP/res.zip"

cp "$TMP/dex/classes.dex" "$TMP/apk/"
"$BIN/llvm-strip" --strip-unneeded -o "$TMP/apk/lib/arm64-v8a/libeffectcraft.so" "$SO"
(cd "$TMP/apk" && zip -q base.apk classes.dex lib/arm64-v8a/libeffectcraft.so)
"$TOOLS/zipalign" -f -P 16 4 "$TMP/apk/base.apk" "$TMP/apk/aligned.apk"
"$TOOLS/apksigner" sign --ks "$MOBICRAFT_KEYSTORE" --ks-key-alias mobicraft --ks-pass env:MOBICRAFT_KEYSTORE_PASS \
  --out "$OUT" "$TMP/apk/aligned.apk"
"$TOOLS/apksigner" verify --print-certs "$OUT" | head -2
echo "$OUT"
