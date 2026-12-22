#!/bin/bash
# Builds the Windows packages of the Rust engine, and an archive of its source, from a clean
# checkout of a tag.
#
#   packaging/windows.sh TAG OUTPUT_DIRECTORY
#
# Needs Git Bash, Rust and a network connection for the first build. NAYEEM_NET can give
# the path of the network, otherwise it has to be in src/.
#
# No profile-guided optimization (issue #20): the Rust packages for x86_64-pc-windows-gnu
# have no profiler runtime, and a PGO build for x86_64-pc-windows-gnullvm was not measurably
# faster, 1.001 (0.988 to 1.015) with one thread and 0.996 (0.983 to 1.010) with eight.
# See docs/rust/PGO.md and scripts/rust_pgo.py.

set -euo pipefail

tag=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
cd "$(dirname "$0")/.."

commit=$(git rev-parse HEAD)
[ "$commit" = "$(git rev-parse "$tag^{commit}")" ] || { echo "This is not $tag"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "There are uncommitted changes"; exit 1; }
[ -z "$(ls -A "$out")" ] || { echo "$out is not empty"; exit 1; }

version=$(sed -n 's/^version = "\(.*\)"/\1/p' rust/Cargo.toml | head -1)
[ "$tag" = "v$version" ] || { echo "Cargo.toml has version $version"; exit 1; }
network=$(sed -n 's/.*EvalFileDefaultName "\(.*\)".*/\1/p' src/evaluate.h)
bench=$(git log -100 --format=%B | sed -n 's/^Bench: \([0-9]*\)$/\1/p' | head -1)
stockfish=$(sed -n 's/^- Integrated commit: `\([0-9a-f]*\)`.*/\1/p' docs/UPSTREAM_SYNC.md)
[ -n "$network" ] && [ -n "$bench" ] && [ -n "$stockfish" ]

# A virus scanner can keep a new program open for some seconds
archive() {
    for attempt in 1 2 3 4 5 6; do
        sleep $((attempt * 2))
        (cd "$out" && /c/Windows/System32/tar.exe -a -c -f "$1.zip" "$1") && return
    done
    echo "Could not create $1.zip"
    exit 1
}

package() {
    local kind=$1 flags=$2
    local name="nayeem-$version-windows-x64-$kind"
    # Without the folders of this computer in the program
    export RUSTFLAGS="$flags --remap-path-prefix=$(pwd -W)=nayeem --remap-path-prefix=$(cygpath -m "${CARGO_HOME:-$HOME/.cargo}")=cargo"
    (cd rust && CARGO_TARGET_DIR="target/package-$kind" cargo build --release --locked)
    mkdir "$out/$name"
    cp "rust/target/package-$kind/release/nayeem.exe" Copying.txt AUTHORS "$out/$name/"
    cp "$(cd rust && rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" \
        "$out/$name/Rust-library-licences.html"
    sed "s|@VERSION@|$version|; s|@TAG@|$tag|; s|@NETWORK@|$network|; s|@BENCH@|$bench|" packaging/README-windows.txt |
        sed 's/$/\r/' > "$out/$name/README.txt"
    {
        echo "Package:    $name"
        echo "Commit:     $commit ($tag)"
        echo "Stockfish:  $stockfish"
        echo "Network:    $network"
        echo "Compiler:   $(cd rust && rustc -vV | sed -n '1p;s/^host: //p' | paste -sd' ')"
        echo "Flags:      ${flags:-none}"
        echo "PGO:        none, see docs/rust/PGO.md"
        echo "Command:    packaging/windows.sh $tag"
        echo "Bench:      $bench"
        echo "nayeem.exe: SHA-256 $(sha256sum "$out/$name/nayeem.exe" | cut -c1-64)"
    } | sed 's/$/\r/' > "$out/$name/BUILD.txt"
    "$out/$name/nayeem.exe" bench 2>&1 > /dev/null | grep -E "^Nodes searched +: $bench\s*$"
    archive "$name"
}

package portable ""
package avx2 "-C target-cpu=x86-64-v3"
# The source of the tag. The network is not in it; scripts/net.sh downloads it.
git archive --format=zip --prefix="nayeem-$version/" -o "$out/nayeem-$version-source.zip" "$commit"
cd "$out"
sha256sum -- *.zip | sed 's/ \*/  /' > SHA256SUMS.txt
cat SHA256SUMS.txt
