# KEMXTRI Studio — FigCraft redesign

Redesign concept for the KEMXTRI Studio desktop app, built with the
FigCraft MCP server (`jhonsu01/figcraft-mcp-server` v1.0.1 driving
FigCraft 0.20.0). Layouts are new; the system is not:

- Tokens: shadcn/ui preset **`bcivVvIe`** (Nova, zinc) from
  [docs/DESIGN.md](../../docs/DESIGN.md), converted from oklch
  (ink `#09090b`, primary `#18181b`, paper `#ffffff`, tint `#f4f4f5`,
  muted ink `#71717b`, line `#e4e4e7`, danger `#e7000b`, chart ramp).
- Type: **Geist** for all text (dashboard-01 parity); **Geist Mono**
  remains for codes/figures on the non-dashboard screens. The
  variable fonts were copied from `app/assets/fonts/` into the
  per-user Windows font folder so the FigCraft engine resolves them.
- Shell: the block's inset sidebar (288px incl. its 8px padding) +
  inset page panel under a 48px header. Frames are 1440×1080 —
  the block's real metrics (250px chart, py-6 cards) overflow an
  800px viewport because the web page scrolls. Copy is English
  (the app default); numbers use English grouping. All names/UIDs
  are illustrative sample data, not production records.
- Icons are the block's real Tabler SVGs (plus Lucide `panel-left`)
  converted to vector paths in `assets/icons.json` (Tabler boilerplate
  subpaths stripped). Dark theme is not included yet.

## Screens (output/)

| File | Screen |
| --- | --- |
| `Dashboard.figcraft` / `.png` | shadcn `dashboard-01` base: section cards, area chart, data table (below) |
| `Projects.figcraft` / `.png` | Project ledger rows, import card |
| `Wristband Overview.figcraft` / `.png` | Edit name/material, production state, danger zone |
| `Wristband Artwork.figcraft` / `.png` | Artwork preview, inspect, import/fit/remove |
| `Wristband Data.figcraft` / `.png` | Lock banner, UID rows with status chips |
| `Wristband Canvas.figcraft` / `.png` | Element list, strip preview, X/Y/W/H inspector |
| `Wristband Generate.figcraft` / `.png` | Scope radios, output folder, progress |
| `Exports.figcraft` / `.png` | Run history with scope/status |
| `Code Registry.figcraft` / `.png` | Issued/retired stats, UID search, clash notice |
| `Settings.figcraft` / `.png` | Dark mode, EN/ID, backup & restore, about |
| `Help.figcraft` / `.png` | Workflow steps, shortcuts |

## Prototype

`output/Prototype.figcraft` combines all eleven screens in one
document with **151 click interactions** (`proto.interaction.add`,
smartAnimate 300ms) and a **Main flow** starting at Dashboard:

- Sidebar items (Dashboard, Projects, Exports, Code Registry,
  Artwork Library, Data Library, Settings, Help, Search), the brand
  button (→ Dashboard), Quick Create (→ Projects), and the footer
  user row (→ Settings) on every screen.
- Workspace tabs (Overview–Generate) and the breadcrumb "Projects"
  text on the five wristband screens.
- Project rows' "Open" buttons (→ Wristband Overview), plus
  "New project" / "Import .kemxtri" (→ Projects).
- Buttons without a destination (Save layout, Generate, table
  tabs) are intentionally unwired; no variables/conditionals yet.

Present it in the FigCraft app via Prototype mode (Shift+E, then
play), or open `output/prototype.html` — a self-contained 2.2 MB
export of the same flow (clicks navigate; transitions are dropped
by the HTML exporter, as its warning notes). Regenerate with:

```bash
node design/figcraft/build-prototype.mjs   # writes specs/prototype.json
# then run_figcraft_commands with that args file (see Regenerating)
```

Every screen scored **0 high-severity findings** in the FigCraft
review pass. Remaining low/medium findings are preset-canonical
values the reviewer does not know: 10px button radius/padding and
14px card radius (`docs/DESIGN.md`), 2px segmented gaps, and the
chart-1 bar fill. They were kept deliberately.

The Dashboard replicates the shadcn/ui block **`dashboard-01`** from
its registry sources (`ui/card`, `badge`, `button`, `table`, `tabs`,
`toggle-group`, `sidebar` + the block's own components): gradient +
shadow-xs section cards with trend badges, the stacked two-area
chart (250px-class plot, dashed gridlines, h-9 outline toggle), and
the data table (drag/checkbox columns, outline badges, right-aligned
numeric inputs, tabs, Customize Columns/Add buttons, pagination).
Only the text/data is adapted to KEMXTRI (export-run columns,
sidebar destinations), plus three forced deviations: a zinc
status icon instead of the block's green check, initials instead of
the avatar photo, and the engine's lack of even-odd fill (filled
icons are drawn as disc + cutout). The shared shell (inset sidebar
with Quick Create/Documents/NavUser, SiteHeader with trigger) was
updated on every screen to match.

## Regenerating

Specs are generated, not hand-written JSON:

```bash
node design/figcraft/build-specs.mjs   # writes design/figcraft/specs/*.json
```

Each spec is a `create_design` call (frames 1440×1080, formats
`figcraft` + `png`, `overwrite: true`, absolute `output_dir`).
The MCP server is registered in this T3 environment as `figcraft`
(`node D:\Projects\figcraft-mcp-server\dist\bundle.cjs`,
`FIGCRAFT_DIR=C:\Program Files\ArtCraft\FigCraft`) — its tools
appear in a fresh session. In the session where it was first
registered, a small stdio helper drives the identical server:

```bash
node D:\Projects\figcraft-mcp-server\call.mjs create_design <spec.json> <result.json>
node D:\Projects\figcraft-mcp-server\call.mjs review_design <args.json> <result.json>
node D:\Projects\figcraft-mcp-server\call.mjs open_in_figcraft <args.json> <result.json>
```

To edit a screen visually, open its `.figcraft` file in the
FigCraft app (all eleven are already opened there), or change the
builder in `build-specs.mjs` and regenerate that one spec.
