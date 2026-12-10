# KEMXTRI Studio

Offline Windows desktop app for producing wristband print sheets. Import artwork, prepare generated or imported codes, lay out the canvas, and generate print-ready PDFs — reprints stay identical, sheet for sheet. No account, no server; all data stays on the PC in `%APPDATA%\KEMXTRI Studio`.

## Quick start

Requires Windows 10/11 and Rust 1.100.0 (MSVC), pinned in `rust-toolchain.toml`.

```bash
cargo run                                      # default member: the GPUI shell (app/)
cargo build --release -p kemxtri-studio        # portable exe with embedded app icon
```

## Workspace

```text
app/                 GPUI shell — binary crate `kemxtri-studio`
crates/
  host/              shared host: startup, storage, state, workflows
  kernel/            units, geometry, color, ids, clock
  engine/            PDF compose/inspect, raster, QR, glyphs
  artwork/ dataset/ merge/ projects/ export/   domain modules
  project-file/      .kemxtri containers, migrations
  production/        numbering/QC/shipping rules (library only, not wired in)
```

The shell is native GPUI (GPUI Kit 0.13) — no WebView, no IPC. Domain crates stay framework-free; `crates/host` composes them and the app owns startup, window, and views.

## Data

Everything lives in `%APPDATA%\KEMXTRI Studio`: `kemxtri.db` (SQLite), `settings.json`, imported `assets/`, daily `backups/` (newest 14 kept), and `logs/`. A single project moves between PCs as a `.kemxtri` file (Export… / Import…): codes merge into the local registry, never replaced, so reprints after an import match the original print.

Set `KEMXTRI_DATA_DIR` to use a different data folder. Keep it local to the operator account.

## Development

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked -j 1
```

### Live preview

GPUI hot reload is enabled (`hot-reload` feature). Install the Dioxus CLI once, then run instead of `cargo run`:

```bash
dx serve --hot-patch
```

Edits patch the running app in place (state preserved); structural changes may still restart the app. Without `dx`, `cargo watch -x run` rebuilds and restarts on every change.

UI copy lives in `app/src/i18n_catalog.rs` (English only for now). Brand assets live in `app/assets/brand/`; `favicon.ico` is embedded into the exe at build time.

## Security & license

Report vulnerabilities privately via the Security tab (see `SECURITY.md`). Copyright © 2026 KEMXTRI — all rights reserved; see `LICENSE`.
