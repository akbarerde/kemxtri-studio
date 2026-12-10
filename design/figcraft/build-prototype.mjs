// Build the clickable FigCraft prototype: all screens in one document
// with onClick navigate interactions (proto.interaction.add) + a flow.
// Reads specs/*.json produced by build-specs.mjs; writes specs/prototype.json
// (run_figcraft_commands args). Then:
//   node D:\Projects\figcraft-mcp-server\call.mjs run_figcraft_commands specs/prototype.json out.json
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const specsDir = join(here, "specs");
const outDir = join(here, "output").replaceAll("\\", "/");

const ORDER = [
  "Dashboard", "Projects", "Wristband Overview", "Wristband Artwork",
  "Wristband Data", "Wristband Canvas", "Wristband Generate",
  "Exports", "Code Registry", "Settings", "Help",
];
const screens = ORDER.map((name) => {
  const spec = JSON.parse(readFileSync(join(specsDir, `${name.toLowerCase().replaceAll(" ", "-")}.json`), "utf8").replace(/^\uFEFF/, ""));
  return { name, tree: spec.nodes[0] };
});
const idxOf = (name) => ORDER.indexOf(name);

// ---- tree search helpers (paths are children-index lists) -------------------
function* walk(node, path = []) {
  yield { node, path };
  for (let i = 0; i < (node.children?.length ?? 0); i++) yield* walk(node.children[i], [...path, i]);
}
const findAll = (tree, pred) => [...walk(tree)].filter(({ node }) => pred(node)).map(({ path }) => path);
const textOf = (node) => node.type === "text" ? node.text : node.children?.map(textOf).find((t) => t !== undefined);
const ref = (step, path) => `$steps[${step}]${path.map((i) => `.children[${i}]`).join("")}.id`;

// label -> destination frame name
const DEST = {
  Dashboard: "Dashboard", Projects: "Projects", Exports: "Exports",
  "Code Registry": "Code Registry", Settings: "Settings", Help: "Help",
  Overview: "Wristband Overview", Artwork: "Wristband Artwork", Data: "Wristband Data",
  Canvas: "Wristband Canvas", Generate: "Wristband Generate",
  Open: "Wristband Overview", "New project": "Projects", "Import .kemxtri": "Projects",
  "Artwork Library": "Wristband Artwork", "Data Library": "Wristband Data",
  Search: "Code Registry", "Quick Create": "Projects",
};

const steps = [];
screens.forEach((s, i) => {
  steps.push({ id: "node.create", params: { ...s.tree, name: s.name, x: i * 1560, y: 0 } });
});

let wired = 0;
const wire = (fromStep, path, destName) => {
  const dest = idxOf(destName);
  if (dest === fromStep || dest < 0) return;
  steps.push({
    id: "proto.interaction.add",
    params: {
      id: ref(fromStep, path),
      trigger: { type: "onClick" },
      action: { type: "navigate", dest: `$steps[${dest}].id` },
      transition: { type: "smartAnimate" },
      durationMs: 300,
    },
  });
  wired++;
};

screens.forEach((s, si) => {
  const t = s.tree;
  // sidebar (dashboard-01 anatomy): brand -> Dashboard, nav items by
  // label, Quick Create -> Projects, footer user -> Settings
  for (const p of findAll(t, (n) => n.name === "BrandButton")) wire(si, p, "Dashboard");
  for (const p of findAll(t, (n) => n.name === "QuickCreate")) wire(si, p, "Projects");
  for (const p of findAll(t, (n) => n.name === "NavUser")) wire(si, p, "Settings");
  for (const p of findAll(t, (n) => n.name?.startsWith("NavItem"))) {
    const label = textOf(p.reduce((n, i) => n.children[i], t));
    if (DEST[label]) wire(si, p, DEST[label]);
  }
  // workspace tabs (by tab label order in the Tabs row)
  for (const tabsPath of findAll(t, (n) => n.name === "Tabs")) {
    const tabs = tabsPath.reduce((n, i) => n.children[i], t);
    tabs.children.forEach((tab, ti) => {
      const label = textOf(tab);
      if (DEST[label]) wire(si, [...tabsPath, ti], DEST[label]);
    });
  }
  // breadcrumb "Projects" text in workspace screens
  for (const crumbPath of findAll(t, (n) => n.name === "CrumbRow")) {
    wire(si, [...crumbPath, 0], "Projects");
  }
  // labelled buttons: Open (project rows), New project, Import .kemxtri
  for (const p of findAll(t, (n) => (n.name === "ButtonGhost" || n.name === "ButtonPrimary" || n.name === "ButtonOutline"))) {
    const label = textOf(p.reduce((n, i) => n.children[i], t));
    if (DEST[label]) wire(si, p, DEST[label]);
  }
});

steps.push({ id: "proto.flow.add", params: { start: "$steps[0].id", name: "Main flow" } });

const args = {
  name: "Prototype",
  output_dir: outDir,
  overwrite: true,
  preview: false,
  formats: ["figcraft"],
  steps,
};
const out = join(specsDir, "prototype.json");
writeFileSync(out, JSON.stringify(args, null, 1), "utf8");
console.log(`wrote ${out} — ${screens.length} frames, ${wired} click interactions, flow start: Dashboard`);
