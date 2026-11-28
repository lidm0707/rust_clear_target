# GUI (gpui-kit) — macOS Install Guide

The GUI app lives in `crates/gui` and uses [gpui-kit](https://gpui-kit.com) (v0.11) — one dependency that bundles GPUI, GPUI Base, GPUI Component and default assets.

## 1. Prerequisites

### Xcode Command Line Tools (required)

GPUI links against Apple's Metal / AppKit frameworks, which ship with Xcode CLT.

```sh
xcode-select --install
# if already installed but broken (e.g. after a macOS upgrade):
sudo rm -rf /Library/Developer/CommandLineTools && xcode-select --install
```

Verify:

```sh
xcode-select -p   # should print /Library/Developer/CommandLineTools
```

> Optional: full Xcode from the App Store also works, CLT is enough for building.

### Rust (stable, edition 2024 capable)

```sh
rustup install stable
rustup default stable
rustc -V   # 1.85+ needed for edition 2024
```

## 2. Run the apps

From the repo root:

```sh
# GUI app
cargo run -p clear_gui

# TUI app (unchanged behavior)
cargo run -p clear_tui

# everything
cargo build
```

First build of gpui-kit takes a few minutes (it pulls in the whole GPUI stack). Subsequent builds are incremental.

## 3. If the build fails on macOS

| Error | Fix |
| --- | --- |
| `xcrun: error: invalid active developer path` | Re-run `xcode-select --install` (or re-install CLT after macOS upgrades) |
| `CoreFoundation.h` / `Metal.h` not found | CLT missing — see step 1 |
| linker `ld: unknown option` | Ensure installed rust target matches your Mac: `rustup target add aarch64-apple-darwin` (Apple Silicon) or `x86_64-apple-darwin` (Intel) |
| crate version conflicts | `cargo update -p gpui-kit` inside the workspace |

## 4. Run as a normal macOS app (optional)

```sh
cargo build --release -p clear_gui
./target/release/clear_gui
```

The binary opens a real AppKit window. To make a double-clickable `.app` bundle later, use [`cargo-bundle`](https://github.com/burtonageo/cargo-bundle) or a hand-written `Info.plist` — not needed for development.

## 5. Project layout after the workspace split

```
rust_clear_target/
├── Cargo.toml          # workspace root (members: core, tui, gui)
├── Cleaner.toml.example
├── docs/
│   └── gui-install-macos.md
└── crates/
    ├── core/           # clear_core: config, scanner, cleaner, util (format_bytes)
    ├── tui/            # clear_tui: ratatui terminal UI
    └── gui/            # clear_gui: gpui-kit windowed app
```

Shared logic (scanning, config, cleaning) lives only in `clear_core`; both UIs consume it via `clear_core::…` paths, so behavior stays in sync.

## 6. Testing the GUI

There is no Playwright for Rust GUIs yet. Options for `clear_gui`, from lightest to heaviest:

1. **Logic tests (works today)** — `cargo test -p clear_gui`. The view data (`build_summary`) is a pure function, so we assert on it directly. Keep more of the GUI as pure functions mapping state → strings and test those.
2. **gpui-kit `test-support` feature (headless UI tests, like a headless browser)** — provides `#[gpui_kit::test]`, `TestAppContext`, and element queries via `.test_support()` on elements. **Currently broken from crates.io**: enabling it requires `gpui-pre-bench-metrics =0.3.14`, which was never published (candidates stop at 0.3.13). When gpui-kit publishes the missing crate, add:

   ```toml
   [dev-dependencies]
   gpui-kit = { version = "0.11.0", features = ["test-support"] }
   ```

   and tests like:

   ```rust
   #[gpui_kit::test]
   fn window_mounts_headlessly(cx: &mut TestAppContext) {
       cx.run_on_main(|cx| {
           assert!(gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
               cx.new(|_| CleanerGui { summary: "test".into() })
           })
           .is_ok());
       });
   }
   ```

   (kept as history in git — re-enable when the crate is published)
3. **Real-window E2E via macOS Accessibility (closest to Playwright)** — GPUI exposes a full accessibility tree (AccessKit), so the running app can be driven externally:

   ```sh
   cargo run -p clear_gui &
   sleep 2
   osascript -e 'tell application "System Events" to get name of every window of (first process whose name is "clear_gui")'
   ```

   For real click/type automation use XCUITest (via an `.app` bundle) or [hammerspoon](https://www.hammerspoon.org/). Accessibility buttons/labels come from the GPUI elements' `id()`/labels.

Recommendation: keep business logic in `clear_core` (unit-testable), assert view strings with plain `#[test]`, and defer E2E until gpui-kit ships `test-support` or you need XCUITest-level coverage.

## 7. gpui-kit API quick reference (used in `crates/gui/src/main.rs`)

```rust
use gpui_kit::*;                      // = gpui (div, rgb, Window, Context, Render, …)
gpui_kit::application().run(|cx| {    // open the platform
    gpui_kit::init(cx);               // init enabled layers (component, assets)
    gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
        cx.new(|_| MyApp)             // root view
    });
});
```

Components are under `gpui_kit::component::…` (e.g. `component::label::Label`). Docs: <https://docs.rs/gpui-kit>.
