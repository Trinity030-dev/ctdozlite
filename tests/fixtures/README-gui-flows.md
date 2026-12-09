# GUI flow regressions

Cargo runs these 33 GUI flow scenarios through the `gui_flow_regressions_are_cargo_discovered` unit test in `src/gui.rs`. The wrapper starts the same test executable in a child process, passes it a temporary data directory, and runs the scenarios serially. `data_dir::initialize` changes the process-wide current directory, so the child keeps that state away from other tests in the parent process. Normal `cargo test --locked` includes the wrapper automatically.

The named scenarios are marked ignored in the parent test harness because the wrapper runs them in the isolated child. Keep the wrapper's expected test count in sync when adding or removing scenarios. To run the GUI suite alone, use:

```powershell
cargo test --locked --lib gui_flow_regressions_are_cargo_discovered -- --nocapture
```

The suite uses an egui context without a native window, synthetic accounts and conversations, and an in-memory command receiver instead of starting network workers. It sends real `GuiEvent` values through `check_events`, exercises GUI state transitions and worker commands, checks SQLite-backed drafts, injects a real SQLite query failure, and clicks rendered egui controls with pointer events. The voice recorder fixture supplies synthetic PCM without opening a microphone.

These tests do not log in to Zalo, send network requests, access an OS audio device, or prove camera behavior. The data directory and all message IDs, paths, and PCM samples are temporary and synthetic.
