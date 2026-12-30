#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
: "${VERSION:?}" "${CROWNOS_PLATFORM:?}" "${IMPELLER_CACHE_DIR:?}"
[[ $VERSION =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || { echo 'Invalid release version' >&2; exit 1; }
case $CROWNOS_PLATFORM in
    x86_64) host=x86_64; sdk=linux_x64; machine='Advanced Micro Devices X86-64' ;;
    arm64 | snapdragon) host=aarch64; sdk=linux_arm64; machine=AArch64 ;;
    *) echo 'Unsupported PC platform' >&2; exit 1 ;;
esac
[[ $(uname -sm) == "Linux $host" ]] || { echo "Use a native Linux $host runner" >&2; exit 1; }
binary=${CARGO_TARGET_DIR:-migration-assistant/target}/release/migration-assistant
[[ -f $binary && -x $binary && ! -L $binary ]] || { echo "Missing native binary $binary" >&2; exit 1; }
header=$(readelf -h -- "$binary")
if ! grep -Eq "Machine: +$machine$" <<<"$header" || ! grep -Eq 'Class: +ELF64$' <<<"$header"; then
    echo "Expected an ELF64 executable for $host" >&2
    exit 1
fi
dynamic=$(readelf -d -- "$binary")
if grep -Eiq 'NEEDED.*impeller' <<<"$dynamic"; then
    echo 'Build Linux with the CrownUI static feature' >&2
    exit 1
fi

mkdir -p native
scratch=$(mktemp -d native/.linux.XXXXXXXX)
trap 'rm -rf -- "$scratch"' EXIT
app=crownos-migration
install -Dm755 -- "$binary" "$scratch/$app/migration-assistant"
install -m644 -- "$IMPELLER_CACHE_DIR/$sdk/LICENSE.sdk.md" "$scratch/$app/"
cat >"$scratch/$app/README.txt" <<TEXT
CrownOS Migration Assistant for Linux
CrownOS $VERSION ($CROWNOS_PLATFORM)

Run ./migration-assistant from a desktop terminal as your normal user.
For a preview release, run ./migration-assistant --preview.
The assistant checks the computer before it prepares the installation.
Back up your files first. Keep the computer connected to power.
TEXT
chmod 755 "$scratch/$app"
tar --zstd --sort=name --mtime="@${SOURCE_DATE_EPOCH:-0}" --owner=0 --group=0 --numeric-owner \
    -cf "$scratch/package.tar.zst" -C "$scratch" "$app"
mv -f -- "$scratch/package.tar.zst" native/migration-linux.tar.zst
