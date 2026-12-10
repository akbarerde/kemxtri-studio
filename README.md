# KEMXTRI Studio

KEMXTRI Studio is a Windows desktop app for making wristbands. You import artwork, prepare the data (generated or imported QR codes and sequential numbers), lay elements out on the canvas, and Generate writes print-ready PDFs. The app is fully offline. There is no sign-in and no server. Projects, artwork, codes, and backups stay on the PC in `%APPDATA%\KEMXTRI Studio`.

This repository holds only Studio. An earlier multi-app system was removed and remains in git history under the tag `archive/full-products-2026-12-09`.

![GPUI Kit](https://img.shields.io/badge/GPUI_Kit-0.13-5B5BD6)
![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)

## How it is built

The shell is GPUI (via GPUI Kit 0.13, which pins a GPUI snapshot) in the `gpui-app` crate: GPU-rendered native windows, no WebView. The backend is Rust (edition 2024) in module crates under `crates/`, composed by the shared host layer in `crates/host` (startup, SQLite storage, app state, and cross-module workflows) and the thin GPUI composition root in `gpui-app`. Data lives in SQLite through `rusqlite`.

Print output uses `pdf-writer` and `hayro-write`. Previews rasterize with `hayro`, glyph outlines come from `skrifa`, and QR codes from `qrcode`. Preview and generate work runs on background threads inside the same process; there is no IPC boundary.

The interface follows [docs/DESIGN.md](docs/DESIGN.md): the zinc design tokens from the shadcn/ui preset `bcivVvIe` (Nova style) mapped onto the GPUI Component theme, Tabler-free Lucide icons from GPUI Kit assets, and self-hosted Geist, Geist Mono, and Bricolage Grotesque variable fonts bundled from `gpui-app/assets/fonts/`.

## Getting started

You need Windows 10 or 11, Rust 1.100.0 with the MSVC toolchain and the Visual Studio C++ Build Tools. The Rust version is pinned in `rust-toolchain.toml`, and rustup installs it on first use in this repo. No other tooling is required.

Run the app:

```bash
cargo run
```

(`cargo run` defaults to the `gpui-app` workspace member.)

To build the release binary, run `cargo build --release -p kemxtri-gpui`. It writes `target\release\kemxtri-gpui.exe`, a portable executable. Installer packaging is not set up yet; see the GPUI Kit packaging docs when it is.

Because releases are promoted manually, you can run `.\scripts\release-checksums.ps1 -InstallerPath <exe>` after building a release binary and upload the generated `<name>.exe.sha256` beside it, verifying downloads against it before installing.

## Data, backups, and logs

Everything Studio stores is in `%APPDATA%\KEMXTRI Studio`:

| Path           | Contents                                                                                                                                                                                     |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `kemxtri.db`   | The SQLite database. Each module migrates its own tables at startup.                                                                                                                         |
| `settings.json` | Shell settings: dark mode and UI language. Written when either changes in Settings.                                                                                                       |
| `assets\`      | Imported artwork (PDF, PNG, or JPG, up to 5 MB). Each file is stored once, named by its SHA-256 and type, for example `<sha256>.pdf`. Files no artwork uses any more are deleted at startup. |
| `backups\`     | `KEMXTRI backup YYYY-MM-DD.zip`, made once a day at startup when there is data. The newest 14 are kept. Restores also leave a `… before restore ….zip` here.                                 |
| `logs\`        | `kemxtri.log` with startup lines, failures, and panics. Past 1 MB it moves to `kemxtri.old.log`.                                                                                             |
| `kemxtri.lock` | Held while the app runs. A second launch refuses to start instead of touching the data.                                                                                                     |

A backup `.zip` holds `backup.json` (app version, time, and schema version per module), a consistent snapshot of `kemxtri.db`, and the referenced `assets\` files. Back up and restore from Settings → Backup & restore. The page shows the newest KEMXTRI backup in `backups\` and ignores other zips there. A restore first backs up the current data. It refuses files that are not KEMXTRI backups or that a newer version made. An older backup is migrated up before the swap, and codes, locks, and runs recorded after the backup was taken are preserved for wristbands the restored data still holds.

One project can also move on its own as a `.kemxtri` file. Use Export… on the project page and Import… on the Overview page. The file holds `project.json`, a `project.db` with only that project's rows (wristbands, artwork records, data, the code registry, lock, canvases, and export runs), and its artwork files. Each module lists its per-project tables in `portable_tables()`.

An import keeps the project's IDs, so a reprint after an import is identical to the original print:

- A project that is already on this PC is replaced only after you confirm.
- The remains of a deleted project are replaced.
- Codes shared with another project on this PC raise a warning.
- The code registry is merged, never replaced. Codes this PC issued after the file was made stay registered, retired.
- The rows go in within one transaction.

The material on a wristband is a free-text label kept with the wristband. Studio has no inventory or stock tracking.

If the app can't start, it shows the reason and the log path in a dialog. Data saved by a newer KEMXTRI Studio is refused rather than changed. Set `KEMXTRI_DATA_DIR` to use another data folder, for example to try something without touching the real data. The single-instance lock is per data folder, so such a run does not take over the normal one. Keep that folder local to the operator account: [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md) lists the folder checks this trust model needs on a production machine.

Artwork JPGs are decoded in full at import, so a damaged file is refused there. A JPG whose EXIF orientation turns or mirrors it is refused too, because it would print other than Windows shows it. Generate writes the PDF and the data file only after it has recorded the run and locked the codes. If the app closes mid-publish, the staged files are finished at the next start.

While a wristband is still locked from its last Generate, the Generate tab offers Reprint sheets "PAGE. a" to "PAGE. b", exactly as printed. The latest "All rows" run and the "New rows only" runs after it decide which rows each PAGE holds. A reprint writes only the PDF, is logged as a run, and leaves the lock and "New rows only" as they are.

## Language

Settings → Appearance switches the whole app between English (the default) and Bahasa Indonesia: numbers and dates (10.000, 0,1 mm) and backend messages included. Copy lives in `gpui-app/src/i18n_catalog.rs` (the `EN` and `ID` tables, originating from the former `src/lib/i18n/{en,id}/` catalogs); keep both tables key-aligned. The backend sends each message as a key with its slot values, so a new message in Rust needs its key in both catalogs. A key the catalog lacks falls back to the backend's log text. Printed sheets, file names, data files, and the log do not depend on the language.

## Scripts

Run from the repository root (`just` wraps the same cargo commands; see the [justfile](justfile)).

| Command                                              | Description                                                        |
| ---------------------------------------------------- | ------------------------------------------------------------------ |
| `cargo run`                                          | Start Studio (GPUI shell)                                          |
| `cargo build --release -p kemxtri-gpui`              | Build the release binary                                         |
| `cargo fmt --all`                                    | Format all Rust sources                                          |
| `cargo fmt --all --check`                            | Check rustfmt                                                      |
| `cargo clippy --workspace --all-targets -- -D warnings` | Clippy with warnings as errors                                  |
| `cargo test --workspace --locked -j 1`               | Run the workspace tests                                          |

## Project structure

```text
kemxtri/
├── gpui-app/             # crate kemxtri-gpui: GPUI shell (main, shell views, theme, i18n, settings)
├── crates/
│   ├── kernel/           # crate kemxtri-kernel: units, geometry, color, ids, clock, messages
│   ├── engine/           # print engine: PDF compose and inspect, raster, QR, glyphs
│   ├── artwork/          # artwork files and their records
│   ├── dataset/          # columns, rows, and the issued-code registry
│   ├── merge/            # canvas layout elements and presets
│   ├── projects/         # projects and their wristbands
│   ├── export/           # generation runs and history queries
│   ├── project-file/     # .kemxtri containers, row copy, and the migration framework
│   ├── production/       # numbering, QC, and shipping rules (library only, not wired into Studio)
│   └── host/             # crate kemxtri-host: startup, storage, state, workflows (shared by shells)
├── docs/                   # PRODUCT.md, DESIGN.md, DEPLOYMENT.md
├── scripts/              # release-checksums.ps1
├── .github/workflows/    # CI
├── Cargo.toml  rust-toolchain.toml  rustfmt.toml
├── justfile  .editorconfig
└── README.md  SECURITY.md  LICENSE
```

### Architecture rules

The kernel crate (`crates/kernel`) and each module's `domain` layer stay pure. They contain no IO, serialization, database, or framework code, and no `kemxtri-engine`. Modules reach the engine through their `infrastructure` adapters. One example is the artwork module's PDF inspector.

Module crates never depend on each other. The host crate (`crates/host`) wires them together: the GPUI composition root in `gpui-app` owns startup, window, and views, and cross-module use cases (the Dashboard overview, previews, canvas checks, Generate, dataset workflows that change the quantity, and delete cascades) live in `crates/host/src/workflows/`.

Each module owns its tables, prefixed with the module name, and registers its migrations through `kemxtri-project-file` (re-exported as `kemxtri_host::db`).

Unit tests live next to the code they cover, in a crate's `tests/` folder or a workflow `#[cfg(test)]` module.

## Design system

The UI follows [docs/DESIGN.md](docs/DESIGN.md), the complete KEMXTRI design system: zinc Paper & Ink tokens (from the shadcn/ui preset `bcivVvIe`, Nova style), Bricolage Grotesque headings with Geist body text and Geist Mono for aligned data, a 10px base radius, and flat-by-default surfaces. The GPUI theme mapping lives in `gpui-app/src/theme.rs`; components come from GPUI Kit (`gpui-component`), with behavior from `gpui-base` where the shell builds its own presentation.

## Code style

Rust code is formatted with rustfmt (`rustfmt.toml`) and linted with Clippy at warnings-as-errors. UI copy and documentation are written in English.

## Contributing

Contributions are limited to authorized team members and collaborators.

1. Create a feature branch from the default branch.
2. Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` before every commit and pull request. All of them must pass.
3. Never edit a migration step once Studio could have applied it, including a dev build on real data. Add a new step instead.
4. Workspace crates and external crates are declared once in the root `Cargo.toml` (`[workspace.dependencies]`); member crates opt in with `.workspace = true`.
5. Write commit messages using [Conventional Commits](https://www.conventionalcommits.org) (`feat:`, `fix:`, `docs:`, and so on).

## Security

Please do not report vulnerabilities in public issues. Use the repository's Security tab → Report a vulnerability, as described in [SECURITY.md](SECURITY.md).

## License

Copyright © 2026 KEMXTRI. All rights reserved.

This is proprietary software; see [LICENSE](LICENSE). Third-party components remain under their own licenses.
