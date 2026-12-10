// KEMXTRI Studio redesign specs for FigCraft MCP (create_design).
// Tokens: shadcn/ui preset bcivVvIe (zinc, Nova) per docs/DESIGN.md,
// converted from oklch. Dashboard follows shadcn block dashboard-01
// exactly (Geist everywhere, Tabler icons from assets/icons.json);
// other screens keep Geist Mono for codes/figures. Light theme.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const T = {
  primary: "#18181b", paper: "#ffffff", ink: "#09090b", tint: "#f4f4f5",
  muted: "#71717b", line: "#e4e4e7", danger: "#e7000b", sidebar: "#fafafa",
  chart1: "#d4d4d8", chart3: "#52525c", chart5: "#27272a",
};
const F = { head: "Geist", body: "Geist", mono: "Geist Mono" };
const R = { sm: 6, md: 8, lg: 10, xl: 14 };
const FRAME_W = 1440, FRAME_H = 1080;
const ICONS = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "assets", "icons.json"), "utf8"));
const FX_XS = [{ type: "dropShadow", offset: [0, 1], radius: 2, spread: 0, color: "#0000000d" }];
const FX_SM = [
  { type: "dropShadow", offset: [0, 1], radius: 3, spread: 0, color: "#0000001a" },
  { type: "dropShadow", offset: [0, 1], radius: 2, spread: 0, color: "#0000001a" },
];

const txt = (text, o = {}) => ({
  type: "text", name: o.name ?? "Text", text,
  props: {
    fontFamily: o.font ?? F.body, fontSize: o.size ?? 14, fontWeight: o.weight ?? 400,
    fills: [o.color ?? T.ink], ...(o.align ? { textAlign: o.align } : {}),
    ...(o.ls ? { letterSpacing: o.ls } : {}), ...(o.features ? { features: o.features } : {}),
  },
  ...(o.width ? { width: o.width } : {}),
  ...(o.sizingH ? { props: { fontFamily: o.font ?? F.body, fontSize: o.size ?? 14, fontWeight: o.weight ?? 400, fills: [o.color ?? T.ink], sizingH: o.sizingH } } : {}),
});
const normPad = (p) => {
  if (p === undefined) return 0;
  if (typeof p === "number") return p;
  if (p.length === 2) return [p[0], p[1], p[0], p[1]];
  if (p.length === 3) return [p[0], p[1], p[2], p[1]];
  return p;
};
const box = (name, o = {}) => ({
  type: "frame", name,
  props: {
    fills: o.fills ? o.fills : o.fill ? [o.fill] : [],
    ...(o.stroke ? { strokes: [o.stroke], strokeWeight: 1 } : {}),
    ...(o.strokeSides ? { strokeSides: o.strokeSides } : {}),
    ...(o.effects ? { effects: o.effects } : {}),
    cornerRadius: o.r ?? 0, layout: o.layout === undefined ? "vertical" : o.layout,
    ...(o.layout ? { gap: o.gap ?? 0, padding: normPad(o.pad), mainAlign: o.main ?? "min", crossAlign: o.cross ?? "min" } : {}),
    ...(o.sizingH ? { sizingH: o.sizingH } : {}), ...(o.sizingV ? { sizingV: o.sizingV } : {}),
  },
  ...(o.w ? { width: o.w } : {}), ...(o.h ? { height: o.h } : {}),
  ...(o.children ? { children: o.children } : {}),
});
const rect = (name, w, h, o = {}) => ({
  type: "rectangle", name, width: w, height: h,
  props: { fills: o.fill ? [o.fill] : [], cornerRadius: o.r ?? 0, ...(o.stroke ? { strokes: [o.stroke], strokeWeight: 1 } : {}) },
});

