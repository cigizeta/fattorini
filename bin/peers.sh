#!/usr/bin/env bash
# Clones the peer engines, each pinned at a release tag, into fattorini-peers/ beside this
# repository, regardless of where this script is invoked from. Peers are read, never edited: they show
# how other engines solve the problems Fattorini faces.
#
# Each peer is a shallow clone (--depth 1) of one tag, never of a branch, so a peer changes only when
# its tag in the list below changes. Rerunning is safe: a peer already at its tag is skipped, and a
# peer at another tag is moved to the listed one. Nothing is ever deleted: a peer dropped from the
# list stays on disk until removed by hand.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PEERS_ROOT="$(dirname "$REPO_ROOT")/fattorini-peers"

# name, tag, URL.
PEERS=(
    "Tony 2.1 https://github.com/cturan/Tony.git"
    "Stockfish sf_19 https://github.com/official-stockfish/Stockfish.git"
    "gaiachess v4.5.1 https://github.com/jromang/gaiachess.git"
    "Reckless v0.9.0 https://github.com/codedeliveryservice/Reckless.git"
    "Ethereal v14.00 https://github.com/AndyGrant/Ethereal.git"
)

# Clones $3 at tag $2 into $PEERS_ROOT/$1, or moves an existing clone to tag $2.
init_peer() {
    local name="$1"
    local tag="$2"
    local url="$3"
    local directory="$PEERS_ROOT/$name"

    if [ ! -d "$directory/.git" ]; then
        echo "Cloning $name at $tag"
        git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$tag" "$url" "$directory"
        return
    fi

    if [ "$(git -C "$directory" describe --tags --exact-match 2>/dev/null || true)" = "$tag" ]; then
        echo "$name is at $tag"
        return
    fi

    echo "Moving $name to $tag"
    git -C "$directory" fetch --quiet --depth 1 origin tag "$tag"
    git -C "$directory" -c advice.detachedHead=false checkout --quiet "$tag"
}

mkdir -p "$PEERS_ROOT"
for peer in "${PEERS[@]}"; do
    # Word splitting is intended: a line holds three fields, none with a space.
    # shellcheck disable=SC2086
    init_peer $peer
done
