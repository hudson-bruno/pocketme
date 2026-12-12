#!/bin/sh
# Builds the web board: the console and the games as one WebAssembly
# program, and the page around it, into one folder ready to serve.
#
#   boards/web/build.sh [OUT]      (default: target/web-site at the root)
#
# Needs only the pinned Rust (1.99.0) with its wasm32-unknown-unknown
# target (boards/web/rust-toolchain.toml); no wasm-bindgen, no npm. The
# page loads the program with fetch, so serve the folder over http (a
# file:// page cannot load it), for example:
#
#   python3 -m http.server -d target/web-site 8000
#
# then open http://localhost:8000/ (sound needs localhost or https).
# CARGO_TARGET_DIR is followed (boards/desktop/check.sh sets it).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=${1:-$root/target/web-site}

cd "$root"
# Paths in the program (panic messages name their source file) say
# pocketme/..., rust/... and ~/... instead of this computer's folders and
# user name: the site is public. (The chip build trims them with
# -Ztrim-paths, which needs nightly; the web build uses the pinned
# stable Rust, so it remaps them. With several matches the last wins.)
sysroot=$(rustc +1.99.0 --print sysroot)
sep=$(printf '\037')
CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=~$sep--remap-path-prefix=$sysroot=rust$sep--remap-path-prefix=$root=pocketme"
export CARGO_ENCODED_RUSTFLAGS
cargo +1.99.0 build --offline --locked -p web-board \
    --target wasm32-unknown-unknown --profile web
wasm=${CARGO_TARGET_DIR:-$root/target}/wasm32-unknown-unknown/web/web_board.wasm

mkdir -p "$out"
cp "$wasm" "$out/pocketme.wasm"
cp "$here/web/index.html" "$here/web/pocketme.js" "$here/web/audio-worklet.js" "$out/"
if grep -q -a -F "$HOME" "$out/pocketme.wasm"; then
    echo "web: pocketme.wasm still holds a local path" >&2
    exit 1
fi
size=$(wc -c < "$out/pocketme.wasm")
echo "web: $out (pocketme.wasm $size bytes)"
