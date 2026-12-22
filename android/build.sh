#!/usr/bin/env bash
# Собирает APK для arm64: android/build.sh ВЫХОД.apk
# Нужны ANDROID_HOME с build-tools и платформой, ANDROID_NDK_HOME, Java и цель aarch64-linux-android у rustup.
# Подпись отладочная, ключ создаётся на месте и в репозиторий не попадает.
set -euo pipefail
out=$(realpath -m "${1:-night-siege.apk}")
cd "$(dirname "$0")"
api=31
bin=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
jar=$(ls -d "$ANDROID_HOME"/platforms/android-*/android.jar | sort -V | tail -1)

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$bin/aarch64-linux-android$api-clang
export CC_aarch64_linux_android=$bin/aarch64-linux-android$api-clang CXX_aarch64_linux_android=$bin/aarch64-linux-android$api-clang++ AR_aarch64_linux_android=$bin/llvm-ar
export ANDROID_NDK=$ANDROID_NDK_HOME ANDROID_NDK_ROOT=$ANDROID_NDK_HOME ANDROID_PLATFORM=$api
# Android 15 и новее могут работать со страницами по 16 КБ.
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
cargo build --release --locked --target aarch64-linux-android
so=target/aarch64-linux-android/release/libnight_siege.so
"$bin/llvm-readelf" -d "$so" | grep NEEDED

work=$(mktemp -d)
mkdir -p "$work/res" "$work/classes" "$work/apk/lib/arm64-v8a"
"$tools/aapt2" compile --dir res -o "$work/res.zip"
"$tools/aapt2" link -I "$jar" --manifest AndroidManifest.xml -o "$work/base.apk" "$work/res.zip"
javac -nowarn --release 11 -classpath "$jar" -d "$work/classes" java/night/siege/Game.java
"$tools/d8" --release --min-api $api --lib "$jar" --output "$work/apk" "$work"/classes/night/siege/*.class
cp "$so" "$work/apk/lib/arm64-v8a/"
# Библиотека лежит без сжатия: система читает её прямо из APK.
(cd "$work/apk" && zip -q "$work/base.apk" classes.dex && zip -q -0 "$work/base.apk" lib/arm64-v8a/libnight_siege.so)
"$tools/zipalign" -f -P 16 4 "$work/base.apk" "$work/aligned.apk"
key=${NIGHT_SIEGE_KEY:-$work/debug.keystore}
[ -f "$key" ] || keytool -genkeypair -keystore "$key" -storepass android -keypass android -alias debug -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug" 2>/dev/null
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --key-pass pass:android --out "$out" "$work/aligned.apk"
"$tools/apksigner" verify --print-certs "$out" | head -1
"$tools/aapt2" dump badging "$out" | grep -E "^package|launchable|native-code"
ls -l "$out"
