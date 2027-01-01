#!/usr/bin/env bash
# Installs libtorch, PyTorch's C++ library, into the data root's libtorch/ directory, regardless of
# where this script is invoked from. Only the smithy uses it. The data root is the repository's
# gitignored data/.
#
#   bin/libtorch.sh cu132    for a machine that trains: with CUDA, about 4 GB to download
#   bin/libtorch.sh cpu      for a machine without a GPU
#
# PyTorch's CUDA zip holds no DLL of CUDA's own, so cu132 also downloads NVIDIA's archives, the versions
# PyTorch's package asks for, and copies their DLLs beside torch's in lib/: one folder on PATH serves.
#
# Rerunning is safe: `installed` lists what is already in place, which is skipped, and an interrupted
# download resumes. Another version or variant of libtorch replaces the whole directory. Each zip is
# deleted once unpacked.
#
# Never run while a smithy is running: Windows refuses to replace a DLL in use.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DATA_ROOT="$REPO_ROOT/data"
LIBTORCH="$DATA_ROOT/libtorch"
INSTALLED="$LIBTORCH/installed"

# The one version the `tch` crate accepts: the two change together.
VERSION="2.16.0"

TORCH_BASE="https://download.pytorch.org/libtorch"
CUDA_BASE="https://developer.download.nvidia.com/compute/cuda/redist"
CUDNN_BASE="https://developer.download.nvidia.com/compute/cudnn/redist"

# CUDA 13.2.2 and cuDNN 9.28.1.4. Base URL, library, version, SHA-256 as NVIDIA's redistrib_*.json gives it.
NVIDIA=(
    "$CUDA_BASE cuda_cudart 13.2.86 024e0c1055343d9d2a7d35c90fb7695db14cc2f05bb962198eb18b92c73b32be"
    "$CUDA_BASE libcublas 13.4.1.3 bc6f590490134f4dbe29672b72e536c44362cc5f738a0f7e48c8c3c141e9b24a"
    "$CUDA_BASE libcufft 12.2.0.57 ac7fbc47e3ed0954a50c3bb732ccfc60a7c60ae4b8ceb78debda57aa45e4533c"
    "$CUDA_BASE libcurand 10.4.2.66 9d05f9e79c1f124c9fd9e6d7692b59c27ee80a733f74e48bbc7b27283d07797f"
    "$CUDA_BASE libcusolver 12.2.0.11 d94126dc14375b561ccd72203565aa4fe69c3c22bc76fb0bc3ab0fcd7b857aa0"
    "$CUDA_BASE libcusparse 12.7.10.12 863c66a69af8608c55a4ea279790bdcae72190789f49b757bbb7e35ab2251b0a"
    "$CUDA_BASE libnvjitlink 13.2.86 e1e94fbb5bf45c3c148a34febb29ca5546c760ebfe8ceb6ecc949b0a4d836bd9"
    "$CUDA_BASE cuda_nvrtc 13.2.86 c8d4254c51bfa3fa982bd40bf36de9800d4c65211945e8393fbf4c310ef9232a"
    "$CUDA_BASE cuda_cupti 13.2.86 8b91f32f346a9e3d15d8d8fcba3c8fbf5e87c1aec448f0477e88ac36ef0a46b2"
    "$CUDNN_BASE cudnn 9.28.1.4_cuda13 5963a8776803a2c3772a5b71ecbb27cba81977321612f5d794c0468af4e5e66b"
)

# Every request retries a timeout or a transient error 5 times, 30 s apart.
RETRY=(--retry 5 --retry-delay 30)

# Downloads $1 to $2 unless $2 is there: to $2.part, resumed from where it stopped, and renamed only
# once complete.
download() {
    local url="$1"
    local path="$2"

    if [ -f "$path" ]; then
        return
    fi
    echo "Downloading $(basename "$path")"
    curl "${RETRY[@]}" -fL -C - -o "$path.part" "$url"
    mv "$path.part" "$path"
}

is_installed() {
    [ -f "$INSTALLED" ] && grep -qxF "$1" "$INSTALLED"
}

# Installs PyTorch's zip for variant $1. PyTorch publishes no checksum we know of, so the zip is tested
# against its own.
install_torch() {
    local variant="$1"
    local name="libtorch-$VERSION-$variant"
    local zip="$LIBTORCH/$name.zip"

    if is_installed "$name"; then
        echo "$name is installed"
        return
    fi
    # %2B is the + of 2.16.0+cu132.
    download "$TORCH_BASE/$variant/libtorch-win-shared-with-deps-$VERSION%2B$variant.zip" "$zip"
    echo "Testing $name.zip"
    if ! unzip -tq "$zip"; then
        rm -f "$zip"
        echo "libtorch: $name.zip is damaged, and now deleted: run this again" >&2
        exit 1
    fi

    # Whatever another version, another variant or an interrupted run left, `installed` first, so that
    # a half-removed libtorch never passes for a whole one. Downloads stay.
    rm -f "$INSTALLED"
    find "$LIBTORCH" -mindepth 1 -maxdepth 1 ! -name '*.zip' ! -name '*.part' -exec rm -rf {} +

    # The zip's one top folder is libtorch/ itself.
    echo "Unpacking $name.zip"
    unzip -qo "$zip" -d "$DATA_ROOT"
    if [ ! -f "$LIBTORCH/lib/torch_cpu.dll" ]; then
        echo "libtorch: $name.zip did not unpack to $LIBTORCH/lib" >&2
        exit 1
    fi
    echo "$name" > "$INSTALLED"
    rm -f "$zip"
}

# Installs the DLLs of NVIDIA's library $2, version $3, from base URL $1, its zip's SHA-256 being $4.
install_nvidia() {
    local base="$1"
    local library="$2"
    local version="$3"
    local sha256="$4"
    local name="$library-windows-x86_64-$version-archive"
    local zip="$LIBTORCH/$name.zip"

    if is_installed "$name"; then
        echo "$name is installed"
        return
    fi
    download "$base/$library/windows-x86_64/$name.zip" "$zip"
    if [ "$(sha256sum < "$zip" | cut -d ' ' -f 1)" != "$sha256" ]; then
        rm -f "$zip"
        echo "libtorch: $name.zip has another SHA-256 than NVIDIA's list, and is now deleted: run this again" >&2
        exit 1
    fi

    # Every DLL, wherever the archive keeps it, straight into lib/. By full name, from the archive's own
    # list: in Git Bash's unzip a * stops at a /, so '*.dll' finds none in a folder.
    local dlls
    mapfile -t dlls < <(unzip -Z1 "$zip" | grep -i '\.dll$')
    if [ "${#dlls[@]}" = 0 ]; then
        echo "libtorch: no DLL in $name.zip" >&2
        exit 1
    fi
    unzip -jo "$zip" "${dlls[@]}" -d "$LIBTORCH/lib"
    echo "$name" >> "$INSTALLED"
    rm -f "$zip"
}

variant="${1:-}"
case "$variant" in
    cu132 | cpu) ;;
    *)
        echo "usage: bin/libtorch.sh cu132|cpu" >&2
        exit 2
        ;;
esac

mkdir -p "$LIBTORCH"
install_torch "$variant"
if [ "$variant" = cu132 ]; then
    for archive in "${NVIDIA[@]}"; do
        # Word splitting is intended: a line holds four fields, none with a space.
        # shellcheck disable=SC2086
        install_nvidia $archive
    done
fi
echo "libtorch $VERSION ($variant) is in $LIBTORCH"