// ---- shared primitives -----------------------------------------------------
const btnPrimary = (label, w) => box("ButtonPrimary", {
  ...(w === "fill" ? { sizingH: "fill" } : { w }), h: 32, fill: T.primary, r: R.lg, layout: "horizontal", main: "center", cross: "center",
  children: [txt(label, { size: 14, weight: 500, color: T.paper })],
});
const btnOutline = (label, w) => box("ButtonOutline", {
  ...(w === "fill" ? { sizingH: "fill" } : { w }), h: 32, fill: T.paper, stroke: T.line, r: R.lg, layout: "horizontal", main: "center", cross: "center",
  children: [txt(label, { size: 14, weight: 500, color: T.ink })],
});
const btnDanger = (label, w) => box("ButtonDestructive", {
  ...(w === "fill" ? { sizingH: "fill" } : { w }), h: 32, fill: T.paper, stroke: T.danger, r: R.lg, layout: "horizontal", main: "center", cross: "center",
  children: [txt(label, { size: 14, weight: 500, color: T.danger })],
});
const btnGhost = (label, w) => box("ButtonGhost", {
  w, h: 32, r: R.lg, layout: "horizontal", main: "center", cross: "center",
  children: [txt(label, { size: 14, weight: 500, color: T.ink })],
});
const input = (placeholder, w) => box("Input", {
  w, h: 32, stroke: T.line, r: R.lg, layout: "horizontal", cross: "center", pad: [0, 10],
  children: [txt(placeholder, { size: 14, color: T.muted })],
});
const chip = (label, active) => box("Chip", {
  h: 24, fill: active ? T.ink : T.tint, r: 12, layout: "horizontal", main: "center", cross: "center", pad: [0, 10],
  children: [txt(label, { size: 12, weight: 500, color: active ? T.paper : T.ink })],
});
// Real Tabler/Lucide vector icons (assets/icons.json, 24x24 path data).
const icon = (name, size = 16, color = T.ink, bg = T.paper) => {
  const ic = ICONS[name];
  if (ic.filled) {
    // No even-odd fill in the engine: disc + cutout glyph in bg color.
    const cut = name === "circle-plus-filled" ? "M12 7v10M7 12h10" : "M20 6 9 17l-5-5";
    return box(`Icon:${name}`, { w: size, h: size, layout: null, children: [
      { type: "ellipse", name: "Disc", x: 0, y: 0, width: size, height: size, props: { fills: [color] } },
      { type: "vector", name: "Cut", x: 0, y: 0, width: size, height: size, props: { path: cut, fill: "none", strokes: [bg], strokeWeight: +(2.4 * size / 24).toFixed(2) } },
    ]});
  }
  return {
    type: "vector", name: `Icon:${name}`, width: size, height: size,
    props: { path: ic.d, fill: "none", strokes: [color], strokeWeight: +(2 * size / 24).toFixed(2) },
  };
};
const checkIcon = (size, color) => ({
  type: "vector", name: "Icon:check", width: size, height: size,
  props: { path: "M20 6 9 17l-5-5", fill: "none", strokes: [color], strokeWeight: +(2 * size / 24).toFixed(2) },
});
const menuBtn = (iconName, label, active, o = {}) => box(active ? "NavItemActive" : "NavItem", {
  h: 32, fill: active ? T.tint : undefined, r: R.md, layout: "horizontal", cross: "center", gap: 8, pad: [0, 8], sizingH: "fill",
  children: [icon(iconName, 16, o.color ?? T.ink), txt(label, { size: 14, weight: active ? 500 : 400, color: o.color ?? T.ink })],
});
const groupLabel = (label) => box("GroupLabel", {
  h: 32, layout: "horizontal", cross: "center", pad: [0, 8], sizingH: "fill",
  children: [txt(label, { size: 12, weight: 500, color: T.chart3 })],
});
const menu = (items) => box("Menu", { layout: "vertical", gap: 4, sizingH: "fill", children: items });
const group = (children) => box("Group", { layout: "vertical", pad: 8, sizingH: "fill", children });
const sidebar = (activeKey) => box("SidebarContainer", {
  w: 288, fill: T.sidebar, layout: "vertical", sizingV: "fill", pad: 8,
  children: [box("SidebarInner", {
    w: 272, sizingV: "fill", fill: T.sidebar, layout: "vertical",
    children: [
      box("SidebarHeader", { layout: "vertical", pad: 8, sizingH: "fill", children: [
        box("BrandButton", { h: 36, r: R.md, layout: "horizontal", cross: "center", gap: 8, pad: [0, 6], sizingH: "fill", children: [
          icon("inner-shadow-top", 20, T.ink),
          txt("KEMXTRI Studio", { size: 16, weight: 600 }),
        ]}),
      ]}),
      box("SidebarContent", { layout: "vertical", gap: 8, sizingH: "fill", sizingV: "fill", children: [
        group([
          box("GroupContent", { layout: "vertical", gap: 8, sizingH: "fill", children: [
            box("QuickRow", { layout: "horizontal", gap: 8, sizingH: "fill", children: [
              box("QuickCreate", { h: 32, fill: T.primary, r: R.md, layout: "horizontal", cross: "center", gap: 8, pad: [0, 8], sizingH: "fill", children: [
                icon("circle-plus-filled", 16, T.paper, T.primary), txt("Quick Create", { size: 14, color: T.paper }),
              ]}),
              box("MailBtn", { w: 32, h: 32, fill: T.paper, stroke: T.line, r: R.md, effects: FX_XS, layout: "horizontal", main: "center", cross: "center", children: [icon("mail", 16, T.ink)] }),
            ]}),
            menu([
              menuBtn("layout-dashboard", "Dashboard", activeKey === "dashboard"),
              menuBtn("folder", "Projects", activeKey === "projects"),
              menuBtn("chart-bar", "Exports", activeKey === "exports"),
              menuBtn("database", "Code Registry", activeKey === "registry"),
            ]),
          ]}),
        ]),
        group([
          groupLabel("Documents"),
          menu([
            menuBtn("database", "Artwork Library", false),
            menuBtn("report", "Data Library", false),
            box("NavItem", { h: 32, r: R.md, layout: "horizontal", cross: "center", gap: 8, pad: [0, 8], sizingH: "fill", children: [
              icon("dots", 16, T.chart3), txt("More", { size: 14, color: T.chart3 }),
            ]}),
          ]),
        ]),
        box("Spacer", { sizingV: "fill" }),
        group([
          menu([
            menuBtn("settings", "Settings", activeKey === "settings"),
            menuBtn("help", "Help", activeKey === "help"),
            menuBtn("search", "Search", false),
          ]),
        ]),
      ]}),
      box("SidebarFooter", { layout: "vertical", pad: 8, sizingH: "fill", children: [
        box("NavUser", { h: 48, r: R.md, layout: "horizontal", cross: "center", gap: 8, pad: [0, 8], sizingH: "fill", children: [
          box("Avatar", { w: 32, h: 32, fill: T.tint, r: R.md, layout: "horizontal", main: "center", cross: "center", children: [txt("OP", { size: 12, weight: 500 })] }),
          box("UserTexts", { layout: "vertical", gap: 0, sizingH: "fill", children: [
            txt("Operator", { size: 14, weight: 500 }),
            txt("kemxtri.db · offline", { size: 12, color: T.muted }),
          ]}),
          icon("dots-vertical", 16, T.muted),
        ]}),
      ]}),
    ],
  })],
});
const header = (crumb, right = []) => box("Header", {
  h: 48, layout: "horizontal", cross: "center", gap: 8, pad: [0, 24], sizingH: "fill", stroke: T.line, strokeSides: [0, 0, 1, 0],
  children: [
    box("SidebarTrigger", { w: 28, h: 28, r: R.md, layout: "horizontal", main: "center", cross: "center", children: [icon("panel-left", 16, T.ink)] }),
    rect("Separator", 1, 16, { fill: T.line }),
    txt(crumb, { size: 16, weight: 500 }),
    box("HeaderSpacer", { sizingH: "fill" }),
    ...right,
  ],
});
const shell = (activeKey, crumb, headerRight, contentChildren) => box("Screen", {
  w: FRAME_W, h: FRAME_H, fill: T.sidebar, layout: "horizontal", pad: [8, 8, 8, 0],
  children: [
    sidebar(activeKey),
    box("PagePanel", { fill: T.paper, stroke: T.line, r: R.xl, effects: FX_SM, layout: "vertical", sizingH: "fill", sizingV: "fill", children: [
      header(crumb, headerRight),
      box("Content", { layout: "vertical", gap: 24, pad: 24, sizingH: "fill", sizingV: "fill", children: contentChildren }),
    ]}),
  ],
});
const pageTitle = (title, sub) => box("TitleBlock", { layout: "vertical", gap: 2, children: [
  txt(title, { font: F.head, size: 24, weight: 600, ls: -0.6 }),
  txt(sub, { size: 14, color: T.muted }),
]});
const card = (children, o = {}) => box("Card", {
  fill: T.paper, stroke: T.line, r: R.xl, layout: "vertical", gap: o.gap ?? 8, pad: o.pad ?? 16,
  ...(o.sizingH ? { sizingH: o.sizingH } : {}), ...(o.h ? { h: o.h } : {}), children,
});
const tableRow = (cells, o = {}) => box("Row", {
  h: o.h ?? 36, layout: "horizontal", cross: "center", gap: 8, pad: [0, 12], sizingH: "fill",
  ...(o.fill ? { fill: o.fill } : {}), ...(o.top ? { stroke: T.line } : {}),
  children: cells.map((c) => box("Cell", { ...(typeof c.w === "number" ? { w: c.w } : { sizingH: "fill" }), children: [txt(c.t, { size: c.size ?? 14, font: c.mono ? F.mono : F.body, weight: c.weight ?? 400, color: c.color ?? T.ink })] })),
});

