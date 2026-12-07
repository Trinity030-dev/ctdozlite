# Scheduler release retry benchmark

Measured offline on 2026-12-07 (Asia/Saigon). When a claimed message cannot be
released after an account switch, the new queue restores it on a later tick.
All 200 injected failures recovered after the database accepted writes again;
the previous implementation left all 200 messages in `sending`.

## Environment and dataset

- Windows 11 Pro, version 10.0.26300, x86_64; NTFS local filesystem.
- AMD Ryzen 9 8945HX, 16 cores / 32 logical processors; 15.3 GiB physical RAM.
- Rust 1.100.0 (`0ef1bc386`, 2026-11-09), bundled SQLite 3.46.0.
- Standalone harness compiled with `rustc -C opt-level=2`, using the application's
  cached debug dependency libraries. No Cargo build or network requests occurred.
- Six isolated synthetic SQLite files: one file per scenario and variant. Each
  contained 100 future messages and one target message, with no account credentials
  or user data. WAL mode was enabled, matching the history store.
- Each scenario used 20 warmup iterations and 200 measured iterations per variant.
  Before/after order alternated each iteration. Samples were sequential; the Tokio
  runtime used two worker threads and a maximum of four blocking threads.

## Compared paths

**Before:** the production scheduler module from commit `e527b95`. A rejected
claim is released once; an update failure is not retained for a later tick.

**After:** the production scheduler module with `ScheduledClaimReleases`, original
row fingerprints, existing-database-only opens, and connection PRAGMAs. The harness
used the same queue clone and `spawn_blocking` boundary as the worker. Dispatch
identity symbols were inert stubs because these measurements exercise SQLite
polling/release paths, not network dispatch or account authentication.

The measured scheduler source snapshot had SHA-256
`2f80a7c518a5d65c136447e8d688a2ac098f80c15d82dfbd433660f146b097c5`.

## Results

All latency columns are milliseconds. Percentiles use the nearest-rank method.

| task | variant | iterations | min_ms | avg_ms | p50_ms | p95_ms | p99_ms |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| idle_due_poll | before | 200 | 0.312800 | 0.338171 | 0.327300 | 0.385800 | 0.567600 |
| idle_due_poll | after | 200 | 0.312700 | 0.338250 | 0.327200 | 0.391100 | 0.454600 |
| release_one_unstarted_claim | before | 200 | 4.649700 | 8.641663 | 8.367200 | 11.057200 | 12.714500 |
| release_one_unstarted_claim | after | 200 | 3.739600 | 6.548187 | 6.149000 | 9.220600 | 9.769000 |
| failed_release_then_next_tick | before | 200 | 6.333100 | 8.340345 | 8.320500 | 9.748700 | 10.412700 |
| failed_release_then_next_tick | after | 200 | 6.704300 | 9.863777 | 9.795100 | 12.808500 | 13.654700 |

| Outcome | before | after |
| :--- | ---: | ---: |
| Successful release restored the target row to `pending` | 200 / 200 | 200 / 200 |
| Failed release restored the target row after writes recovered | 0 / 200 | 200 / 200 |

The idle queue check introduced no material difference in this run. Successful
releases were faster here because the new connection explicitly applies
`synchronous=NORMAL`, while the old scheduler connection used SQLite's default
synchronous setting. This result is specific to this filesystem and build.

The failure scenario performs additional recovery work in the new implementation;
its median measured work increased by 1.475 ms while restoring the stranded row.

## Method and limits

1. `idle_due_poll`: query for due messages before the target's deadline. The new
   variant first checks that the release queue is empty, so it does not start a
   blocking task or open an extra database.
2. `release_one_unstarted_claim`: mark the target row `sending` outside the timed
   region. Measure the old direct release against queuing and processing the new
   targeted release in `spawn_blocking`. Verify the final state is `pending`.
3. `failed_release_then_next_tick`: install a SQLite trigger that raises `FAIL`
   for `sending` to `pending` updates. Measure the failed release, remove the
   trigger outside the timed region, then measure the next tick's work. The old
   path only queries due `pending` rows and leaves the target `sending`; the new
   path retries its retained claim and restores it to `pending`.

Database setup, resetting target state, trigger installation/removal, and final
state queries were excluded. The failure timing is the sum of its two timed
phases. It does not simulate prolonged database locks or filesystem failure.

The scheduler retains its two-second cadence. A queued release first runs on the
next tick, and another failed attempt waits for a later tick; these timer waits
are excluded from the latency table. This is a local storage microbenchmark, not
an end-to-end delivery or UI responsiveness measurement.

The scratch harness, compiler arguments, and raw CSV were kept in the working
chat's `work/scheduler-benchmark/` directory. Functional regression coverage is in
[`scheduled_account_download_regressions.rs`](../../tests/scheduled_account_download_regressions.rs).
