---
description: Build and start the Ohmline desktop app
---

1. On Windows, stop a running app first: `taskkill /IM ohmline.exe /F` (ignore "not found").
2. Run cargo from the repository root: `.cargo/config.toml` finds `dlltool` at
   `tools/bin/dlltool.exe` relative to it.
3. Run `cargo run` (add `-- --sheet 2` to open the demo project on sheet 2).