// ---- screens ---------------------------------------------------------------
// Based on shadcn/ui block dashboard-01, replicated faithfully:
// SectionCards (gradient + shadow-xs, trend badges), ChartAreaInteractive
// (two stacked areas + dashed gridlines, h-9 outline toggle), DataTable
// (tabs, sm outline buttons, bordered table, pagination). Text content
// adapted to export runs; zinc status dot instead of the block's green.
function dashboard() {
  const badge = (iconName, label) => box("Badge", {
    h: 22, fill: T.paper, stroke: T.line, r: 11, effects: FX_XS, layout: "horizontal", cross: "center", gap: 4, pad: [0, 8],
    children: [icon(iconName, 12, T.ink), txt(label, { size: 12, weight: 500 })],
  });
  const secCard = (desc, value, badgeNode, foot1, foot1Icon, foot2) => box("SectionCard", {
    fills: [{ type: "linearGradient", stops: ["#ffffff", "#f4f4f5"] }], stroke: T.line, r: R.xl, effects: FX_XS,
    layout: "vertical", gap: 24, pad: [24, 24], sizingH: "fill",
    children: [
      box("CardHeader", { layout: "horizontal", cross: "min", gap: 8, sizingH: "fill", children: [
        box("Titles", { layout: "vertical", gap: 8, sizingH: "fill", children: [
          txt(desc, { size: 14, color: T.muted }),
          txt(value, { size: 24, weight: 600, ls: -0.6, features: { tnum: true } }),
        ]}),
        badgeNode,
      ]}),
      box("CardFooter", { layout: "vertical", gap: 6, children: [
        box("Foot1", { layout: "horizontal", cross: "center", gap: 8, children: [
          txt(foot1, { size: 14, weight: 500 }), icon(foot1Icon, 16, T.ink),
        ]}),
        txt(foot2, { size: 14, color: T.muted }),
      ]}),
    ],
  });
  // ChartAreaInteractive: stacked areas (mobile = new rows, desktop = all rows)
  const mobile = [120, 150, 90, 180, 240, 160, 210, 140, 260, 180, 230, 170, 280, 200, 240, 190, 260, 220, 180, 240, 270, 210, 250, 230, 260, 240, 280, 250];
  const desktopAdd = [200, 180, 220, 160, 240, 280, 200, 260, 220, 300, 240, 280, 220, 300, 260, 240, 280, 260, 240, 280, 300, 260, 280, 300, 320, 280, 300, 320];
  const PW = 1040, PH = 224, MAXV = 620;
  const px = (i) => Math.round(5 + (i * (PW - 10)) / (mobile.length - 1));
  const py = (v) => Math.round(PH - 5 - (v / MAXV) * (PH - 10));
  const cum2 = mobile.map((v, i) => v + desktopAdd[i]);
  const areaPath = (cum) => {
    const pts = cum.map((v, i) => [px(i), py(v)]);
    let d = `M${pts[0][0]},${pts[0][1]}`;
    for (let i = 1; i < pts.length - 1; i++) {
      const mx = Math.round((pts[i][0] + pts[i + 1][0]) / 2), my = Math.round((pts[i][1] + pts[i + 1][1]) / 2);
      d += ` Q${pts[i][0]},${pts[i][1]} ${mx},${my}`;
    }
    d += ` L${pts[pts.length - 1][0]},${pts[pts.length - 1][1]} L${PW - 5},${PH - 2} L5,${PH - 2} Z`;
    return d;
  };
  const gridLine = (v) => ({ type: "vector", name: "Grid", x: 5, y: py(v), width: PW - 10, height: 1, props: { path: `M0,0 L${PW - 10},0`, fill: "none", strokes: [T.line], strokeWeight: 1, dashes: [3, 3] } });
  const plot = box("Plot", { layout: null, w: PW, h: PH, children: [
    gridLine(150), gridLine(300), gridLine(450), gridLine(600),
    { type: "vector", name: "AreaMobile", x: 0, y: 0, width: PW, height: PH, props: { path: areaPath(mobile), fills: [{ type: "linearGradient", stops: ["#a1a1aa", "#f4f4f5"] }], strokes: [T.primary], strokeWeight: 2 } },
    { type: "vector", name: "AreaDesktop", x: 0, y: 0, width: PW, height: PH, props: { path: areaPath(cum2), fills: [{ type: "linearGradient", stops: ["#27272a", "#d4d4d8"] }], strokes: [T.primary], strokeWeight: 2 } },
  ]});
  const toggleItem = (label, active, pos) => box("ToggleItem", {
    h: 36, fill: active ? T.tint : T.paper, stroke: T.line,
    strokeSides: pos === 0 ? [1, 1, 1, 1] : [1, 1, 1, 0],
    r: pos === 0 ? [8, 0, 0, 8] : pos === 2 ? [0, 8, 8, 0] : 0,
    effects: FX_XS, layout: "horizontal", main: "center", cross: "center", pad: [0, 12],
    children: [txt(label, { size: 14, weight: 500 })],
  });
  const gripCell = () => box("Cell", { w: 32, layout: "horizontal", main: "center", cross: "center", children: [icon("grip-vertical", 16, T.muted)] });
  const checkboxCell = (checked) => box("Cell", { w: 32, layout: "horizontal", main: "center", cross: "center", children: [
    box("Checkbox", { w: 16, h: 16, fill: checked ? T.ink : T.paper, stroke: T.line, r: 4, effects: FX_XS, layout: "horizontal", main: "center", cross: "center", children: checked ? [checkIcon(12, T.paper)] : [] }),
  ]});
  const pageBtn = (iconName, color) => box("PageBtn", { w: 32, h: 32, fill: T.paper, stroke: T.line, r: R.md, effects: FX_XS, layout: "horizontal", main: "center", cross: "center", children: [icon(iconName, 16, color)] });
  const tabPill = (label, count, active) => box("Tab", {
    h: 30, fill: active ? T.paper : undefined, r: R.md, ...(active ? { effects: FX_XS } : {}),
    layout: "horizontal", cross: "center", gap: 6, pad: [0, 8],
    children: [
      txt(label, { size: 14, weight: 500, color: active ? T.ink : "#65656d" }),
      ...(count ? [box("Count", { h: 20, fill: T.tint, r: 10, layout: "horizontal", main: "center", cross: "center", pad: [0, 4], children: [txt(String(count), { size: 11, weight: 500 })] })] : []),
    ],
  });
  const statusBadge = (label) => box("StatusBadge", {
    h: 22, fill: T.paper, stroke: T.line, r: 11, layout: "horizontal", cross: "center", gap: 4, pad: [0, 6],
    children: [
      icon(label === "Completed" ? "circle-check-filled" : "loader", 12, label === "Completed" ? T.ink : T.muted),
      txt(label, { size: 12, color: T.muted }),
    ],
  });
  const scopeBadge = (label) => box("Badge", {
    h: 22, fill: T.paper, stroke: T.line, r: 11, layout: "horizontal", cross: "center", pad: [0, 6],
    children: [txt(label, { size: 12, color: T.muted })],
  });
  const btnSmOutline = (name, iconName, label, trailing) => box(name, {
    h: 32, fill: T.paper, stroke: T.line, r: R.md, effects: FX_XS, layout: "horizontal", cross: "center", gap: 6, pad: [0, 12],
    children: [...(iconName ? [icon(iconName, 16, T.ink)] : []), txt(label, { size: 14, weight: 500 }), ...(trailing ? [icon(trailing, 16, T.ink)] : [])],
  });
  const numCell = (v) => box("Cell", { w: 80, layout: "horizontal", main: "max", children: [
    box("Input", { w: 64, h: 32, layout: "horizontal", main: "max", cross: "center", pad: [0, 8], children: [txt(v, { size: 14, features: { tnum: true } })] }),
  ]});
  const dtRow = (r, first) => box("Row", {
    h: 38, layout: "horizontal", cross: "center", gap: 8, pad: [0, 8], sizingH: "fill", stroke: T.line,
    children: [
      gripCell(),
      checkboxCell(first),
      box("Project", { layout: "horizontal", cross: "center", gap: 6, sizingH: "fill", children: [
        txt(r.name, { size: 14, weight: 500 }),
        txt(`${r.run} · ${r.when}`, { font: F.mono, size: 12, color: T.muted }),
      ]}),
      box("Scope", { w: 126, children: [scopeBadge(r.scope)] }),
      box("Status", { w: 132, children: [statusBadge(r.status)] }),
      numCell(r.rows),
      numCell(r.sheets),
      box("Reviewer", { w: 108, children: [txt("Operator", { size: 14 })] }),
      box("Cell", { w: 40, layout: "horizontal", main: "center", cross: "center", children: [icon("dots-vertical", 16, T.muted)] }),
    ],
  });
  const runs = [
    { run: "R-1042", when: "2026-12-09 14:32", name: "Festival Wristbands", scope: "All rows", status: "Completed", rows: "1,240", sheets: "10" },
    { run: "R-1041", when: "2026-12-08 10:15", name: "Campus Open Day", scope: "New rows only", status: "Completed", rows: "386", sheets: "4" },
    { run: "R-1040", when: "2026-12-06 09:41", name: "Charity Run 2026", scope: "Reprint", status: "Reprint", rows: "120", sheets: "1" },
    { run: "R-1039", when: "2026-12-04 16:08", name: "Festival Wristbands", scope: "All rows", status: "Completed", rows: "1,240", sheets: "10" },
    { run: "R-1038", when: "2026-12-02 11:27", name: "Winter Market", scope: "New rows only", status: "Completed", rows: "64", sheets: "1" },
  ];
  const dtHead = box("Row", {
    h: 40, fill: T.tint, layout: "horizontal", cross: "center", gap: 8, pad: [0, 8], sizingH: "fill",
    children: [
      gripCell(),
      checkboxCell(false),
      box("H", { sizingH: "fill", children: [txt("Project", { size: 14, weight: 500 })] }),
      box("H", { w: 126, children: [txt("Scope", { size: 14, weight: 500 })] }),
      box("H", { w: 132, children: [txt("Status", { size: 14, weight: 500 })] }),
      box("H", { w: 80, layout: "horizontal", main: "max", children: [txt("Wristbands", { size: 14, weight: 500 })] }),
      box("H", { w: 80, layout: "horizontal", main: "max", children: [txt("Sheets", { size: 14, weight: 500 })] }),
      box("H", { w: 108, children: [txt("Reviewer", { size: 14, weight: 500 })] }),
      box("Cell", { w: 40 }),
    ],
  });
  const ghostImport = box("ButtonGhost", {
    h: 32, r: R.md, layout: "horizontal", main: "center", cross: "center", pad: [0, 12],
    children: [txt("Import .kemxtri", { size: 14, weight: 500 })],
  });
  return shell("dashboard", "Dashboard", [ghostImport], [
    box("SectionCards", { layout: "horizontal", gap: 16, sizingH: "fill", children: [
      secCard("Active projects", "4", badge("trending-up", "+12.5%"), "Trending up this month", "trending-up", "Created in the last 6 months"),
      secCard("Wristbands", "12,480", badge("trending-up", "+12.5%"), "Trending up this month", "trending-up", "Generated in the last 30 days"),
      secCard("Sheets exported", "96", badge("trending-down", "-20%"), "Down 20% this period", "trending-down", "Sheets need attention"),
      secCard("Code registry", "31,207", badge("trending-up", "+4.5%"), "Steady performance increase", "trending-up", "Codes issued all time"),
    ]}),
    box("ChartCard", {
      fill: T.paper, stroke: T.line, r: R.xl, effects: FX_SM, layout: "vertical", gap: 24, pad: [24, 24], sizingH: "fill",
      children: [
        box("ChartHead", { layout: "horizontal", cross: "min", gap: 8, sizingH: "fill", children: [
          box("Titles", { layout: "vertical", gap: 8, sizingH: "fill", children: [
            txt("Wristbands generated", { size: 16, weight: 600 }),
            txt("Total for the last 3 months", { size: 14, color: T.muted }),
          ]}),
          box("ToggleGroup", { layout: "horizontal", children: [
            toggleItem("Last 3 months", true, 0), toggleItem("Last 30 days", false, 1), toggleItem("Last 7 days", false, 2),
          ]}),
        ]}),
        box("ChartContent", { layout: "vertical", gap: 8, pad: [24, 0, 0, 0], sizingH: "fill", children: [
          plot,
          box("XLabels", { layout: "horizontal", main: "spaceBetween", pad: [0, 5], sizingH: "fill", children: ["Sep 11", "Oct 1", "Oct 21", "Nov 10", "Nov 30", "Dec 9"].map((d) => txt(d, { size: 12, color: T.muted })) }),
        ]}),
      ],
    }),
    box("DataTable", { layout: "vertical", gap: 24, sizingH: "fill", children: [
      box("TableToolbar", { layout: "horizontal", cross: "center", gap: 8, sizingH: "fill", children: [
        box("Tabs", { layout: "horizontal", gap: 0, pad: 3, fill: T.tint, r: R.lg, children: [
          tabPill("All runs", null, true), tabPill("New rows only", 3, false), tabPill("Reprints", 2, false),
        ]}),
        box("S", { sizingH: "fill" }),
        btnSmOutline("ButtonOutline", "layout-columns", "Customize Columns", "chevron-down"),
        btnSmOutline("ButtonOutline", "plus", "New project", null),
      ]}),
      box("TableWrap", { layout: "vertical", gap: 16, sizingH: "fill", children: [
        box("BorderedTable", { layout: "vertical", stroke: T.line, r: R.lg, sizingH: "fill", children: [
          dtHead, ...runs.map((r, i) => dtRow(r, i === 0)),
        ]}),
        box("Pagination", { layout: "horizontal", cross: "center", gap: 8, sizingH: "fill", children: [
          txt("0 of 128 row(s) selected.", { size: 14, color: T.muted }),
          box("S", { sizingH: "fill" }),
          box("PerPageGroup", { layout: "horizontal", cross: "center", gap: 8, children: [
            txt("Rows per page", { size: 14, weight: 500 }),
            box("PerPage", { w: 80, h: 32, fill: T.paper, stroke: T.line, r: R.md, effects: FX_XS, layout: "horizontal", cross: "center", gap: 4, pad: [0, 8], children: [txt("10", { size: 14 }), box("S", { sizingH: "fill" }), icon("chevron-down", 14, T.muted)] }),
          ]}),
          txt("Page 1 of 13", { size: 14, weight: 500 }),
          box("NavBtns", { layout: "horizontal", gap: 8, children: [
            pageBtn("chevrons-left", T.muted), pageBtn("chevron-left", T.muted), pageBtn("chevron-right", T.ink), pageBtn("chevrons-right", T.ink),
          ]}),
        ]}),
      ]}),
    ]}),
  ]);
}

