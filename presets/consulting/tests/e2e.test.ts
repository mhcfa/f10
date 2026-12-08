import { spawnSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, describe, expect, it } from "vitest";

import {
  assetBytes,
  box,
  builtDocument,
  callout,
  chart,
  flex,
  fr,
  image,
  layer,
  layerItem,
  linearGradient,
  lineSeries,
  multiScenarioLines,
  page,
  pt,
  referenceLine,
  row,
  serializeDocumentSpec,
  stack,
  strong,
  table,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  timelineBars,
} from "f10-engine";
import type { DocumentSpec } from "f10-engine";
import { compile } from "f10-engine/node";

import { createConsulting } from "../src/index.js";

const PRESET_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const REPO_ROOT = resolve(PRESET_ROOT, "../..");
const SRC_DIR = resolve(PRESET_ROOT, "src");
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");

const EXPECTED_RUNTIME_EXPORTS = [
  "CONSULTING_COLOR_TOKENS",
  "CONSULTING_DARK_16X9",
  "CONSULTING_DARK_4X5",
  "CONSULTING_DARK_COLORS",
  "CONSULTING_FORMATS",
  "CONSULTING_LIGHT_16X9",
  "CONSULTING_LIGHT_4X5",
  "CONSULTING_LIGHT_COLORS",
  "CONSULTING_TABLE_STYLES",
  "CONSULTING_TEXT_STYLES",
  "applyFinancialInlines",
  "applyFinancialTextRules",
  "consultingThemes",
  "createConsulting",
  "resolveFormatProfile",
  "upper",
];

const REMOVED_STANDALONE_EXPORTS = [
  "branding",
  "bullets",
  "consultingDocument",
  "consultingPage",
  "disclaimer",
  "exhibitFrame",
  "footer",
  "hero",
  "kpi",
  "module",
  "p",
  "slideGrid",
  "source",
  "sticker",
  "takeaway",
  "toc",
  "tracker",
];

const VALID_PNG_1X1 = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 240, 152, 0, 0, 1, 108, 0,
  241, 91, 53, 52, 97, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

const tempDirs: string[] = [];

afterAll(() => {
  for (const dir of tempDirs) {
    rmSync(dir, { recursive: true, force: true });
  }
});

function collectTsFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...collectTsFiles(full));
    } else if (entry.isFile() && entry.name.endsWith(".ts")) {
      out.push(full);
    }
  }
  return out.toSorted();
}

