# KEMXTRI

KEMXTRI is a Windows desktop app for the internal operations team. It opens in Console on first use and remembers the last mode on this PC. In Console, choose the three dots on the profile card, then Account → Studio. In Studio, choose Console at the top of the sidebar. Use Ctrl+Shift+E or the button beside the logo to toggle the sidebar in either mode.

Click the name or photo in the sidebar to open the hanging badge. Click the badge to flip it or pull it down and release to dismiss it. The three-dot menu also offers Billing, Notifications and Log out. Log out returns to a local demo screen. Continue opens Overview without a password. This screen provides no access control.

- **Console** opens the KEMXTRI demo store. Its native GPUI layout follows the [Marlow Studio demo](https://marlow-studio-e-commerce-store-admin-v1.21st.app/). The store link and team addresses use `kemxtri.com`. Its sample data, chart series and store photos are bundled locally. Store edits are saved in `marlow-console.json` in the app data folder. Product covers accept PNG or JPEG files up to 16 MB. Saving a product copies its uploaded photo into `marlow-covers/`. Settings → Reset demo data restores the sample store and leaves those copies on disk. Payments, refunds, invites and channel connections are simulations. The Assistant answers sample questions locally. The demo supports draft orders, a fulfilment board, return decisions, manual and automatic collections, CSV export and PDF downloads for receipts, invoices and payment records. Only orders with known line items can show a full item breakdown. The dashboard includes fixed sample metrics.
- **Studio** works offline with local projects and imported `.kemxtri` files. Import artwork, generate or import codes, lay out wristbands, and export print-ready PDFs. Reprints stay identical, sheet for sheet. Data stays on the PC in `%APPDATA%\KEMXTRI Studio`.

See the [design system](docs/DESIGN.md) and [Console workflows](docs/UI-UX.md) for the desktop layout, controls, keyboard shortcuts and demo data.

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