const here = dirname(fileURLToPath(import.meta.url));
const specsDir = join(here, "specs");
mkdirSync(specsDir, { recursive: true });
const outDir = join(here, "output").replaceAll("\\", "/");
function emit(name, frame) {
  const spec = { name, nodes: [frame], formats: ["figcraft", "png"], output_dir: outDir, overwrite: true };
  const p = join(specsDir, `${name.toLowerCase().replaceAll(" ", "-")}.json`);
  writeFileSync(p, JSON.stringify(spec, null, 1), "utf8");
  console.log("wrote", p);
}
// ---- workspace (wristband) screens -----------------------------------------
const WS_TABS = [["overview", "Overview", 66], ["artwork", "Artwork", 54], ["data", "Data", 38], ["canvas", "Canvas", 54], ["generate", "Generate", 70]];
const wsHead = (active) => [
  box("CrumbRow", { layout: "horizontal", cross: "center", gap: 8, children: [
    txt("Projects", { size: 14, color: T.muted }), txt("/", { size: 14, color: T.muted }),
    txt("Festival Wristbands", { size: 14, weight: 500 }),
  ]}),
  box("Tabs", { layout: "horizontal", gap: 4, sizingH: "fill", children: WS_TABS.map(([k, label, w]) => {
    const on = k === active;
    return box("Tab", { layout: "vertical", gap: 6, pad: [0, 12], children: [
      txt(label, { size: 14, weight: on ? 500 : 400, color: on ? T.ink : T.muted }),
      rect("Underline", w, 2, { fill: on ? T.ink : undefined, r: 1 }),
    ]});
  })}),
  rect("Divider", 1096, 1, { fill: T.line }),
];
const wsShell = (tab, children) => shell("projects", "Projects / Festival Wristbands", [btnOutline("Export…", 96)], [...wsHead(tab), ...children]);
const field = (label, value, mono = false) => box("Field", { layout: "vertical", gap: 6, sizingH: "fill", children: [
  txt(label, { size: 12, weight: 500, color: T.muted }),
  box("Input", { h: 32, stroke: T.line, r: R.lg, layout: "horizontal", cross: "center", pad: [0, 10], sizingH: "fill", children: [txt(value, { size: mono ? 12 : 14, font: mono ? F.mono : F.body })] }),
]});
const metaRow = (label, value) => box("MetaRow", { layout: "horizontal", sizingH: "fill", children: [
  txt(label, { size: 13, color: T.muted, name: "K" }), box("S", { sizingH: "fill" }),
  txt(value, { size: 13, font: F.mono }),
]});
const cardTitle = (t, sub) => box("CardHead", { layout: "vertical", gap: 2, children: [
  txt(t, { font: F.head, size: 16, weight: 600 }),
  ...(sub ? [txt(sub, { size: 13, color: T.muted })] : []),
]});

