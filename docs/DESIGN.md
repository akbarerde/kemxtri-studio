---
name: KEMXTRI Studio
description: Offline wristband production workbench — quiet, precise, ledger-like.
preset:
  code: "bcivVvIe"
  style: "ui-sdk-nova"
  base: "ui-sdk"
  baseColor: "zinc"
  theme: "zinc"
  chartColor: "zinc"
  iconLibrary: "tabler"
  font: "geist"
  fontHeading: "inherit"
  radius: "default"
  menuAccent: "subtle"
  menuColor: "default"
  pointer: true
colors:
  primary: "oklch(0.21 0.006 285.885)"
  primary-foreground: "oklch(0.985 0 0)"
  paper: "oklch(1 0 0)"
  ink: "oklch(0.141 0.005 285.823)"
  graphite: "oklch(0.21 0.006 285.885)"
  tint: "oklch(0.967 0.001 286.375)"
  muted-ink: "oklch(0.552 0.016 285.938)"
  line: "oklch(0.92 0.004 286.32)"
  danger: "oklch(0.577 0.245 27.325)"
  sidebar-paper: "oklch(0.985 0 0)"
  chart-1: "oklch(0.871 0.006 286.286)"
  chart-2: "oklch(0.552 0.016 285.938)"
  chart-3: "oklch(0.442 0.017 285.786)"
  chart-4: "oklch(0.37 0.013 285.805)"
  chart-5: "oklch(0.274 0.006 286.033)"
typography:
  display:
    fontFamily: "Bricolage Grotesque Variable, sans-serif"
    fontSize: "1.5rem"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "-0.025em"
  headline:
    fontFamily: "Bricolage Grotesque Variable, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 500
    lineHeight: 1.3
  title:
    fontFamily: "Bricolage Grotesque Variable, sans-serif"
    fontSize: "1rem"
    fontWeight: 500
    lineHeight: 1.4
  body:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.43
  label:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: 1.33
  mono:
    fontFamily: "Geist Mono Variable, monospace"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.43
rounded:
  sm: "6px"
  md: "8px"
  lg: "10px"
  xl: "14px"
  2xl: "20px"
  3xl: "22px"
  4xl: "26px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "24px"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-foreground}"
    rounded: "{rounded.lg}"
    padding: "0px 10px"
    height: "32px"
  button-primary-hover:
    backgroundColor: "color-mix(in oklch, {colors.primary} 80%, transparent)"
  button-outline:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "0px 10px"
    height: "32px"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    height: "32px"
  button-destructive:
    backgroundColor: "color-mix(in oklch, {colors.danger} 10%, transparent)"
    textColor: "{colors.danger}"
    rounded: "{rounded.lg}"
    height: "32px"
  input:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "4px 10px"
    height: "32px"
  card:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.xl}"
    padding: "16px"
  nav-item:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "8px"
  nav-item-active:
    backgroundColor: "{colors.tint}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "8px"
---

# Design System: KEMXTRI Studio

## Provenance

Built from the shadcn/ui preset **`bcivVvIe`** on the **ui-sdk**
base (`@ui-sdk/core` + `@ui-sdk/react`), style `ui-sdk-nova`,
generated with:

```bash
npx shadcn@latest init --preset bcivVvIe --base ui-sdk --template vite --pointer
```

Decoded preset values (source of truth — do not hand-decode):

| Key           | Value      |
| ------------- | ---------- |
| style         | nova       |
| baseColor     | zinc       |
| theme         | zinc       |
| chartColor    | zinc       |
| iconLibrary   | tabler     |
| font          | geist      |
| fontHeading   | inherit    |
| radius        | default    |
| menuAccent    | subtle     |
| menuColor     | default    |
| pointer       | enabled    |

`npx shadcn@latest preset resolve` in this repo resolves to
`bcivVvIe`. The Vite app shell (Tauri + TanStack Router) was kept at generation
time (superseded by the GPUI rewrite below);
only the design-system layer — `components.json` style,
`ui/src/styles/globals.css` tokens, and the component primitives
under `ui/src/components/` — was regenerated. Icons are Tabler
throughout. Buttons get the pointer cursor (`--pointer`); all
other interactive primitives follow their own cursors.

Fonts are pinned by KEMXTRI, overriding the preset's Geist-only
setting: **Bricolage Grotesque Variable** for headings
(`--font-heading`), **Geist Variable** for UI text
(`--font-sans`), **Geist Mono Variable** for aligned data
(`--font-mono`), all self-hosted via Fontsource.

## Overview

**Creative North Star: "The Print Room Ledger"**