function buildHybrid16x9Deck(): DocumentSpec {
  const {
    branding,
    bullets,
    disclaimer,
    document: consultingDocument,
    exhibitFrame,
    footer,
    hero,
    kpi,
    module,
    p,
    page: consultingPage,
    slideGrid,
    source,
    sticker,
    takeaway,
    toc,
    tracker,
  } = createConsulting("16:9");

  // Raw full-bleed f10 photo + gradient-scrim cover (zero preset lock-in).
  const fullBleedCover = page(
    { id: "cover", bookmark: "Cover" },
    layer([
      layerItem({ align: "stretch", valign: "stretch" }, image("hero-photo", { fit: "cover" })),
      layerItem(
        { align: "stretch", valign: "stretch" },
        box({
          fill: linearGradient({
            start: { x: 0, y: 0 },
            end: { x: 0, y: 1 },
            stops: [
              { offset: 0, color: "#00356B55" },
              { offset: 1, color: "#171717E6" },
            ],
          }),
        }),
      ),
      layerItem(
        { align: "start", valign: "end", inset: { top: 48, right: 48, bottom: 54, left: 48 } },
        stack({ gap: 10 }, [
          text("heroEyebrow", "ANNUAL INVESTOR BRIEFING · FY 2026E", { color: "#A9CFF0" }),
          text("heroTitleDisplay", "Acme Global Holdings", { color: "#FFFFFF" }),
          text(
            "heroSubtitle",
            "Full-bleed raw f10 cover seamlessly mixed with f10-engine/presets/consulting spreads.",
            {
              color: "#E5E5E5",
            },
          ),
        ]),
      ),
    ]),
  );

  const tocPage = consultingPage(
    {
      id: "toc",
      bookmark: "Contents",
      top: { left: branding("Acme Advisory", "investor briefing"), right: sticker("confidential") },
      title: "Agenda & Contents",
      lead: "Jump directly to any section using clickable internal PDF links.",
      bottom: footer({ pageNumber: "pageOfTotal" }),
    },
    toc([
      { title: "Executive Overview", target: "sec-overview" },
      { title: "Financial Performance & Tables", target: "sec-tables" },
      { title: "Forecast Exhibits & Scenarios", target: "sec-exhibits" },
      { title: "Raw Primitives Inside Grid Modules", target: "sec-hybrid" },
      { title: "Closing & Important Disclosures", target: "sec-closing" },
    ]),
  );

  const darkDivider = consultingPage(
    {
      id: "sec-overview",
      theme: "dark",
      bookmark: "01 Executive Overview",
      top: { left: tracker("01 · executive overview"), right: sticker("fy 2026e") },
      bottom: footer({ pageNumber: "pageOfTotal" }),
    },
    hero({
      numeral: "01",
      title: "Durable expansion across core enterprise segments",
      titleScale: "section",
      rule: "accent",
      subtitle: "Dark theme switch paints #171717 canvas automatically with lifted accents.",
      valign: "optical",
    }),
  );

  const tablesSlide = consultingPage(
    {
      id: "sec-tables",
      bookmark: "02 Financial Tables",
      top: { left: tracker("02 · financials") },
      title: "Revenue growth (+14% YoY) drove +240 bps operating leverage",
      lead: "Summary regular table paired with compact schedule table and scoped dark KPI panel.",
      bottom: footer({
        source: source({
          note: "Non-GAAP basis excluding +$12M restructuring credit.",
          cite: "Company filings, FY 2026E estimates.",
        }),
        pageNumber: "pageOfTotal",
      }),
    },
    slideGrid([
      module(
        { span: "5x4", title: "Segment Summary ($M)", subtitle: "Regular table style" },
        table({
          tableStyle: "regular",
          columns: [
            tableColumn(fr(2), { align: "start" }),
            tableColumn(fr(1), { align: "end" }),
            tableColumn(fr(1), { align: "end" }),
          ],
          headers: [tableHeaderRow(["Segment", "FY25", "FY26E"])],
          rows: [
            tableRow(["Cloud", "$310", "$372"]),
            tableRow(["Services", "$145", "$158"]),
            tableRow(["Subtotal", "$455", "$530"], { kind: "subtotal" }),
            tableRow(["Hardware", "$105", "$115"]),
            tableRow(["Total", "$560", "$645"], { kind: "total" }),
          ],
        }),
      ),
      module(
        { span: "4x4", title: "Margin Schedule", subtitle: "Schedule table style" },
        table({
          tableStyle: "schedule",
          columns: [
            tableColumn(fr(2), { align: "start" }),
            tableColumn(fr(1), { align: "end" }),
            tableColumn(fr(1), { align: "end" }),
          ],
          headers: [tableHeaderRow(["Line Item", "FY25", "FY26E"])],
          rows: [
            tableRow(["Profitability", "", ""], { kind: "section" }),
            tableRow(["Gross margin", "68.2%", "70.1%"]),
            tableRow(["EBITDA margin", "26.4%", "28.8%"]),
            tableRow(["FCF margin", "19.1%", "21.5%"]),
            tableRow(["EPS ($/sh)", "$4.10", "$4.95"], { kind: "total" }),
          ],
        }),
      ),
      module({ span: "3x4", theme: "dark", fill: "canvas", title: "Key Metrics" }, [
        kpi({
          label: "FY 2026E Revenue",
          value: "$645M",
          delta: "+15.2%",
          deltaTone: "positive",
        }),
        kpi({
          label: "Implied Target",
          value: "$145/sh",
          delta: "+$22/sh",
          deltaTone: "positive",
        }),
        kpi({ label: "Net Leverage", value: "1.2x", note: "Down from 1.8x" }),
      ]),
      module(
        { span: "12x2" },
        takeaway([
          strong("Key takeaway:"),
          " Cloud mix lift accounts for >75% of incremental margin expansion in FY 2026E.",
        ]),
      ),
    ]),
  );

  const exhibitsSlide = consultingPage(
    {
      id: "sec-exhibits",
      bookmark: "03 Forecast Exhibits",
      top: { left: tracker("03 · exhibits") },
      title: "Forward revenue trajectory and scenario valuation paths",
      lead: "Slot-first vector charts bounded cleanly inside exhibitFrame and flex(1) module slots.",
      bottom: footer({
        source: source("Company guidance and consensus models."),
        pageNumber: "pageOfTotal",
      }),
    },
    slideGrid([
      module(
        { span: "6x6", footer: [strong("Note:"), " Shaded region denotes forecast period."] },
        [
          flex(
            1,
            exhibitFrame({
              tag: "exhibit 1",
              title: "Total Revenue ($M)",
              body: chart(
                timelineBars({
                  categories: ["FY22", "FY23", "FY24", "FY25", "FY26E", "FY27E"],
                  values: [340, 410, 485, 560, 645, 740],
                  forecastStart: 4,
                  valueFmt: "${:,.0f}",
                  showValues: true,
                  marks: [referenceLine(600, { label: "Plan" })],
                }),
              ),
            }),
          ),
        ],
      ),
      module({ span: "6x6", footer: [strong("Upside:"), " Driven by AI attach rate."] }, [
        flex(
          1,
          exhibitFrame({
            tag: "exhibit 2",
            title: "Indexed Share Value",
            body: chart(
              multiScenarioLines({
                categories: ["2024", "2025", "2026E", "2027E"],
                series: [
                  lineSeries("Bull", [100, 128, 162, 204]),
                  lineSeries("Base", [100, 118, 138, 161]),
                  lineSeries("Bear", [100, 106, 112, 118]),
                ],
                forecastStart: 2,
                valueFmt: "{:,.0f}",
                endLabels: "nameAndValue",
                marks: [
                  referenceLine(150, { label: "Hurdle", lineStyle: "dashed" }),
                  callout({ categoryIndex: 3, value: 204, text: "+104%" }),
                ],
              }),
            ),
          }),
        ),
      ]),
    ]),
  );

  const hybridModuleSlide = consultingPage(
    {
      id: "sec-hybrid",
      bookmark: "04 Hybrid Composition",
      top: { left: tracker("04 · strategy") },
      eyebrow: "open escape hatches",
      title: "Open module slots accept raw f10 containers and leaves",
      bottom: footer({ pageNumber: "pageOfTotal" }),
    },
    slideGrid([
      module(
        {
          span: "6x6",
          tag: "pillars",
          title: "Strategic Pillars",
          footer: "All-auto prose anchors footer.",
        },
        [
          p("Authors combine preset atoms with arbitrary raw f10 primitives."),
          bullets([
            {
              lead: "Retention:",
              body: "124% net dollar retention across FY 2025.",
              children: ["Enterprise cohort at 131%"],
            },
            { lead: "Pricing power:", body: "+$4/sh annual ARPU uplift." },
          ]),
        ],
      ),
      module({ span: "6x6", title: "Raw f10 Row & Boxes" }, [
        row({ gap: 10, valign: "stretch" }, [
          flex(
            1,
            box(
              { fill: "surface", padding: 12, stroke: { top: { weight: 2, color: "primary" } } },
              stack({ gap: 4 }, [
                text("tracker", "PHASE 1"),
                text("body", "Foundation & migration completed in Q4 2025."),
              ]),
            ),
          ),
          flex(
            1,
            box(
              { fill: "surface", padding: 12, stroke: { top: { weight: 2, color: "forecast" } } },
              stack({ gap: 4 }, [
                text("tracker", "PHASE 2"),
                text("body", "Commercial expansion ramping in Q4 2026."),
              ]),
            ),
          ),
        ]),
        box({ height: 1, fill: "borderLight" }),
        table({
          tableStyle: "schedule",
          columns: [tableColumn(pt(120)), tableColumn(fr(1))],
          rows: [
            tableRow(["Owner", "Corporate Strategy"]),
            tableRow(["Cadence", "Quarterly board review"]),
          ],
        }),
      ]),
    ]),
  );

  const closingSlide = consultingPage(
    {
      id: "sec-closing",
      bookmark: "Disclosures",
      bottom: disclaimer(
        "Confidential. Not an offer to sell or solicitation of an offer to buy any security. Past performance is not indicative of future results.",
      ),
    },
    hero({
      align: "center",
      valign: "center",
      eyebrow: "acme advisory",
      title: "Questions & Discussion",
      rule: "accent",
      meta: [
        { label: "contact", value: "ir@acme.example" },
        { label: "date", value: "Q4 2026" },
      ],
    }),
  );

  return consultingDocument({
    metadata: { title: "Acme Hybrid Deck", author: "Acme Advisory" },
    pages: [
      fullBleedCover,
      tocPage,
      darkDivider,
      tablesSlide,
      exhibitsSlide,
      hybridModuleSlide,
      closingSlide,
    ],
  });
}

