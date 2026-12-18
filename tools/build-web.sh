#!/usr/bin/env bash
# Build the Ohmline web app into dist/ (static files: host anywhere over HTTPS, or localhost).
#   tools/build-web.sh            build
#   tools/build-web.sh --serve    build, then serve on http://localhost:8080
# Needs: rustup target add wasm32-unknown-unknown
#        cargo install wasm-bindgen-cli --version <same as wasm-bindgen in Cargo.lock>
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown
rm -rf dist && mkdir -p dist
wasm-bindgen --target web --no-typescript --out-dir dist --out-name ohmline \
  target/wasm32-unknown-unknown/release/ohmline.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -Oz -o dist/ohmline_bg.wasm dist/ohmline_bg.wasm
fi
cp web/index.html web/manifest.webmanifest dist/
# app icons (installable web app); the .svg sources of the PNGs stay in web/icons too
cp -r web/icons dist/
echo "Web app built in dist/ ($(du -sh dist | cut -f1))"
if [[ "${1:-}" == "--serve" ]]; then
  echo "Serving on http://localhost:8080"
  cd dist && python3 -m http.server 8080
fi
