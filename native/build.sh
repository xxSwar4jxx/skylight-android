#!/bin/sh
# Builds the library for one or more kinds of phone, and puts it where the app
# looks for it. Without a kind it builds all of them.
set -eu
cd "$(dirname "$0")"
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
ndk=${ANDROID_NDK_HOME:-$(ls -d "$sdk"/ndk/* | sort -V | tail -1)}
bin=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.94-x86_64-unknown-linux-gnu}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}
sep=$(printf '\037')
[ $# -gt 0 ] || set -- arm64-v8a armeabi-v7a x86_64 x86
seen=""
distinct=0
for abi in "$@"; do
    case $abi in
        arm64-v8a|armeabi-v7a|x86_64|x86) ;;
        *) echo "Unknown: $abi" >&2; exit 2 ;;
    esac
    case " $seen " in
        *" $abi "*) ;;
        *) seen="$seen $abi"; distinct=$((distinct + 1)) ;;
    esac
done
# A full build starts clean. A partial one only replaces the kinds named.
if [ "$distinct" -eq 4 ]; then
    rm -rf ../android/app/src/main/jniLibs
fi
for abi in $seen; do
    case $abi in
        arm64-v8a) target=aarch64-linux-android clang=aarch64-linux-android21-clang ;;
        armeabi-v7a) target=armv7-linux-androideabi clang=armv7a-linux-androideabi21-clang ;;
        x86_64) target=x86_64-linux-android clang=x86_64-linux-android21-clang ;;
        x86) target=i686-linux-android clang=i686-linux-android21-clang ;;
        *) echo "Unknown: $abi" >&2; exit 2 ;;
    esac
    upper=$(echo "$target" | tr 'a-z-' 'A-Z_')
    under=$(echo "$target" | tr - _)
    export "CARGO_TARGET_${upper}_LINKER=$bin/$clang" "CC_$under=$bin/$clang" "AR_$under=$bin/llvm-ar"
    # Newer phones have memory pages of 16 KB. The folders of whoever builds it
    # stay out of it.
    CARGO_ENCODED_RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384${sep}--remap-path-prefix=$HOME=home" \
        cargo build --release --target "$target"
    to=../android/app/src/main/jniLibs/$abi
    rm -rf "$to"
    mkdir -p "$to"
    cp "$CARGO_TARGET_DIR/$target/release/libskylight.so" "$to/"
done