function buildPortrait4x5Deck(): DocumentSpec {
  const c45 = createConsulting("4:5");
  return c45.document({
    metadata: { title: "Acme 4:5 Carousel" },
    pages: [
      c45.page(
        {
          top: { left: c45.branding("Acme", "briefing"), right: c45.sticker("4:5") },
          bottom: c45.footer({ pageNumber: "pageOfTotal" }),
        },
        c45.hero({
          eyebrow: "carousel",
          title: "Cloud Margins Inflecting",
          rule: "accent",
          meta: [
            { label: "revenue", value: "$645M" },
            { label: "ebitda", value: "28.8%" },
          ],
        }),
      ),
      c45.page(
        {
          top: { left: c45.tracker("01 · breakdown") },
          title: "Two-module stacked portrait layout",
          bottom: c45.footer({ source: c45.source("Company filings"), pageNumber: "pageOfTotal" }),
        },
        c45.slideGrid([
          c45.module(
            { span: "12x2", title: "Headline KPI" },
            c45.kpi({
              label: "FY 2026E Revenue",
              value: "$645M",
              delta: "+15.2%",
              deltaTone: "positive",
              deltaLayout: "below",
            }),
          ),
          c45.module({ span: "12x4", title: "Revenue Trajectory" }, [
            flex(
              1,
              c45.exhibitFrame({
                body: chart(
                  timelineBars({
                    categories: ["FY23", "FY24", "FY25", "FY26E"],
                    values: [410, 485, 560, 645],
                    forecastStart: 3,
                    valueFmt: "${:,.0f}",
                    showValues: true,
                  }),
                ),
              }),
            ),
          ]),
        ]),
      ),
    ],
  });
}