function projects() {
  const proj = (initial, name, meta, status) => box("ProjectRow", {
    h: 56, layout: "horizontal", cross: "center", gap: 12, pad: [0, 12], sizingH: "fill",
    children: [
      box("Tile", { w: 36, h: 36, fill: T.tint, r: R.md, layout: "horizontal", main: "center", cross: "center", children: [txt(initial, { font: F.head, size: 16, weight: 600 })] }),
      box("Meta", { layout: "vertical", gap: 2, sizingH: "fill", children: [
        txt(name, { size: 15, weight: 500 }),
        txt(meta, { font: F.mono, size: 12, color: T.muted }),
      ]}),
      chip(status, status === "Locked"),
      btnGhost("Open", 64),
    ],
  });
  return shell("projects", "Projects", [btnOutline("Import .kemxtri", 140)], [
    box("TitleRow", { layout: "horizontal", cross: "center", sizingH: "fill", children: [
      pageTitle("Projects", "Wristband projects stored on this PC."),
      box("S", { sizingH: "fill" }), btnPrimary("New project", 128),
    ]}),
    box("Toolbar", { layout: "horizontal", cross: "center", gap: 12, sizingH: "fill", children: [
      input("Search projects…", 280), txt("4 projects", { size: 13, color: T.muted }),
    ]}),
    card([
      proj("F", "Festival Wristbands", "1,240 wristbands · Tyvek 19 mm · Updated 2026-12-09", "Locked"),
      proj("C", "Campus Open Day", "386 wristbands · Fabric 25 mm · Updated 2026-12-08", "Locked"),
      proj("C", "Charity Run 2026", "120 wristbands · Tyvek 19 mm · Updated 2026-12-06", "Draft"),
      proj("W", "Winter Market", "64 wristbands · Vinyl 20 mm · Updated 2026-12-02", "Draft"),
    ], { fill: T.paper, sizingH: "fill", pad: 8, gap: 4 }),
    box("ImportCard", { fill: T.tint, r: R.xl, layout: "horizontal", cross: "center", gap: 12, pad: 16, sizingH: "fill", children: [
      box("Texts", { layout: "vertical", gap: 2, sizingH: "fill", children: [
        txt("Move a project between PCs", { size: 14, weight: 500 }),
        txt("A .kemxtri file carries artwork, data, and merges the code registry — reprints stay identical.", { size: 13, color: T.chart3 }),
      ]}),
      btnOutline("Import…", 110),
    ]}),
  ]);
}

function wsOverview() {
  return wsShell("overview", [
    box("Cols", { layout: "horizontal", gap: 16, sizingH: "fill", children: [
      card([
        cardTitle("Project", "Name and material travel with the wristband."),
        field("Project name", "Festival Wristbands"),
        field("Material (free text)", "Tyvek 19 mm"),
        metaRow("Created", "2026-11-28"),
        metaRow("Project file", "festival-2026.kemxtri"),
        btnOutline("Save changes", 140),
      ], { sizingH: "fill", gap: 12 }),
      box("RightCol", { w: 340, layout: "vertical", gap: 16, children: [
        card([
          cardTitle("Production"),
          metaRow("State", "Locked"),
          metaRow("Generated", "2026-12-09"),
          metaRow("Codes issued", "1,240"),
          metaRow("Sheets", "10"),
        ], { sizingH: "fill", gap: 8 }),
        card([
          txt("Danger zone", { font: F.head, size: 16, weight: 500, color: T.danger }),
          txt("Deleting removes artwork and data rows from this PC. Issued codes stay retired in the registry.", { size: 13, color: T.muted, width: 308 }),
          btnDanger("Delete project…", "fill"),
        ], { sizingH: "fill", gap: 8 }),
      ]}),
    ]}),
  ]);
}

