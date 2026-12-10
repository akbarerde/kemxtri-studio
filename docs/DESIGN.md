---
name: KEMXTRI Studio
description: Design system generated from shadcn/ui preset bcivVvIe (Nova, zinc).
preset:
  code: "bcivVvIe"
  version: "b"
  style: "nova"
  baseColor: "zinc"
  theme: "zinc"
  chartColor: "zinc"
  iconLibrary: "tabler"
  font: "geist"
  fontHeading: "inherit"
  radius: "default"
  menuAccent: "subtle"
  menuColor: "default"
  url: "https://ui.shadcn.com/create?preset=bcivVvIe"
generatedWith: "npx shadcn@latest init --preset bcivVvIe --base ui-sdk --template vite --pointer"
colors:
  background: "oklch(1 0 0)"
  foreground: "oklch(0.141 0.005 285.823)"
  card: "oklch(1 0 0)"
  card-foreground: "oklch(0.141 0.005 285.823)"
  popover: "oklch(1 0 0)"
  popover-foreground: "oklch(0.141 0.005 285.823)"
  primary: "oklch(0.21 0.006 285.885)"
  primary-foreground: "oklch(0.985 0 0)"
  secondary: "oklch(0.967 0.001 286.375)"
  secondary-foreground: "oklch(0.21 0.006 285.885)"
  muted: "oklch(0.967 0.001 286.375)"
  muted-foreground: "oklch(0.552 0.016 285.938)"
  accent: "oklch(0.967 0.001 286.375)"
  accent-foreground: "oklch(0.21 0.006 285.885)"
  destructive: "oklch(0.577 0.245 27.325)"
  border: "oklch(0.92 0.004 286.32)"
  input: "oklch(0.92 0.004 286.32)"
  ring: "oklch(0.705 0.015 286.067)"
  chart-1: "oklch(0.871 0.006 286.286)"
  chart-2: "oklch(0.552 0.016 285.938)"
  chart-3: "oklch(0.442 0.017 285.786)"
  chart-4: "oklch(0.37 0.013 285.805)"
  chart-5: "oklch(0.274 0.006 286.033)"
  sidebar: "oklch(0.985 0 0)"
  sidebar-foreground: "oklch(0.141 0.005 285.823)"
  sidebar-primary: "oklch(0.21 0.006 285.885)"
  sidebar-primary-foreground: "oklch(0.985 0 0)"
  sidebar-accent: "oklch(0.967 0.001 286.375)"
  sidebar-accent-foreground: "oklch(0.21 0.006 285.885)"
  sidebar-border: "oklch(0.92 0.004 286.32)"
  sidebar-ring: "oklch(0.705 0.015 286.067)"
colorsDark:
  background: "oklch(0.141 0.005 285.823)"
  foreground: "oklch(0.985 0 0)"
  card: "oklch(0.21 0.006 285.885)"
  card-foreground: "oklch(0.985 0 0)"
  popover: "oklch(0.21 0.006 285.885)"
  popover-foreground: "oklch(0.985 0 0)"
  primary: "oklch(0.92 0.004 286.32)"
  primary-foreground: "oklch(0.21 0.006 285.885)"
  secondary: "oklch(0.274 0.006 286.033)"
  secondary-foreground: "oklch(0.985 0 0)"
  muted: "oklch(0.274 0.006 286.033)"
  muted-foreground: "oklch(0.705 0.015 286.067)"
  accent: "oklch(0.274 0.006 286.033)"
  accent-foreground: "oklch(0.985 0 0)"
  destructive: "oklch(0.704 0.191 22.216)"
  border: "oklch(1 0 0 / 10%)"
  input: "oklch(1 0 0 / 15%)"
  ring: "oklch(0.552 0.016 285.938)"
  chart-1: "oklch(0.871 0.006 286.286)"
  chart-2: "oklch(0.552 0.016 285.938)"
  chart-3: "oklch(0.442 0.017 285.786)"
  chart-4: "oklch(0.37 0.013 285.805)"
  chart-5: "oklch(0.274 0.006 286.033)"
  sidebar: "oklch(0.21 0.006 285.885)"
  sidebar-foreground: "oklch(0.985 0 0)"
  sidebar-primary: "oklch(0.488 0.243 264.376)"
  sidebar-primary-foreground: "oklch(0.985 0 0)"
  sidebar-accent: "oklch(0.274 0.006 286.033)"
  sidebar-accent-foreground: "oklch(0.985 0 0)"
  sidebar-border: "oklch(1 0 0 / 10%)"
  sidebar-ring: "oklch(0.552 0.016 285.938)"