function buildMixedFormatDeck(): DocumentSpec {
  const wide = createConsulting("16:9");
  const portrait = createConsulting("4:5");
  return wide.document({
    metadata: { title: "Mixed Format Deck" },
    themes: { portraitLight: portrait.themes.light },
    pages: [
      wide.page(
        { id: "wide-1", title: "Widescreen overview" },
        wide.slideGrid([wide.module({}, wide.p("16:9 slide body."))]),
      ),
      portrait.page(
        {
          id: "port-1",
          size: { width: portrait.profile.pageWidth, height: portrait.profile.pageHeight },
          theme: "portraitLight",
          title: "Portrait insert",
        },
        portrait.slideGrid([
          portrait.module(
            {},
            portrait.kpi({
              label: "FY 2026E Rev",
              value: "$645M",
              delta: "+15%",
              deltaTone: "positive",
            }),
          ),
        ]),
      ),
    ],
  });
}

describe("createConsulting factory, barrel surface, and browser-safe boundary (Scenario 1)", () => {
  it("caches and freezes ConsultingKit instances and binds 4:5 geometry across destructured methods", () => {
    const defKit = createConsulting();
    const wideKit = createConsulting("16:9");
    const portKit = createConsulting("4:5");

    expect(defKit).toBe(wideKit);
    expect(portKit).toBe(createConsulting("4:5"));
    expect(wideKit).not.toBe(portKit);

    expect(wideKit.format).toBe("16:9");
    expect(portKit.format).toBe("4:5");
    expect(Object.isFrozen(wideKit)).toBe(true);
    expect(Object.isFrozen(wideKit.profile)).toBe(true);
    expect(Object.isFrozen(wideKit.profile.gaps)).toBe(true);
    expect(Object.isFrozen(wideKit.themes)).toBe(true);
    expect(Object.isFrozen(wideKit.themes.light)).toBe(true);
    expect(Object.isFrozen(portKit)).toBe(true);

    // Destructured methods from 4:5 kit run without `this` and emit 4:5 geometry automatically.
    const {
      bullets,
      document: buildDoc,
      exhibitFrame,
      hero,
      kpi,
      module,
      p,
      page: buildPage,
      slideGrid,
      takeaway,
      toc,
    } = portKit;

    const bNode = bullets(["Item"]);
    expect(bNode.type === "list" && bNode.indent === 14).toBe(true);

    const kNode = kpi({ label: "L", value: "V", delta: "+1%" });
    expect(JSON.stringify(kNode)).toContain('"textStyle":"kpiDelta"');
    expect(portKit.themes.light.textStyles["kpiDelta"]?.size).toBe(13);

    const tkNode = takeaway("Takeaway");
    expect(tkNode.type === "box" && tkNode.padding?.left === 13.5).toBe(true);

    const efNode = exhibitFrame({ title: "T", body: p("Body") });
    expect(efNode.type === "stack" && efNode.gap === 9).toBe(true);

    const tNode = toc([{ title: "Sec", target: "s1" }]);
    expect(tNode.type === "box" && tNode.padding?.top === 4.5).toBe(true);

    const hNode = hero({ title: "T", meta: [{ label: "a", value: "b" }] });
    expect(JSON.stringify(hNode)).not.toContain('"type":"row"');

    const gNode = slideGrid([module({ title: "H" }, p("B"))]);
    expect(gNode.type).toBe("grid");
    if (gNode.type === "grid") {
      const cell = gNode.children[0]?.node;
      expect(cell?.type === "box" && cell.child?.type === "stack").toBe(true);
      if (cell?.type === "box" && cell.child?.type === "stack") {
        const spacer = cell.child.children[1]?.node;
        expect(spacer?.type === "box" && spacer.height === 6.5).toBe(true);
      }
    }

    const pg = buildPage({ id: "s1" }, gNode);
    expect(pg.root?.type === "box" && pg.root.padding?.left === 36).toBe(true);

    const doc = buildDoc({ pages: [pg] });
    expect(doc.defaultPageSize).toStrictEqual({ width: 540, height: 675 });
  });

  it("imports strictly from f10 or relative paths within presets/consulting/src with zero suppressions", () => {
    const files = collectTsFiles(SRC_DIR);
    expect(files.length).toBeGreaterThanOrEqual(8);

    const specifierRe = /\b(?:import|export)\s+(?:type\s+)?[\s\S]*?\sfrom\s+["']([^"']+)["']/g;
    const sideEffectImportRe = /(?:^|[;\n])\s*import\s+["']([^"']+)["']/g;
    const dynamicImportRe = /\bimport\s*\(\s*["']([^"']+)["']\s*\)/g;
    const requireRe = /\brequire\s*\(\s*["']([^"']+)["']\s*\)/g;
    const suppressionRe = /oxlint-disable|eslint-disable|@ts-ignore|@ts-expect-error/;
    const tsBuild: unknown = JSON.parse(
      readFileSync(resolve(PRESET_ROOT, "tsconfig.build.json"), "utf8"),
    );
    expect(typeof tsBuild === "object" && tsBuild !== null).toBe(true);
    if (typeof tsBuild === "object" && tsBuild !== null) {
      const compilerOpts: unknown = Reflect.get(tsBuild, "compilerOptions");
      expect(typeof compilerOpts === "object" && compilerOpts !== null).toBe(true);
      if (typeof compilerOpts === "object" && compilerOpts !== null) {
        expect(Reflect.get(compilerOpts, "types")).toStrictEqual([]);
      }
    }

    expect(existsSync(resolve(PRESET_ROOT, "package.json"))).toBe(false);

    const rootPkgJson: unknown = JSON.parse(
      readFileSync(resolve(REPO_ROOT, "package.json"), "utf8"),
    );
    expect(typeof rootPkgJson === "object" && rootPkgJson !== null).toBe(true);
    if (typeof rootPkgJson === "object" && rootPkgJson !== null) {
      const exportsMap: unknown = Reflect.get(rootPkgJson, "exports");
      expect(typeof exportsMap === "object" && exportsMap !== null).toBe(true);
      if (typeof exportsMap === "object" && exportsMap !== null) {
        expect(Reflect.get(exportsMap, "./presets/consulting")).toStrictEqual({
          types: "./dist/presets/consulting/index.d.ts",
          import: "./dist/presets/consulting/index.js",
        });
        for (const file of [
          "consulting-16x9-light.json",
          "consulting-16x9-dark.json",
          "consulting-4x5-light.json",
          "consulting-4x5-dark.json",
        ]) {
          expect(Reflect.get(exportsMap, `./presets/consulting/themes/${file}`)).toBe(
            `./dist/presets/consulting/themes/${file}`,
          );
        }
      }
      expect(Reflect.get(rootPkgJson, "dependencies")).toBeUndefined();
    }

    for (const file of files) {
      const content = readFileSync(file, "utf8");
      expect(suppressionRe.test(content), `suppression found in ${file}`).toBe(false);

      const specifiers: string[] = [];
      for (const match of content.matchAll(specifierRe)) {
        if (match[1] !== undefined) specifiers.push(match[1]);
      }
      for (const match of content.matchAll(sideEffectImportRe)) {
        if (match[1] !== undefined) specifiers.push(match[1]);
      }
      for (const match of content.matchAll(dynamicImportRe)) {
        if (match[1] !== undefined) specifiers.push(match[1]);
      }
      for (const match of content.matchAll(requireRe)) {
        if (match[1] !== undefined) specifiers.push(match[1]);
      }

      for (const spec of specifiers) {
        if (spec === "f10-engine") {
          continue;
        }
        expect(spec.startsWith("node:"), `node:* import in ${file}: ${spec}`).toBe(false);
        expect(
          spec.startsWith("./") || spec.startsWith("../"),
          `external import in ${file}: ${spec}`,
        ).toBe(true);
        const resolved = resolve(dirname(file), spec);
        const rel = relative(SRC_DIR, resolved);
        expect(rel.startsWith(".."), `escaped src/ in ${file}: ${spec}`).toBe(false);
      }
    }
  });

  it("loads f10-engine/presets/consulting with exact 16 runtime exports, zero standalone builders, and zero root barrel leaks", () => {
    const script = [
      'const rootMod = await import("f10-engine");',
      'const nodeMod = await import("f10-engine/node");',
      'const mod = await import("f10-engine/presets/consulting");',
      "const presetKeys = Object.keys(mod).toSorted();",
      `const expected = ${JSON.stringify(EXPECTED_RUNTIME_EXPORTS)};`,
      `const removed = ${JSON.stringify(REMOVED_STANDALONE_EXPORTS)};`,
      "if (JSON.stringify(presetKeys) !== JSON.stringify(expected)) {",
      "  throw new Error(`unexpected barrel keys: ${JSON.stringify(presetKeys)}`);",
      "}",
      "for (const oldKey of removed) {",
      "  if (oldKey in mod) {",
      "    throw new Error(`removed standalone builder ${oldKey} still exported`);",
      "  }",
      "}",
      "for (const key of presetKeys) {",
      "  if (key in rootMod) {",
      "    throw new Error(`consulting export ${key} leaked into root f10-engine barrel`);",
      "  }",
      "  if (key in nodeMod) {",
      "    throw new Error(`consulting export ${key} leaked into f10-engine/node barrel`);",
      "  }",
      "}",
      'if (typeof mod.createConsulting !== "function") {',
      '  throw new Error("missing createConsulting export from f10-engine/presets/consulting");',
      "}",
      "const themeFiles = [",
      '  "consulting-16x9-light.json",',
      '  "consulting-16x9-dark.json",',
      '  "consulting-4x5-light.json",',
      '  "consulting-4x5-dark.json",',
      "];",
      "for (const file of themeFiles) {",
      '  const themeMod = await import(`f10-engine/presets/consulting/themes/${file}`, { with: { type: "json" } });',
      '  if (typeof themeMod.default !== "object" || themeMod.default === null) {',
      "    throw new Error(`missing default object for ${file}`);",
      "  }",
      "}",
      'const distMod = await import("./dist/presets/consulting/index.js");',
      "if (distMod.createConsulting !== mod.createConsulting) {",
      '  throw new Error("subpath export did not resolve to dist/presets/consulting/index.js");',
      "}",
    ].join("\n");

    const probe = spawnSync(process.execPath, ["--input-type=module", "-e", script], {
      cwd: REPO_ROOT,
      encoding: "utf8",
    });
    expect(probe.status, probe.stderr).toBe(0);
  });
});