function wsArtwork() {
  return wsShell("artwork", [
    box("Cols", { layout: "horizontal", gap: 16, sizingH: "fill", children: [
      card([
        box("PreviewHead", { layout: "horizontal", cross: "center", sizingH: "fill", children: [
          txt("festival-artwork.pdf", { font: F.mono, size: 13, weight: 500 }),
          box("S", { sizingH: "fill" }), chip("1 page", false),
        ]}),
        box("ArtworkArea", { h: 344, fill: T.chart1, r: R.md, layout: "horizontal", main: "center", cross: "center", sizingH: "fill", children: [
          box("ArtworkTile", { w: 440, h: 224, fill: T.paper, stroke: T.line, r: R.md, layout: "vertical", main: "center", cross: "center", gap: 6, children: [
            txt("ARTWORK PREVIEW", { font: F.mono, size: 13, color: T.muted, ls: 1 }),
            txt("225 × 19 mm strip", { size: 13, color: T.muted }),
          ]}),
        ]}),
        txt("PDF · 2.4 MB · Single page · Not rotated", { font: F.mono, size: 12, color: T.muted }),
      ], { sizingH: "fill", gap: 12 }),
      box("RightCol", { w: 300, layout: "vertical", gap: 16, children: [
        card([
          cardTitle("Inspect"),
          metaRow("File", "festival-artwork.pdf"),
          metaRow("Pages", "1"),
          metaRow("Size", "2.4 MB"),
          metaRow("Strip", "225 × 19 mm"),
        ], { sizingH: "fill", gap: 8 }),
        card([
          btnPrimary("Import artwork", "fill"),
          btnOutline("Fit to strip", "fill"),
          btnDanger("Remove artwork", "fill"),
          txt("JPGs with EXIF orientation are refused at import — they would print other than shown.", { size: 12, color: T.muted, width: 268 }),
        ], { sizingH: "fill", gap: 8 }),
      ]}),
    ]}),
  ]);
}

function wsData() {
  const st = (label) => chip(label, label === "Issued");
  const rows = [
    ["0001", "KMX-8F3K2A91", "Ayu Lestari", "Issued"],
    ["0002", "KMX-8F3K2A92", "Bima Prasetyo", "Issued"],
    ["0003", "KMX-8F3K2A93", "Citra Dewi", "Issued"],
    ["0004", "KMX-8F3K2A94", "Dimas Saputra", "Issued"],
    ["0005", "KMX-8F3K2A95", "Eka Rahmadani", "Ready"],
    ["0006", "KMX-8F3K2A96", "Fajar Nugroho", "Ready"],
  ].map((r) => tableRow([
    { t: r[0], w: 70, mono: true }, { t: r[1], w: "fill", mono: true }, { t: r[2], w: 240 }, { t: "", w: 120 },
  ], { top: true, h: 36 }));
  // status chips are separate nodes appended by index replacement below
  rows.forEach((row, i) => { row.children[3].children = [st(["Issued", "Issued", "Issued", "Issued", "Ready", "Ready"][i])]; });
  return wsShell("data", [
    box("Banner", { fill: T.tint, r: R.lg, layout: "horizontal", cross: "center", gap: 10, pad: [10, 12], sizingH: "fill", children: [
      { type: "ellipse", name: "Dot", width: 8, height: 8, props: { fills: [T.ink] } },
      box("Texts", { layout: "vertical", gap: 2, sizingH: "fill", children: [
        txt("Locked — 1,240 codes issued", { size: 14, weight: 500 }),
        txt("Generate is limited to new rows and reprints. Unlock to print every row again.", { size: 13, color: T.chart3 }),
      ]}),
    ]}),
    box("Toolbar", { layout: "horizontal", cross: "center", gap: 8, sizingH: "fill", children: [
      btnPrimary("Import data file", 150), btnOutline("Create data…", 140),
      box("S", { sizingH: "fill" }),
      txt("1,240 rows", { font: F.mono, size: 13, color: T.muted }), btnGhost("Export CSV", 110),
    ]}),
    card([
      txt("Rows", { font: F.head, size: 16, weight: 500 }),
      box("Table", { layout: "vertical", sizingH: "fill", children: [
        tableRow([{ t: "No.", w: 70, weight: 500, size: 13 }, { t: "UID", w: "fill", weight: 500, size: 13 }, { t: "Name", w: 240, weight: 500, size: 13 }, { t: "Status", w: 120, weight: 500, size: 13 }], { fill: T.tint, h: 34 }),
        ...rows,
      ]}),
    ], { sizingH: "fill", gap: 6 }),
    txt("3 duplicate codes were replaced before locking.", { size: 13, color: T.muted }),
  ]);
}

const qrBlock = () => {
  const pat = ["1111111", "1000101", "1011101", "1101011", "1011101", "1000101", "1111111"];
  return box("QR", { layout: "vertical", gap: 3, children: pat.map((r) => box("QRRow", { layout: "horizontal", gap: 3, children: [...r].map((ch, j) => rect("px", 9, 9, { fill: ch === "1" ? T.ink : T.paper })) })) });
};
function wsCanvas() {
  const el = (name, sub, sel) => box("Element", {
    fill: sel ? T.tint : undefined, r: R.md, layout: "vertical", gap: 2, pad: [8, 10], sizingH: "fill",
    children: [txt(name, { size: 14, weight: sel ? 500 : 400 }), txt(sub, { font: F.mono, size: 11, color: sel ? T.chart3 : T.muted })],
  });
  return wsShell("canvas", [
    box("Cols", { layout: "horizontal", gap: 16, sizingH: "fill", h: 540, children: [
      card([
        cardTitle("Elements"),
        el("QR panel", "X 12 · Y 4 mm", true),
        el("Number panel", "X 96 · Y 4 mm", false),
        el("Static text", "X 150 · Y 6 mm", false),
        txt("Drag on the strip, or type X/Y/W/H.", { size: 12, color: T.muted }),
      ], { w: 232, h: 540, gap: 8 }),
      card([
        box("StripHead", { layout: "horizontal", cross: "center", sizingH: "fill", children: [
          txt("Strip preview — row 1", { font: F.head, size: 16, weight: 500 }),
          box("S", { sizingH: "fill" }), chip("225 mm", false),
        ]}),
        box("Strip", { h: 252, fill: T.chart1, r: R.md, layout: "horizontal", cross: "center", gap: 20, pad: [0, 20], sizingH: "fill", children: [
          box("QRPanel", { w: 92, h: 92, fill: T.paper, stroke: T.ink, r: R.sm, layout: "horizontal", main: "center", cross: "center", children: [qrBlock()] }),
          box("NumberPanel", { w: 150, h: 92, fill: T.paper, stroke: T.line, r: R.sm, layout: "vertical", gap: 4, pad: 10, children: [
            txt("No.", { size: 11, color: T.muted }),
            txt("0001", { font: F.mono, size: 24, weight: 600 }),
            txt("KMX-8F3K2A91", { font: F.mono, size: 11, color: T.muted }),
          ]}),
          txt("FESTIVAL 2026", { font: F.head, size: 20, weight: 600 }),
        ]}),
        txt("Artwork: festival-artwork.pdf · 720 px ↔ 225 mm · Grid 1 mm", { font: F.mono, size: 12, color: T.muted }),
      ], { sizingH: "fill", h: 540, gap: 12 }),
      card([
        cardTitle("Selected: QR panel"),
        box("Fields", { layout: "vertical", gap: 10, sizingH: "fill", children: [
          box("FR", { layout: "horizontal", gap: 10, sizingH: "fill", children: [field("X", "12.0 mm", true), field("Y", "4.0 mm", true)] }),
          box("FR", { layout: "horizontal", gap: 10, sizingH: "fill", children: [field("W", "19.0 mm", true), field("H", "19.0 mm", true)] }),
        ]}),
        txt("PRESETS", { size: 11, weight: 500, color: T.muted }),
        btnOutline("Add QR panel", "fill"),
        btnOutline("Add number panel", "fill"),
        btnOutline("Add static text", "fill"),
        chip("Preflight passed", true),
      ], { w: 284, h: 540, gap: 10 }),
    ]}),
    box("BottomRow", { layout: "horizontal", cross: "center", gap: 12, sizingH: "fill", children: [
      btnPrimary("Save layout", 130),
      txt("Saved on this wristband · Rotation and per-element font keep stored values for now.", { size: 13, color: T.muted }),
    ]}),
  ]);
}

