#!/usr/bin/env bash
# Renders the logo's raster files from its SVGs, run by hand whenever a logo changes, never by a
# build: docs/logo/fattorini.ico, the icon crates/fattorini/build.rs embeds in fattorini.exe, and
# docs/logo/social-preview.png, GitHub's social preview (uploaded by hand, Settings > General). Both are
# committed. Needs resvg alone (`cargo install resvg`).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

OUT="target/logo"
mkdir -p "$OUT"

command -v resvg > /dev/null || { echo "resvg not found: cargo install resvg" >&2; exit 1; }

# The icon's sizes, each rendered from the SVG at its own size rather than downscaled from one.
SIZES=(16 32 48 256)
for size in "${SIZES[@]}"; do
    resvg -w "$size" -h "$size" docs/logo/logo-light-small.svg "$OUT/icon-$size.png"
done

# Each $1, $2... written as one byte, as 16 bits or as 32, lowest byte first. The inner printf writes the
# escapes (\x2a), the outer one their bytes.
bytes() {
    local value
    for value in "$@"; do
        # shellcheck disable=SC2059
        printf "$(printf '\\x%02x' "$value")"
    done
}
words() {
    local value
    for value in "$@"; do
        bytes $((value & 255)) $((value >> 8 & 255))
    done
}
longs() {
    local value
    for value in "$@"; do
        words $((value & 65535)) $((value >> 16 & 65535))
    done
}

# An .ico holding PNGs: a header of 6 bytes, an entry of 16 for each image, then the PNG files as they are.
write_ico() {
    local size length
    # Reserved, the type (1, an icon), how many images.
    words 0 1 "${#SIZES[@]}"
    local offset=$((6 + 16 * ${#SIZES[@]}))
    for size in "${SIZES[@]}"; do
        length="$(stat -c %s "$OUT/icon-$size.png")"
        # Width and height, 256 written as 0; no palette; reserved.
        bytes $((size & 255)) $((size & 255)) 0 0
        # Colour planes, bits a pixel.
        words 1 32
        longs "$length" "$offset"
        offset=$((offset + length))
    done
    for size in "${SIZES[@]}"; do
        cat "$OUT/icon-$size.png"
    done
}
# Written aside and moved whole, so a failure leaves the committed icon as it was.
write_ico > "$OUT/fattorini.ico"
mv "$OUT/fattorini.ico" docs/logo/fattorini.ico

resvg -w 1280 docs/logo/social-preview.svg docs/logo/social-preview.png
echo "written: docs/logo/fattorini.ico, docs/logo/social-preview.png"
