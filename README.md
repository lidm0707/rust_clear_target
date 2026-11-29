# rust_clear_target

Find and clean stale Rust `target/` directories across your machine — with a terminal UI, a desktop GUI, and a fast parallel scanner core.

## Features

- **Parallel project scanner** — walks your filesystem with `ignore::WalkBuilder` (multi-threaded, respects `.gitignore`), finds every Rust project and its `target/` directory.
- **Stale detection** — flags projects by last-access time (`lastseen` days, default 7, configurable in `Cleaner.toml`).
- **Dry-run by default** — nothing is deleted until you explicitly confirm; toggle between dry-run and live mode from the UI (`d`).
- **Interactive TUI** (`clear_tui`) — browse found projects with size/access info, multi-select, confirm, clean.
- **GUI** (`clear_gui`) — same engine behind a desktop window.
- **Configurable** — ignore paths, dry-run, verbosity, and staleness threshold via `Cleaner.toml` (see `Cleaner.toml.example`).

## Screenshots

### Scanning (animated, runs in background at startup)

![TUI scanning](assets/tui_scanning.png)

### Browsing found projects

Each entry shows the project name, path, `target/` size and last-access time. 🔴 = stale, 🟢 = recently used.

![TUI browse](assets/tui_browse.png)

### Select & confirm

`Space` selects projects, `Enter` asks for confirmation (`y/N`). Dry-run is on by default — the status bar always shows what would be freed.

![TUI confirm](assets/tui_confirm.png)

### Desktop GUI (gpui-kit)

Same engine behind a native window — sortable project table, stale badges, dry-run badge, select/clean toolbar. Captured headlessly in Docker with Xvfb (see `docker/`).

![GUI](assets/gui_main.png)

### Scanner benchmark

Sequential `walkdir` vs parallel `ignore` walker, measured over a real workspace tree:

![Scanner benchmark](assets/bench_scan.png)

The parallel scanner with gitignore support is **~70x faster** than a sequential walk on this machine.

## Usage

```sh
# Terminal UI
cargo run --release -p clear_tui

# Desktop GUI
cargo run --release -p clear_gui

# Scanner benchmark
cargo run --release -p clear_core --example scan_bench -- <root-dir>
```

### Keys (TUI)

| Key | Action |
|---|---|
| `↑` / `↓` | Navigate projects |
| `Space` | Select / deselect project |
| `Enter` | Confirm deletion of selected targets (asks `y/N`) |
| `y` / `n` | Confirm or cancel |
| `d` | Toggle dry-run / live mode |
| `r` | Back to selection |
| `q` | Quit |

## Configuration

Copy `Cleaner.toml.example` to `Cleaner.toml` and adjust:

```toml
[ignore]
paths = []            # directories to skip while scanning

[settings]
dry_run = false       # true = show what would be deleted (recommended)

[access]
lastseen = 30         # days before a target dir counts as stale
```

## Workspace layout

| Crate | Description |
|---|---|
| `crates/core` | Scanner + cleaner engine (`clear_core`) |
| `crates/tui` | Terminal UI (`clear_tui`) |
| `crates/gui` | Desktop GUI (`clear_gui`) |
