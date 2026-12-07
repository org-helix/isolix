#!/usr/bin/env bash
set -euo pipefail

die() { printf 'build-apk: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null || die "Missing tool: $1"; }

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
root=$PWD
android="$root/packaging/android"
target=aarch64-linux-android

if [[ -n ${ANDROID_HOME:-} ]]; then
    sdk=$ANDROID_HOME
elif [[ -d $HOME/Android/sdk ]]; then
    sdk=$HOME/Android/sdk
else
    sdk=$HOME/Android/Sdk
fi
sdk=$(cd -- "$sdk" 2>/dev/null && pwd -P) || die "Android SDK not found. Set ANDROID_HOME."

need sort
shopt -s nullglob
newest() {
    local path
    for path in "$@"; do
        if [[ -d $path ]]; then
            printf '%s\n' "$path"
        fi
    done | sort -V | tail -n 1
}

ndk=$(newest "$sdk"/ndk/[0-9]*)
build_tools=$(newest "$sdk"/build-tools/[0-9]*)
platform=$(newest "$sdk"/platforms/android-[0-9]*)
[[ -n $ndk ]] || die "No NDK installed under $sdk/ndk."
[[ -n $build_tools ]] || die "No build-tools installed under $sdk/build-tools."
[[ -n $platform ]] || die "No numeric Android platform installed under $sdk/platforms."
[[ -f $platform/android.jar ]] || die "Missing platform file: $platform/android.jar"
platform_name=${platform##*/}
# The manifest takes the major API level even when the SDK has a minor version.
[[ $platform_name =~ ^android-([0-9]+) ]] || die "Cannot read the API level from $platform_name."
target_sdk=${BASH_REMATCH[1]}
((target_sdk >= 30)) || die "The installed Android platform must be API 30 or newer."

# The installed NDK includes one host toolchain.
toolchains=("$ndk"/toolchains/llvm/prebuilt/*/bin)
[[ ${#toolchains[@]} == 1 ]] || die "Expected one host LLVM toolchain in $ndk."
llvm=${toolchains[0]}
linker="$llvm/${target}30-clang"
for tool in cargo zip "${JAVA_HOME:+$JAVA_HOME/bin/}java" "$linker" "$llvm/llvm-ar" \
    "$build_tools/aapt2" "$build_tools/zipalign" "$build_tools/apksigner"; do
    need "$tool"
done

version=$(awk '
    /^\[package\][[:space:]]*$/ { package = 1; next }
    /^\[/ { package = 0 }
    package && /^[[:space:]]*version[[:space:]]*=/ { split($0, fields, "\""); print fields[2]; exit }
' Cargo.toml)
[[ $version =~ ^([0-9]{1,4})\.([0-9]{1,3})\.([0-9]{1,3})([-+][[:alnum:].+-]+)?$ ]] \
    || die "Cargo.toml needs a package version that fits in an Android version code."
version_code=$((10#${BASH_REMATCH[1]} * 1000000 + 10#${BASH_REMATCH[2]} * 1000 + 10#${BASH_REMATCH[3]} + 1))
((version_code > 0 && version_code <= 2100000000)) || die "Cargo version exceeds Android's version code range."

keystore=${ISOLIX_KEYSTORE:-$HOME/.android/debug.keystore}
if [[ -n ${ISOLIX_KEYSTORE:-} ]]; then
    [[ -f $keystore ]] || die "Keystore not found: $keystore"
    [[ -n ${ISOLIX_KEYSTORE_PASS:-} ]] || die "Set ISOLIX_KEYSTORE_PASS for the supplied keystore."
    signing_pass=$ISOLIX_KEYSTORE_PASS
else
    signing_pass=android
    if [[ ! -f $keystore ]]; then
        keystore="$root/target/android-debug.keystore"
        [[ -f $keystore ]] || need "${JAVA_HOME:+$JAVA_HOME/bin/}keytool"
    fi
fi

export CARGO_TARGET_DIR="$root/target"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$linker"
export CC_aarch64_linux_android="$linker"
export AR_aarch64_linux_android="$llvm/llvm-ar"
cargo rustc --offline --locked --release --target "$target" --lib --crate-type cdylib \
    -- -C link-arg=-Wl,-z,max-page-size=16384

work=$(mktemp -d "$CARGO_TARGET_DIR/isolix-apk.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
if [[ ! -f $keystore ]]; then
    "${JAVA_HOME:+$JAVA_HOME/bin/}keytool" -genkeypair -noprompt -keystore "$work/debug.keystore" \
        -storepass android -keypass android -alias androiddebugkey \
        -dname "CN=Android Debug,O=Android,C=US" -keyalg RSA -keysize 2048 -validity 10000
    chmod 600 "$work/debug.keystore"
    ln -- "$work/debug.keystore" "$keystore" 2>/dev/null || [[ -f $keystore ]] \
        || die "Could not save generated debug keystore: $keystore"
fi

"$build_tools/aapt2" compile --dir "$android/res" -o "$work/resources.zip"
"$build_tools/aapt2" link -I "$platform/android.jar" --manifest "$android/AndroidManifest.xml" \
    --target-sdk-version "$target_sdk" --version-name "$version" --version-code "$version_code" \
    --debug-mode -o "$work/unsigned.apk" "$work/resources.zip"
lib=lib/arm64-v8a/libisolix.so
mkdir -p "$work/${lib%/*}"
cp "$CARGO_TARGET_DIR/$target/release/libisolix.so" "$work/$lib"
(cd -- "$work" && zip -q -0 unsigned.apk "$lib")
"$build_tools/zipalign" -P 16 4 "$work/unsigned.apk" "$work/aligned.apk"
ISOLIX_SIGNING_PASS=$signing_pass "$build_tools/apksigner" sign \
    --ks "$keystore" --ks-pass env:ISOLIX_SIGNING_PASS \
    --v4-signing-enabled false --out "$work/signed.apk" "$work/aligned.apk"
"$build_tools/zipalign" -c -P 16 4 "$work/signed.apk"
"$build_tools/apksigner" verify "$work/signed.apk"

mkdir -p "$root/dist"
mv -f -- "$work/signed.apk" "$root/dist/isolix-android.apk"
printf 'Built %s\n' "$root/dist/isolix-android.apk"
