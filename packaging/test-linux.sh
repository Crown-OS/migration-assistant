#!/usr/bin/env bash
set -euo pipefail
package=$(realpath -- "$(dirname -- "${BASH_SOURCE[0]}")/linux.sh")
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cd "$scratch"
case $(uname -m) in
    x86_64) platform=x86_64; other=arm64; sdk=linux_x64 ;;
    aarch64) platform=arm64; other=x86_64; sdk=linux_arm64 ;;
    *) exit 1 ;;
esac
export CARGO_TARGET_DIR="$PWD/cargo output" IMPELLER_CACHE_DIR="$PWD/sdk" VERSION=1.2.3 CROWNOS_PLATFORM="$platform"
binary="$CARGO_TARGET_DIR/release/migration-assistant"
install -Dm755 /usr/bin/true "$binary"
install -Dm644 /dev/null "$IMPELLER_CACHE_DIR/$sdk/LICENSE.sdk.md"
echo 'Fixture SDK license' > "$IMPELLER_CACHE_DIR/$sdk/LICENSE.sdk.md"
"$package"
archive=native/migration-linux.tar.zst
tar --zstd -xf "$archive"
cmp crownos-migration/migration-assistant "$binary"
[[ -x crownos-migration/migration-assistant ]]
cmp "crownos-migration/LICENSE.sdk.md" "$IMPELLER_CACHE_DIR/$sdk/LICENSE.sdk.md"
grep -Fq "1.2.3 ($platform)" crownos-migration/README.txt
cp "$archive" first.tar.zst
"$package"
cmp first.tar.zst "$archive"
if CROWNOS_PLATFORM=$other "$package"; then exit 1; fi
if CROWNOS_PLATFORM=apple-silicon "$package"; then exit 1; fi
if VERSION=1.2.3-dev "$package"; then exit 1; fi
echo 'not an executable' > "$binary"
if "$package"; then exit 1; fi
cmp first.tar.zst "$archive"
echo 'Linux packaging checks passed.'