typography:
  fontSans: "'Geist Variable', sans-serif"
  fontHeading: "var(--font-sans)"
rounded:
  base: "0.625rem (10px)"
  sm: "calc(var(--radius) * 0.6) = 6px"
  md: "calc(var(--radius) * 0.8) = 8px"
  lg: "var(--radius) = 10px"
  xl: "calc(var(--radius) * 1.4) = 14px"
  2xl: "calc(var(--radius) * 1.8) = 18px"
  3xl: "calc(var(--radius) * 2.2) = 22px"
  4xl: "calc(var(--radius) * 2.6) = 26px"
---

# Design System — preset `bcivVvIe`

This document is generated from the shadcn/ui preset **`bcivVvIe`**
only. Every token value below comes from the preset's generated CSS
(`src/index.css` of a project initialized with
`npx shadcn@latest init --preset bcivVvIe --base ui-sdk --template vite --pointer`)
and the preset axes from `npx shadcn@latest preset decode bcivVvIe`.
Never decode preset codes by hand; regenerate them with the CLI.

## Preset axes

| Axis | Value |
| ---- | ----- |
| Code / version | `bcivVvIe` / `b` |
| Style | `nova` (project style: `ui-sdk-nova`) |
| Base | `ui-sdk` (`@ui-sdk/react` primitives) |
| Base color / theme / chart color | `zinc` / `zinc` / `zinc` |
| Icon library | `tabler` (`@tabler/icons-react`) |
| Font / heading font | `geist` / `inherit` (heading = sans) |
| Radius | `default` (`--radius: 0.625rem`) |
| Menu accent / menu color | `subtle` / `default` |
| Pointer cursor | enabled (`--pointer`): buttons use `cursor: pointer` |
| CSS variables | on (`cssVariables: true`) — components consume tokens, never raw palette classes |

Preset URL: <https://ui.shadcn.com/create?preset=bcivVvIe>

## Principles

1. **Semantic tokens only.** Components reference `background`, `foreground`, `primary`, `muted-foreground`, `border`, `ring`, … — never raw zinc steps or one-off hex.
2. **One accent.** The zinc ink ramp carries action and selection; charts share the same hue family. No second accent color.
3. **Flat by default.** Surfaces separate by token steps (`card` on `background`, `sidebar` beside `background`) and the preset's base `border-border` hairline. Shadows are not part of the token set.
4. **Compose, don't reinvent.** Settings = Card + form controls; dashboard = Sidebar + Card + Chart + Table. Use built-in variants (`variant`, `size`) before custom classes.
5. **Dark-mode safe.** Every component works in `:root` and `.dark` by consuming variables; no manual `dark:` color overrides.

## Colors

Oklch values exactly as generated. Light is `:root`; dark is `.dark`.
The chart ramp is identical in both themes.

