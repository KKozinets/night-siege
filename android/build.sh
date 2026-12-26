#!/usr/bin/env bash
# Собирает APK: android/build.sh ВЫХОД.apk
# Работает на Linux и в Git Bash на Windows. Нужны ANDROID_HOME с build-tools и платформой, ANDROID_NDK_HOME (или ndk внутри
# ANDROID_HOME), Java, Python 3 и цели rustup: rustup target add aarch64-linux-android.
# ABIS="arm64-v8a x86_64" добавляет библиотеку для эмулятора.
# Подпись отладочная. Ключ лежит вне репозитория и живёт между сборками, иначе новая версия не встанет поверх старой.
set -euo pipefail
cd "$(dirname "$0")"
# В Windows python3 — заглушка магазина, на Linux python может не быть.
py=python
"$py" -c "" 2>/dev/null || py=python3
out=$("$py" -c 'import os,sys; print(os.path.abspath(os.path.join(sys.argv[1], sys.argv[2])).replace("\\", "/"))' "$OLDPWD" "${1:-night-siege.apk}")
case "$(uname -s)" in
    MINGW* | MSYS*) host=windows-x86_64 cmd=.cmd bat=.bat exe=.exe ;;
    Darwin) host=darwin-x86_64 cmd= bat= exe= ;;
    *) host=linux-x86_64 cmd= bat= exe= ;;
esac
slash() { echo "${1//\\//}"; }
ANDROID_HOME=$(slash "${ANDROID_HOME:-${LOCALAPPDATA:-}/Android/Sdk}")
ndk=$(slash "${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}")
api=31
bin=$ndk/toolchains/llvm/prebuilt/$host/bin
tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
jar=$(ls -d "$ANDROID_HOME"/platforms/android-*/android.jar | sort -V | tail -1)
export ANDROID_HOME ANDROID_NDK=$ndk ANDROID_NDK_HOME=$ndk ANDROID_NDK_ROOT=$ndk ANDROID_PLATFORM=$api

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
[ "$host" = windows-x86_64 ] && work=$(cygpath -m "$work")
mkdir -p "$work/classes" "$work/apk"
# Сначала быстрое: ошибка здесь видна сразу, а не после двадцати минут сборки игры.
javac -nowarn --release 17 -classpath "$jar" -d "$work/classes" java/night/siege/*.java
for abi in ${ABIS:-arm64-v8a}; do
    case $abi in
        arm64-v8a) target=aarch64-linux-android ;;
        x86_64) target=x86_64-linux-android ;;
        *) echo "неизвестная архитектура $abi" >&2; exit 1 ;;
    esac
    low=${target//-/_} up=$(echo "${target//-/_}" | tr a-z A-Z)
    export "CARGO_TARGET_${up}_LINKER=$bin/$target$api-clang$cmd" "CC_$low=$bin/$target$api-clang$cmd" "CXX_$low=$bin/$target$api-clang++$cmd" "AR_$low=$bin/llvm-ar$exe"
    # Android 15 и новее могут работать со страницами по 16 КБ.
    # Адреса внутри библиотеки в сжатой таблице (relr): без этого она на десятки мегабайт больше.
    export "CARGO_TARGET_${up}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,--pack-dyn-relocs=android+relr -C link-arg=-Wl,--gc-sections"
    cargo build --release --locked --target "$target"
    so=target/$target/release/libnight_siege.so
    "$bin/llvm-readelf$exe" -d "$so" | grep NEEDED
    mkdir -p "$work/apk/lib/$abi"
    cp "$so" "$work/apk/lib/$abi/"
done

"$tools/aapt2$exe" compile --dir res -o "$work/res.zip"
"$tools/aapt2$exe" link -I "$jar" --manifest AndroidManifest.xml -o "$work/base.apk" "$work/res.zip"
"$tools/d8$bat" --release --min-api $api --lib "$jar" --output "$work/apk" "$work"/classes/night/siege/*.class
# Библиотеки сжаты: APK втрое меньше, а при установке система их распакует.
# Текст лицензий обязателен: шрифты и библиотеки разрешают себя раздавать только вместе с ним.
"$py" - "$work" <<'PY'
import glob, os, sys, zipfile
work = sys.argv[1]
with zipfile.ZipFile(f"{work}/base.apk", "a") as z:
    z.write(f"{work}/apk/classes.dex", "classes.dex", zipfile.ZIP_DEFLATED)
    z.write(glob.glob("../assets/*.txt")[0], "assets/licences.txt", zipfile.ZIP_DEFLATED, compresslevel=9)
    for abi in sorted(os.listdir(f"{work}/apk/lib")):
        z.write(f"{work}/apk/lib/{abi}/libnight_siege.so", f"lib/{abi}/libnight_siege.so", zipfile.ZIP_DEFLATED, compresslevel=9)
PY
# -z пережимает Zopfli: на пару минут дольше, на несколько процентов меньше.
"$tools/zipalign$exe" -f -z -P 16 4 "$work/base.apk" "$work/aligned.apk"
key=$(slash "${NIGHT_SIEGE_KEY:-$HOME/.android/night-siege.keystore}")
mkdir -p "$(dirname "$key")"
[ -f "$key" ] || keytool -genkeypair -keystore "$key" -storepass android -keypass android -alias debug -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug" 2>/dev/null
"$tools/apksigner$bat" sign --ks "$key" --ks-pass pass:android --key-pass pass:android --out "$out" "$work/aligned.apk"
"$tools/apksigner$bat" verify --print-certs "$out" | head -1
"$tools/aapt2$exe" dump badging "$out" | grep -E "^package|launchable|native-code"
ls -l "$out"
