---
description: Run the Ohmline test suite the way CI does
---

1. On Windows, stop a running app first: `taskkill /IM ohmline.exe /F` (ignore "not found").
// turbo
2. Run `cargo test --bins --examples`.
3. Report the `test result:` lines. If a test fails, show its panic message and fix the cause;
   never skip, ignore or delete a test to make the suite pass.