| Token | Light | Dark |
| ----- | ----- | ---- |
| `background` | `oklch(1 0 0)` | `oklch(0.141 0.005 285.823)` |
| `foreground` | `oklch(0.141 0.005 285.823)` | `oklch(0.985 0 0)` |
| `card` / `popover` | `oklch(1 0 0)` | `oklch(0.21 0.006 285.885)` |
| `card-foreground` / `popover-foreground` | `oklch(0.141 0.005 285.823)` | `oklch(0.985 0 0)` |
| `primary` | `oklch(0.21 0.006 285.885)` | `oklch(0.92 0.004 286.32)` |
| `primary-foreground` | `oklch(0.985 0 0)` | `oklch(0.21 0.006 285.885)` |
| `secondary` / `muted` / `accent` | `oklch(0.967 0.001 286.375)` | `oklch(0.274 0.006 286.033)` |
| `secondary-foreground` / `accent-foreground` | `oklch(0.21 0.006 285.885)` | `oklch(0.985 0 0)` |
| `muted-foreground` | `oklch(0.552 0.016 285.938)` | `oklch(0.705 0.015 286.067)` |
| `destructive` | `oklch(0.577 0.245 27.325)` | `oklch(0.704 0.191 22.216)` |
| `border` / `input` | `oklch(0.92 0.004 286.32)` | `oklch(1 0 0 / 10%)` / `oklch(1 0 0 / 15%)` |
| `ring` | `oklch(0.705 0.015 286.067)` | `oklch(0.552 0.016 285.938)` |
| `chart-1` | `oklch(0.871 0.006 286.286)` | same |
| `chart-2` | `oklch(0.552 0.016 285.938)` | same |
| `chart-3` | `oklch(0.442 0.017 285.786)` | same |
| `chart-4` | `oklch(0.37 0.013 285.805)` | same |
| `chart-5` | `oklch(0.274 0.006 286.033)` | same |
| `sidebar` | `oklch(0.985 0 0)` | `oklch(0.21 0.006 285.885)` |
| `sidebar-foreground` / `sidebar-accent-foreground` | `oklch(0.141 0.005 285.823)` / `oklch(0.21 0.006 285.885)` | `oklch(0.985 0 0)` (both) |
| `sidebar-primary` | `oklch(0.21 0.006 285.885)` | `oklch(0.488 0.243 264.376)` |
| `sidebar-primary-foreground` | `oklch(0.985 0 0)` | `oklch(0.985 0 0)` |
| `sidebar-accent` | `oklch(0.967 0.001 286.375)` | `oklch(0.274 0.006 286.033)` |
| `sidebar-border` | `oklch(0.92 0.004 286.32)` | `oklch(1 0 0 / 10%)` |
| `sidebar-ring` | `oklch(0.705 0.015 286.067)` | `oklch(0.552 0.016 285.938)` |

Base layer (from the generated CSS): every element gets
`border-border` + `outline-ring/50`; `body` is `bg-background
text-foreground`; the root font is Geist (`font-sans`).

## Typography

One family for everything: **Geist Variable** (`--font-sans`), with
`--font-heading: var(--font-sans)` — headings inherit the sans.
There is no separate display or mono token in this preset.

| Utility | Size | Typical weight |
| ------- | ---- | -------------- |
| `text-xs` | 0.75rem | 400–500 (labels, captions) |
| `text-sm` | 0.875rem | 500 (controls), 400 (body copy) |
| `text-base` | 1rem | 400 (body) |
| `text-lg` | 1.125rem | 500–600 (headings) |
| `text-xl` | 1.25rem | 600 (headings) |
| `text-2xl` | 1.5rem | 600 (page titles, KPI figures) |

Controls pair `text-sm` with `font-medium`; hierarchy comes from
size and weight only — one family, no display face.

## Spacing, radius, elevation

- **Spacing:** Tailwind's 4px-based scale (`gap-1` = 0.25rem … `gap-6` = 1.5rem). Stack with `flex flex-col gap-*`; never `space-x-*`/`space-y-*`.
- **Radius:** `--radius: 0.625rem` (10px) drives the scale — `sm` 6px, `md` 8px, `lg` 10px, `xl` 14px, `2xl` 18px, `3xl` 22px, `4xl` 26px. Controls use `rounded-lg`; cards `rounded-xl`.
- **Elevation:** token steps, not shadows. `card`/`popover` surfaces sit on `background`; hairlines come from `border`. Focus elevation is the ring (`ring-3 ring-ring/50` on buttons).

## Components

Primitives come from `@ui-sdk/react`; shadcn wrappers own the
visuals (`cva` variants). Rules that ship with the preset's
components: items always inside their group (`SelectItem` →
`SelectGroup`, `TabsTrigger` → `TabsList`, `CommandItem` →
`CommandGroup`); forms use `FieldGroup`/`Field` with
`data-invalid`/`aria-invalid` states; full Card composition
(`CardHeader`, `CardTitle`, `CardDescription`, `CardContent`,
`CardFooter`); `Badge` for status instead of custom spans;
`Separator` instead of `<hr>`; `Skeleton` for loading; `Empty` for
empty states; callouts use `Alert`.

### Button (generated spec)

Base: inline-flex, centered, `rounded-lg`, `text-sm font-medium`,
16px icons (`size-4`), `focus-visible` ring (`border-ring` +
`ring-3 ring-ring/50`), 1px press translation, disabled at 50%
opacity with pointer events off, `aria-invalid` ring in
`destructive/20` (dark: `/40`).

