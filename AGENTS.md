# Ohmline – guide for coding agents

Ohmline is an electrical schematic CAD (in the spirit of Zuken E³) written in Rust with
egui/eframe. One codebase builds a **desktop app** (Windows) and a **web app** (wasm, GitHub
Pages). Every change must work in both.

This file is read by Antigravity, Claude Code and other agents. Keep it current; the details
live in `docs/` (start with [`docs/HANDOVER.md`](docs/HANDOVER.md) for the current state and
next steps, then [`docs/GAP_AND_AUDIT_LOG.md`](docs/GAP_AND_AUDIT_LOG.md), the one register of every gap,
bug and audit finding with its status).

## Hard rules

- **Never commit drawings or documents from the user or third parties**: `.e3s` projects, their
  PDF exports, customer drawings, vendor (e.g. Schneider) PDFs, `../reference/`. Keep test inputs
  you make yourself outside the repo too. The DACI frames already in `src/frames_daci*` may stay.
- **Never run `cargo fmt`** – the code is hand-formatted; a format run rewrites every file.
- **Never claim a check you did not run.** Say what you ran: a test, a trace (read the code) or
  the app (tried in a running build).
- Work on a branch and open a pull request; do not push to `main` and do not merge unless the
  user asks. Do not force-push.
- No stray files in the repository root; screenshots and scratch files go outside the repo.
- Arial is the default drawing font.
- Use this link to understand and take idea on functions and feature implementation. https://www.zuken.com/doc/e3/series/en/Content/reference/welcome/welcome_help.htm

## Build, run, test

| What | Command |
|---|---|
| Tests (what CI runs) | `cargo test --bins --examples` |
| Desktop app | `cargo run` (`--sheet 2` opens the demo on sheet 2) |
| Web app | `bash tools/build-web.sh` → `dist/`; `bash tools/build-web.sh --serve` serves on http://localhost:8080 |
| Model/PDF without UI | `cargo run --example schematic_audit` |

- Web build needs `rustup target add wasm32-unknown-unknown` and `wasm-bindgen-cli` at the
  **same version as `wasm-bindgen` in `Cargo.lock`**. On Windows run the script from Git Bash.
- Windows GNU toolchain: `.cargo/config.toml` points `dlltool` at `tools/bin/dlltool.exe`
  relative to the repository root, so run `cargo` from the root.
- Stop a running `ohmline.exe` before building on Windows (`taskkill /IM ohmline.exe /F`), or the
  link fails on the locked exe.
- E³ import checks against a real project (kept outside the repo):
  `E3S_FILE=path/to/project.e3s cargo test --bins g36_ -- --ignored --nocapture`.
- CI (`.github/workflows/web.yml`) runs the tests and the web build on Ubuntu for every PR and
  `main`; docs-only changes (`docs/**`, `*.md`) start no run. `main` deploys to GitHub Pages
  **password protected**: `tools/build_locked_web.js` encrypts `dist/` (AES-256-GCM, key from the
  `SITE_PASSWORD` Actions secret) into `site/`, whose page asks for the password and starts the app
  from memory. Without the secret nothing is published. Local `tools/build-web.sh` stays unlocked.
- The Windows `ohmline.exe` is built only on request: Actions ▸ "Desktop release (Windows)" ▸
  Run workflow. The version counts up by itself (last release's patch + 1, or the Cargo.toml
  version when that is higher; a typed version overrides). It is published as GitHub Release
  `v<version>` and the older releases and tags are deleted; the app's Messages show the version.
- egui only repaints on input: in a headless browser, move or click before a screenshot, and
  leave ~1 s between clicks (two quick clicks anywhere count as a double-click).

## Code map

| File | What lives there |
|---|---|
| `model.rs` | Project data and edits: sheets, devices, gates (placed symbols), nodes, wires, fields, shapes, texts, `assign_area`, `symbol_in_way` |
| `engine.rs` | Connectivity (potentials, wire nets), cross-references, numbering, checks; most **tests** |
| `render.rs` | Drawing to screen and PDF through the `Pen` trait (`draw_sheet`) |
| `app.rs` | App state, selection, hit-testing, file commands, screen pen (`EguiPen`); app tests |
| `input.rs` | Keys and mouse tools (select, connection `C`, place, paste, move) |
| `dialogs.rs`, `devprops.rs`, `dialog.rs` | Property dialogs, Device Table; `Dialog` window – **use `crate::dialog::Dialog::new`, never `egui::Window`** |
| `menus.rs`, `panels.rs`, `trees.rs` | Menus, toolbars, Component/Preview/Messages panes, Sheets/Devices trees |
| `e3s.rs`, `e3s_export.rs` | E³ `.e3s` import and export |
| `dxf.rs`, `dxfwiz.rs` | DXF parser and the DWG/DXF Options import wizard |
| `reports.rs`, `listpages.rs` | Lists (BOM, devices, terminals, connections) and report sheets |
| `web.rs` | Browser glue (file pickers, downloads, autosave); `web/` holds `index.html` and `fsa.js` |

## Conventions

- Every edit calls `self.checkpoint()` first (undo) and ends with `self.project.touch()`.
- Log user-visible results like E³'s Messages window: `self.log("I - …")`, `"W - …"`, `"E - …"`.
- Platform-specific code is gated with `#[cfg(target_arch = "wasm32")]` /
  `#[cfg(not(target_arch = "wasm32"))]`; keep both sides compiling.
- New behaviour gets a test (`src/engine.rs` or the `tests` module of `src/app.rs`) named after
  what it checks; run the whole suite before you push.
- Gap/bug IDs (G-, B-, N-, R-, U-, W-numbers) from `docs/GAP_AND_AUDIT_LOG.md` go in commit messages;
  update the row when you fix one.
- Commit messages: a short summary line, then what changed and why.