KEMXTRI Studio is the internal print-room workbench where every
wristband, code, and sheet is accounted for. The interface behaves
like a ledger: calm, tabular, and exact. Nothing is decorative
unless it carries information — density serves repeated expert
use, and every number on screen can be traced back to a run,
a row, or a code in the local registry.

The voice is quiet precision. Surfaces stay flat and tonal,
controls are small and direct, and the ink-black primary is
reserved for action and generated output. The system is
bilingual (English by default, Indonesian at full parity),
including backend messages and number formats, so copy is
written once per key and never as inline literals.

**Key Characteristics:**

- Flat by default: tonal layering and hairline rings carry depth; shadows belong only to floating layers.
- One voice (Ink primary) marks primary action, selection, and generated data — never decoration.
- Paper & Ink zinc neutrals in both themes; the dark theme inverts the same scale rather than inventing new hues.
- Dense but calm: 32px controls, 14px UI text, tabular figures for counts and codes.
- Bilingual at full parity: every string exists in English and Indonesian with checked key parity.

## Colors

A restrained zinc paper-and-ink system carried through charts.
Frontmatter values are the light theme; dark counterparts are
listed where they differ. Tokens live as CSS variables in
`ui/src/styles/globals.css` (`:root` / `.dark`) and are consumed
only through semantic utilities (`bg-primary`,
`text-muted-foreground`, …) — never raw values.

### Primary

- **Ink Primary** (oklch(0.21 0.006 285.885)): primary buttons, active selection, and the deepest chart step. Text on primary is Paper (oklch(0.985 0 0)). Dark theme primary inverts to oklch(0.92 0.004 286.32) with graphite text.
- **Chart ramp** (oklch(0.871 0.006 286.286) → oklch(0.274 0.006 286.033)): five zinc steps from lightest (chart-1) to deepest (chart-5), shared hue with primary; the dashboard chart series uses chart-1. The ramp is identical in both themes.

### Neutral

- **Paper** (oklch(1 0 0)): page and card background in light mode. Dark background is oklch(0.141 0.005 285.823).
- **Ink** (oklch(0.141 0.005 285.823)): primary text in light mode; dark foreground is oklch(0.985 0 0).
- **Graphite** (oklch(0.21 0.006 285.885)): dark-mode card and sidebar surface; also light-mode primary.
- **Sidebar Paper** (oklch(0.985 0 0)): light-mode sidebar tint, a whisper away from Paper. Dark sidebar is Graphite.
- **Tint** (oklch(0.967 0.001 286.375)): muted fills, secondary buttons, hover surfaces. Dark muted is oklch(0.274 0.006 286.033).
- **Muted Ink** (oklch(0.552 0.016 285.938)): secondary text, descriptions, placeholders. Dark muted-foreground is oklch(0.705 0.015 286.067).
- **Line** (oklch(0.92 0.004 286.32)): borders and input strokes. Dark border is white at 10% alpha.
- **Danger** (oklch(0.577 0.245 27.325)): destructive actions and validation rings; dark danger is oklch(0.704 0.191 22.216).

### Named Rules

**The One Voice Rule.** Ink is ink, not paint: it appears only where action, selection, or generated output needs marking. If everything is ink, nothing is.

## Typography

**Display Font:** Bricolage Grotesque Variable (with sans-serif fallback)
**Body Font:** Geist Variable (with sans-serif fallback)
**Label/Mono Font:** Geist Mono Variable (with monospace fallback) for paths, codes, and figures

**Character:** Bricolage gives headings a grotesque, slightly quirky editorial snap; Geist keeps the working surface neutral and legible at small sizes. The pairing reads as an instrument panel with a humanist edge, never as marketing type.

### Hierarchy

- **Display** (600, 1.5rem, line-height 1.2, tracking -0.025em): page titles in the content header.
- **Headline** (500, 1.125rem, line-height 1.3): section headings inside a page.
- **Title** (500, 1rem, line-height 1.4): card titles.
- **Body** (400, 0.875rem, line-height 1.43): default UI copy, tables, dialogs, and form labels.
- **Label** (500, 0.75rem, line-height 1.33): sidebar group labels, badges, and captions.

### Named Rules

**The Two-Voice Rule.** Bricolage speaks only for headings; Geist speaks for everything the operator reads, enters, or verifies. Data that must align (counts, codes, paths) uses Geist Mono.

## Layout

A frameless desktop window (minimum 1024 × 680) with an inset
shell: a 288px sidebar on the left and the page inset panel
beside it under a 48px header. The sidebar collapses to an icon
rail (clicking the mark expands it again) and becomes a sheet
overlay on narrow windows. The page area scrolls as one column;
header and sidebar stay fixed. Content rhythm is 16px padding
and gaps on small windows, 24px on large ones, with dashboard
cards as container-query units. No visible scrollbars anywhere —
scrolling is wheel, touchpad, keyboard, and drag-selection only.

