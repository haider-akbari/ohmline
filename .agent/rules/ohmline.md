---
trigger: always_on
---

# Ohmline workspace rules

Read and follow [AGENTS.md](../../AGENTS.md) at the repository root before changing code. In short:

- Rust + egui; one codebase for the desktop app and the web (wasm) app – keep both building.
- Test with `cargo test --bins --examples` before you push; build the web app with
  `bash tools/build-web.sh`.
- Never commit user or third-party drawings/documents (`.e3s`, their PDFs, vendor PDFs,
  `../reference/`), never run `cargo fmt`, never claim a check you did not run.
- Work on a branch and open a pull request; do not push to or merge into `main` unless asked.
- Dialogs use `crate::dialog::Dialog::new`, never `egui::Window`; edits start with
  `self.checkpoint()` and end with `self.project.touch()`.