function wsGenerate() {
  const scope = (title, sub, sel) => box("Scope", {
    fill: sel ? T.tint : T.paper, stroke: sel ? T.line : T.line, r: R.md, layout: "horizontal", cross: "center", gap: 10, pad: [8, 12], sizingH: "fill",
    children: [
      { type: "ellipse", name: "Radio", width: 14, height: 14, props: sel ? { fills: [T.ink] } : { fills: [], strokes: [T.muted], strokeWeight: 1 } },
      box("Texts", { layout: "vertical", gap: 1, sizingH: "fill", children: [
        txt(title, { size: 14, weight: 500 }),
        txt(sub, { size: 12, color: sel ? T.chart3 : T.muted }),
      ]}),
    ],
  });
  return wsShell("generate", [
    box("Cols", { layout: "horizontal", gap: 16, sizingH: "fill", children: [
      card([
        cardTitle("Generate sheets", "Writes the print PDF and the companion data file."),
        metaRow("Wristband", "Festival Wristbands"),
        metaRow("Rows", "1,240"),
        metaRow("Sheets", "10"),
        metaRow("Codes to issue", "0 · locked"),
        txt("SCOPE", { size: 11, weight: 500, color: T.muted }),
        scope("All rows", "Every wristband. Locks codes again.", false),
        scope("New rows only", "0 new wristbands since the last run.", true),
        scope("Reprint sheets", "PAGE. 2 to 3 — exactly as printed.", false),
        txt("OUTPUT FOLDER", { size: 11, weight: 500, color: T.muted }),
        box("FolderRow", { layout: "horizontal", gap: 8, sizingH: "fill", children: [
          box("FolderInput", { h: 32, stroke: T.line, r: R.lg, sizingH: "fill", layout: "horizontal", cross: "center", pad: [0, 10], children: [txt("D:\\Print\\Festival Wristbands", { font: F.mono, size: 13 })] }),
          btnGhost("Choose…", 90),
        ]}),
        btnPrimary("Generate 1,240 wristbands", 230),
      ], { sizingH: "fill", gap: 10 }),
      box("RightCol", { w: 330, layout: "vertical", gap: 16, children: [
        card([
          cardTitle("Output preview"),
          box("Sheet", { h: 232, fill: T.paper, stroke: T.line, r: R.md, layout: "vertical", gap: 8, pad: 12, sizingH: "fill", children: [
            box("SRow", { layout: "horizontal", gap: 8, sizingH: "fill", children: [rect("QRmini", 34, 34, { fill: T.ink, r: 3 }), box("Lines", { layout: "vertical", gap: 4, sizingH: "fill", children: [rect("l1", 150, 8, { fill: T.chart1 }), rect("l2", 110, 8, { fill: T.chart1 })] })] }),
            rect("l3", 260, 10, { fill: T.tint }),
            rect("l4", 220, 10, { fill: T.tint }),
            rect("l5", 260, 10, { fill: T.tint }),
          ]}),
        ], { sizingH: "fill", gap: 10 }),
        card([
          metaRow("Progress", "Sheet 4 of 10"),
          box("Track", { h: 8, fill: T.tint, r: 4, layout: "horizontal", sizingH: "fill", children: [rect("Fill", 118, 8, { fill: T.ink, r: 4 })] }),
          txt("Files publish only after the run is recorded and codes are locked.", { size: 12, color: T.muted, width: 298 }),
        ], { sizingH: "fill", gap: 8 }),
      ]}),
    ]}),
  ]);
}

function exportsScreen() {
  const rows = [
    ["R-1042", "2026-12-09 14:32", "Festival Wristbands", "All rows", "1,240", "Completed"],
    ["R-1041", "2026-12-08 10:15", "Campus Open Day", "New rows only", "386", "Completed"],
    ["R-1040", "2026-12-06 09:41", "Charity Run 2026", "Reprint · PAGE. 2–3", "120", "Reprint"],
    ["R-1039", "2026-12-04 16:08", "Festival Wristbands", "All rows", "1,240", "Completed"],
    ["R-1038", "2026-12-02 11:27", "Winter Market", "New rows only", "64", "Completed"],
    ["R-1037", "2026-11-30 08:52", "Campus Open Day", "All rows", "386", "Completed"],
  ].map((r) => {
    const row = tableRow([
      { t: r[0], w: 80, mono: true }, { t: r[1], w: 150, mono: true }, { t: r[2], w: "fill" },
      { t: r[3], w: 170 }, { t: r[4], w: 80, mono: true }, { t: "", w: 110 },
    ], { top: true, h: 38 });
    row.children[5].children = [chip(r[5], r[5] === "Completed")];
    return row;
  });
  return shell("exports", "Exports", [btnOutline("Export CSV", 120)], [
    pageTitle("Exports", "Every Generate run on this PC, newest first."),
    box("Filters", { layout: "horizontal", gap: 8, sizingH: "fill", children: [chip("All runs", true), chip("New rows only", false), chip("Reprints", false)] }),
    card([
      txt("History", { font: F.head, size: 16, weight: 500 }),
      box("Table", { layout: "vertical", sizingH: "fill", children: [
        tableRow([{ t: "Run", w: 80, weight: 500, size: 13 }, { t: "Date", w: 150, weight: 500, size: 13 }, { t: "Project", w: "fill", weight: 500, size: 13 }, { t: "Scope", w: 170, weight: 500, size: 13 }, { t: "Rows", w: 80, weight: 500, size: 13 }, { t: "Status", w: 110, weight: 500, size: 13 }], { fill: T.tint, h: 34 }),
        ...rows,
      ]}),
    ], { sizingH: "fill", gap: 6 }),
    txt("Reprints write only the PDF and never change the lock.", { size: 13, color: T.muted }),
  ]);
}