## Elevation & Depth

Flat by default. Resting surfaces — cards, panels, sidebar — are
separated by tonal steps and a 1px hairline ring (`ring-1` at
10% foreground), never by shadow. Shadows are reserved for
things that float above the page (popovers, dropdowns:
`shadow-md`) and for the inset page panel's structural lift
(`shadow-sm`).

### Named Rules

**The Flat-By-Default Rule.** A resting surface carries no shadow. Elevation appears only as a response to floating (menus, popovers, dialogs) or focus.

## Shapes

Gently curved, consistently small radii from the 10px base
(`--radius: 0.625rem`, preset radius `default`): controls at
10px (lg), menu rows at 8px (md), cards at 14px (xl), and
dialog-class containers up to 20px (2xl). Cards are outlined by
a hairline ring instead of a border-plus-shadow stack.
Scrollbars are hidden; the canvas color behind the window is
the sidebar tint so overscroll never flashes black or white.

## Components

Primitive behaviors come from ui-sdk (`@ui-sdk/react/*` entries);
the shadcn wrappers in `ui/src/components/` own the visuals
(CVA variants, `data-slot` styling). Composition follows the
shadcn rules: items inside their groups, full Card composition,
`FieldGroup`/`Field` for forms, `render` for custom triggers,
semantic tokens only — no raw color classes, no `space-*`,
`gap-*` for stacks, `size-*` for squares.

Installed set: alert, alert-dialog, badge, button, button-group,
card, chart, checkbox, collapsible, context-menu, dialog,
dropdown-menu, empty, field, input, input-group, kbd, label,
popover, progress, radio-group, select, separator, sheet,
sidebar, skeleton, sonner, spinner, switch, table, tabs,
textarea, toggle, toggle-group, tooltip.

### Buttons

Quietly precise: compact 32px height, 10px inline padding,
medium-weight 14px label, 16px icons, and a 1px press
translation on active. Radius is 10px at default size, capped
smaller at xs/sm. Focus is a 3px ring at 50% ring color;
disabled buttons drop to 50% opacity with pointer events off.
Pointer cursor is enabled project-wide (`--pointer`).

- **Primary:** Ink fill with Paper text; hover softens to 80% ink.
- **Outline:** Paper fill (translucent input fill in dark), hairline border, muted hover.
- **Ghost:** transparent until hover/active muted fill; the header and sidebar default.
- **Destructive:** danger at 10% fill with danger text, deepening on hover, with matching focus ring.

### Cards / Containers

Flat tonal slabs, 14px radius, 16px internal spacing (12px in
the small size), separated by a 1px ring at 10% foreground —
never a shadow at rest. Headers stack title over muted
description with actions pinned right; footers switch to a
muted 50% fill behind a top border.

### Inputs / Fields

32px tall, 10px radius, transparent fill with a hairline input
stroke (15% white in dark). Focus shifts the border to the ring
color with a 3px 50% ring; invalid adds the same treatment in
danger. Placeholder text uses muted ink. Field errors render
below the control in danger text. Option sets of 2–5 choices
use `ToggleGroup`; validation uses `data-invalid` on `Field`
and `aria-invalid` on the control.

### Navigation

Sidebar menu rows are 32px-class buttons at 8px radius with
16px icons and 14px labels; hover and active states use the
sidebar accent fill, active text turns medium weight. Collapsed
to icons, labels hide and tooltips name each destination. The
sidebar header carries the wordmark (expanding the rail when
collapsed); the footer profile button opens Settings/Help.

### Dashboard Chart Card

The signature surface: a flat card whose header pins a
segmented time-range toggle (90/30/7 days) to the right —
collapsing to a Select under a 768px container width. The
single area series uses a natural curve, a 2px chart-1 stroke,
and a tonal ink gradient fill (60% → 5% alpha), with no Y axis;
values live in the dot-indicator tooltip. A screen-reader-only
table mirrors every plotted day.

## Do's and Don'ts

### Do:

- **Do** build every color from the token set above (light values in frontmatter, dark counterparts in the Colors section) — no one-off hex values in components.
- **Do** keep surfaces flat: hairline ring plus tonal step at rest; shadow only for floating layers.
- **Do** reserve Ink primary for primary action, selection, and generated data.
- **Do** write every user-facing string as an en/id key pair; backend messages travel as keys with slot values.
- **Do** keep controls at 32px height with 10px radius and 16px icons for consistent density.
- **Do** hide scrollbars and overscroll in the desktop window; content still scrolls by wheel, touchpad, and keyboard.
- **Do** name every control (label part or `aria-label`) so assistive tech and agents both find it.

