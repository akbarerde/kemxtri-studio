---
name: KEMXTRI Studio
description: GPUI Kit design system — native, quiet, precise desktop interface (gpui-kit 0.13).
framework:
  gpuiKit: "0.13.0"
  gpui: "gpui-pre 0.3.16 (pinned GPUI snapshot)"
  layers: ["gpui", "gpui-base", "gpui-component", "gpui-kit"]
fonts:
  sans: "Geist Variable"
  mono: "Geist Mono Variable"
  heading: "Bricolage Grotesque Variable"
theme:
  mode: "light | dark (persisted in settings.json)"
  radius: "10px"
  radiusLarge: "16px"
  controlHeight: "32px (small)"
assets:
  icons: "gpui-kit-assets full catalog (AllAssets)"
  brand: "app/assets/brand/"
  appIcon: "app/assets/brand/favicon.ico (embedded via build.rs)"
language: "English only (locked; no option in Settings yet)"
---

# Design System — GPUI Kit

This document defines how KEMXTRI Studio is designed and built on
**GPUI Kit** (`gpui-kit 0.13`, pinned GPUI snapshot `gpui-pre 0.3.16`).
It follows the [GPUI Kit Design Guides](https://gpui-kit.com/docs/design-guides):
native, quiet, precise desktop interfaces where content, hierarchy,
and interaction carry the experience.

## Architecture

| Layer | Role |
| ----- | ---- |
| `gpui` (`gpui-pre`) | UI runtime: entities, windows, elements, layout, rendering |
| `gpui-base` | Unstyled behavior: state, focus, overlays, virtual lists, semantic tokens |
| `gpui-component` | Styled component library: 75+ components, themes, data tables, charts, dock, code editor |
| `gpui-kit` | One-dependency entry point re-exporting GPUI + Base + Component + assets |

The app depends on `gpui-kit` only. All component features are
enabled in the workspace manifest (`decimal`, `speech`, `syntect`,
and the full `tree-sitter` grammar set for the code editor);
`gpui-fast`, `inspector`, and `profiler` stay off — those are
renderer/tooling variants, not components.

## Principles

1. **Clarity before personality.** The primary task and next action read clearly before any brand expression.
2. **Composition before invention.** Start from Kit components; create a primitive only when its behavior is genuinely new.
3. **Tokens before values.** Colors, radii, spacing, and type come from `cx.theme()` semantic roles — never isolated literals at call sites.
4. **Desktop before web convention.** Persistent sidebar, tabs, menus, keyboard paths, and region-owned scrolling are the structure.
5. **State must be visible.** Hover, focus, selection, disabled, loading, validation, and destructive states each look distinct.
6. **Geometry explains containment.** Radii, insets, and hairlines describe one hierarchy; nested surfaces use concentric radii (`inner ≈ max(0, outer − gap)`).

## Color & themes

Read every color from `cx.theme()` by semantic role:
`background`/`foreground` (main surface/text), `card`/`popover`/
`sidebar` (+ foregrounds), `muted`/`muted_foreground` (supporting
information), `primary` (principal action/selection), `border`/
`input` (structure), `ring` (focus), `danger` (destructive only),
`chart_1…chart_5` (data series). Never encode meaning by color
alone, and verify custom surfaces in light and dark.

Raw hex belongs **only** inside theme definitions. This app's
single definition point is `app/src/theme.rs`:

| Role | Light | Dark |
| ---- | ----- | ---- |
| background | `#ffffff` | `#18181b` |
| foreground | `#18181b` | `#fafafa` |
| primary | `#27272a` | `#e4e4e7` (text `#27272a`) |
| secondary / muted / accent | `#f4f4f5` | `#27272a` |
| muted_foreground | `#71717a` | `#a1a1aa` |
| border / input | `#e4e4e7` | white 10% / 15% alpha |
| ring | `#a1a1aa` | `#71717a` |
| sidebar | `#fafafa` | `#27272a` |
| danger | `#dc2626` | `#f87171` (hover `#fca5a5`) |
| charts 1–5 | `#d4d4d8`, `#71717a`, `#52525b`, `#3f3f46`, `#27272a` (both themes) |

Dark `sidebar_primary` is the Kit preset blue `#4f46e5` — kept
faithful to the theme definition.

Badges carry short state/count information only; keep most neutral
and reserve semantic variants for real success/warning/danger
states.

## Typography & rem

Bundled variable fonts (`app/assets/fonts/`), registered at startup
and picked by family name in `theme::Fonts`:

- **Geist Variable** — interface text (the theme `font_family`).
- **Geist Mono Variable** — codes, identifiers, paths, tabular figures.
- **Bricolage Grotesque Variable** — display headings.

Type scales fluidly with the base font size through `Root`'s
`rem`: use relative helpers (`text_sm()`, `gap_3()`, `p_4()`,
`h_8()`, `size_4()`) instead of raw `px(...)` for layout, type, and
icons. Fixed pixels are reserved for physical boundaries (hairlines,
window insets, bitmap geometry). Hierarchy stays near 12/14/16/18/20px
at the default base; test zoom at several base sizes.

## Spacing, radius, density

Semantic spacing scale: 2, 4, 8, 12, 16, 24, 32px (`xxs`…`xxl` via
`cx.theme().spacing_tokens()`). Inside-before-outside: a component's
padding belongs to it; the gap between components belongs to the
parent. Title→description gaps are smaller than section gaps;
repeated rows share alignment spines (leading edges, baselines,
fixed trailing-action lanes). No double padding, no decorative
indentation.

Radius tiers come from the theme (`radius` 10px, `radius_lg` 16px);
pick the closest tier — pills (`radius_full()`) only for intentional
circles/badges. Rounded parents do not clip descendants in GPUI:
give inner surfaces their own radius or clip.

Density is medium by default; compact/small is for toolbars, menus,
and data-dense screens. Change density for a whole context through
component `Size` (`xsmall`/`small`/default/`large`), never by
changing one control's height alone. Default control height is
32px (`small`); table rows run 30–40px by density tier.

## Layout shell

One stable shell for the whole app:

- **Sidebar workspace:** persistent 288px navigation sidebar
  (collapsible to a 48px icon rail) beside the work area; sidebar
  content scrolls internally, footer stays pinned.
- **Inset panel:** the work surface is an inset rounded panel
  (`radius_lg`, hairline border) under a 48px header: panel toggle,
  separator, breadcrumb.
- **Region-owned scrolling:** each pane scrolls itself (`flex_1()` +
  `min_w_0()`/`min_h_0()` so children can shrink); the window never
  scrolls as a whole. Scrollbars sit on the scrolling region's edge.
- **Window:** minimum 1024×680, opens centered at 1440×900.
- **Custom title bar:** the Kit `TitleBar` at its default 34px,
  gradient surface, and bottom hairline; a small KEMXTRI wordmark
  (16px tall, tinted `foreground`) sits 12px from the start edge,
  and the Kit window controls stay flush at the end. Hovering the
  bar shows a pointer cursor. The bar owns dragging, double-click
  maximize, and Windows snap-layout hit testing.
- Narrowing behavior: preserve the primary task, give panes
  documented minima, collapse secondary labels/inspectors, and move
  low-frequency actions into menus — never hide an action without
  another reachable path.

Elevation explains stacking, not importance: flat base surface,
hairlines define regions, stronger shadows only for popovers,
menus, and dialogs (the topmost decision layer).

## Components

Everything below ships in `gpui-component` 0.13 and is available
through `gpui_kit::component::*`. Compose these before hand-rolling
markup; wrap a pattern in an application component only when it
carries domain language.

- **Actions:** `Button` (variants below), `Link` (external URLs only), `DropdownMenu`, `ContextMenu`, `MenuBar` (`native_menu`), `Toolbar`.
- **Forms:** `Input` (+ `Textarea`, `NumberInput`, `OtpInput`, `SearchInput`), `Checkbox`, `RadioGroup`, `Switch`, `Select`, `Combobox`, `Slider`, `Rating`, `ColorPicker`, `DatePicker`/`Calendar`/`TimeField`, `Form` (`form` module), `Label`, `Tag`/`Badge`.
- **Navigation:** `Sidebar`, `Tab`/`Tabs`, `Breadcrumb`, `Pagination`, `Tree`, `List`/`VirtualList`, `Dock`, `Resizable`, `Collapsible`, `Accordion`, `Stepper`.
- **Overlays:** `Dialog`, `AlertDialog`, `Sheet`, `Popover`, `HoverCard`, `Tooltip`, `Command` (palette), `Notification`, `ContextMenu`.
- **Data display:** `Table` (virtualized, sortable, resizable columns), `Chart` (`plot`, area/bar/line/pie/radar/candlestick/sankey), `Avatar`, `Badge`, `DescriptionList`, `GroupBox`, `Separator`, `Skeleton`, `Shimmer`, `Progress`, `Spinner`, `StatusBar`.
- **Editing:** code editor (`input` with tree-sitter highlighting, diagnostics, completion), `Diff`, `Markdown`/rich text (`text`, `Message`, `MessageScroller`, `Bubble`, `Attachment`, `Marker`).
- **Layout/misc:** `Scroll` (`Scrollable`), `SearchableList`, `GridLayout`, `TitleBar`, `WindowBorder` kit chrome, `Kbd` for shortcut hints, `Empty` for empty states, `LiveRegion` for announcements.

### Buttons

Variants by meaning, not emphasis-by-default:

| Variant | Use |
| ------- | --- |
| `primary()` | The one default commitment in a decision area (the Enter action) |
| default | Ordinary visible commands (Add, Open, Refresh) |
| `outline()` | Action needing a clear boundary, less emphasis |
| `ghost()` | Quiet toolbar/inline actions, navigation rows |
| `danger()` | Destructive commitment |

Sizes via `Sizable`: `xsmall`, `small` (32px, app default), default,
`large`. Icon-only buttons always carry an accessible name and a
tooltip when meaning is unclear. A lone or top-right action is
**not** automatically primary.

### Menus instead of hover toolbars

Primary/frequent actions stay visible as labeled buttons.
Secondary region actions go behind a visible `DropdownMenu`
trigger; object-scoped commands (rename, duplicate, remove) use
`ContextMenu` — never as the only path, and never as a row of
hover-only icon buttons. Menus own keyboard navigation, dismissal,
separators, and focus restoration; don't rebuild them.

### Tables & data-heavy views

Use `Table` for consistent-field comparison, lists for scanning,
trees for real hierarchy. Keep headers and row identity stable,
align comparable values (tabular numerals), distinguish
focus/hover/active/selection, preserve selection by domain identity
across filtering/reordering, and virtualize large collections
without changing keyboard semantics. Empty states explain the next
action.

## Interaction states & pointer

Every control designs for: rest, hover, pressed, open, focus-visible,
selected/checked, disabled, loading, error. Selection shows on the
item's own surface (fill/weight) — never a leading-edge bar. Button
labels name the action **and** object (`Delete “Roadmap”?` +
`Delete`); confirmation dialogs are one compact decision: title =
decision, body = only new consequence/recovery info, actions =
`Cancel` + result verb. Destructive irreversible work uses
`AlertDialog`; reversible work prefers undo.

Pointer: default arrow cursor for buttons/menus/tabs; pointing hand
only for links to external resources. Internal navigation is a
Button/tab/sidebar row — never link-styled text. Hover never
reveals the only copy of an essential action. Keyboard: GPUI focus
system + `Action`/`KeyBinding` for commands; focus returns to the
trigger after overlays dismiss; Escape dismisses the topmost layer.

## Icons & assets

One icon family per product surface: the GPUI Kit asset catalog
(`gpui-kit-assets`, Lucide), rendered through `Icon`/`IconName`.
Enable the **full** catalog (`AllAssets`) — the default `Assets`
bundle lacks glyphs and renders blanks. Custom assets are served
by composing an `AssetSource` that delegates to `AllAssets` and
adds app files by path (this app: `AppAssets` in `app/src/main.rs`,
serving `brand/*` from `app/assets/brand/`).

Raw `svg().path(...)` elements only paint when a text color is set
— always apply `.text_color(...)`. Monochrome glyphs (brand mark,
wordmark) render in the theme foreground with transparent
backgrounds; multi-color artwork (the app-icon tile) goes through
`img()` so its colors survive. The exe icon (`favicon.ico`) is
embedded at build time by `app/build.rs`.

## Language

English only for now: the shell locks `Lang::En`, Settings has no
language option, and all copy goes through keys in
`app/src/i18n_catalog.rs` (the Indonesian table is dormant).
Interface copy rules: sentence case; nouns for destinations, verbs
for commands; shortest accurate wording; context carries context
(no “Management”/“Settings” suffixes inside Settings); button
labels are 1–2 words naming the result (`Save`, `Delete`,
`Discard changes`); no trailing periods on labels/buttons;
complete sentences in explanatory/error text end with a period.

## Accessibility & testing

Built on AccessKit: roles, names, states, and actions come from the
interaction layer — name every control, keep focus visible, and
never encode state by color alone. Verify with headless UI
integration tests (`#[gpui_kit::test]`, test-support feature):
real pointer/keyboard/focus/layout behavior without a display.
Check alignment at representative window sizes and zoom levels;
a one-pixel spine drift is a defect, fixed at its structural owner
(shared token/inset), not with pixel patches.

## Page rebuild state

Pages are rebuilt one at a time from scratch on this system. The
current shell carries its permanent window chrome — the Kit title
bar — above an intentionally empty work area. Each step adds
its own layout, state, handlers, and service wiring. Service-layer
workflows in `crates/host` are unaffected and reused as pages
return.

## Do's and Don'ts

Do:

- Read colors, radii, and spacing from `cx.theme()` semantic roles.
- Start from the task: primary work gets the space; chrome stays subordinate.
- Use `Size` tiers and rem helpers so density and zoom scale together.
- Keep one icon family; name icon-only buttons and tooltip the unclear ones.
- Show selection, focus, loading, and errors as distinct, persistent states.

Don't:

- Don't embed raw hex/rgb/hsla outside theme definitions, or invent per-element radii/heights.
- Don't hand-roll menus, popovers, tables, or scrolling that Kit components own.
- Don't reveal essential actions only on hover, or style commands as links.
- Don't nest cards in cards, double padding, or shadow every surface.
- Don't encode meaning by color alone, or ship a screen verified in one theme only.
