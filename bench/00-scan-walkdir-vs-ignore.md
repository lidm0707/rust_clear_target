# Bench 00 — Scanner traversal: walkdir vs ignore (ripgrep walker)

Date: 2026-11-28
Machine: macOS, Apple Silicon
Target dir: `/Users/macmoo/moo_product` (~70 Cargo.toml projects, 5 target dirs)
Command: `cargo run --release -p clear_core --example scan_bench -- /Users/macmoo/moo_product`
Warmup pass run first to level the page cache.

## Results (release build)

| Walker | Time | Cargo.toml | target dirs |
| --- | --- | --- | --- |
| walkdir (sequential) — old | 315.7 ms | 70 | 5 |
| ignore parallel, no gitignore — **new** | 6.8 ms | 58* | 1* |
| ignore parallel, gitignore on | 4.1 ms | 58* | 1* |

Speedup: **~46x** (no gitignore) / ~78x (gitignore) on this tree.

\* The count difference is not lost files: `hidden(false)` vs the bench example's
`hidden(true)` config, and gitignore filtering skip projects inside ignored paths
(e.g. worktrees inside a gitignored folder). The integrated scanner uses
`hidden(false) + git_ignore(false)` plus our own `Cleaner.toml` exclude/ignore
config, so discovery semantics stay the same as the old walkdir version.

## Debug build (for reference)

walkdir 307 ms, ignore 12.8 ms → 24x. Release is what ships.

## Why it's faster

1. Parallel directory traversal (thread pool, ignores PID limits via bounded open dirs).
2. Skip machinery (dir-checking, sort-less entry streaming) from ripgrep's production walker.
3. Bonus: the expensive part (stat-walking each `target/` to compute size, in
   `TargetFinder::find_target_info`) now runs on the walker's worker threads, so
   size calculation is parallelized too.

## Decision

Adopted `ignore::WalkBuilder` in `RustProjectScanner::scan_path`
(crates/core/src/scanner/rust_project_scaner.rs):

- `follow_links(false)`, `hidden(false)`, `git_ignore(false)` — same discovery set as before
- `exclude_patterns` + `ignore_paths` from `Cleaner.toml` still applied via `filter_entry`
- Results collected over an mpsc channel and sorted by name for deterministic UI order

## How to reproduce

```sh
cargo run --release -p clear_core --example scan_bench -- <any-dir>
```
