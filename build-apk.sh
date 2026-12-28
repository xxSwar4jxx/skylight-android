#!/bin/sh
# Builds the app and puts it into apk/. Name kinds of phone (arm64-v8a,
# armeabi-v7a, x86_64, x86) to build the Rust part for those only.
set -eu
cd "$(dirname "$0")"
root=$PWD
export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}

# The key that signs it is made here and stays here. Keep it: a phone takes an
# update only when it has the same key.
keys=$root/android/signing
if [ ! -f "$keys/skylight.jks" ]; then
    mkdir -p "$keys"
    password=$(head -c 24 /dev/urandom | base64 | tr -d '+/=')
    (umask 077 && echo "password=$password" > "$keys/key.properties")
    keytool -genkeypair -keystore "$keys/skylight.jks" -alias skylight -keyalg RSA -keysize 3072 \
        -validity 10000 -storepass "$password" -keypass "$password" -dname "CN=Skylight local build" 2>/dev/null
    chmod 600 "$keys/skylight.jks"
fi

sh native/build.sh "$@"
gradle=${GRADLE:-$(ls -d "$HOME"/.gradle/wrapper/dists/gradle-8.14-*/*/gradle-8.14/bin/gradle 2>/dev/null | head -1)}
[ -n "$gradle" ] || gradle=gradle
abi_flag=""
if [ $# -gt 0 ]; then
    abis=$(printf '%s,' "$@" | sed 's/,$//')
    abi_flag="-Pskylight.abis=$abis"
fi
(cd android && "$gradle" --console=plain ${GRADLE_FLAGS:-} ${abi_flag:+"$abi_flag"} :app:assembleRelease)
mkdir -p apk
cp android/app/build/outputs/apk/release/app-release.apk apk/Skylight-Android-0.1.0.apk
ls -l "$root/apk/Skylight-Android-0.1.0.apk"
