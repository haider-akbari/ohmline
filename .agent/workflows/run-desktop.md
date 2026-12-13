---
description: Build and start the Ohmline desktop app
---

1. On Windows, stop a running app first: `taskkill /IM ohmline.exe /F` (ignore "not found").
2. If the Windows build fails at the link step about `dlltool`, fix the absolute path in
   `.cargo/config.toml` so it points at this checkout's `tools/bin/dlltool.exe`.
3. Run `cargo run` (add `-- --sheet 2` to open the demo project on sheet 2).