function registryScreen() {
  const stat = (label, value) => card([
    txt(label, { size: 12, weight: 500, color: T.muted }),
    txt(value, { font: F.mono, size: 22, weight: 600 }),
  ], { sizingH: "fill", gap: 4 });
  const rows = [
    ["KMX-8F3K2A91", "Festival Wristbands", "Festival Wristbands", "2026-12-09", "Issued"],
    ["KMX-8F3K2A92", "Festival Wristbands", "Festival Wristbands", "2026-12-09", "Issued"],
    ["KMX-1C9D44E0", "Campus Open Day", "Campus Open Day", "2026-12-08", "Issued"],
    ["KMX-77B0C1D2", "Charity Run 2026", "Charity Run 2026", "2026-11-21", "Retired"],
    ["KMX-77B0C1D3", "Winter Market", "Winter Market", "2026-11-18", "Issued"],
  ].map((r) => {
    const row = tableRow([
      { t: r[0], w: "fill", mono: true }, { t: r[1], w: 200 }, { t: r[3], w: 120, mono: true }, { t: "", w: 100 },
    ], { top: true, h: 38 });
    row.children[3].children = [chip(r[4], r[4] === "Issued")];
    return row;
  });
  return shell("registry", "Code Registry", [], [
    pageTitle("Code Registry", "Every UID issued on this PC. A code is never issued twice."),
    box("Stats", { layout: "horizontal", gap: 16, sizingH: "fill", children: [
      stat("Issued", "31,207"), stat("Retired", "412"), stat("Projects using codes", "4"),
    ]}),
    box("Toolbar", { layout: "horizontal", cross: "center", gap: 8, sizingH: "fill", children: [
      input("Search by UID…", 300), btnOutline("Search", 96),
      box("S", { sizingH: "fill" }),
      { type: "ellipse", name: "Dot", width: 8, height: 8, props: { fills: [T.danger] } },
      txt("1 clash is holding Generate — replace it on the Data page.", { size: 13, color: T.danger }),
    ]}),
    card([
      txt("Codes", { font: F.head, size: 16, weight: 500 }),
      box("Table", { layout: "vertical", sizingH: "fill", children: [
        tableRow([{ t: "UID", w: "fill", weight: 500, size: 13 }, { t: "Project", w: 200, weight: 500, size: 13 }, { t: "Issued", w: 120, weight: 500, size: 13 }, { t: "Status", w: 100, weight: 500, size: 13 }], { fill: T.tint, h: 34 }),
        ...rows,
      ]}),
    ], { sizingH: "fill", gap: 6 }),
  ]);
}

function settingsScreen() {
  const sw = box("Switch", { w: 44, h: 24, fill: T.ink, r: 12, layout: "horizontal", main: "max", cross: "center", pad: [0, 2], children: [
    { type: "ellipse", name: "Knob", width: 20, height: 20, props: { fills: [T.paper] } },
  ]});
  const setRow = (label, sub, control) => box("SetRow", { layout: "horizontal", cross: "center", gap: 12, sizingH: "fill", children: [
    box("Texts", { layout: "vertical", gap: 2, sizingH: "fill", children: [txt(label, { size: 14, weight: 500 }), txt(sub, { size: 13, color: T.muted })] }),
    control,
  ]});
  return shell("settings", "Settings", [], [
    pageTitle("Settings", "Appearance, backup, and this installation."),
    box("Cols", { layout: "horizontal", gap: 16, sizingH: "fill", children: [
      card([
        cardTitle("Appearance"),
        setRow("Dark mode", "Inverts the zinc scale. Saved to settings.json.", sw),
        setRow("Language", "English is the default. Number formats follow.", box("Segmented", { layout: "horizontal", gap: 2, pad: 2, fill: T.tint, r: R.lg, children: [chip("EN", true), chip("ID", false)] })),
      ], { sizingH: "fill", gap: 14 }),
      card([
        cardTitle("Backup & restore", "A daily zip keeps database and artwork together."),
        txt("KEMXTRI backup 2026-12-10.zip", { font: F.mono, size: 13 }),
        btnPrimary("Back up now", 140),
        box("RestoreRow", { layout: "horizontal", cross: "center", gap: 10, sizingH: "fill", children: [
          btnOutline("Restore…", 120),
          txt("Two-step restore. Current data is backed up first.", { size: 13, color: T.muted }),
        ]}),
      ], { sizingH: "fill", gap: 10 }),
    ]}),
    card([
      cardTitle("About this installation"),
      metaRow("Version", "0.1.0"),
      metaRow("Data folder", "%APPDATA%\\KEMXTRI Studio"),
      metaRow("Platform", "Windows x64 · GPUI"),
      metaRow("Mode", "Offline · Single PC"),
    ], { sizingH: "fill", gap: 8 }),
  ]);
}

function helpScreen() {
  const step = (n, title, desc) => card([
    box("Num", { w: 28, h: 28, fill: T.ink, r: 14, layout: "horizontal", main: "center", cross: "center", children: [txt(String(n), { font: F.head, size: 14, weight: 600, color: T.paper })] }),
    txt(title, { font: F.head, size: 16, weight: 500, width: 188 }),
    txt(desc, { size: 13, color: T.muted, width: 188 }),
  ], { sizingH: "fill", gap: 8 });
  const kbd = (k, label) => box("KbdRow", { layout: "horizontal", cross: "center", gap: 12, sizingH: "fill", children: [
    box("Kbd", { h: 26, fill: T.tint, r: R.sm, layout: "horizontal", main: "center", cross: "center", pad: [0, 10], children: [txt(k, { font: F.mono, size: 12, weight: 500 })] }),
    txt(label, { size: 14, color: T.ink }),
  ]});
  return shell("help", "Help", [], [
    pageTitle("Help", "From artwork to printed sheet — entirely offline."),
    box("Steps", { layout: "horizontal", gap: 16, sizingH: "fill", children: [
      step(1, "Import artwork", "PDF, PNG, or JPG up to 5 MB. Damaged or rotated JPGs are refused."),
      step(2, "Prepare data", "Generate QR codes and sequential numbers, or import a file."),
      step(3, "Lay out the canvas", "Place QR, number, and text panels on the 225 mm strip."),
      step(4, "Generate & reprint", "Generate locks the codes. Reprints are identical, sheet for sheet."),
    ]}),
    box("Cols", { layout: "horizontal", gap: 16, sizingH: "fill", children: [
      card([
        cardTitle("Shortcuts"),
        kbd("Ctrl+S", "Save canvas layout"),
        kbd("Ctrl+Enter", "Generate sheets"),
        kbd("Ctrl+K", "Search the code registry"),
      ], { sizingH: "fill", gap: 10 }),
      card([
        cardTitle("On this PC", "No sign-in, no server, no uploads."),
        txt("Projects, artwork, codes, and backups live in %APPDATA%\\KEMXTRI Studio. Projects move as single .kemxtri files.", { size: 13, color: T.muted, width: 410 }),
      ], { sizingH: "fill", gap: 8 }),
    ]}),
  ]);
}

emit("Dashboard", dashboard());
emit("Projects", projects());
emit("Wristband Overview", wsOverview());
emit("Wristband Artwork", wsArtwork());
emit("Wristband Data", wsData());
emit("Wristband Canvas", wsCanvas());
emit("Wristband Generate", wsGenerate());
emit("Exports", exportsScreen());
emit("Code Registry", registryScreen());
emit("Settings", settingsScreen());
emit("Help", helpScreen());