| Variant | Recipe |
| ------- | ------ |
| `default` | `bg-primary text-primary-foreground`, hover `bg-primary/80` |
| `outline` | `border-border bg-background`, hover `bg-muted` (dark: `border-input bg-input/30`, hover `bg-input/50`) |
| `secondary` | `bg-secondary text-secondary-foreground`, hover +5% foreground mix |
| `ghost` | transparent; hover `bg-muted` (dark `/50`) |
| `destructive` | `bg-destructive/10 text-destructive`, hover `/20`, invalid ring `/20` (dark `/40`) |
| `link` | `text-primary underline-offset-4`, hover underline |

| Size | Height | Padding | Text | Icon |
| ---- | ------ | ------- | ---- | ---- |
| `xs` | `h-6` (1.5rem) | `px-2` | `text-xs` | `size-3` |
| `sm` | `h-7` (1.75rem) | `px-2.5` | `text-[0.8rem]` | `size-3.5` |
| `default` | `h-8` (2rem) | `px-2.5`, `gap-1.5` | `text-sm` | `size-4` |
| `lg` | `h-9` (2.25rem) | `px-2.5`, `gap-1.5` | `text-sm` | `size-4` |
| `icon-xs` / `icon-sm` / `icon` / `icon-lg` | `size-6` / `size-7` / `size-8` / `size-9` | — | — | as size |

Icon placement inside buttons uses `data-icon="inline-start"` /
`data-icon="inline-end"`; the button adjusts inline padding from
`has-data-[icon=…]` — never add manual padding or sizing classes to
icons inside components.

### Color-role recipes

- **Surface:** `card` on `background`; `popover` for floating layers; `sidebar` beside `background`.
- **Muted text/details:** `muted-foreground` on `background`/`card`.
- **Quiet fills:** `muted`/`secondary`/`accent` for hover, selected rows, chips; `-foreground` pairs carry the text.
- **Focus:** `border-ring` + `ring-ring/50`; invalid: `border-destructive` + `ring-destructive/20`.
- **Sidebar:** `sidebar` background, `sidebar-foreground` text, `sidebar-accent` hover/active (menuAccent `subtle`), `sidebar-border` hairlines, `sidebar-primary` for the brand/active mark.

## Icons

`iconLibrary: tabler` — `@tabler/icons-react`, passed as objects
(`icon={CheckIcon}`), never string lookups or manual `size-*` on
icons inside components (components size them: button icons are
16px at default size, 14px at `sm`, 12px at `xs`).

## Accessibility baseline

- Focus visible everywhere: `ring-3 ring-ring/50` + `border-ring` on interactive elements; invalid state switches both to destructive.
- Every control named (visible label or `aria-label`); dialogs/sheets require titles (`sr-only` when hidden).
- Pointer cursor on buttons and `[role="button"]` (preset `--pointer`), except disabled.
- Semantic tokens in both themes — verify contrast in light **and** dark; never ship a `dark:`-only color fix.

## Do's and Don'ts

Do:

- Consume semantic tokens (`bg-primary`, `text-muted-foreground`, `border-border`) in both themes.
- Use `size-*` when width = height, `truncate` for ellipsis, `gap-*` for stacks.
- Compose with existing components and built-in variants before custom markup.
- Keep the chart ramp zinc-only (chart-1…5), identical in both themes.

Don't:

- Don't use raw palette classes (`bg-zinc-500`) or manual `dark:` color overrides.
- Don't add `space-x-*`/`space-y-*`, manual `z-index` on overlays, or sizing classes on icons inside components.
- Don't hand-roll menus, dialogs, badges, separators, skeletons, or empty states that the preset ships.
- Don't decode or edit preset codes by hand — resolve/apply with the CLI (`preset decode`, `preset resolve`, `apply`, `init --preset`).

## Applying this preset

```bash
# New project
npx shadcn@latest init --preset bcivVvIe --base ui-sdk --template vite --pointer

# Existing project (keeps the project's base)
npx shadcn@latest apply bcivVvIe            # full preset
npx shadcn@latest apply bcivVvIe --only theme,font

# Inspect
npx shadcn@latest preset decode bcivVvIe
npx shadcn@latest preset resolve --json
```
