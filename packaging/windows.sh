#!/bin/bash
# Builds the Windows packages of the Rust engine from a clean checkout of a tag.
#
#   packaging/windows.sh TAG OUTPUT_DIRECTORY
#
# Needs Git Bash, Rust and a network connection for the first build. NAYEEM_NET can give
# the path of the network, otherwise it has to be in src/.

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
stockfish=$(sed -n 's/^- Baseline: `\([0-9a-f]*\)`.*/\1/p' docs/rust/UPSTREAM_LEDGER.md)
[ -n "$network" ] && [ -n "$bench" ] && [ -n "$stockfish" ]

package() {
    local kind=$1 flags=$2
    local name="nayeem-$version-windows-x64-$kind"
    # Without the folders of this computer in the program
    export RUSTFLAGS="$flags --remap-path-prefix=$(pwd -W)=nayeem --remap-path-prefix=$(cygpath -m "${CARGO_HOME:-$HOME/.cargo}")=cargo"
    (cd rust && CARGO_TARGET_DIR="target/package-$kind" cargo build --release --locked)
    mkdir "$out/$name"
    cp "rust/target/package-$kind/release/nayeem.exe" Copying.txt AUTHORS "$out/$name/"
    sed "s|@VERSION@|$version|; s|@TAG@|$tag|; s|@NETWORK@|$network|" packaging/README-windows.txt |
        sed 's/$/\r/' > "$out/$name/README.txt"
    {
        echo "Package:    $name"
        echo "Commit:     $commit ($tag)"
        echo "Stockfish:  $stockfish"
        echo "Network:    $network"
        echo "Compiler:   $(cd rust && rustc -vV | sed -n '1p;s/^host: //p' | paste -sd' ')"
        echo "Flags:      ${flags:-none}"
        echo "Command:    packaging/windows.sh $tag"
        echo "Bench:      $bench"
        echo "nayeem.exe: SHA-256 $(sha256sum "$out/$name/nayeem.exe" | cut -c1-64)"
    } | sed 's/$/\r/' > "$out/$name/BUILD.txt"
    "$out/$name/nayeem.exe" bench 2>&1 > /dev/null | grep -E "^Nodes searched +: $bench\s*$"
    (cd "$out" && powershell -NoProfile -Command "Compress-Archive -Path '$name' -DestinationPath '$name.zip'")
}

package portable ""
package avx2 "-C target-cpu=x86-64-v3"
(cd "$out" && sha256sum ./*.zip | sed 's|\*\./| |; s|  \./|  |' > SHA256SUMS.txt && cat SHA256SUMS.txt)
