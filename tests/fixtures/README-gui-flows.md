# Offline GUI flow regressions

Run the 32 tests in a new disposable source copy, using the same native Rust build
environment as `cargo test`. The following PowerShell commands use native file
copy, a checked-in static patch, and Cargo directly. Run them from the repository:

```powershell
$guiRepo = (Get-Location).Path
$guiScratch = Join-Path $env:TEMP ('ctdoz-gui-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path "$guiScratch/crate/tests/fixtures" -Force | Out-Null
foreach ($part in @('src', 'vendor', 'packaging', '.cargo')) {
    Copy-Item -LiteralPath "$guiRepo/$part" -Destination "$guiScratch/crate" -Recurse
}
foreach ($part in @('Cargo.toml', 'Cargo.lock', 'build.rs')) {
    Copy-Item -LiteralPath "$guiRepo/$part" -Destination "$guiScratch/crate"
}
Copy-Item -LiteralPath "$guiRepo/tests/fixtures/gui_flows.rs.inc", "$guiRepo/tests/fixtures/gui_audio.rs.inc" -Destination "$guiScratch/crate/tests/fixtures"
$manifest = Get-ChildItem "$guiScratch/crate/src" -Filter *.rs -Recurse |
    Sort-Object FullName | ForEach-Object {
        [ordered]@{
            path = $_.FullName.Substring(("$guiScratch/crate/").Length).Replace('\', '/')
            sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }
$manifest | ConvertTo-Json | Set-Content "$guiScratch/source-manifest.json" -Encoding utf8
git -C "$guiScratch/crate" apply --check "$guiRepo/tests/fixtures/gui-isolation.patch"
if ($LASTEXITCODE -ne 0) { throw 'Constructor isolation patch no longer matches source' }
git -C "$guiScratch/crate" apply "$guiRepo/tests/fixtures/gui-isolation.patch"
if ($LASTEXITCODE -ne 0) { throw 'Constructor isolation patch failed' }
New-Item -ItemType Directory -Path "$guiScratch/synthetic-data" | Out-Null
$env:CTDOZ_GUI_FLOW_DATA = "$guiScratch/synthetic-data"
Set-Location "$guiScratch/crate"
(Get-Item -LiteralPath src/lib.rs).LastWriteTimeUtc = [DateTime]::UtcNow
cargo test --locked -j 1 --lib gui_flow_regressions -- --test-threads=1 --nocapture *> "$guiScratch/cargo.log"
$guiTestExit = $LASTEXITCODE
Get-Content "$guiScratch/cargo.log" -Tail 40
if ($guiTestExit -ne 0) { throw "GUI regressions failed: $guiTestExit" }
```

For the local Windows Opus Debug CRT workaround used during PR #268 verification,
add `--config profile.dev.package.audiopus_sys.opt-level=1` before `--lib`.
Build outputs follow the usual `CARGO_TARGET_DIR` setting. When sharing a target
directory between source copies, serialize Cargo invocations, update the copied
`src/lib.rs` timestamp as above, and verify the log's `Compiling ctdozlite` path and
`running 32 tests` line. The result must show 32 passed, 0 failed, and 0 ignored.

`gui-isolation.patch` changes only constructor integration in the disposable copy:
an egui-only context replaces eframe's native-window context, and network worker,
settings writer, tray and native-window hook startup are omitted. It includes the
checked-in fixtures at module scope. A synthetic recorder supplies PCM without
opening a microphone. The event handlers, draft logic, account-switch methods,
schedule modal and workspace rendering are the production implementations. The
real source and its visibility remain unchanged; no source rewriting runner is
needed. `git apply --check` detects drift in every isolation hunk.

`gui_flows.rs.inc` sends actual `GuiEvent`s through the app's event channel, invokes
`check_events`, injects a real SQLite query failure, and activates the real Cancel
button through headless egui pointer events. Round-trip account tests capture the
real GUI switch command, run the worker's production draft persistence function in
command order, and inject the resulting account snapshot. This checks the GUI/IPC
boundary without logging in to Zalo. It does not run the full worker switch arm,
exercise network requests, test an OS audio device, or prove camera behavior.

All IDs, message text, paths and PCM samples are synthetic. The fixture initializes
`--data-dir` from `CTDOZ_GUI_FLOW_DATA` before constructing the GUI, directing every
database/settings/session path into scratch storage. Keep the source manifest and
Cargo log for review. This supplemental suite needs no desktop display and adds
no production test hooks; normal `cargo test --locked` remains required separately.

For a regression proof, apply a small reviewable static patch restoring the
specific old behavior only in a disposable copy, then rerun the affected Cargo
test filter without changing its assertions. An expected runtime assertion failure
is red evidence; a compiler failure is not. Both forward-button tests render an
initial egui layout frame before locating and clicking the real submit control.
