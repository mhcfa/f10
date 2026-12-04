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
} from "f10";
import type { DocumentSpec } from "f10";
import { compile } from "f10/node";

import {
  branding,
  bullets,
  consultingDocument,
  consultingPage,
  disclaimer,
  exhibitFrame,
  footer,
  hero,
  kpi,
  module,
  p,
  slideGrid,
  source,
  sticker,
  takeaway,
  toc,
  tracker,
} from "../src/index.js";

const PRESET_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const REPO_ROOT = resolve(PRESET_ROOT, "../..");
const SRC_DIR = resolve(PRESET_ROOT, "src");
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");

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
            "Full-bleed raw f10 cover seamlessly mixed with f10/presets/consulting spreads.",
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
      bottom: footer({ pageNumber: "pageOfTotal" }),
    },
    toc(
      {
        title: "Agenda & Contents",
        lead: "Jump directly to any section using clickable internal PDF links.",
      },
      [
        { title: "Executive Overview", target: "sec-overview" },
        { title: "Financial Performance & Tables", target: "sec-tables" },
        { title: "Forecast Exhibits & Scenarios", target: "sec-exhibits" },
        { title: "Raw Primitives Inside Grid Modules", target: "sec-hybrid" },
        { title: "Closing & Important Disclosures", target: "sec-closing" },
      ],
    ),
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
      bottom: footer({
        source: source({
          note: "Non-GAAP basis excluding +$12M restructuring credit.",
          cite: "Company filings, FY 2026E estimates.",
        }),
        pageNumber: "pageOfTotal",
      }),
    },
    slideGrid(
      {
        title: "Revenue growth (+14% YoY) drove +240 bps operating leverage",
        lead: "Summary regular table paired with compact schedule table and scoped dark KPI panel.",
      },
      [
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
      ],
    ),
  );

  const exhibitsSlide = consultingPage(
    {
      id: "sec-exhibits",
      bookmark: "03 Forecast Exhibits",
      top: { left: tracker("03 · exhibits") },
      bottom: footer({
        source: source("Company guidance and consensus models."),
        pageNumber: "pageOfTotal",
      }),
    },
    slideGrid(
      {
        title: "Forward revenue trajectory and scenario valuation paths",
        lead: "Slot-first vector charts bounded cleanly inside exhibitFrame and flex(1) module slots.",
      },
      [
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
      ],
    ),
  );

  const hybridModuleSlide = consultingPage(
    {
      id: "sec-hybrid",
      bookmark: "04 Hybrid Composition",
      top: { left: tracker("04 · strategy") },
      bottom: footer({ pageNumber: "pageOfTotal" }),
    },
    slideGrid({ title: "Open module slots accept raw f10 containers and leaves" }, [
      module(
        { span: "6x6", title: "Strategic Pillars", footer: "All-auto prose anchors footer." },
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
    format: "16:9",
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
  return consultingDocument({
    format: "4:5",
    metadata: { title: "Acme 4:5 Carousel" },
    pages: [
      consultingPage(
        {
          format: "4:5",
          top: { left: branding("Acme", "briefing"), right: sticker("4:5") },
          bottom: footer({ pageNumber: "pageOfTotal" }),
        },
        hero({
          format: "4:5",
          eyebrow: "carousel",
          title: "Cloud Margins Inflecting",
          rule: "accent",
          meta: [
            { label: "revenue", value: "$645M" },
            { label: "ebitda", value: "28.8%" },
          ],
        }),
      ),
      consultingPage(
        {
          format: "4:5",
          top: { left: tracker("01 · breakdown") },
          bottom: footer({ source: source("Company filings"), pageNumber: "pageOfTotal" }),
        },
        slideGrid({ format: "4:5", title: "Two-module stacked portrait layout" }, [
          module(
            { span: "12x2", title: "Headline KPI" },
            kpi({
              format: "4:5",
              label: "FY 2026E Revenue",
              value: "$645M",
              delta: "+15.2%",
              deltaTone: "positive",
            }),
          ),
          module({ span: "12x4", title: "Revenue Trajectory" }, [
            flex(
              1,
              exhibitFrame({
                format: "4:5",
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

describe("public-only browser-safe boundary audit (Scenario 1)", () => {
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
        if (spec === "f10") {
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

  it("loads f10/presets/consulting and all four theme JSON subpath exports cleanly in Node ESM", () => {
    const script = [
      'const rootMod = await import("f10");',
      'const nodeMod = await import("f10/node");',
      'const mod = await import("f10/presets/consulting");',
      "const presetKeys = Object.keys(mod);",
      "if (presetKeys.length === 0) {",
      '  throw new Error("empty f10/presets/consulting barrel");',
      "}",
      "for (const key of presetKeys) {",
      "  if (key in rootMod) {",
      "    throw new Error(`consulting export ${key} leaked into root f10 barrel`);",
      "  }",
      "  if (key in nodeMod) {",
      "    throw new Error(`consulting export ${key} leaked into f10/node barrel`);",
      "  }",
      "}",
      'if (typeof mod.consultingDocument !== "function" || typeof mod.slideGrid !== "function") {',
      '  throw new Error("missing expected exports from f10/presets/consulting");',
      "}",
      "const themeFiles = [",
      '  "consulting-16x9-light.json",',
      '  "consulting-16x9-dark.json",',
      '  "consulting-4x5-light.json",',
      '  "consulting-4x5-dark.json",',
      "];",
      "for (const file of themeFiles) {",
      '  const themeMod = await import(`f10/presets/consulting/themes/${file}`, { with: { type: "json" } });',
      '  if (typeof themeMod.default !== "object" || themeMod.default === null) {',
      "    throw new Error(`missing default object for ${file}`);",
      "  }",
      "}",
      'const distMod = await import("./dist/presets/consulting/index.js");',
      "if (distMod.consultingDocument !== mod.consultingDocument) {",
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

describe("end-to-end hybrid deck, 4:5 multi-module, determinism, debug PDF, and CLI (Scenario 10)", () => {
  it("compiles hybrid 16:9 and 4:5 decks deterministically with zero diagnostics and emits debug PDF", () => {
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

    // Link root f10 into temp consumer dir so CLI exercises bare `f10` and `f10/presets/consulting` imports.
    const nodeModulesDir = join(dir, "node_modules");
    mkdirSync(nodeModulesDir);
    symlinkSync(REPO_ROOT, join(nodeModulesDir, "f10"), "dir");

    // Hybrid 16:9 BuiltDocument module referencing PNG via assetFile.
    const wideSpecJson = serializeDocumentSpec(buildHybrid16x9Deck());
    const wideSpecPath = join(dir, "wide-spec.json");
    writeFileSync(wideSpecPath, wideSpecJson, "utf8");
    const wideModulePath = join(dir, "wide.mjs");
    writeFileSync(
      wideModulePath,
      [
        'import { readFileSync } from "node:fs";',
        'import { assetFile, builtDocument } from "f10";',
        'import { consultingDocument, consultingPage, module, p, slideGrid } from "f10/presets/consulting";',
        "const smokeSpec = consultingDocument({",
        '  pages: [consultingPage({}, slideGrid({ title: "CLI smoke" }, [module({}, p("ok"))]))],',
        "});",
        "if (smokeSpec.pages.length !== 1) {",
        '  throw new Error("unexpected consultingDocument output from f10/presets/consulting");',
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
