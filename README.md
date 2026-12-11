# KEMXTRI Studio

Offline Windows desktop app for producing wristband print sheets. Import artwork, prepare generated or imported codes, lay out the canvas, and generate print-ready PDFs — reprints stay identical, sheet for sheet. No account, no server; all data stays on the PC in `%APPDATA%\KEMXTRI Studio`.

## Quick start

Requires Windows 10/11 and Rust 1.100.0 (MSVC), pinned in `rust-toolchain.toml`.

```bash
cargo run                                      # builds and opens the app (default member: app/)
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

Everything lives in `%APPDATA%\KEMXTRI Studio`: `kemxtri.db` (SQLite), `settings.json`, imported `assets/`, daily `backups/` (newest 14 kept), and `logs/`. To move a project to another PC, choose **Export project** in the project, then **Import project** in the destination’s Projects list. Inspect the project name and wristband count before confirming. Studio keeps codes already registered on the destination PC.

To replace a damaged sheet, open its wristband and go to **Preview**. Enter the original sheet number and choose **Reprint this sheet**. Studio writes a single-page PDF with the original codes and positions.

Set `KEMXTRI_DATA_DIR` to use a different data folder. Keep it local to the operator account.

## Development

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked -j 1
```

### Live preview

`cargo run` builds and opens the app once. For auto-rebuild + restart on every save, use `cargo hot` — a user-level Cargo alias (`~/.cargo/config.toml`, `hot = "watch -x run"`) that needs `cargo-watch` installed once:

```bash
cargo install cargo-watch   # once
cargo hot                   # build, open the app, reload on every save
```

The GPUI `hot-reload` feature is enabled for `dx serve --hot-patch`, but Dioxus CLI 0.7.11 currently fails to build this workspace on Windows (`Missing rustc capture`, then a link error through its rustc wrapper).

UI copy lives in `app/src/i18n_catalog.rs` (English only for now). Brand assets live in `app/assets/brand/`; `favicon.ico` is embedded into the exe at build time.

## Security & license

Report vulnerabilities privately via the Security tab (see `SECURITY.md`). Copyright © 2026 KEMXTRI — all rights reserved; see `LICENSE`.
