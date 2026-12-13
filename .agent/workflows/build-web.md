---
description: Build (and optionally serve) the Ohmline web app
---

1. Make sure the wasm target is installed: `rustup target add wasm32-unknown-unknown`.
2. Make sure `wasm-bindgen --version` matches the `wasm-bindgen` version in `Cargo.lock`; if not,
   `cargo install wasm-bindgen-cli --version <that version> --locked`.
// turbo
3. Run `bash tools/build-web.sh` (Git Bash on Windows). The app is written to `dist/`.
4. To try it, run `bash tools/build-web.sh --serve` and open http://localhost:8080.
