#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
ndk="${ANDROID_NDK_HOME:-${ANDROID_HOME:?}/ndk/27.2.12479018}"
case "$(uname)" in
  Darwin) host=darwin-x86_64 ;;
  Linux) host=linux-x86_64 ;;
  *) exit 1 ;;
esac
build() {
  local out="build/generated/forecast/$1"
  mkdir -p "$out"
  rustc rust/forecast.rs --target "$2" --crate-type cdylib -O -C panic=abort -C strip=symbols \
    -C linker="$ndk/toolchains/llvm/prebuilt/$host/bin/${3:-$2}29-clang" \
    -C link-arg=-Wl,-z,max-page-size=16384 -o "$out/libforecast.so"
}
build arm64-v8a aarch64-linux-android
build armeabi-v7a armv7-linux-androideabi armv7a-linux-androideabi
build x86_64 x86_64-linux-android
build x86 i686-linux-android
