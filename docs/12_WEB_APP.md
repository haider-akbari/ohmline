# 12 — Ohmline as a web app

The web app is the same program as the desktop build, compiled to WebAssembly. It runs in
**Chrome or Edge** with nothing to install: open the page and start working.

## One codebase for web and desktop

Both builds compile from the same `src/`, so work done while testing the web app also applies to
the desktop app: editor, rendering, engine, reports, dialogs and menus. Only file access differs:

- Put new code in the shared modules as usual. It must not call `std::fs`, `rfd` or
  `std::process` directly, because those don't exist in the browser.
- When a feature needs files, add both versions side by side: the desktop one behind
  `#[cfg(not(target_arch = "wasm32"))]`, and the web one through `src/web.rs` + `web/fsa.js`
  behind `#[cfg(target_arch = "wasm32")]`.
- CI (`.github/workflows/web.yml`) builds the web app and builds and tests the desktop app on
  Windows for every push and pull request, so a change that breaks either build shows up red.

## Component database stays on the PC

The browser never uploads the library. Ohmline uses the browser's File System Access API:

1. **First visit:** a *Component database* dialog offers **Open Library File…** (pick your
   `library.ohmlib`) or **Save Built-in as File…** (start a new library file from the built-in one).
2. **Every later visit:** Ohmline links the same file again on load. If Chrome asks, one click on
   **Reconnect** allows access. In Chrome, "Allow on every visit" skips even that.
3. Edits made in the Component Editor are written back into that file (**Save**).

*File ▸ Component Database* opens another library file, saves the library (or saves it as a new
file), or unlinks it and goes back to the built-in library.

## Differences from the desktop build

| Desktop | Web |
|---|---|
| Open / Save / Save As | Same. Save writes back into the opened `.ohm` file. |
| Export PDF to a file | Downloads the PDF, or opens it in a new tab if "Open the PDF file after exporting" is ticked. |
| Lists as CSV into a folder | Same: you pick a folder and the CSV files are written into it. |
| Exit | Not offered: close the tab. Closing with unsaved changes asks first. |
| Windows UI fonts (Tahoma…) | egui's built-in fonts. |

## Build and run

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130   # same version as wasm-bindgen in Cargo.lock
tools/build-web.sh --serve                         # builds dist/ and serves http://localhost:8080
```

`dist/` holds static files only. Host them on any HTTPS server (the browser allows file access
only on HTTPS or `localhost`). The `Web app` GitHub workflow builds `dist/` on every push and can
publish it to GitHub Pages from `main`. In Settings ▸ Pages, set **Source** to **GitHub Actions**:
with "Deploy from a branch", GitHub publishes the raw repository and the site answers 404.

## Code layout

- `web/fsa.js`: browser side, with file pickers, the remembered library handle (IndexedDB),
  in-place writes, downloads, and the leave-page guard.
- `src/web.rs`: Rust side. Browser requests finish asynchronously, so their results are queued
  and `App::poll_web` applies them at the start of the next frame.
- Desktop-only code (`rfd` dialogs, `std::fs`) is behind `#[cfg(not(target_arch = "wasm32"))]`.