### Don't:

- **Don't** introduce a second accent hue or gradient text; emphasis comes from weight, size, or the ink itself.
- **Don't** put a shadow under a resting card or panel — that is the flat-by-default line.
- **Don't** round cards beyond 14px or controls beyond 10px; pills are for badges and small controls only.
- **Don't** use monospace for decoration — Geist Mono is for codes, paths, and aligned figures only.
- **Don't** add visible scrollbars or elastic overscroll to the desktop window.
- **Don't** hardcode copy in components; a string without an en/id key pair does not ship.
- **Don't** hand-roll roles (`listbox`, `menu`, `dialog`, `switch`, …) that ui-sdk already ships.

## Known Gaps

- **Sonner** is not published for the `ui-sdk-nova` registry style; the existing base-agnostic wrapper (Tabler status icons, `next-themes`) is kept as-is.
- **Dark `--sidebar-primary`** ships as oklch(0.488 0.243 264.376) in the generated preset CSS — a blue accent in an otherwise zinc system. Kept faithful to the preset; change it in `globals.css` only by deliberate decision.
- **Tooltip delay** defaults to 100ms in the KEMXTRI wrapper (ui-sdk has no provider), preserving the pre-refactor quick-tooltip feel.
- **Checkbox indeterminate** renders a minus icon (wrapper-level customization); the upstream registry wrapper shows only the check.

## GPUI Rewrite (in progress)

The shell is being rewritten from Tauri + React to **GPUI** via
**GPUI Kit** (`gpui-kit 0.13`, pinned GPUI snapshot `gpui-pre 0.3.16`).
Architecture: domain crates (`crates/*`) → `kemxtri-host` (startup,
storage, state, workflows — extracted from the Tauri shell, no Tauri
dependency) → shells. The Tauri shell remains as a thin re-export +
commands layer until parity; `app` (`kemxtri-studio`, now the
workspace default member) is the GPUI composition root.

Migrated: bootstrap (data dir, instance lock, log, migrations,
maintenance threads), bundled variable fonts (Geist, Geist Mono,
Bricolage Grotesque from `app/assets/fonts/`), zinc theme tokens
above mapped onto GPUI Component `Theme` (light + dark palettes),
app shell (288px sidebar, 48px header), Projects page (list +
create) and project wristband list, Dashboard (stats + 90-day
export rows), Exports history, Code Registry search, Settings
(dark-mode toggle — in-memory until the settings store lands — and
About), Help, and the wristband workspace: Overview (edit +
two-step delete), Artwork (inspect/import/fit/remove + preview),
Data (file preview, import, rows, lock/unlock, CSV export), Canvas
(element list, row-1 render preview, preflight check), and
Generate (plan, folder pick, background run with sheet progress
and cancel).

Since then: append-data flow in the Data tab (mode radio, check
append, allowed while locked), generate scopes (all rows / new
rows / reprint sheet range), and Settings backup & restore
(info, back up now, inspect, two-step restore — all background).

Since then: the canvas editor — elements draggable on the artwork
strip (720px ↔ 225mm), corner-handle resize, numeric X/Y/W/H
fields, delete element, presets (QR panel / number panel / static
text with column + QR toggle), and Save layout. Rotation, color,
panel, and per-element font editing are not yet in the GPUI driven
editor (elements keep their stored values).

The Create Data builder has since migrated as well (column
drafts with the TS validation rules ported). i18n now lives in
`app/src/i18n_catalog.rs` (en/id, generated from the former
TS catalogs) with a persisted language + dark-mode choice in
`settings.json`. The old Tauri/React frontend has been removed;
this repository is Rust-only (GPUI shell + host + domain crates).

The shell chrome and dashboard now follow the FigCraft redesign in
`design/figcraft/` (shadcn/ui `dashboard-01` parity): inset sidebar
with brand button, Quick Create, Documents + Recent groups and the
Operator footer; header with panel toggle, separator, breadcrumb
and a per-page action (Import `.kemxtri`, or Export… on wristband
pages); gradient section cards with trend badges computed from
real export history; a stacked two-series area chart (wristbands +
sheets, 7/30/90-day toggle); and the runs table with scope tabs,
row selection, and pagination. Projects (ledger rows, live search,
import card), Exports (scope tabs + history table), Code Registry
(stat cards + codes table), and Settings/Help (card sections)
follow the same screens. Geist is used for all dashboard text;
Geist Mono remains for codes and tabular figures.
