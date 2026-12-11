# AGENTS.md

KEMXTRI Studio is an offline Windows desktop app for producing wristband print sheets: import artwork, prepare generated or imported codes, lay out the canvas, and generate print-ready PDFs where reprints stay identical. The shell is native GPUI (GPUI Kit 0.13) — no WebView, no IPC. All data stays on the PC.

## Required skills

Skills are installed globally in `~/.agents/skills` and load through the `skill` tool.

- `gpui-kit` — GPUI Kit framework and GPUI mechanics: components, component state, theming, overlays, actions/keybindings, async tasks, contexts, custom elements, entities, events, focus, global state, layout/styling, `ElementId`, and tests (including UI integration tests). Its Coding Guides are normative for architecture, state ownership, public API, naming, and testing decisions. Load it before setting up or changing any GPUI code.
- `gpui-kit-design-guides` — the normative Design Guides. Load it in full before designing or changing any screen, layout, spacing, visual hierarchy, color, density, component choice, interaction state, overlay, motion, data-heavy view, or UI copy — and before reviewing UI work for design quality.

Read the [KEMXTRI Design System](docs/DESIGN.md) alongside these guides for frontend implementation and review. It maps shadcn/ui preset `bcivVNCa` to GPUI Kit tokens, components, and Windows interactions.

## Workspace

```text
app/                 GPUI shell — binary crate `kemxtri-studio` (default member)
crates/
  host/              shared host: startup, storage, state, workflows; composes domain crates
  kernel/            units, geometry, color, ids, clock
  engine/            PDF compose/inspect, raster, QR, glyphs
  artwork/ dataset/ merge/ projects/ export/   domain modules
  project-file/      .kemxtri containers, migrations
  production/        numbering/QC/shipping rules (library only, not wired in)
```

- Domain crates stay framework-free: no GPUI/UI dependencies. `crates/host` composes them; the app owns startup, window, and views.
- Rust edition 2024; toolchain pinned in `rust-toolchain.toml` (1.100.0 MSVC); formatting configured in `rustfmt.toml`.
- Workspace lints: `unsafe_code = "forbid"`, clippy `all = "warn"`.
- Declare external dependencies in the root `Cargo.toml` (`[workspace.dependencies]`) and reference them with `workspace = true` in member crates.
- The full multi-app workspace (Console, web apps, Core API/Worker) is archived under tag `archive/full-products-2026-12-09`; do not resurrect it.

## Commands

```bash
cargo run                                        # build and open the app
cargo hot                                        # auto-rebuild + restart on save (cargo-watch alias)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked -j 1
cargo build --release -p kemxtri-studio          # portable exe
```

Run fmt, clippy, and tests before handing work back. `cargo hot` requires `cargo-watch` (`cargo install cargo-watch`) and the alias in user `~/.cargo/config.toml`. Dioxus CLI `dx serve --hot-patch` does not build this workspace on Windows.

## Conventions

- Prefer GPUI Kit components (`gpui_kit::component`: Button, Input, Select, Dialog, Sheet, Tabs, Sidebar, List, DataTable, Tree, Chart, …) and the `gpui_kit::base` / `gpui_kit::assets` modules over hand-rolled widgets; follow the `gpui-kit` guides for state and theming.
- UI copy lives in `app/src/i18n_catalog.rs` (English only for now). Brand assets live in `app/assets/brand/`.
- App data lives in `%APPDATA%\KEMXTRI Studio` (`kemxtri.db`, `settings.json`, `assets/`, daily `backups/`, `logs/`). `KEMXTRI_DATA_DIR` overrides the location; keep it local to the operator account.
- `.kemxtri` files are the only project interchange format; imports merge codes into the local registry and never replace it.
- Never edit build artifacts in `target/`.