describe("end-to-end hybrid deck, 4:5, mixed-format, determinism, debug PDF, and CLI (Scenario 11)", () => {
  it("compiles hybrid 16:9, 4:5, and mixed-format decks deterministically with zero diagnostics and emits debug PDF", () => {
    const wideInput = builtDocument({
      spec: buildHybrid16x9Deck(),
      assets: {
        "hero-photo": assetBytes(VALID_PNG_1X1),
      },
    });

    const first = compile(wideInput);
    const second = compile(wideInput);
    try {
      expect(first.diagnostics()).toStrictEqual([]);
      expect(first.summary().canEmitPdf).toBe(true);
      expect(first.summary().pageCount).toBe(7);

      const pdf1 = first.emitPdf();
      const pdf2 = second.emitPdf();
      expect(new TextDecoder().decode(pdf1.subarray(0, 8))).toBe("%PDF-1.7");
      expect(pdf1.byteLength).toBe(pdf2.byteLength);
      expect(Buffer.compare(pdf1, pdf2)).toBe(0);

      const debugPdf = first.emitDebugPdf();
      expect(new TextDecoder().decode(debugPdf.subarray(0, 8))).toBe("%PDF-1.7");

      const layoutMd = first.toMarkdown("layout", { pages: [5] });
      expect(layoutMd).toContain("timelineBars");
      expect(layoutMd).toContain("multiScenarioLines");
      expect(layoutMd).toContain("plotBox:");
    } finally {
      first.dispose();
      second.dispose();
    }

    const portraitSpec = buildPortrait4x5Deck();
    const pFirst = compile(portraitSpec);
    const pSecond = compile(portraitSpec);
    try {
      expect(pFirst.diagnostics()).toStrictEqual([]);
      expect(pFirst.summary().canEmitPdf).toBe(true);
      expect(pFirst.summary().pageCount).toBe(2);
      const pdf1 = pFirst.emitPdf();
      const pdf2 = pSecond.emitPdf();
      expect(new TextDecoder().decode(pdf1.subarray(0, 8))).toBe("%PDF-1.7");
      expect(Buffer.compare(pdf1, pdf2)).toBe(0);
    } finally {
      pFirst.dispose();
      pSecond.dispose();
    }

    const mixedSpec = buildMixedFormatDeck();
    const mFirst = compile(mixedSpec);
    const mSecond = compile(mixedSpec);
    try {
      expect(mFirst.diagnostics()).toStrictEqual([]);
      expect(mFirst.summary().canEmitPdf).toBe(true);
      expect(mFirst.summary().pageCount).toBe(2);
      const md = mFirst.toMarkdown("layout");
      expect(md).toContain("Canvas: 960x540pt");
      expect(md).toContain("Canvas: 540x675pt");
      expect(Buffer.compare(mFirst.emitPdf(), mSecond.emitPdf())).toBe(0);
      expect(new TextDecoder().decode(mFirst.emitDebugPdf().subarray(0, 8))).toBe("%PDF-1.7");
    } finally {
      mFirst.dispose();
      mSecond.dispose();
    }
  });

  it("passes f10 CLI check with exit code 0 for both 16:9 hybrid module and 4:5 JSON spec", () => {
    const dir = mkdtempSync(join(tmpdir(), "f10-consulting-e2e-"));
    tempDirs.push(dir);

    const pngPath = join(dir, "hero.png");
    writeFileSync(pngPath, VALID_PNG_1X1);

    const portraitJsonPath = join(dir, "portrait.json");
    writeFileSync(portraitJsonPath, serializeDocumentSpec(buildPortrait4x5Deck()), "utf8");

    const portraitCheck = spawnSync(process.execPath, [DIST_BIN_PATH, "check", portraitJsonPath], {
      cwd: REPO_ROOT,
      encoding: "utf8",
    });
    expect(portraitCheck.status, portraitCheck.stderr).toBe(0);

    // Link root f10-engine into temp consumer dir so CLI exercises bare `f10-engine` and `f10-engine/presets/consulting` imports.
    const nodeModulesDir = join(dir, "node_modules");
    mkdirSync(nodeModulesDir);
    symlinkSync(REPO_ROOT, join(nodeModulesDir, "f10-engine"), "dir");

    // Hybrid 16:9 BuiltDocument module referencing PNG via assetFile.
    const wideSpecJson = serializeDocumentSpec(buildHybrid16x9Deck());
    const wideSpecPath = join(dir, "wide-spec.json");
    writeFileSync(wideSpecPath, wideSpecJson, "utf8");
    const wideModulePath = join(dir, "wide.mjs");
    writeFileSync(
      wideModulePath,
      [
        'import { readFileSync } from "node:fs";',
        'import { assetFile, builtDocument } from "f10-engine";',
        'import { createConsulting } from "f10-engine/presets/consulting";',
        "const c = createConsulting();",
        "const smokeSpec = c.document({",
        '  pages: [c.page({ title: "CLI smoke" }, c.slideGrid([c.module({}, c.p("ok"))]))],',
        "});",
        "if (smokeSpec.pages.length !== 1) {",
        '  throw new Error("unexpected createConsulting().document output from f10-engine/presets/consulting");',
        "}",
        `const spec = JSON.parse(readFileSync(${JSON.stringify(wideSpecPath)}, "utf8"));`,
        `export default builtDocument({ spec, assets: { "hero-photo": assetFile(${JSON.stringify(pngPath)}) } });`,
      ].join("\n"),
      "utf8",
    );

    const wideCheck = spawnSync(
      process.execPath,
      [DIST_BIN_PATH, "check", wideModulePath, "--format", "json"],
      {
        cwd: REPO_ROOT,
        encoding: "utf8",
      },
    );
    expect(wideCheck.status, wideCheck.stderr).toBe(0);
    const parsed: unknown = JSON.parse(wideCheck.stdout);
    expect(typeof parsed === "object" && parsed !== null).toBe(true);
    if (typeof parsed === "object" && parsed !== null) {
      const diagnostics: unknown = Reflect.get(parsed, "diagnostics");
      expect(diagnostics).toStrictEqual([]);
    }
  });
});
