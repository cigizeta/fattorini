#!/usr/bin/env bash
# Renders the logo's raster files from its SVGs, run by hand whenever a logo changes, never by a
# build: docs/logo/fattorini.ico, the icon crates/fattorini/build.rs embeds in fattorini.exe, and
# docs/logo/social-preview.png, GitHub's social preview (uploaded by hand, Settings > General). Both are
# committed. Needs resvg (`cargo install resvg`) and Pillow in the .fattorini venv, which this
# activates itself when it is not already active.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

# Activates this repo's own .fattorini venv, for this script's process alone, unless it is already
# the active one (VIRTUAL_ENV may be a C:\ path while REPO_ROOT is /c/..., so both are compared in
# the Unix form). The activate script is not written for `set -u`, hence the pause.
active_venv="${VIRTUAL_ENV:-}"
if [ -n "$active_venv" ]; then
    active_venv="$(cygpath -u "$active_venv")"
fi
if [ "$active_venv" != "$REPO_ROOT/.fattorini" ]; then
    ACTIVATE="$REPO_ROOT/.fattorini/Scripts/activate"
    if [ ! -f "$ACTIVATE" ]; then
        echo "logo.sh: no $ACTIVATE -- see DEV.md's \"Setting up a machine\" section" >&2
        exit 1
    fi
    set +u
    # shellcheck disable=SC1090
    source "$ACTIVATE"
    set -u
fi
OUT="target/logo"
mkdir -p "$OUT"

command -v resvg > /dev/null || { echo "resvg not found: cargo install resvg" >&2; exit 1; }
python -c "import PIL" 2> /dev/null || { echo "Pillow not found: with the .fattorini venv active, uv pip install pillow" >&2; exit 1; }

# The icon's sizes, each rendered from the SVG at its own size rather than downscaled from one.
SIZES=(16 32 48 256)
for size in "${SIZES[@]}"; do
    resvg -w "$size" -h "$size" docs/logo/logo-light-small.svg "$OUT/icon-$size.png"
done
python - "$OUT" docs/logo/fattorini.ico "${SIZES[@]}" <<'EOF'
import sys
from PIL import Image

out, ico, sizes = sys.argv[1], sys.argv[2], [int(s) for s in sys.argv[3:]]
images = [Image.open(f"{out}/icon-{s}.png").convert("RGBA") for s in sizes]
# The largest is the base; the others are given as they are, so Pillow resamples none of them.
images[-1].save(ico, format="ICO", sizes=[(s, s) for s in sizes], append_images=images[:-1])
EOF

resvg -w 1280 docs/logo/social-preview.svg docs/logo/social-preview.png
echo "written: docs/logo/fattorini.ico, docs/logo/social-preview.png"
