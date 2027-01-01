import { spawn, spawnSync } from "node:child_process";
import {
  copyFileSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { Writable } from "node:stream";
import { fileURLToPath, pathToFileURL } from "node:url";
import { runInNewContext } from "node:vm";

import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

import {
  CompiledDocument,
  F10Error,
  FontSet,
  assetFile,
  box,
  builtDocument,
  connectorLabel,
  diagram,
  document,
  edge,
  fontDir,
  image,
  isF10Error,
  page,
  pageSize,
  port,
  row,
  stack,
  text,
  theme,
} from "../src/index.js";
import type { DocumentInput, DocumentSpec, ThemeSpec } from "../src/index.js";
import * as browserBarrel from "../src/index.js";
import { describeError, rehydrateF10Error } from "../src/errors.js";
import { listFontDirFiles } from "../src/node/fonts.js";
import { compile, loadFonts } from "../src/node/index.js";
import * as nodeBarrel from "../src/node/index.js";
import {
  CliUsageError,
  findPackageRoot,
  formatHelp,
  parseCliArgs,
  parsePageSelector,
  readPackageVersion,
} from "../src/node/cli/args.js";
import {
  formatCheckJson,
  formatDiagnosticLine,
  formatEmitBlockedError,
  formatError,
  formatRenderStatus,
  formatSummaryText,
} from "../src/node/cli/format.js";
import * as formatModule from "../src/node/cli/format.js";
import type { CheckJsonOutput } from "../src/node/cli/format.js";
import { runCli, writeStreamChunk } from "../src/node/cli/index.js";
import type { CliIo } from "../src/node/cli/index.js";
import { CliInputError, loadDocumentInput } from "../src/node/cli/input.js";
import { GUIDE_REFERENCE_TOPICS, GUIDE_TOPICS } from "../src/node/cli/skills.js";
import * as skillsModule from "../src/node/cli/skills.js";
import {
  DEFAULT_SYNTHETIC_CJK_FAMILY,
  buildSyntheticCjkFont,
} from "./helpers/synthetic-cjk-font.js";
import {
  DEFAULT_SYNTHETIC_VARIABLE_FAMILY,
  buildSyntheticVariableFont,
} from "./helpers/synthetic-variable-font.js";
import { parseZip } from "./helpers/zip.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DIST_INDEX_URL = pathToFileURL(resolve(REPO_ROOT, "dist/index.js")).href;
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");
const FONTS_DIR = resolve(REPO_ROOT, "crates/f10-fonts/fonts");

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function readRootPackageMeta(): {
  readonly name: string;
  readonly version: string;
  readonly binF10?: string;
} {
  const parsed: unknown = JSON.parse(readFileSync(resolve(REPO_ROOT, "package.json"), "utf8"));
  if (!isRecord(parsed)) {
    throw new Error("expected package.json to be a JSON object");
  }
  const name = parsed.name;
  const version = parsed.version;
  if (typeof name !== "string" || typeof version !== "string") {
    throw new Error("expected package.json name and version strings");
  }
  const bin = parsed.bin;
  const binF10 = isRecord(bin) && typeof bin.f10 === "string" ? bin.f10 : undefined;
  return { name, version, ...(binF10 !== undefined ? { binF10 } : {}) };
}

function isCheckJsonOutput(value: unknown): value is CheckJsonOutput {
  return isRecord(value) && isRecord(value.summary) && Array.isArray(value.diagnostics);
}

function parseCheckJsonOutput(raw: string): CheckJsonOutput {
  const parsed: unknown = JSON.parse(raw);
  if (!isCheckJsonOutput(parsed)) {
    throw new Error("expected CheckJsonOutput with summary object and diagnostics array");
  }
  return parsed;
}

const PACKAGE_JSON = readRootPackageMeta();

const VALID_PNG_1X1 = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 240, 152, 0, 0, 1, 108, 0,
  241, 91, 53, 52, 97, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

const VALID_SVG_MARK =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2" y="2" width="20" height="20" fill="#1D4ED8"/></svg>';

const PDF_HEADER = "%PDF-1.7";

interface CapturedRun {
  readonly exitCode: number;
  readonly stdout: string;
  readonly stdoutBytes: Uint8Array;
  readonly stderr: string;
}

function pdfHeaderOf(bytes: Uint8Array): string {
  return new TextDecoder().decode(bytes.subarray(0, 8));
}

function makeTestTheme(): ThemeSpec {
  return theme({
    colors: {
      canvas: "#FFFFFF",
      ink: "#0F172A",
      muted: "#475569",
      accent: "#1D4ED8",
    },
    fonts: {
      sans: ["Instrument Sans"],
      mono: ["JetBrains Mono"],
    },
    textStyles: {
      title: {
        fontRole: "sans",
        size: 18,
        weight: 700,
        leading: 24,
        color: "ink",
      },
      body: {
        fontRole: "sans",
        size: 11,
        weight: 400,
        leading: 16,
        color: "ink",
      },
      mono: {
        fontRole: "mono",
        size: 10,
        weight: 400,
        leading: 14,
        color: "muted",
      },
    },
    tableStyles: {
      simple: {
        cellPadding: 4,
        valign: "start",
        textStyle: "body",
      },
    },
  });
}

function makeCleanSpec(): DocumentSpec {
  return document({
    metadata: { title: "Quarterly Brief" },
    defaultPageSize: pageSize("16:9", "landscape"),
    themes: { light: makeTestTheme() },
    defaultTheme: "light",
    pages: [
      page(
        { id: "cover", pageNumber: "i", bookmark: "Cover", fill: "canvas" },
        box(
          { padding: 24 },
          stack({ gap: 8 }, [
            text("title", "Quarterly Brief"),
            text("body", "Clean fixed-page spread compiled by f10."),
          ]),
        ),
      ),
      page(
        { id: "summary", fill: "canvas" },
        box({ padding: 24 }, text("body", "Second page with default physical numbering.")),
      ),
    ],
  });
}

function makeSingleSlideSpec(): DocumentSpec {
  return document({
    metadata: { title: "Single Slide Brief" },
    defaultPageSize: pageSize("16:9", "landscape"),
    themes: { light: makeTestTheme() },
    defaultTheme: "light",
    pages: [
      page(
        { id: "only", fill: "canvas" },
        box(
          { padding: 24 },
          stack({ gap: 8 }, [text("title", "Single Slide"), text("mono", "KPI-001")]),
        ),
      ),
    ],
  });
}

function makeMixedSizeSpec(): DocumentSpec {
  return document({
    metadata: { title: "Mixed Size Deck" },
    defaultPageSize: pageSize("16:9", "landscape"),
    themes: { light: makeTestTheme() },
    defaultTheme: "light",
    pages: [
      page({ id: "wide", fill: "canvas" }, box({ padding: 24 }, text("title", "Slide 1"))),
      page(
        { id: "letter", size: { width: 612, height: 792 }, fill: "canvas" },
        box({ padding: 24 }, text("body", "Letter appendix")),
      ),
    ],
  });
}

function makeNumericIdMultiPageSpec(): DocumentSpec {
  return document({
    metadata: { title: "Selector & Wrapper Test" },
    defaultPageSize: { width: 400, height: 240 },
    themes: { light: makeTestTheme() },
    defaultTheme: "light",
    pages: [
      page(
        { id: "2", fill: "canvas" },
        box(
          { padding: 12 },
          box({ padding: 6 }, text("title", "Physical page 1 with numeric Page.id 2")),
        ),
      ),
      page(
        { id: "second", fill: "canvas" },
        box({ padding: 12 }, text("body", "Physical page 2 with string id")),
      ),
    ],
  });
}

function makeOverflowMultiPageSpec(): DocumentSpec {
  const repeated = Array.from({ length: 24 }, (_, idx) => `Overflow line ${idx + 1}`).join("\n");
  return document({
    metadata: { title: "Overflow Deck" },
    defaultPageSize: { width: 320, height: 120 },
    themes: { light: makeTestTheme() },
    defaultTheme: "light",
    pages: [
      page({ id: "clean-page", fill: "canvas" }, box({ padding: 12 }, text("body", "Fits fine."))),
      page(
        { id: "overflow-page", fill: "canvas" },
        box({ padding: 12 }, text("body", repeated, { label: "overflow-body" })),
      ),
    ],
  });
}

function makeImageBuiltSpec(): DocumentSpec {
  return document({
    metadata: { title: "Asset Spread" },
    defaultPageSize: { width: 320, height: 200 },
    themes: { light: makeTestTheme() },
    defaultTheme: "light",
    pages: [
      page(
        { id: "media", fill: "canvas" },
        box(
          { padding: 16 },
          stack({ gap: 8 }, [
            image("photo", { width: 48, height: 48, fit: "cover" }),
            image("mark", { width: 24, height: 24, fit: "contain" }),
          ]),
        ),
      ),
    ],
  });
}

async function captureCli(
  argv: readonly string[],
  options?: {
    readonly cwd?: string;
    readonly stdin?: string;
    readonly packageRoot?: string;
  },
): Promise<CapturedRun> {
  const stdoutChunks: string[] = [];
  const stdoutByteChunks: Uint8Array[] = [];
  const stderrChunks: string[] = [];

  const io: CliIo = {
    cwd: options?.cwd ?? fixtureDir,
    ...(options?.packageRoot !== undefined ? { packageRoot: options.packageRoot } : {}),
    readStdin: (): Promise<string> => Promise.resolve(options?.stdin ?? ""),
    writeStdout: (textChunk: string): void => {
      stdoutChunks.push(textChunk);
    },
    writeStdoutBytes: (bytes: Uint8Array): void => {
      stdoutByteChunks.push(new Uint8Array(bytes));
    },
    writeStderr: (textChunk: string): void => {
      stderrChunks.push(textChunk);
    },
  };

  const exitCode = await runCli(argv, io);
  return {
    exitCode,
    stdout: stdoutChunks.join(""),
    stdoutBytes: Buffer.concat(stdoutByteChunks),
    stderr: stderrChunks.join(""),
  };
}

function spawnBin(
  argv: readonly string[],
  options?: { readonly cwd?: string; readonly stdin?: string },
): { readonly status: number | null; readonly stdout: Buffer; readonly stderr: string } {
  const result = spawnSync(process.execPath, [DIST_BIN_PATH, ...argv], {
    cwd: options?.cwd ?? fixtureDir,
    input: options?.stdin,
    encoding: null,
  });
  return {
    status: result.status,
    stdout: result.stdout,
    stderr: result.stderr.toString("utf8"),
  };
}

let fixtureDir = "";
let nestedDir = "";
let sharedAssetsDir = "";

beforeAll(() => {
  fixtureDir = mkdtempSync(join(tmpdir(), "f10-s18-cli-"));
  nestedDir = mkdtempSync(join(fixtureDir, "nested-"));
  sharedAssetsDir = mkdtempSync(join(fixtureDir, "shared-assets-"));

  writeFileSync(join(fixtureDir, "hero.png"), VALID_PNG_1X1);
  writeFileSync(join(fixtureDir, "logo.svg"), VALID_SVG_MARK, "utf8");
  writeFileSync(join(nestedDir, "hero.png"), VALID_PNG_1X1);
  writeFileSync(join(nestedDir, "logo.svg"), VALID_SVG_MARK, "utf8");
  writeFileSync(join(sharedAssetsDir, "hero.png"), VALID_PNG_1X1);
  writeFileSync(join(sharedAssetsDir, "logo.svg"), VALID_SVG_MARK, "utf8");
  writeFileSync(join(fixtureDir, "corrupt.ttf"), new Uint8Array([0xde, 0xad, 0xbe, 0xef]));

  writeFileSync(join(fixtureDir, "clean.json"), JSON.stringify(makeCleanSpec(), null, 2), "utf8");
  writeFileSync(
    join(fixtureDir, "single-slide.json"),
    JSON.stringify(makeSingleSlideSpec(), null, 2),
    "utf8",
  );
  writeFileSync(
    join(fixtureDir, "mixed-size.json"),
    JSON.stringify(makeMixedSizeSpec(), null, 2),
    "utf8",
  );
  writeFileSync(
    join(fixtureDir, "numeric-ids.json"),
    JSON.stringify(makeNumericIdMultiPageSpec(), null, 2),
    "utf8",
  );
  writeFileSync(
    join(fixtureDir, "overflow.json"),
    JSON.stringify(makeOverflowMultiPageSpec(), null, 2),
    "utf8",
  );

  // BuiltDocument JSON using assetFile
  const builtJson = builtDocument({
    spec: makeImageBuiltSpec(),
    assets: {
      photo: assetFile("hero.png"),
      mark: assetFile("logo.svg"),
    },
  });
  writeFileSync(join(nestedDir, "built.json"), JSON.stringify(builtJson, null, 2), "utf8");

  // Module inputs (.js, .mjs, .cjs, .ts, .mts)
  const cleanJsonLiteral = JSON.stringify(makeCleanSpec());
  const imageSpecLiteral = JSON.stringify(makeImageBuiltSpec());
  const pngBytesLiteral = `[${Array.from(VALID_PNG_1X1).join(",")}]`;

  writeFileSync(join(nestedDir, "direct.js"), `export default ${cleanJsonLiteral};\n`, "utf8");

  writeFileSync(
    join(nestedDir, "sync-factory.mjs"),
    `import { assetBytes, assetFile, builtDocument } from ${JSON.stringify(DIST_INDEX_URL)};
export default function buildDoc() {
  return builtDocument({
    spec: ${imageSpecLiteral},
    assets: {
      photo: assetBytes(new Uint8Array(${pngBytesLiteral})),
      mark: assetFile("logo.svg"),
    },
  });
}
`,
    "utf8",
  );

  writeFileSync(
    join(nestedDir, "common.cjs"),
    `module.exports = () => (${cleanJsonLiteral});\n`,
    "utf8",
  );

  writeFileSync(
    join(nestedDir, "async-ts.ts"),
    `import { assetBytes, assetFile, builtDocument } from ${JSON.stringify(DIST_INDEX_URL)};
import type { BuiltDocument } from ${JSON.stringify(DIST_INDEX_URL)};

const build = async (): Promise<BuiltDocument> => {
  await Promise.resolve();
  return builtDocument({
    spec: ${imageSpecLiteral},
    assets: {
      photo: assetBytes(new Uint8Array(${pngBytesLiteral})),
      mark: assetFile("logo.svg"),
    },
  });
};

export default build;
`,
    "utf8",
  );

  writeFileSync(
    join(nestedDir, "direct-mts.mts"),
    `import type { DocumentSpec } from ${JSON.stringify(DIST_INDEX_URL)};
const doc: DocumentSpec = ${cleanJsonLiteral};
export default doc;
`,
    "utf8",
  );

  // Module referencing shared asset only present in sharedAssetsDir (missing from dirname(input))
  writeFileSync(
    join(nestedDir, "override-base.ts"),
    `import { assetFile, builtDocument } from ${JSON.stringify(DIST_INDEX_URL)};
import type { BuiltDocument } from ${JSON.stringify(DIST_INDEX_URL)};
export default (): BuiltDocument => builtDocument({
  spec: ${imageSpecLiteral},
  assets: {
    photo: assetFile("only-in-shared.png"),
    mark: assetFile("logo.svg"),
  },
});
`,
    "utf8",
  );
  writeFileSync(join(sharedAssetsDir, "only-in-shared.png"), VALID_PNG_1X1);

  // Invalid inputs for Scenario 9
  writeFileSync(join(fixtureDir, "malformed.json"), "{ not valid json", "utf8");
  writeFileSync(join(fixtureDir, "array.json"), "[1, 2, 3]", "utf8");
  writeFileSync(join(fixtureDir, "unsupported.txt"), "hello", "utf8");
  writeFileSync(join(fixtureDir, "UPPER.JSON"), JSON.stringify(makeCleanSpec()), "utf8");
  writeFileSync(join(fixtureDir, "UPPER.TS"), `export default ${cleanJsonLiteral};\n`, "utf8");
  writeFileSync(join(fixtureDir, "UPPER.MJS"), `export default ${cleanJsonLiteral};\n`, "utf8");
  writeFileSync(
    join(fixtureDir, "throw-null-proto.mjs"),
    "export default () => { throw Object.create(null); };\n",
    "utf8",
  );
  writeFileSync(
    join(fixtureDir, "throw-getter.mjs"),
    'export default () => { throw { get name() { throw new Error("getter-boom"); } }; };\n',
    "utf8",
  );
  writeFileSync(join(fixtureDir, "bad-export-number.mjs"), "export default 42;\n", "utf8");
  writeFileSync(join(fixtureDir, "bad-export-null.mjs"), "export default null;\n", "utf8");
  writeFileSync(join(fixtureDir, "no-default.mjs"), "export const x = 1;\n", "utf8");
  writeFileSync(
    join(fixtureDir, "throwing-factory.mjs"),
    'export default () => { throw new Error("factory exploded"); };\n',
    "utf8",
  );
  writeFileSync(
    join(fixtureDir, "f10-throwing-factory.mjs"),
    `import { F10Error } from ${JSON.stringify(DIST_INDEX_URL)};
export default () => { throw new F10Error("INVALID_VALUE", "bad builder input", { astPath: "pages[0].root" }); };
`,
    "utf8",
  );
  writeFileSync(
    join(fixtureDir, "vm-f10-throwing-factory.mjs"),
    `import { runInNewContext } from "node:vm";
export default () => {
  const err = runInNewContext(
    'Object.assign(new Error("cross-realm builder failure"), { name: "F10Error", code: "INVALID_VALUE", astPath: "pages[0].root" })',
  );
  throw err;
};
`,
    "utf8",
  );
  writeFileSync(
    join(fixtureDir, "bad-factory-return.mjs"),
    "export default async () => 'not-an-object';\n",
    "utf8",
  );
  writeFileSync(
    join(fixtureDir, "invalid-pass1.json"),
    JSON.stringify({
      defaultPageSize: { width: 400, height: 200 },
      themes: { light: makeTestTheme() },
      defaultTheme: "light",
      pages: [],
    }),
    "utf8",
  );
  writeFileSync(
    join(fixtureDir, "missing-image.json"),
    JSON.stringify(makeImageBuiltSpec()),
    "utf8",
  );
});

afterAll(() => {
  if (fixtureDir.length > 0) {
    rmSync(fixtureDir, { recursive: true, force: true });
  }
});

describe("Unit: CLI argument parsing, page selectors, version, and formatters", () => {
  it("parses page selectors unambiguously and rejects 0 or >u32::MAX with F10Error(INVALID_PAGE_SELECTOR)", () => {
    expect(parsePageSelector("1")).toBe(1);
    expect(parsePageSelector("01")).toBe(1);
    expect(parsePageSelector("4294967295")).toBe(4294967295);
    expect(parsePageSelector("#1")).toBe("1");
    expect(parsePageSelector("#2")).toBe("2");
    expect(parsePageSelector("#0")).toBe("0");
    expect(parsePageSelector("#cover")).toBe("cover");
    expect(parsePageSelector("#")).toBe("");
    expect(parsePageSelector("")).toBe("");
    expect(parsePageSelector("cover")).toBe("cover");
    expect(parsePageSelector("-1")).toBe("-1");

    for (const bad of ["0", "00", "4294967296", "999999999999999999999999"]) {
      let caught: unknown;
      try {
        parsePageSelector(bad);
      } catch (err: unknown) {
        caught = err;
      }
      expect(isF10Error(caught)).toBe(true);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_PAGE_SELECTOR");
        expect(Object.hasOwn(caught, "astPath")).toBe(false);
      }
    }
  });

  it("locates package root and reads package version dynamically from both source and dist locations", () => {
    expect(findPackageRoot()).toBe(REPO_ROOT);
    expect(findPackageRoot(pathToFileURL(DIST_BIN_PATH).href)).toBe(REPO_ROOT);
    expect(readPackageVersion()).toBe(PACKAGE_JSON.version);
    expect(readPackageVersion(pathToFileURL(DIST_BIN_PATH).href)).toBe(PACKAGE_JSON.version);
  });

  it("parses valid CLI commands and rejects grammar violations with CliUsageError", () => {
    expect(parseCliArgs([])).toEqual({ kind: "help", topic: "main" });
    expect(parseCliArgs(["-h"])).toEqual({ kind: "help", topic: "main" });
    expect(parseCliArgs(["--help", "check"])).toEqual({ kind: "help", topic: "check" });
    expect(parseCliArgs(["-h", "render"])).toEqual({ kind: "help", topic: "render" });
    expect(parseCliArgs(["check", "--help"])).toEqual({ kind: "help", topic: "check" });
    expect(parseCliArgs(["render", "-h"])).toEqual({ kind: "help", topic: "render" });
    expect(parseCliArgs(["-V"])).toEqual({ kind: "version" });
    expect(parseCliArgs(["--version"])).toEqual({ kind: "version" });

    expect(
      parseCliArgs([
        "check",
        "-",
        "-p",
        "1",
        "-p",
        "#2",
        "--font",
        "a.ttf",
        "--font",
        "fonts-a",
        "--font=b.ttf",
        "--font=fonts-b",
      ]),
    ).toEqual({
      kind: "check",
      input: "-",
      output: {
        format: "layout",
        pages: [1, "2"],
      },
      fontPaths: ["a.ttf", "fonts-a", "b.ttf", "fonts-b"],
    });

    expect(parseCliArgs(["check", "doc.json", "-f", "summary"])).toEqual({
      kind: "check",
      input: "doc.json",
      output: { format: "summary" },
      fontPaths: [],
    });

    expect(parseCliArgs(["check", "doc.json", "--format", "json"])).toEqual({
      kind: "check",
      input: "doc.json",
      output: { format: "json" },
      fontPaths: [],
    });

    expect(parseCliArgs(["render", "doc.json", "-o", "out.pdf"])).toEqual({
      kind: "render",
      input: "doc.json",
      output: "out.pdf",
      mode: { kind: "strict" },
      fontPaths: [],
    });

    expect(parseCliArgs(["render", "doc.json", "-o", "out.pptx"])).toEqual({
      kind: "render",
      input: "doc.json",
      output: "out.pptx",
      mode: { kind: "pptx" },
      fontPaths: [],
    });

    expect(parseCliArgs(["render", "doc.json", "-o", "OUT.PPTX"])).toEqual({
      kind: "render",
      input: "doc.json",
      output: "OUT.PPTX",
      mode: { kind: "pptx" },
      fontPaths: [],
    });

    expect(parseCliArgs(["render", "doc.json", "-f", "pptx", "-o", "out.bin"])).toEqual({
      kind: "render",
      input: "doc.json",
      output: "out.bin",
      mode: { kind: "pptx" },
      fontPaths: [],
    });

    expect(parseCliArgs(["render", "doc.json", "-f", "pdf", "-o", "out.pptx"])).toEqual({
      kind: "render",
      input: "doc.json",
      output: "out.pptx",
      mode: { kind: "strict" },
      fontPaths: [],
    });

    expect(parseCliArgs(["render", "doc.json", "-f", "pdf", "-o", "out.pptx", "--debug"])).toEqual({
      kind: "render",
      input: "doc.json",
      output: "out.pptx",
      mode: { kind: "debug" },
      fontPaths: [],
    });

    expect(
      parseCliArgs([
        "render",
        "doc.json",
        "-o",
        "-",
        "--format",
        "pptx",
        "--font-map",
        "Instrument Sans=Arial",
        "--font-map",
        "JetBrains Mono=Consolas=Alt",
        "--font-map",
        " A = B ",
      ]),
    ).toEqual({
      kind: "render",
      input: "doc.json",
      output: "-",
      mode: {
        kind: "pptx",
        pptxOptions: {
          fontMap: {
            "Instrument Sans": "Arial",
            "JetBrains Mono": "Consolas=Alt",
            " A ": " B ",
          },
        },
      },
      fontPaths: [],
    });

    // Prototype-name keys in --font-map are stored safely as own enumerable properties.
    const protoParsed = parseCliArgs([
      "render",
      "doc.json",
      "-o",
      "deck.pptx",
      "--font-map",
      "__proto__=Arial",
      "--font-map",
      "toString=Calibri",
      "--font-map",
      "constructor=Georgia",
    ]);
    expect(protoParsed.kind).toBe("render");
    if (protoParsed.kind === "render" && protoParsed.mode.kind === "pptx") {
      const fm = protoParsed.mode.pptxOptions?.fontMap;
      expect(fm).toBeDefined();
      if (fm !== undefined) {
        expect(Object.getPrototypeOf(fm)).toBe(Object.prototype);
        expect(Object.hasOwn(fm, "__proto__")).toBe(true);
        expect(Object.hasOwn(fm, "toString")).toBe(true);
        expect(Object.hasOwn(fm, "constructor")).toBe(true);
        expect(JSON.stringify(fm)).toBe(
          '{"__proto__":"Arial","toString":"Calibri","constructor":"Georgia"}',
        );
      }
    }

    // Case-insensitive duplicates pass CLI parsing so f10-core ValidatedFontMap remains single source of truth.
    expect(
      parseCliArgs([
        "render",
        "doc.json",
        "-o",
        "deck.pptx",
        "--font-map",
        "Instrument Sans=Arial",
        "--font-map",
        "instrument sans=Calibri",
      ]),
    ).toEqual({
      kind: "render",
      input: "doc.json",
      output: "deck.pptx",
      mode: {
        kind: "pptx",
        pptxOptions: {
          fontMap: {
            "Instrument Sans": "Arial",
            "instrument sans": "Calibri",
          },
        },
      },
      fontPaths: [],
    });

    expect(
      parseCliArgs([
        "render",
        "doc.json",
        "-o",
        "-",
        "--debug",
        "-p",
        "cover",
        "--font",
        "custom-fonts",
      ]),
    ).toEqual({
      kind: "render",
      input: "doc.json",
      output: "-",
      mode: { kind: "debug", pages: ["cover"] },
      fontPaths: ["custom-fonts"],
    });

    expect(parseCliArgs(["guide"])).toEqual({ kind: "guide", mode: { kind: "overview" } });
    expect(parseCliArgs(["guide", "--list"])).toEqual({ kind: "guide", mode: { kind: "list" } });
    expect(parseCliArgs(["guide", "all"])).toEqual({
      kind: "guide",
      mode: { kind: "topic", topic: "all" },
    });
    expect(parseCliArgs(["guide", "tables"])).toEqual({
      kind: "guide",
      mode: { kind: "topic", topic: "tables" },
    });
    expect(parseCliArgs(["guide", "charts"])).toEqual({
      kind: "guide",
      mode: { kind: "topic", topic: "charts" },
    });
    expect(parseCliArgs(["guide", "video"])).toEqual({
      kind: "guide",
      mode: { kind: "topic", topic: "video" },
    });
    expect(parseCliArgs(["guide", "video-motion"])).toEqual({
      kind: "guide",
      mode: { kind: "topic", topic: "video-motion" },
    });
    expect(parseCliArgs(["guide", "video-audio"])).toEqual({
      kind: "guide",
      mode: { kind: "topic", topic: "video-audio" },
    });
    expect(parseCliArgs(["guide", "--help"])).toEqual({ kind: "help", topic: "guide" });
    expect(parseCliArgs(["--help", "guide"])).toEqual({ kind: "help", topic: "guide" });
    expect(parseCliArgs(["agent"])).toEqual({ kind: "help", topic: "agent" });
    expect(parseCliArgs(["agent", "--help"])).toEqual({ kind: "help", topic: "agent" });
    expect(parseCliArgs(["--help", "agent"])).toEqual({ kind: "help", topic: "agent" });
    expect(parseCliArgs(["agent", "init", "--help"])).toEqual({
      kind: "help",
      topic: "agent-init",
    });
    expect(parseCliArgs(["agent", "--help", "init"])).toEqual({
      kind: "help",
      topic: "agent-init",
    });
    expect(parseCliArgs(["agent", "init"])).toEqual({ kind: "agent-init", overwrite: "error" });
    expect(parseCliArgs(["agent", "init", "--dest", "proj", "-f"])).toEqual({
      kind: "agent-init",
      dest: "proj",
      overwrite: "replace",
    });
    expect(parseCliArgs(["agent", "init", "--force"])).toEqual({
      kind: "agent-init",
      overwrite: "replace",
    });

    // Verify help text lists only surviving flags (no removed flags)
    for (const removedFlag of ["--font-dir", "--no-bundled-fonts", "--base-dir", "--wrappers"]) {
      expect(formatHelp("check")).not.toContain(removedFlag);
      expect(formatHelp("render")).not.toContain(removedFlag);
    }
    expect(formatHelp("guide")).not.toContain("--all");

    const badInvocations: readonly (readonly string[])[] = [
      ["unknown"],
      ["-v"],
      ["--unknown"],
      ["-h", "-V"],
      ["-h", "unknown"],
      ["-h", "check", "extra"],
      ["-V", "extra"],
      ["--"],
      ["check"],
      ["check", "a.json", "b.json"],
      ["check", "   "],
      ["check", "a.json", "-f", "yaml"],
      ["check", "a.json", "-f", "summary", "-p", "1"],
      ["check", "a.json", "--debug"],
      // Removed flags fail fast with CliUsageError (Scenario 6)
      ["check", "a.json", "--font-dir", "fonts"],
      ["check", "a.json", "--no-bundled-fonts"],
      ["check", "a.json", "--base-dir", "assets"],
      ["check", "a.json", "--wrappers", "expanded"],
      ["check", "a.json", "--wrappers", "collapsed"],
      ["render"],
      ["render", "a.json"],
      ["render", "a.json", "-o", "  "],
      ["render", "a.json", "-o", "out.pdf", "-p", "1"],
      ["render", "a.json", "-o", "out.pdf", "--format", "json"],
      ["render", "a.json", "-o", "out.bin", "-f", "PPTX"],
      ["render", "a.json", "-o", "out.pptx", "--debug"],
      ["render", "a.json", "-o", "out.PPTX", "--debug"],
      ["render", "a.json", "-o", "out.pptx", "-p", "1"],
      ["render", "a.json", "-o", "out.bin", "-f", "pptx", "--debug"],
      ["render", "a.json", "-o", "out.bin", "-f", "pptx", "-p", "1"],
      // Removed flags on render fail fast with CliUsageError (Scenario 6)
      ["render", "a.json", "-o", "out.pdf", "--font-dir", "fonts"],
      ["render", "a.json", "-o", "out.pdf", "--no-bundled-fonts"],
      ["render", "a.json", "-o", "out.pdf", "--base-dir", "assets"],
      ["render", "a.json", "-o", "out.pdf", "--debug", "--wrappers", "expanded"],
      ["render", "a.json", "-o", "out.pptx", "--wrappers", "expanded"],
      ["render", "a.json", "-o", "out.pdf", "--font-map", "Instrument Sans=Arial"],
      ["render", "a.json", "-o", "out.pptx", "-f", "pdf", "--font-map", "Instrument Sans=Arial"],
      ["render", "a.json", "-o", "-", "--font-map", "Instrument Sans=Arial"],
      ["render", "a.json", "-o", "out.pptx", "--font-map", "missing-equals"],
      ["render", "a.json", "-o", "out.pptx", "--font-map", "=Arial"],
      ["render", "a.json", "-o", "out.pptx", "--font-map", "   =Arial"],
      ["render", "a.json", "-o", "out.pptx", "--font-map", "Instrument Sans="],
      ["render", "a.json", "-o", "out.pptx", "--font-map", "Instrument Sans=   "],
      [
        "render",
        "a.json",
        "-o",
        "out.pptx",
        "--font-map",
        "Instrument Sans=Arial",
        "--font-map",
        "Instrument Sans=Calibri",
      ],
      [
        "render",
        "a.json",
        "-o",
        "out.pptx",
        "--font-map",
        "__proto__=Arial",
        "--font-map",
        "__proto__=Calibri",
      ],
      [
        "render",
        "a.json",
        "-o",
        "out.pptx",
        "--font-map",
        "toString=Arial",
        "--font-map",
        "toString=Calibri",
      ],
      ["guide", "unknown-topic"],
      ["guide", "consulting"],
      ["guide", "layout", "charts"],
      ["guide", "--bogus"],
      ["guide", "--all"],
      ["guide", "--list", "--all"],
      ["guide", "--list", "layout"],
      ["guide", "--all", "layout"],
      ["guide", "LAYOUT"],
      ["agent", "unknown"],
      ["agent", "--bogus"],
      ["agent", "--"],
      ["agent", "-h", "unknown"],
      ["agent", "-h", "init", "extra"],
      ["agent", "init", "extra-pos"],
      ["agent", "init", "--bogus"],
      ["agent", "init", "--dest", ""],
      ["agent", "init", "--dest", "   "],
    ];

    for (const args of badInvocations) {
      expect(() => parseCliArgs(args), `expected usage error for ${args.join(" ")}`).toThrow(
        CliUsageError,
      );
    }

    expect(() => parseCliArgs(["render", "a.json", "-o", "out.pptx", "--debug"])).toThrow(
      "(not PPTX output)",
    );
    expect(() => parseCliArgs(["render", "a.json", "-o", "out.pptx", "-p", "1"])).toThrow(
      "(not PPTX output)",
    );
  });

  it("formats diagnostics identically to f10-core Markdown lines and formats summaries/errors cleanly", () => {
    using compiled = compile(makeOverflowMultiPageSpec());
    const diags = compiled.diagnostics();
    const summary = compiled.summary();
    const layoutMd = compiled.toMarkdown("layout");

    expect(diags.length).toBeGreaterThan(0);
    for (const diag of diags) {
      const formatted = formatDiagnosticLine(diag);
      expect(layoutMd).toContain(`${formatted}\n`);
    }

    const summaryText = formatSummaryText(summary, diags);
    expect(summaryText).toContain("# Overflow Deck\n");
    expect(summaryText).toContain("Emit PDF: blocked\n");
    expect(summaryText).toContain("Codes: OVERFLOW=1\n");
    expect(summaryText).toContain(
      "- Page 1 (`clean-page`): 320x120pt | theme=light | nodes=2 | errors=0 | warnings=0\n",
    );
    expect(summaryText).toContain(
      "- Page 2 (`overflow-page`): 320x120pt | theme=light | nodes=2 | errors=1 | warnings=0\n",
    );
    expect(summaryText).toContain("Diagnostics:\n");
    for (const diag of diags) {
      expect(summaryText).toContain(`${formatDiagnosticLine(diag)}\n`);
    }

    // Blank/omitted title defaults to "Document"
    const untitledSummary = formatSummaryText(
      {
        pageCount: 1,
        nodeCount: 1,
        errorCount: 0,
        warningCount: 0,
        canEmitPdf: true,
        diagnosticsByCode: {},
        pages: [
          {
            page: 1,
            pageNumber: "A-1",
            theme: "light",
            size: { width: 595.28, height: 841.89 },
            nodeCount: 1,
            errorCount: 0,
            warningCount: 0,
          },
        ],
      },
      [],
    );
    expect(untitledSummary).toContain("# Document\n");
    expect(untitledSummary).toContain(
      '- Page 1 (number="A-1"): 595.3x841.9pt | theme=light | nodes=1 | errors=0 | warnings=0\n',
    );
    expect(untitledSummary).not.toContain("Codes:");
    expect(untitledSummary).not.toContain("Diagnostics:");

    // Extreme finite f32 page dimensions exceeding safe tenths format cleanly without bogus `.d`
    const extremeSummary = formatSummaryText(
      {
        title: "Extreme",
        pageCount: 1,
        nodeCount: 1,
        errorCount: 0,
        warningCount: 0,
        canEmitPdf: true,
        diagnosticsByCode: {},
        pages: [
          {
            page: 1,
            pageNumber: "1",
            theme: "light",
            size: { width: 1e38, height: 1e16 },
            nodeCount: 1,
            errorCount: 0,
            warningCount: 0,
          },
        ],
      },
      [],
    );
    expect(extremeSummary).toContain(
      `- Page 1: ${BigInt(Math.round(1e38)).toString()}x10000000000000000pt | theme=light | nodes=1 | errors=0 | warnings=0\n`,
    );
    expect(extremeSummary).not.toContain("e+");
    expect(extremeSummary).not.toContain("1e38.");

    // JSON formatting
    const jsonText = formatCheckJson(summary, diags);
    expect(jsonText.endsWith("\n")).toBe(true);
    const parsedJson = parseCheckJsonOutput(jsonText);
    expect(parsedJson.summary).toEqual(summary);
    expect(parsedJson.diagnostics).toEqual(diags);

    // Status lines (singular vs plural, file vs stdout)
    expect(formatRenderStatus("out.pdf", 1234, { ...summary, pageCount: 1 }, "strict")).toBe(
      "Wrote out.pdf (1234 bytes, 1 page)\n",
    );
    expect(formatRenderStatus("-", 4567, { ...summary, pageCount: 2 }, "strict")).toBe(
      "Wrote stdout (4567 bytes, 2 pages)\n",
    );
    expect(
      formatRenderStatus(
        "debug.pdf",
        7890,
        { ...summary, errorCount: 1, warningCount: 0 },
        "debug",
      ),
    ).toBe("Wrote debug PDF debug.pdf (7890 bytes, 1 error, 0 warnings)\n");
    expect(
      formatRenderStatus("-", 7890, { ...summary, errorCount: 2, warningCount: 1 }, "debug"),
    ).toBe("Wrote debug PDF stdout (7890 bytes, 2 errors, 1 warning)\n");
    expect(formatRenderStatus("deck.pptx", 2048, { ...summary, pageCount: 1 }, "pptx")).toBe(
      "Wrote PPTX deck.pptx (2048 bytes, 1 slide)\n",
    );
    expect(formatRenderStatus("-", 4096, { ...summary, pageCount: 2 }, "pptx")).toBe(
      "Wrote PPTX stdout (4096 bytes, 2 slides)\n",
    );
    expect(formatHelp("render")).toContain("-f, --format <pdf|pptx>");
    expect(formatHelp("render")).toContain("--font-map <from=to>");

    // Error formatting
    expect(
      formatError(new F10Error("UNKNOWN_THEME", "unknown theme", { astPath: "defaultTheme" })),
    ).toBe("error[UNKNOWN_THEME] (defaultTheme): unknown theme\n");
    expect(formatError(new F10Error("INVALID_PAGE_SELECTOR", "bad selector"))).toBe(
      "error[INVALID_PAGE_SELECTOR]: bad selector\n",
    );
    expect(formatError(new CliUsageError("bad flag"))).toBe("error: bad flag\n");
    expect(formatError(new CliInputError("bad input"))).toBe("error: bad input\n");

    const blockedErr = new F10Error(
      "EMIT_BLOCKED",
      "cannot emit PDF: document has 1 hard layout error",
    );
    const blockedText = formatEmitBlockedError(blockedErr, diags);
    expect(blockedText).toContain(
      "error[EMIT_BLOCKED]: cannot emit PDF: document has 1 hard layout error\n",
    );
    for (const diag of diags) {
      expect(blockedText).toContain(`${formatDiagnosticLine(diag)}\n`);
    }
  });

  it("rehydrates cross-realm and structural F10Error payloads via shared rehydrateF10Error", () => {
    const nativeErr = new F10Error("UNKNOWN_THEME", "missing theme", { astPath: "defaultTheme" });
    expect(rehydrateF10Error(nativeErr)).toBe(nativeErr);

    const crossRealmWithPath: unknown = runInNewContext(
      'Object.assign(new Error("cross-realm value error"), { name: "F10Error", code: "INVALID_VALUE", astPath: "pages[0].root" })',
    );
    expect(crossRealmWithPath instanceof Error).toBe(false);
    const rehydratedWithPath = rehydrateF10Error(crossRealmWithPath);
    expect(rehydratedWithPath).toBeInstanceOf(F10Error);
    expect(rehydratedWithPath?.code).toBe("INVALID_VALUE");
    expect(rehydratedWithPath?.message).toBe("cross-realm value error");
    expect(rehydratedWithPath?.astPath).toBe("pages[0].root");
    expect(rehydratedWithPath?.cause).toBe(crossRealmWithPath);
    expect(formatError(crossRealmWithPath)).toBe(
      "error[INVALID_VALUE] (pages[0].root): cross-realm value error\n",
    );

    const crossRealmNoPath: unknown = runInNewContext(
      'Object.assign(new Error("cross-realm selector error"), { name: "F10Error", code: "INVALID_PAGE_SELECTOR" })',
    );
    const rehydratedNoPath = rehydrateF10Error(crossRealmNoPath);
    expect(rehydratedNoPath).toBeInstanceOf(F10Error);
    expect(rehydratedNoPath?.code).toBe("INVALID_PAGE_SELECTOR");
    expect(rehydratedNoPath !== undefined && Object.hasOwn(rehydratedNoPath, "astPath")).toBe(
      false,
    );
    expect(rehydratedNoPath?.cause).toBe(crossRealmNoPath);

    expect(rehydrateF10Error(new Error("ordinary error"))).toBeUndefined();
    expect(rehydrateF10Error({ name: "F10Error", code: "NOT_A_REAL_CODE" })).toBeUndefined();
    expect(rehydrateF10Error("raw string")).toBeUndefined();

    // Null-prototype objects and hostile throwing getters never crash rehydration or formatting
    const nullProto: unknown = Object.create(null);
    expect(rehydrateF10Error(nullProto)).toBeUndefined();
    expect(describeError(nullProto)).toContain("null prototype");
    expect(formatError(nullProto)).toMatch(/^error: .+\n$/);
    expect(describeError(Symbol("cli-err"))).toBe("Symbol(cli-err)");
    expect(formatError(Symbol("cli-err"))).toBe("error: Symbol(cli-err)\n");

    const throwingGetter = {
      get name(): string {
        throw new Error("getter-boom");
      },
    };
    expect(rehydrateF10Error(throwingGetter)).toBeUndefined();
    expect(formatError(throwingGetter)).toMatch(/^error: .+\n$/);

    // Dead internal CLI symbols and old describeError shim remain un-exported
    expect("describeError" in formatModule).toBe(false);
    expect("resolveSkillResourceDir" in skillsModule).toBe(false);
    expect("formatGuideTopicList" in skillsModule).toBe(false);
    const argsDts = readFileSync(resolve(REPO_ROOT, "dist/node/cli/args.d.ts"), "utf8");
    expect(argsDts).not.toMatch(/\bexport\s+type\s+RenderFormat\b/);
  });

  it("loads stdin and file inputs with deterministic cwd / dirname(input) baseDir", async () => {
    const stdinResult = await loadDocumentInput("-", {
      cwd: sharedAssetsDir,
      readStdin: () => Promise.resolve(JSON.stringify(makeCleanSpec())),
    });
    expect(stdinResult.baseDir).toBe(sharedAssetsDir);

    const fileResult = await loadDocumentInput(
      relative(fixtureDir, join(nestedDir, "built.json")),
      {
        cwd: fixtureDir,
        readStdin: () => Promise.resolve(""),
      },
    );
    expect(fileResult.baseDir).toBe(nestedDir);
  });
});

describe("Scenario 1: Global help, bare invocation, subcommand help, version, and unknown commands", () => {
  it("prints help or version and exits 0 for valid global/subcommand help and version flags", async () => {
    const bare = await captureCli([]);
    expect(bare.exitCode).toBe(0);
    expect(bare.stdout).toBe(formatHelp("main"));
    expect(bare.stderr).toBe("");

    for (const args of [["--help"], ["-h"]]) {
      const res = await captureCli(args);
      expect(res.exitCode).toBe(0);
      expect(res.stdout).toBe(formatHelp("main"));
      expect(res.stderr).toBe("");
    }

    for (const args of [
      ["check", "--help"],
      ["check", "-h"],
      ["--help", "check"],
      ["-h", "check"],
    ]) {
      const res = await captureCli(args);
      expect(res.exitCode).toBe(0);
      expect(res.stdout).toBe(formatHelp("check"));
      expect(res.stderr).toBe("");
    }

    for (const args of [
      ["render", "--help"],
      ["render", "-h"],
      ["--help", "render"],
      ["-h", "render"],
    ]) {
      const res = await captureCli(args);
      expect(res.exitCode).toBe(0);
      expect(res.stdout).toBe(formatHelp("render"));
      expect(res.stderr).toBe("");
    }

    for (const args of [["-V"], ["--version"]]) {
      const res = await captureCli(args);
      expect(res.exitCode).toBe(0);
      expect(res.stdout).toBe(`f10 ${PACKAGE_JSON.version}\n`);
      expect(res.stderr).toBe("");
    }
  });

  it("prints an error to stderr and exits 2 for unknown subcommands and unknown flags including -v", async () => {
    for (const args of [["compile", "clean.json"], ["-v"], ["--bogus"], ["check", "--bogus"]]) {
      const res = await captureCli(args);
      expect(res.exitCode).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toMatch(/^error: /);
    }
  });
});

describe("Scenario 2: check on valid JSON DocumentSpec across all three formats", () => {
  it("produces deterministic layout, summary, and json outputs with exit 0", async () => {
    using compiled = compile(makeCleanSpec());
    const expectedLayout = compiled.toMarkdown("layout");
    const expectedSummary = compiled.summary();
    const expectedDiagnostics = compiled.diagnostics();

    const layoutRun1 = await captureCli(["check", "clean.json"]);
    const layoutRun2 = await captureCli(["check", "clean.json", "--format", "layout"]);
    expect(layoutRun1.exitCode).toBe(0);
    expect(layoutRun1.stderr).toBe("");
    expect(layoutRun1.stdout).toBe(expectedLayout);
    expect(layoutRun2.stdout).toBe(layoutRun1.stdout);

    const summaryRun = await captureCli(["check", "clean.json", "-f", "summary"]);
    expect(summaryRun.exitCode).toBe(0);
    expect(summaryRun.stderr).toBe("");
    expect(summaryRun.stdout).toContain("# Quarterly Brief\n");
    expect(summaryRun.stdout).toContain("Pages: 2 | Nodes: ");
    expect(summaryRun.stdout).toContain("Emit PDF: ok\n");
    expect(summaryRun.stdout).toContain('- Page 1 (`cover`, number="i"): 960x540pt');
    expect(summaryRun.stdout).toContain("- Page 2 (`summary`): 960x540pt");

    const jsonRun = await captureCli(["check", "clean.json", "--format", "json"]);
    expect(jsonRun.exitCode).toBe(0);
    expect(jsonRun.stderr).toBe("");
    const parsed = parseCheckJsonOutput(jsonRun.stdout);
    expect(parsed.summary).toEqual(expectedSummary);
    expect(parsed.summary.canEmitPdf).toBe(true);
    expect(parsed.diagnostics).toEqual(expectedDiagnostics);
  });
});

describe("Scenario 3: check on stdin (-) and JS/TS authoring modules (.js, .mjs, .cjs, .ts, .mts)", () => {
  it("compiles raw DocumentSpec and BuiltDocument JSON from stdin with cwd asset and font resolution", async () => {
    const rawStdin = await captureCli(["check", "-", "--format", "json"], {
      cwd: fixtureDir,
      stdin: JSON.stringify(makeCleanSpec()),
    });
    expect(rawStdin.exitCode).toBe(0);
    expect(rawStdin.stderr).toBe("");
    const rawParsed = parseCheckJsonOutput(rawStdin.stdout);
    expect(rawParsed.summary.canEmitPdf).toBe(true);

    const builtStdinPayload = JSON.stringify(
      builtDocument({
        spec: makeImageBuiltSpec(),
        assets: {
          photo: assetFile("hero.png"),
          mark: assetFile("logo.svg"),
        },
      }),
    );
    const builtStdinCwd = await captureCli(["check", "-"], {
      cwd: fixtureDir,
      stdin: builtStdinPayload,
    });
    expect(builtStdinCwd.exitCode).toBe(0);
    expect(builtStdinCwd.stdout).toContain('key="photo"');
    expect(builtStdinCwd.stdout).toContain('key="mark"');

    // Stdin BuiltDocument resolves assets relative to io.cwd (e.g. sharedAssetsDir)
    const sharedStdinPayload = JSON.stringify(
      builtDocument({
        spec: makeImageBuiltSpec(),
        assets: {
          photo: assetFile("only-in-shared.png"),
          mark: assetFile("logo.svg"),
        },
      }),
    );
    const builtStdinSharedCwd = await captureCli(["check", "-"], {
      cwd: sharedAssetsDir,
      stdin: sharedStdinPayload,
    });
    expect(builtStdinSharedCwd.exitCode).toBe(0);
    expect(builtStdinSharedCwd.stdout).toContain('key="photo"');

    // Stdin BuiltDocument resolves fonts: [fontDir(...)] and bundledLatin: false relative to io.cwd
    const stdinFontsRoot = mkdtempSync(join(fixtureDir, "stdin-fonts-"));
    const stdinFontsDir = join(stdinFontsRoot, "fonts");
    mkdirSync(stdinFontsDir, { recursive: true });
    writeFileSync(
      join(stdinFontsDir, "stdin-cjk.ttf"),
      buildSyntheticCjkFont({
        family: "StdinCwdFont",
        postscript: "StdinCwdFont-Regular",
        chars: "中文测试",
      }),
    );
    const stdinCjkSpec = document({
      defaultPageSize: { width: 320, height: 180 },
      themes: {
        cjk: theme({
          colors: { ink: "#111827" },
          fonts: { sans: ["StdinCwdFont"] },
          textStyles: {
            body: { fontRole: "sans", size: 14, weight: 400, leading: 18, color: "ink" },
          },
        }),
      },
      defaultTheme: "cjk",
      pages: [page({}, text("body", "中文测试"))],
    });
    const stdinFontPayload = JSON.stringify(
      builtDocument({
        spec: stdinCjkSpec,
        fonts: [fontDir("fonts")],
        bundledLatin: false,
      }),
    );
    const stdinFontOk = await captureCli(["check", "-", "--format", "json"], {
      cwd: stdinFontsRoot,
      stdin: stdinFontPayload,
    });
    expect(stdinFontOk.exitCode, stdinFontOk.stderr).toBe(0);
    const stdinFontJson = parseCheckJsonOutput(stdinFontOk.stdout);
    expect(stdinFontJson.summary.canEmitPdf).toBe(true);
    expect(stdinFontJson.diagnostics).toEqual([]);

    // Running same stdin BuiltDocument from a cwd without fonts/ fails with INVALID_FONT
    const stdinFontMissing = await captureCli(["check", "-"], {
      cwd: fixtureDir,
      stdin: stdinFontPayload,
    });
    expect(stdinFontMissing.exitCode).toBe(2);
    expect(stdinFontMissing.stderr).toMatch(/^error\[INVALID_FONT\]:/);

    // BuiltDocument with bundledLatin: false on stdin disables bundled Instrument Sans
    const stdinNoBundled = await captureCli(["check", "-"], {
      cwd: fixtureDir,
      stdin: JSON.stringify(builtDocument({ spec: makeCleanSpec(), bundledLatin: false })),
    });
    expect(stdinNoBundled.exitCode).toBe(2);
    expect(stdinNoBundled.stderr).toContain("error[UNKNOWN_FONT_FAMILY]");

    // Nested double-envelope BuiltDocuments must never double-unwrap (exit 2 with INVALID_JSON)
    const validSpec = makeCleanSpec();
    for (const nestedEnvelope of [
      { spec: { spec: validSpec } },
      { spec: { ...validSpec, spec: validSpec } },
    ]) {
      const nestedRes = await captureCli(["check", "-"], {
        cwd: fixtureDir,
        stdin: JSON.stringify(nestedEnvelope),
      });
      expect(nestedRes.exitCode).toBe(2);
      expect(nestedRes.stdout).toBe("");
      expect(nestedRes.stderr).toContain("error[INVALID_JSON]");
    }
  });

  it("compiles .js, .mjs, .cjs, .ts, and .mts modules exporting direct specs or sync/async factories", async () => {
    const nestedRel = relative(fixtureDir, nestedDir);
    const moduleFiles = [
      "direct.js",
      "sync-factory.mjs",
      "common.cjs",
      "async-ts.ts",
      "direct-mts.mts",
    ];

    for (const file of moduleFiles) {
      const res = await captureCli(["check", join(nestedRel, file), "--format", "json"], {
        cwd: fixtureDir,
      });
      expect(res.exitCode, `module ${file} failed: ${res.stderr}`).toBe(0);
      expect(res.stderr).toBe("");
      const parsed = parseCheckJsonOutput(res.stdout);
      expect(parsed.summary.canEmitPdf).toBe(true);
    }

    // BuiltDocument JSON file resolves assetFile relative to dirname(input) even when cwd differs
    const nestedBuiltJson = await captureCli(["check", join(nestedRel, "built.json")], {
      cwd: tmpdir(),
    });
    expect(nestedBuiltJson.exitCode).toBe(2); // relative input path from tmpdir does not exist
    const nestedBuiltAbs = await captureCli(["check", join(nestedDir, "built.json")], {
      cwd: tmpdir(),
    });
    expect(nestedBuiltAbs.exitCode).toBe(0);
    expect(nestedBuiltAbs.stdout).toContain('key="photo"');

    // Module referencing file absent from dirname(input) fails with INVALID_IMAGE_ASSET
    const missingAsset = await captureCli(["check", join(nestedRel, "override-base.ts")], {
      cwd: fixtureDir,
    });
    expect(missingAsset.exitCode).toBe(2);
    expect(missingAsset.stderr).toContain("error[INVALID_IMAGE_ASSET]");
  });
});

describe("Scenario 4: check layout filtering (--page) and selector disambiguation", () => {
  it("matches compiled.toMarkdown('layout', { pages: [2, '2'] }) and rejects invalid or removed flags", async () => {
    using compiled = compile(makeNumericIdMultiPageSpec());
    const expected = compiled.toMarkdown("layout", { pages: [2, "2"] });
    const physicalPage2Only = compiled.toMarkdown("layout", { pages: [2] });
    const id2Only = compiled.toMarkdown("layout", { pages: ["2"] });
    expect(expected).not.toBe(physicalPage2Only);
    expect(expected).not.toBe(id2Only);
    expect(physicalPage2Only).not.toBe(id2Only);

    const res = await captureCli(["check", "numeric-ids.json", "-p", "2", "-p", "#2"]);
    expect(res.exitCode).toBe(0);
    expect(res.stderr).toBe("");
    expect(res.stdout).toBe(expected);

    // Invalid selectors fail fast with exit 2
    for (const badPage of ["0", "4294967296", "#", "", "unknown"]) {
      const badRes = await captureCli(["check", "numeric-ids.json", "-p", badPage]);
      expect(badRes.exitCode, `expected exit 2 for -p ${JSON.stringify(badPage)}`).toBe(2);
      expect(badRes.stdout).toBe("");
      expect(badRes.stderr).toContain("error[INVALID_PAGE_SELECTOR]:");
    }

    // Combining -p with summary/json or passing removed flags fails fast with exit 2
    for (const args of [
      ["check", "numeric-ids.json", "--format", "summary", "-p", "1"],
      ["check", "numeric-ids.json", "--format", "json", "-p", "1"],
      ["check", "numeric-ids.json", "--wrappers", "expanded"],
      ["check", "numeric-ids.json", "--font-dir", "fonts"],
      ["check", "numeric-ids.json", "--no-bundled-fonts"],
      ["check", "numeric-ids.json", "--base-dir", "."],
    ]) {
      const badRes = await captureCli(args);
      expect(badRes.exitCode).toBe(2);
      expect(badRes.stdout).toBe("");
      expect(badRes.stderr).toMatch(/^error: /);
    }
  });
});

describe("Scenario 5: check exit code 1 on Pass 3 hard diagnostics (including filtered views)", () => {
  it("exits 1 and emits complete output across layout, summary, json, and filtered clean page views", async () => {
    const layoutRun = await captureCli(["check", "overflow.json"]);
    expect(layoutRun.exitCode).toBe(1);
    expect(layoutRun.stderr).toBe("");
    expect(layoutRun.stdout).toContain("Emit PDF: blocked");
    expect(layoutRun.stdout).toContain("`OVERFLOW`");

    const summaryRun = await captureCli(["check", "overflow.json", "--format", "summary"]);
    expect(summaryRun.exitCode).toBe(1);
    expect(summaryRun.stderr).toBe("");
    expect(summaryRun.stdout).toContain("Emit PDF: blocked");
    expect(summaryRun.stdout).toContain("Codes: OVERFLOW=1");
    expect(summaryRun.stdout).toContain("`OVERFLOW`");

    const jsonRun = await captureCli(["check", "overflow.json", "--format", "json"]);
    expect(jsonRun.exitCode).toBe(1);
    expect(jsonRun.stderr).toBe("");
    const parsed = parseCheckJsonOutput(jsonRun.stdout);
    expect(parsed.summary.canEmitPdf).toBe(false);
    expect(parsed.summary.errorCount).toBeGreaterThan(0);
    expect(parsed.diagnostics.some((d) => d.code === "OVERFLOW")).toBe(true);

    // Filtered to page 1 (which has no errors itself) still exits 1 to match whole-document status
    const filteredRun = await captureCli(["check", "overflow.json", "-p", "1"]);
    expect(filteredRun.exitCode).toBe(1);
    expect(filteredRun.stderr).toBe("");
    expect(filteredRun.stdout).toContain("Emit PDF: blocked");
    expect(filteredRun.stdout).toContain("## Page 1 (`clean-page`)");
    expect(filteredRun.stdout).not.toContain("## Page 2");
  });
});

describe("Scenario 6: Unified --font <path> (file or dir) and additive BuiltDocument.fonts composition (Scenario 5)", () => {
  it("composes BuiltDocument.bundledLatin, BuiltDocument.fonts (dirname), and repeatable --font <file|dir> (cwd) additively on check and render", async () => {
    const dirA = mkdtempSync(join(fixtureDir, "font-dir-a-"));
    const dirB = mkdtempSync(join(fixtureDir, "font-dir-b-"));
    const dirARel = relative(fixtureDir, dirA);
    const dirBRel = relative(fixtureDir, dirB);

    // Include uppercase extension, non-font license file, font-extension subdirectory, and nested font file (ignored).
    copyFileSync(
      join(FONTS_DIR, "InstrumentSans-Variable.ttf"),
      join(dirA, "InstrumentSans-Variable.TTF"),
    );
    symlinkSync(
      join(FONTS_DIR, "InstrumentSans-Italic-Variable.ttf"),
      join(dirA, "InstrumentSans-Italic-Variable.ttf"),
    );
    writeFileSync(join(dirA, "OFL.txt"), "license text\n", "utf8");
    symlinkSync(join(dirA, "does-not-exist.txt"), join(dirA, "broken-readme.txt"));
    mkdirSync(join(dirA, "ignored-dir.ttf"));
    mkdirSync(join(dirA, "nested"));
    copyFileSync(
      join(FONTS_DIR, "JetBrainsMono-Variable.ttf"),
      join(dirA, "nested", "JetBrainsMono-Variable.ttf"),
    );
    copyFileSync(
      join(FONTS_DIR, "JetBrainsMono-Variable.ttf"),
      join(dirB, "JetBrainsMono-Variable.ttf"),
    );

    // BuiltDocument with bundledLatin: false and no fonts fails Pass 2 UNKNOWN_FONT_FAMILY
    const noBundledDocPath = join(nestedDir, "no-bundled.json");
    writeFileSync(
      noBundledDocPath,
      JSON.stringify(builtDocument({ spec: makeCleanSpec(), bundledLatin: false })),
      "utf8",
    );
    const noBundledRel = relative(fixtureDir, noBundledDocPath);

    const withoutFonts = await captureCli(["check", noBundledRel]);
    expect(withoutFonts.exitCode).toBe(2);
    expect(withoutFonts.stdout).toBe("");
    expect(withoutFonts.stderr).toContain("error[UNKNOWN_FONT_FAMILY]");

    // Non-recursive: JetBrainsMono in nested/ must NOT be loaded when only dirA is supplied via --font
    const withoutMono = await captureCli(["check", noBundledRel, "--font", dirARel]);
    expect(withoutMono.exitCode).toBe(2);
    expect(withoutMono.stderr).toContain("error[UNKNOWN_FONT_FAMILY]");

    // Deterministic UTF-16 code-unit sort order ("Z.otf" precedes "a.ttf", unlike localeCompare).
    const sortDir = mkdtempSync(join(fixtureDir, "font-dir-sort-"));
    writeFileSync(join(sortDir, "a.ttf"), "");
    writeFileSync(join(sortDir, "Z.otf"), "");
    writeFileSync(join(sortDir, "m.TTC"), "");
    writeFileSync(join(sortDir, "b.otc"), "");
    writeFileSync(join(sortDir, "ignore.woff2"), "");
    expect(listFontDirFiles(relative(fixtureDir, sortDir), fixtureDir)).toEqual([
      join(relative(fixtureDir, sortDir), "Z.otf"),
      join(relative(fixtureDir, sortDir), "a.ttf"),
      join(relative(fixtureDir, sortDir), "b.otc"),
      join(relative(fixtureDir, sortDir), "m.TTC"),
    ]);

    // Repeatable --font <dir> + --font <dir> resolves from io.cwd even for nested input
    const checkDirs = await captureCli([
      "check",
      noBundledRel,
      "--font",
      dirARel,
      "--font",
      dirBRel,
    ]);
    expect(checkDirs.exitCode, checkDirs.stderr).toBe(0);
    expect(checkDirs.stderr).toBe("");
    expect(checkDirs.stdout).toContain("Emit PDF: ok");

    const renderDirs = await captureCli([
      "render",
      noBundledRel,
      "-o",
      "-",
      "--font",
      dirARel,
      "--font",
      dirBRel,
    ]);
    expect(renderDirs.exitCode, renderDirs.stderr).toBe(0);
    expect(pdfHeaderOf(renderDirs.stdoutBytes)).toBe(PDF_HEADER);

    // Byte-for-byte parity with explicit sorted --font file arguments
    const renderExplicit = await captureCli([
      "render",
      noBundledRel,
      "-o",
      "-",
      "--font",
      join(dirARel, "InstrumentSans-Italic-Variable.ttf"),
      "--font",
      join(dirARel, "InstrumentSans-Variable.TTF"),
      "--font",
      join(dirBRel, "JetBrainsMono-Variable.ttf"),
    ]);
    expect(renderExplicit.exitCode, renderExplicit.stderr).toBe(0);
    expect(
      Buffer.from(renderDirs.stdoutBytes).equals(Buffer.from(renderExplicit.stdoutBytes)),
    ).toBe(true);

    // Interleaved --font <dir> and --font <file> works cleanly
    const interleaved = await captureCli([
      "check",
      noBundledRel,
      "--font",
      dirARel,
      "--font",
      join(dirBRel, "JetBrainsMono-Variable.ttf"),
    ]);
    expect(interleaved.exitCode, interleaved.stderr).toBe(0);

    // Additive composition: BuiltDocument.fonts (resolved from dirname(input)) + CLI --font (resolved from io.cwd)
    const additiveDir = mkdtempSync(join(fixtureDir, "additive-doc-"));
    const localFonts = join(additiveDir, "local-fonts");
    mkdirSync(localFonts, { recursive: true });
    copyFileSync(
      join(FONTS_DIR, "InstrumentSans-Variable.ttf"),
      join(localFonts, "InstrumentSans-Variable.ttf"),
    );
    copyFileSync(
      join(FONTS_DIR, "InstrumentSans-Italic-Variable.ttf"),
      join(localFonts, "InstrumentSans-Italic-Variable.ttf"),
    );
    const additiveDocPath = join(additiveDir, "doc.json");
    writeFileSync(
      additiveDocPath,
      JSON.stringify(
        builtDocument({
          spec: makeCleanSpec(),
          fonts: [fontDir("local-fonts")],
          bundledLatin: false,
        }),
      ),
      "utf8",
    );
    // Without CLI --font for JetBrainsMono, fails UNKNOWN_FONT_FAMILY (proves bundledLatin: false respected)
    const additiveMissingMono = await captureCli(["check", relative(fixtureDir, additiveDocPath)]);
    expect(additiveMissingMono.exitCode).toBe(2);
    expect(additiveMissingMono.stderr).toContain("error[UNKNOWN_FONT_FAMILY]");

    // Appending CLI --font <file> (from io.cwd) composes additively after BuiltDocument.fonts and succeeds!
    const additiveOk = await captureCli([
      "check",
      relative(fixtureDir, additiveDocPath),
      "--font",
      join(dirBRel, "JetBrainsMono-Variable.ttf"),
    ]);
    expect(additiveOk.exitCode, additiveOk.stderr).toBe(0);
    expect(additiveOk.stdout).toContain("Emit PDF: ok");

    // Help text documents unified --font <path> (file or directory) on check and render
    expect(formatHelp("check")).toContain("--font <path>");
    expect(formatHelp("render")).toContain("--font <path>");
  });

  it("rejects blank, missing, empty-dir, broken-symlink, non-regular (FIFO), and corrupt --font inputs with exit 2", async () => {
    const emptyDir = mkdtempSync(join(fixtureDir, "font-empty-"));
    writeFileSync(join(emptyDir, "README.txt"), "no fonts here\n", "utf8");
    mkdirSync(join(emptyDir, "sub"));
    copyFileSync(
      join(FONTS_DIR, "InstrumentSans-Variable.ttf"),
      join(emptyDir, "sub", "InstrumentSans-Variable.ttf"),
    );

    const brokenLinkDir = mkdtempSync(join(fixtureDir, "font-dir-broken-"));
    symlinkSync(join(brokenLinkDir, "missing.otf"), join(brokenLinkDir, "broken.otf"));

    const brokenFileLink = join(fixtureDir, "broken-font-link.ttf");
    symlinkSync(join(fixtureDir, "no-such-target.ttf"), brokenFileLink);

    const corruptDir = mkdtempSync(join(fixtureDir, "font-dir-corrupt-"));
    copyFileSync(
      join(FONTS_DIR, "InstrumentSans-Variable.ttf"),
      join(corruptDir, "InstrumentSans-Variable.ttf"),
    );
    writeFileSync(join(corruptDir, "bad.ttf"), "not-a-font", "utf8");

    const badFontArgs: string[] = [
      "",
      "   ",
      "no-such-font.ttf",
      "corrupt.ttf",
      relative(fixtureDir, brokenFileLink),
      relative(fixtureDir, emptyDir),
      relative(fixtureDir, brokenLinkDir),
      relative(fixtureDir, corruptDir),
    ];

    // Also test a real POSIX FIFO when mkfifo is available (verifies upfront statSync().isFile() never hangs)
    const fifoPath = join(fixtureDir, "not-a-regular-file.ttf");
    const mkfifoRes = spawnSync("mkfifo", [fifoPath], { encoding: "utf8" });
    if (mkfifoRes.status === 0) {
      badFontArgs.push(relative(fixtureDir, fifoPath));
    }

    for (const badFont of badFontArgs) {
      const res = await captureCli(["check", "clean.json", "--font", badFont]);
      expect(res.exitCode, `expected exit 2 for --font ${JSON.stringify(badFont)}`).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toContain("error[INVALID_FONT]:");
    }

    // Missing value / unsupported subcommand fail CLI arg parsing with exit 2.
    expect((await captureCli(["check", "clean.json", "--font"])).exitCode).toBe(2);
    expect((await captureCli(["guide", "--font", relative(fixtureDir, emptyDir)])).exitCode).toBe(
      2,
    );
  });
});

describe("Scenario 7: Strict render writes deterministic PDFs and refuses hard diagnostics without touching disk", () => {
  it("emits bit-for-bit identical %PDF-1.7 files and pure binary stdout on -o -", async () => {
    const out1 = join(fixtureDir, "strict-1.pdf");
    const out2 = join(fixtureDir, "strict-2.pdf");

    const run1 = await captureCli(["render", "clean.json", "-o", "strict-1.pdf"]);
    const run2 = await captureCli(["render", "clean.json", "-o", "strict-2.pdf"]);

    expect(run1.exitCode).toBe(0);
    expect(run2.exitCode).toBe(0);
    expect(run1.stderr).toBe("");
    expect(run2.stderr).toBe("");

    const bytes1 = readFileSync(out1);
    const bytes2 = readFileSync(out2);
    expect(pdfHeaderOf(bytes1)).toBe(PDF_HEADER);
    expect(Buffer.compare(bytes1, bytes2)).toBe(0);
    expect(run1.stdout).toBe(`Wrote strict-1.pdf (${bytes1.byteLength} bytes, 2 pages)\n`);

    // -o - emits strictly raw PDF bytes to stdout and status to stderr
    const stdoutRun = await captureCli(["render", "clean.json", "-o", "-"]);
    expect(stdoutRun.exitCode).toBe(0);
    expect(stdoutRun.stdout).toBe("");
    expect(pdfHeaderOf(stdoutRun.stdoutBytes)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(stdoutRun.stdoutBytes), bytes1)).toBe(0);
    expect(stdoutRun.stderr).toBe(`Wrote stdout (${bytes1.byteLength} bytes, 2 pages)\n`);
  });

  it("refuses overflowing documents with exit 1 and never creates or overwrites output files", async () => {
    const absentOut = join(fixtureDir, "should-not-exist.pdf");
    const absentRun = await captureCli(["render", "overflow.json", "-o", "should-not-exist.pdf"]);
    expect(absentRun.exitCode).toBe(1);
    expect(absentRun.stdout).toBe("");
    expect(absentRun.stdoutBytes.byteLength).toBe(0);
    expect(absentRun.stderr).toContain("error[EMIT_BLOCKED]:");
    expect(absentRun.stderr).toContain("`OVERFLOW`");
    expect(existsSync(absentOut)).toBe(false);

    const sentinelOut = join(fixtureDir, "sentinel.pdf");
    const sentinelContent = "SENTINEL-UNMODIFIED";
    writeFileSync(sentinelOut, sentinelContent, "utf8");

    const sentinelRun = await captureCli(["render", "overflow.json", "-o", "sentinel.pdf"]);
    expect(sentinelRun.exitCode).toBe(1);
    expect(sentinelRun.stdout).toBe("");
    expect(sentinelRun.stderr).toContain("error[EMIT_BLOCKED]:");
    expect(readFileSync(sentinelOut, "utf8")).toBe(sentinelContent);
  });
});

describe("Scenario 8: Permissive render --debug with --page", () => {
  it("writes a valid debug X-ray PDF matching compiled.emitDebugPdf() and exits 0 even with hard errors", async () => {
    using compiled = compile(makeOverflowMultiPageSpec());
    const expectedDebugBytes = compiled.emitDebugPdf({ pages: [1] });

    const outPath = join(fixtureDir, "debug-filtered.pdf");
    const res = await captureCli([
      "render",
      "overflow.json",
      "-o",
      "debug-filtered.pdf",
      "--debug",
      "-p",
      "1",
    ]);

    expect(res.exitCode).toBe(0);
    expect(res.stderr).toBe("");
    expect(res.stdout).toBe(
      `Wrote debug PDF debug-filtered.pdf (${expectedDebugBytes.byteLength} bytes, 1 error, 0 warnings)\n`,
    );

    const written = readFileSync(outPath);
    expect(pdfHeaderOf(written)).toBe(PDF_HEADER);
    expect(Buffer.compare(written, Buffer.from(expectedDebugBytes))).toBe(0);

    // -o - --debug writes raw debug PDF bytes to stdout and status to stderr
    const stdoutDebug = await captureCli([
      "render",
      "overflow.json",
      "-o",
      "-",
      "--debug",
      "-p",
      "1",
    ]);
    expect(stdoutDebug.exitCode).toBe(0);
    expect(stdoutDebug.stdout).toBe("");
    expect(
      Buffer.compare(Buffer.from(stdoutDebug.stdoutBytes), Buffer.from(expectedDebugBytes)),
    ).toBe(0);
    expect(stdoutDebug.stderr).toBe(
      `Wrote debug PDF stdout (${expectedDebugBytes.byteLength} bytes, 1 error, 0 warnings)\n`,
    );

    // Passing -p without --debug or any removed flag fails fast with exit 2 and does not touch disk
    const untouched = join(fixtureDir, "untouched-debug.pdf");
    for (const args of [
      ["render", "overflow.json", "-o", "untouched-debug.pdf", "-p", "1"],
      ["render", "overflow.json", "-o", "untouched-debug.pdf", "--wrappers", "expanded"],
      ["render", "overflow.json", "-o", "untouched-debug.pdf", "--font-dir", "fonts"],
      ["render", "overflow.json", "-o", "untouched-debug.pdf", "--no-bundled-fonts"],
      ["render", "overflow.json", "-o", "untouched-debug.pdf", "--base-dir", "."],
    ]) {
      const bad = await captureCli(args);
      expect(bad.exitCode).toBe(2);
      expect(bad.stdout).toBe("");
      expect(bad.stderr).toMatch(/^error: /);
      expect(existsSync(untouched)).toBe(false);
    }

    // Invalid selector in --debug fails with INVALID_PAGE_SELECTOR, exit 2, without touching disk
    const badSel = await captureCli([
      "render",
      "overflow.json",
      "-o",
      "untouched-debug.pdf",
      "--debug",
      "-p",
      "nonexistent",
    ]);
    expect(badSel.exitCode).toBe(2);
    expect(badSel.stdout).toBe("");
    expect(badSel.stderr).toContain("error[INVALID_PAGE_SELECTOR]:");
    expect(existsSync(untouched)).toBe(false);
  });
});

describe("Scenario 9: Fail-fast exit 2 on malformed inputs, bad exports, Pass 1–2 errors, I/O failures, and handle disposal", () => {
  it("reports structured F10Error or CLI/I/O errors on stderr with empty stdout and exit 2", async () => {
    const f10Cases: readonly {
      readonly args: readonly string[];
      readonly code: string;
      readonly stdin?: string;
    }[] = [
      { args: ["check", "malformed.json"], code: "INVALID_JSON" },
      { args: ["check", "-"], stdin: "{ broken", code: "INVALID_JSON" },
      { args: ["check", "f10-throwing-factory.mjs"], code: "INVALID_VALUE" },
      { args: ["check", "vm-f10-throwing-factory.mjs"], code: "INVALID_VALUE" },
      { args: ["check", "invalid-pass1.json"], code: "EMPTY_DOCUMENT" },
      { args: ["check", "missing-image.json"], code: "UNKNOWN_IMAGE_ASSET" },
    ];

    for (const testCase of f10Cases) {
      const res = await captureCli(testCase.args, { stdin: testCase.stdin });
      expect(res.exitCode, `expected exit 2 for ${testCase.args.join(" ")}`).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toContain(`error[${testCase.code}]`);
    }

    const cliErrorCases: readonly (readonly string[])[] = [
      ["check", "array.json"],
      ["check", "unsupported.txt"],
      ["check", "no-extension-file"],
      ["check", "does-not-exist.json"],
      ["check", "does-not-exist.ts"],
      ["check", "bad-export-number.mjs"],
      ["check", "bad-export-null.mjs"],
      ["check", "no-default.mjs"],
      ["check", "throwing-factory.mjs"],
      ["check", "bad-factory-return.mjs"],
      ["render", "clean.json", "-o", "clean.json/out.pdf"],
      ["render", "clean.json", "-o", "."],
    ];

    for (const args of cliErrorCases) {
      const res = await captureCli(args);
      expect(res.exitCode, `expected exit 2 for ${args.join(" ")}`).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toMatch(/^error: /);
    }

    // Uppercase .JSON succeeds, while uppercase module extensions (.TS, .MJS) fail consistently at extension check
    const upperJson = await captureCli(["check", "UPPER.JSON", "--format", "json"]);
    expect(upperJson.exitCode).toBe(0);
    expect(upperJson.stderr).toBe("");

    for (const upperMod of ["UPPER.TS", "UPPER.MJS"]) {
      const res = await captureCli(["check", upperMod]);
      expect(res.exitCode).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toContain("unsupported input file extension");
    }

    // Null-prototype and throwing-getter factory errors preserve context and never escape runCli
    for (const hostileMod of ["throw-null-proto.mjs", "throw-getter.mjs"]) {
      const res = await captureCli(["check", hostileMod]);
      expect(res.exitCode).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toContain(`input module "${hostileMod}" default factory failed:`);
    }

    const stderrChunks: string[] = [];
    const hostileWriteCode = await runCli(["--version"], {
      cwd: fixtureDir,
      readStdin: () => Promise.resolve(""),
      writeStdout: () => Promise.reject(Object.create(null)),
      writeStdoutBytes: () => {},
      writeStderr: (chunk: string) => {
        stderrChunks.push(chunk);
      },
    });
    expect(hostileWriteCode).toBe(2);
    expect(stderrChunks.join("")).toMatch(/^error: .+\n$/);
  });

  it("disposes FontSet and CompiledDocument WASM handles deterministically across success and error paths", async () => {
    const fontDisposeSpy = vi.spyOn(FontSet.prototype, "dispose");
    const docDisposeSpy = vi.spyOn(CompiledDocument.prototype, "dispose");

    try {
      // Clean check -> disposes both
      fontDisposeSpy.mockClear();
      docDisposeSpy.mockClear();
      expect((await captureCli(["check", "clean.json"])).exitCode).toBe(0);
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);
      expect(docDisposeSpy).toHaveBeenCalledTimes(1);

      // Invalid page selector (Pass 4 error) -> disposes both
      fontDisposeSpy.mockClear();
      docDisposeSpy.mockClear();
      expect((await captureCli(["check", "clean.json", "-p", "nope"])).exitCode).toBe(2);
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);
      expect(docDisposeSpy).toHaveBeenCalledTimes(1);

      // Pass 2 error -> FontSet still disposed
      fontDisposeSpy.mockClear();
      docDisposeSpy.mockClear();
      expect((await captureCli(["check", "missing-image.json"])).exitCode).toBe(2);
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);
      expect(docDisposeSpy).toHaveBeenCalledTimes(0);

      // Strict render EMIT_BLOCKED -> disposes both
      fontDisposeSpy.mockClear();
      docDisposeSpy.mockClear();
      expect((await captureCli(["render", "overflow.json", "-o", "blocked.pdf"])).exitCode).toBe(1);
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);
      expect(docDisposeSpy).toHaveBeenCalledTimes(1);

      // Debug render -> disposes both
      fontDisposeSpy.mockClear();
      docDisposeSpy.mockClear();
      expect(
        (await captureCli(["render", "overflow.json", "-o", "dbg-dispose.pdf", "--debug"]))
          .exitCode,
      ).toBe(0);
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);
      expect(docDisposeSpy).toHaveBeenCalledTimes(1);
    } finally {
      fontDisposeSpy.mockRestore();
      docDisposeSpy.mockRestore();
    }
  });
});

describe("Scenario 10: End-to-end Node subprocess verification of compiled dist/node/bin.js", () => {
  it("verifies package bin metadata, shebang, library barrel isolation, and browser-safe zero node:* isolation", () => {
    expect(PACKAGE_JSON.binF10).toBe("./dist/node/bin.js");
    const binSource = readFileSync(DIST_BIN_PATH, "utf8");
    expect(binSource.startsWith("#!/usr/bin/env node\n")).toBe(true);
    expect(statSync(DIST_BIN_PATH).mode & 0o111).not.toBe(0);

    // Direct shebang execution without explicit `node` prefix
    const directExec = spawnSync(DIST_BIN_PATH, ["--version"], { encoding: "utf8" });
    expect(directExec.status).toBe(0);
    expect(directExec.stdout).toBe(`f10 ${PACKAGE_JSON.version}\n`);
    expect(directExec.stderr).toBe("");

    // Out-of-scope / internal-helper guarantees: CLI and internal helpers are not in public barrels
    expect("runCli" in browserBarrel).toBe(false);
    expect("createDefaultCliIo" in browserBarrel).toBe(false);
    expect("rehydrateF10Error" in browserBarrel).toBe(false);
    expect("runCli" in nodeBarrel).toBe(false);
    expect("createDefaultCliIo" in nodeBarrel).toBe(false);

    // Browser-safe dist/index.js dependency graph has zero node:* imports
    const visited = new Set<string>();
    const queue = [resolve(REPO_ROOT, "dist/index.js")];
    const importRe = /(?:import|export)\s+(?:[^"']*?\s+from\s+)?["']([^"']+)["']/g;
    while (queue.length > 0) {
      const current = queue.pop();
      if (current === undefined || visited.has(current)) continue;
      visited.add(current);
      const source = readFileSync(current, "utf8");
      for (const match of source.matchAll(importRe)) {
        const spec = match[1];
        if (spec === undefined) continue;
        expect(spec.startsWith("node:"), `unexpected node import ${spec} in ${current}`).toBe(
          false,
        );
        if (spec.startsWith(".")) {
          queue.push(resolve(dirname(current), spec));
        }
      }
    }
  });

  it("executes check and render subcommands end-to-end via node dist/node/bin.js", () => {
    // Version & bare help
    const versionProc = spawnBin(["--version"]);
    expect(versionProc.status).toBe(0);
    expect(versionProc.stdout.toString("utf8")).toBe(`f10 ${PACKAGE_JSON.version}\n`);
    expect(versionProc.stderr).toBe("");

    const bareProc = spawnBin([]);
    expect(bareProc.status).toBe(0);
    expect(bareProc.stdout.toString("utf8")).toContain("Usage:");

    // check on JSON
    const checkJsonProc = spawnBin(["check", "clean.json", "--format", "json"]);
    expect(checkJsonProc.status).toBe(0);
    expect(checkJsonProc.stderr).toBe("");
    const parsedCheck = parseCheckJsonOutput(checkJsonProc.stdout.toString("utf8"));
    expect(parsedCheck.summary.canEmitPdf).toBe(true);
    expect(parsedCheck.summary.pageCount).toBe(2);

    // check on .ts module with BuiltDocument assetBytes + assetFile
    const nestedRel = relative(fixtureDir, nestedDir);
    const checkTsProc = spawnBin(["check", join(nestedRel, "async-ts.ts")]);
    expect(checkTsProc.status).toBe(0);
    expect(checkTsProc.stderr).toBe("");
    expect(checkTsProc.stdout.toString("utf8")).toContain("Emit PDF: ok");
    expect(checkTsProc.stdout.toString("utf8")).toContain('key="photo"');
    expect(checkTsProc.stdout.toString("utf8")).toContain('key="mark"');

    // check on stdin (-)
    const checkStdinProc = spawnBin(["check", "-", "--format", "summary"], {
      stdin: JSON.stringify(makeCleanSpec()),
    });
    expect(checkStdinProc.status).toBe(0);
    expect(checkStdinProc.stderr).toBe("");
    expect(checkStdinProc.stdout.toString("utf8")).toContain("# Quarterly Brief\n");

    // check on overflowing doc -> exit 1
    const checkOverflowProc = spawnBin(["check", "overflow.json"]);
    expect(checkOverflowProc.status).toBe(1);
    expect(checkOverflowProc.stdout.toString("utf8")).toContain("`OVERFLOW`");

    // check on invalid doc -> exit 2
    const checkInvalidProc = spawnBin(["check", "invalid-pass1.json"]);
    expect(checkInvalidProc.status).toBe(2);
    expect(checkInvalidProc.stdout.byteLength).toBe(0);
    expect(checkInvalidProc.stderr).toContain("error[EMPTY_DOCUMENT]");

    // render strict to file -> exit 0
    const strictPdfPath = join(fixtureDir, "subproc-strict.pdf");
    const renderFileProc = spawnBin(["render", "clean.json", "-o", "subproc-strict.pdf"]);
    expect(renderFileProc.status).toBe(0);
    expect(renderFileProc.stderr).toBe("");
    const strictFileBytes = readFileSync(strictPdfPath);
    expect(pdfHeaderOf(strictFileBytes)).toBe(PDF_HEADER);
    expect(renderFileProc.stdout.toString("utf8")).toBe(
      `Wrote subproc-strict.pdf (${strictFileBytes.byteLength} bytes, 2 pages)\n`,
    );

    // render strict to stdout (-o -) -> exact binary bytes on stdout, status on stderr
    const renderStdoutProc = spawnBin(["render", "clean.json", "-o", "-"]);
    expect(renderStdoutProc.status).toBe(0);
    expect(pdfHeaderOf(renderStdoutProc.stdout)).toBe(PDF_HEADER);
    expect(Buffer.compare(renderStdoutProc.stdout, strictFileBytes)).toBe(0);
    expect(renderStdoutProc.stderr).toBe(
      `Wrote stdout (${strictFileBytes.byteLength} bytes, 2 pages)\n`,
    );

    // render --debug on overflowing doc -> exit 0, valid PDF
    const debugPdfPath = join(fixtureDir, "subproc-debug.pdf");
    const renderDebugProc = spawnBin([
      "render",
      "overflow.json",
      "-o",
      "subproc-debug.pdf",
      "--debug",
    ]);
    expect(renderDebugProc.status).toBe(0);
    expect(renderDebugProc.stderr).toBe("");
    const debugFileBytes = readFileSync(debugPdfPath);
    expect(pdfHeaderOf(debugFileBytes)).toBe(PDF_HEADER);
    expect(renderDebugProc.stdout.toString("utf8")).toContain("Wrote debug PDF subproc-debug.pdf");
    expect(renderDebugProc.stdout.toString("utf8")).toContain("1 error");

    // render strict on overflowing doc -> exit 1, file untouched
    const refusedPdfPath = join(fixtureDir, "subproc-refused.pdf");
    const renderRefusedProc = spawnBin(["render", "overflow.json", "-o", "subproc-refused.pdf"]);
    expect(renderRefusedProc.status).toBe(1);
    expect(renderRefusedProc.stdout.byteLength).toBe(0);
    expect(renderRefusedProc.stderr).toContain("error[EMIT_BLOCKED]:");
    expect(renderRefusedProc.stderr).toContain("`OVERFLOW`");
    expect(existsSync(refusedPdfPath)).toBe(false);
  }, 20_000);

  it("compiles a document via external --font with BuiltDocument.bundledLatin: false in a subprocess", () => {
    const relSans = relative(fixtureDir, join(FONTS_DIR, "InstrumentSans-Variable.ttf"));
    const relSansItalic = relative(
      fixtureDir,
      join(FONTS_DIR, "InstrumentSans-Italic-Variable.ttf"),
    );
    const relMono = relative(fixtureDir, join(FONTS_DIR, "JetBrainsMono-Variable.ttf"));

    // Verify helper matches direct compile() using loadFonts()
    using customFonts = loadFonts([relSans, relSansItalic, relMono], {
      bundledLatin: false,
      baseDir: fixtureDir,
    });
    const cleanInput: DocumentInput = makeCleanSpec();
    using direct = compile(cleanInput, { fonts: customFonts });
    const expectedPdf = direct.emitPdf();

    const noBundledPath = join(fixtureDir, "clean-no-bundled.json");
    writeFileSync(
      noBundledPath,
      JSON.stringify(builtDocument({ spec: makeCleanSpec(), bundledLatin: false })),
      "utf8",
    );

    const proc = spawnBin([
      "render",
      "clean-no-bundled.json",
      "-o",
      "-",
      "--font",
      relSans,
      "--font",
      relSansItalic,
      "--font",
      relMono,
    ]);
    expect(proc.status).toBe(0);
    expect(Buffer.compare(proc.stdout, Buffer.from(expectedPdf))).toBe(0);
    expect(proc.stderr).toContain("Wrote stdout");
  });

  it("handles broken stdout and stderr pipes (EPIPE) cleanly with exit 2 and zero unhandled error crash", async () => {
    // Build a large document whose layout and PDF outputs exceed OS pipe buffers (>128 KiB) so
    // closing the reader triggers a real async EPIPE on stdout.
    const bigPages = Array.from({ length: 120 }, (_pageSlot, p) =>
      page(
        { id: `p-${p + 1}`, fill: "canvas" },
        box(
          { padding: 12 },
          stack(
            { gap: 2 },
            Array.from({ length: 24 }, (_lineSlot, i) =>
              text("body", `Page ${p + 1} item ${i + 1}: deterministic pipe stress line`),
            ),
          ),
        ),
      ),
    );
    const bigSpec = document({
      metadata: { title: "Big Pipe Document" },
      defaultPageSize: { width: 612, height: 792 },
      themes: { light: makeTestTheme() },
      defaultTheme: "light",
      pages: bigPages,
    });
    const bigPath = join(fixtureDir, "big-pipe.json");
    writeFileSync(bigPath, JSON.stringify(bigSpec), "utf8");

    const runBrokenStdoutMidStream = (
      argv: readonly string[],
    ): Promise<{ readonly code: number | null; readonly stderr: string }> =>
      new Promise((resolveProc, rejectProc) => {
        const child = spawn(process.execPath, [DIST_BIN_PATH, ...argv], {
          cwd: fixtureDir,
          stdio: ["ignore", "pipe", "pipe"],
        });
        const stderrChunks: Buffer[] = [];
        let closedStdout = false;

        child.stdout.on("data", () => {
          if (!closedStdout) {
            closedStdout = true;
            child.stdout.destroy();
          }
        });
        child.stderr.on("data", (chunk: Buffer) => {
          stderrChunks.push(chunk);
        });
        child.once("error", rejectProc);
        child.once("close", (code) => {
          resolveProc({ code, stderr: Buffer.concat(stderrChunks).toString("utf8") });
        });
      });

    // Mid-stream EPIPE while streaming >256 KiB check output
    const checkBroken = await runBrokenStdoutMidStream(["check", "big-pipe.json"]);
    expect(checkBroken.code).toBe(2);
    expect(checkBroken.stderr).toMatch(/^error: /);
    expect(checkBroken.stderr).not.toContain("Unhandled 'error' event");
    expect(checkBroken.stderr).not.toContain("UnhandledPromiseRejection");

    // Broken stdout pipe when emitting binary PDF bytes (`render -o -`)
    const renderBroken = await new Promise<{
      readonly code: number | null;
      readonly stderr: string;
    }>((resolveProc, rejectProc) => {
      const child = spawn(process.execPath, [DIST_BIN_PATH, "render", "clean.json", "-o", "-"], {
        cwd: fixtureDir,
        stdio: ["ignore", "pipe", "pipe"],
      });
      const stderrChunks: Buffer[] = [];
      child.stdout.destroy();
      child.stderr.on("data", (chunk: Buffer) => {
        stderrChunks.push(chunk);
      });
      child.once("error", rejectProc);
      child.once("close", (code) => {
        resolveProc({ code, stderr: Buffer.concat(stderrChunks).toString("utf8") });
      });
    });
    expect(renderBroken.code).toBe(2);
    expect(renderBroken.stderr).toMatch(/^error: /);
    expect(renderBroken.stderr).not.toContain("Unhandled 'error' event");
    expect(renderBroken.stderr).not.toContain("UnhandledPromiseRejection");

    // Simultaneously broken stdout + stderr (simulating `2>&1 | head -c 8`):
    // stderr breaking during error reporting must still exit cleanly with code 2 and no crash.
    const bothBrokenCode = await new Promise<number | null>((resolveProc, rejectProc) => {
      const child = spawn(process.execPath, [DIST_BIN_PATH, "check", "big-pipe.json"], {
        cwd: fixtureDir,
        stdio: ["ignore", "pipe", "pipe"],
      });
      let closed = false;
      child.stdout.on("data", () => {
        if (!closed) {
          closed = true;
          child.stderr.destroy();
          child.stdout.destroy();
        }
      });
      child.once("error", rejectProc);
      child.once("close", (code) => {
        resolveProc(code);
      });
    });
    expect(bothBrokenCode).toBe(2);
  });
});

describe("S22 Scenario 8: CLI end-to-end chart verification (f10 check, f10 render)", () => {
  let chartFixtureDir = "";

  beforeAll(() => {
    chartFixtureDir = mkdtempSync(join(tmpdir(), "f10-s22-cli-charts-"));
    writeFileSync(join(chartFixtureDir, "test-cjk.ttf"), buildSyntheticCjkFont());

    const sharedChartThemeSnippet = `
const light = theme({
  colors: {
    canvas: "#FFFFFF",
    surface: "#F8FAFC",
    ink: "#0F172A",
    muted: "#475569",
    accent: "#1D4ED8",
    border: "#CBD5E1",
  },
  fonts: {
    sans: ["Instrument Sans"],
    mono: ["JetBrains Mono"],
  },
  textStyles: {
    title: { fontRole: "sans", size: 13, weight: 600, leading: 17, color: "ink" },
    subtitle: { fontRole: "sans", size: 9, weight: 400, leading: 12, color: "muted" },
    source: { fontRole: "sans", size: 8, weight: 400, leading: 11, color: "muted" },
  },
  chart: {
    fontRole: "sans",
    series: ["accent", "#0F766E", "#D97706"],
    actualColor: "accent",
    forecastColor: "#93C5FD",
    positiveColor: "#166534",
    negativeColor: "#991B1B",
    mutedBarColor: "#A1A1A1",
    axisColor: "ink",
    gridColor: "border",
    labelColor: "ink",
    mutedLabelColor: "muted",
    forecastZoneFill: "surface",
    legendCardFill: "canvas",
    legendCardBorder: "border",
    calloutFill: "canvas",
    referenceLineColor: "#DC2626",
    markerHaloColor: "canvas",
    compactThresholds: { narrowWidth: 260, shortHeight: 150 },
    minPlotSize: { width: 80, height: 50 },
    typography: {
      regular: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
      compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
    },
  },
});
`;

    writeFileSync(
      join(chartFixtureDir, "charts-clean.ts"),
      `import {
  box,
  callout,
  chart,
  document,
  exhibit,
  extendTheme,
  lineSeries,
  multiScenarioLines,
  page,
  pageSize,
  referenceLine,
  text,
  theme,
  timelineBars,
} from ${JSON.stringify(DIST_INDEX_URL)};
import type { DocumentSpec } from ${JSON.stringify(DIST_INDEX_URL)};

${sharedChartThemeSnippet}

const dark = extendTheme(light, {
  colors: {
    canvas: "#0F172A",
    surface: "#1E293B",
    ink: "#F8FAFC",
    muted: "#94A3B8",
    accent: "#38BDF8",
    border: "#334155",
  },
  chart: {
    series: ["accent", "#34D399", "#FBBF24"],
    actualColor: "accent",
    forecastColor: "#0284C7",
    forecastZoneFill: "#1E293B",
    legendCardFill: "#0F172A",
    calloutFill: "#1E293B",
    markerHaloColor: "canvas",
  },
});

export default function buildCleanChartDeck(): DocumentSpec {
  return document({
    metadata: { title: "S22 CLI Charts" },
    defaultPageSize: pageSize("16:9", "landscape"),
    themes: { light, dark },
    defaultTheme: "light",
    pages: [
      page(
        { id: "bars", fill: "canvas" },
        box(
          { padding: 28 },
          exhibit({
            title: text("title", "Revenue Trajectory"),
            subtitle: text("subtitle", "USD millions"),
            body: chart(
              timelineBars({
                categories: ["FY22", "FY23", "FY24E", "FY25E"],
                values: [320, 410, 505, 610],
                forecastStart: 2,
                valueFmt: "\${:,.0f}M",
                marks: [
                  referenceLine(450, { label: "Plan" }),
                  callout({ categoryIndex: 3, value: 610, text: "Peak" }),
                ],
              }),
              { label: "cli-bars" },
            ),
            source: text("source", "Source: Internal model."),
            gap: 8,
            headerGap: 2,
          }),
        ),
      ),
      page(
        { id: "lines", theme: "dark", fill: "canvas" },
        box(
          { padding: 28 },
          exhibit({
            title: text("title", "Margin Scenarios"),
            body: chart(
              multiScenarioLines({
                categories: ["FY22", "FY23", "FY24E", "FY25E"],
                series: [
                  lineSeries("Bull", [18, 21, 24, 27]),
                  lineSeries("Base", [18, 20, 22, 24]),
                  lineSeries("Bear", [null, 17, 16, 15], { lineStyle: "dashed" }),
                ],
                forecastStart: 2,
                valueFmt: "{:.0f}%",
              }),
              { label: "cli-lines" },
            ),
            gap: 8,
          }),
        ),
      ),
    ],
  });
}
`,
      "utf8",
    );

    writeFileSync(
      join(chartFixtureDir, "charts-cjk.mjs"),
      `import {
  appendFallbackFonts,
  box,
  callout,
  chart,
  document,
  page,
  referenceLine,
  theme,
  timelineBars,
} from ${JSON.stringify(DIST_INDEX_URL)};

${sharedChartThemeSnippet}

const cjkTheme = appendFallbackFonts(light, {
  sans: [${JSON.stringify(DEFAULT_SYNTHETIC_CJK_FAMILY)}],
});

export default document({
  metadata: { title: "S22 CLI CJK Chart" },
  defaultPageSize: { width: 560, height: 320 },
  themes: { light: cjkTheme },
  defaultTheme: "light",
  pages: [
    page(
      { id: "cjk", fill: "canvas" },
      box(
        { padding: 20 },
        chart(
          timelineBars({
            categories: ["年度1", "年度2", "年度3"],
            values: [120, 180, 240],
            axisLabel: "收入亿元",
            marks: [
              referenceLine(160, { label: "目标" }),
              callout({ categoryIndex: 2, value: 240, text: "峰值" }),
            ],
          }),
          { label: "cli-cjk-bars" },
        ),
      ),
    ),
  ],
});
`,
      "utf8",
    );

    writeFileSync(
      join(chartFixtureDir, "charts-too-small.ts"),
      `import { box, chart, document, page, theme, timelineBars } from ${JSON.stringify(DIST_INDEX_URL)};

${sharedChartThemeSnippet}

export default document({
  metadata: { title: "Undersized Chart Deck" },
  defaultPageSize: { width: 320, height: 200 },
  themes: { light },
  defaultTheme: "light",
  pages: [
    page(
      { id: "small", fill: "canvas" },
      box(
        { padding: 12 },
        chart(
          timelineBars({
            categories: ["A", "B", "C"],
            values: [10, 20, 30],
            axisLabel: "USD",
          }),
          { width: 90, height: 55, label: "too-small-bars" },
        ),
      ),
    ),
  ],
});
`,
      "utf8",
    );

    writeFileSync(
      join(chartFixtureDir, "charts-invalid-pass1.ts"),
      `import { chart, document, page, theme, timelineBars } from ${JSON.stringify(DIST_INDEX_URL)};

${sharedChartThemeSnippet}

export default document({
  defaultPageSize: { width: 480, height: 280 },
  themes: { light },
  defaultTheme: "light",
  pages: [
    page(
      { id: "bad" },
      chart(timelineBars({ categories: ["A", "B"], values: [10] })),
    ),
  ],
});
`,
      "utf8",
    );

    writeFileSync(
      join(chartFixtureDir, "charts-missing-theme.ts"),
      `import { chart, document, extendTheme, page, theme, timelineBars } from ${JSON.stringify(DIST_INDEX_URL)};

${sharedChartThemeSnippet}

const bare = extendTheme(light, { chart: null });

export default document({
  defaultPageSize: { width: 480, height: 280 },
  themes: { bare },
  defaultTheme: "bare",
  pages: [
    page(
      { id: "missing-theme" },
      chart(timelineBars({ categories: ["A"], values: [10] })),
    ),
  ],
});
`,
      "utf8",
    );
  });

  afterAll(() => {
    if (chartFixtureDir.length > 0) {
      rmSync(chartFixtureDir, { recursive: true, force: true });
    }
  });

  it("checks and renders clean multi-chart TS modules with plotBox Markdown and deterministic PDF bytes", () => {
    const checkLayout = spawnBin(["check", "charts-clean.ts"], { cwd: chartFixtureDir });
    expect(checkLayout.status).toBe(0);
    expect(checkLayout.stderr).toBe("");
    const layoutText = checkLayout.stdout.toString("utf8");
    expect(layoutText).toContain("Emit PDF: ok");
    expect(layoutText).toContain("| timelineBars | plotBox:");
    expect(layoutText).toContain("| multiScenarioLines | plotBox:");

    const checkSummary = spawnBin(["check", "charts-clean.ts", "--format", "summary"], {
      cwd: chartFixtureDir,
    });
    expect(checkSummary.status).toBe(0);
    expect(checkSummary.stderr).toBe("");
    expect(checkSummary.stdout.toString("utf8")).toContain("# S22 CLI Charts");
    expect(checkSummary.stdout.toString("utf8")).toContain("Emit PDF: ok");

    const checkJson = spawnBin(["check", "charts-clean.ts", "--format", "json"], {
      cwd: chartFixtureDir,
    });
    expect(checkJson.status).toBe(0);
    expect(checkJson.stderr).toBe("");
    const parsedJson = parseCheckJsonOutput(checkJson.stdout.toString("utf8"));
    expect(parsedJson.summary.canEmitPdf).toBe(true);
    expect(parsedJson.summary.pageCount).toBe(2);
    expect(parsedJson.diagnostics).toEqual([]);

    const renderFile = spawnBin(["render", "charts-clean.ts", "-o", "charts-clean.pdf"], {
      cwd: chartFixtureDir,
    });
    expect(renderFile.status).toBe(0);
    expect(renderFile.stderr).toBe("");
    const fileBytes = readFileSync(join(chartFixtureDir, "charts-clean.pdf"));
    expect(pdfHeaderOf(fileBytes)).toBe(PDF_HEADER);

    const renderStdout = spawnBin(["render", "charts-clean.ts", "-o", "-"], {
      cwd: chartFixtureDir,
    });
    expect(renderStdout.status).toBe(0);
    expect(Buffer.compare(renderStdout.stdout, fileBytes)).toBe(0);
  }, 20_000);

  it("loads a hermetic synthetic CJK font via --font for CLI chart checking and rendering", () => {
    // Missing --font fails Pass 2 UNKNOWN_FONT_FAMILY with exit 2.
    const missingFont = spawnBin(["check", "charts-cjk.mjs"], { cwd: chartFixtureDir });
    expect(missingFont.status).toBe(2);
    expect(missingFont.stderr).toContain("error[UNKNOWN_FONT_FAMILY]");

    // Passing --font test-cjk.ttf compiles cleanly with exit 0 and deterministic PDF.
    const checkCjk = spawnBin(["check", "charts-cjk.mjs", "--font", "test-cjk.ttf"], {
      cwd: chartFixtureDir,
    });
    expect(checkCjk.status).toBe(0);
    expect(checkCjk.stderr).toBe("");
    expect(checkCjk.stdout.toString("utf8")).toContain("| timelineBars | plotBox:");

    const renderCjk1 = spawnBin(
      ["render", "charts-cjk.mjs", "--font", "test-cjk.ttf", "-o", "charts-cjk.pdf"],
      { cwd: chartFixtureDir },
    );
    expect(renderCjk1.status).toBe(0);
    const cjkPdfBytes = readFileSync(join(chartFixtureDir, "charts-cjk.pdf"));
    expect(pdfHeaderOf(cjkPdfBytes)).toBe(PDF_HEADER);

    const renderCjk2 = spawnBin(["render", "charts-cjk.mjs", "--font", "test-cjk.ttf", "-o", "-"], {
      cwd: chartFixtureDir,
    });
    expect(renderCjk2.status).toBe(0);
    expect(Buffer.compare(renderCjk2.stdout, cjkPdfBytes)).toBe(0);
  }, 20_000);

  it("enforces exit codes for CHART_TOO_SMALL (exit 1 check/strict render, exit 0 debug render) and Pass 1 chart errors (exit 2)", () => {
    // CHART_TOO_SMALL check -> exit 1
    const checkSmall = spawnBin(["check", "charts-too-small.ts"], { cwd: chartFixtureDir });
    expect(checkSmall.status).toBe(1);
    expect(checkSmall.stdout.toString("utf8")).toContain("`CHART_TOO_SMALL`");

    const checkSmallJson = spawnBin(["check", "charts-too-small.ts", "--format", "json"], {
      cwd: chartFixtureDir,
    });
    expect(checkSmallJson.status).toBe(1);
    const parsedSmall = parseCheckJsonOutput(checkSmallJson.stdout.toString("utf8"));
    expect(parsedSmall.summary.canEmitPdf).toBe(false);
    expect(parsedSmall.diagnostics.some((d) => d.code === "CHART_TOO_SMALL")).toBe(true);

    // Strict render refused -> exit 1, file untouched
    const refusedPath = join(chartFixtureDir, "charts-refused.pdf");
    const renderRefused = spawnBin(["render", "charts-too-small.ts", "-o", "charts-refused.pdf"], {
      cwd: chartFixtureDir,
    });
    expect(renderRefused.status).toBe(1);
    expect(renderRefused.stdout.byteLength).toBe(0);
    expect(renderRefused.stderr).toContain("error[EMIT_BLOCKED]:");
    expect(renderRefused.stderr).toContain("`CHART_TOO_SMALL`");
    expect(existsSync(refusedPath)).toBe(false);

    // Debug render -> exit 0, valid deterministic PDF
    const debugPath = join(chartFixtureDir, "charts-debug.pdf");
    const renderDebug1 = spawnBin(
      ["render", "charts-too-small.ts", "-o", "charts-debug.pdf", "--debug"],
      { cwd: chartFixtureDir },
    );
    expect(renderDebug1.status).toBe(0);
    expect(renderDebug1.stderr).toBe("");
    const debugBytes = readFileSync(debugPath);
    expect(pdfHeaderOf(debugBytes)).toBe(PDF_HEADER);

    const renderDebug2 = spawnBin(["render", "charts-too-small.ts", "-o", "-", "--debug"], {
      cwd: chartFixtureDir,
    });
    expect(renderDebug2.status).toBe(0);
    expect(Buffer.compare(renderDebug2.stdout, debugBytes)).toBe(0);

    // Pass 1 chart errors -> exit 2
    const invalidChart = spawnBin(["check", "charts-invalid-pass1.ts"], { cwd: chartFixtureDir });
    expect(invalidChart.status).toBe(2);
    expect(invalidChart.stdout.byteLength).toBe(0);
    expect(invalidChart.stderr).toContain("error[INVALID_CHART]");
    expect(invalidChart.stderr).toContain("pages[0].root.spec.values");

    const missingTheme = spawnBin(["check", "charts-missing-theme.ts"], { cwd: chartFixtureDir });
    expect(missingTheme.status).toBe(2);
    expect(missingTheme.stdout.byteLength).toBe(0);
    expect(missingTheme.stderr).toContain("error[MISSING_CHART_THEME]");

    const invalidRenderPath = join(chartFixtureDir, "never.pdf");
    const invalidRender = spawnBin(["render", "charts-invalid-pass1.ts", "-o", "never.pdf"], {
      cwd: chartFixtureDir,
    });
    expect(invalidRender.status).toBe(2);
    expect(existsSync(invalidRenderPath)).toBe(false);
  }, 20_000);

  it("formats ancestorLabel identically across formatDiagnosticLine, check formats, and strict render stderr", () => {
    expect(
      formatDiagnosticLine({
        code: "OVERFLOW",
        severity: "error",
        page: 1,
        pageId: "risks",
        astPath: "pages[0].root.child.child",
        ancestorLabel: "exec-risks-mod",
        message: "vertical overflow by +12pt",
      }),
    ).toBe(
      "- [error] Page 1 (`risks`) `OVERFLOW` `pages[0].root.child.child` (in `exec-risks-mod`): vertical overflow by +12pt",
    );

    // Explicit precedence: label wins over ancestorLabel when both are present.
    expect(
      formatDiagnosticLine({
        code: "OVERFLOW",
        severity: "error",
        page: 1,
        pageId: "risks",
        astPath: "pages[0].root",
        label: "self",
        ancestorLabel: "parent",
        message: "both present",
      }),
    ).toBe("- [error] Page 1 (`risks`) `OVERFLOW` `pages[0].root` (`self`): both present");

    // Inline whitespace normalization on ancestorLabel.
    expect(
      formatDiagnosticLine({
        code: "OVERFLOW",
        severity: "warning",
        ancestorLabel: "anc\nwith\ttab",
        message: "normalized",
      }),
    ).toBe("- [warning] `OVERFLOW` (in `anc with tab`): normalized");

    const dir = mkdtempSync(join(tmpdir(), "f10-cli-ancestor-"));
    try {
      const engineUrl = pathToFileURL(resolve(REPO_ROOT, "dist/index.js")).href;
      const lines = Array.from({ length: 40 }, (_, i) => `Risk line ${i + 1}`).join("\\n");
      const fixtureSource = [
        `import { box, document, page, row, text, theme } from ${JSON.stringify(engineUrl)};`,
        `const t = theme({`,
        `  colors: { canvas: "#FFFFFF", dark: "#171717", ink: "#171717", lightInk: "#FAFAFA" },`,
        `  fonts: { sans: ["Instrument Sans"] },`,
        `  textStyles: {`,
        `    body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },`,
        `    darkBody: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "lightInk" },`,
        `  },`,
        `});`,
        `export default document({`,
        `  metadata: { title: "Ancestor CLI Parity" },`,
        `  defaultPageSize: { width: 960, height: 540 },`,
        `  themes: { light: t },`,
        `  defaultTheme: "light",`,
        `  pages: [`,
        `    page(`,
        `      { id: "risks", fill: "canvas" },`,
        `      box(`,
        `        { padding: 24, align: "stretch", valign: "stretch" },`,
        `        row({ gap: 16, valign: "stretch" }, [`,
        `          box(`,
        `            { width: 420, height: 180, fill: "dark", padding: 12, label: "exec-risks-mod" },`,
        `            text("darkBody", "${lines}"),`,
        `          ),`,
        `          box({ width: 420, height: 180, padding: 12, label: "neighbor-mod" }, text("body", "OK")),`,
        `        ]),`,
        `      ),`,
        `    ),`,
        `  ],`,
        `});`,
      ].join("\n");
      expect(fixtureSource).not.toContain("presets/");
      writeFileSync(join(dir, "ancestor-overflow.ts"), fixtureSource, "utf8");

      const layoutRun = spawnBin(["check", "ancestor-overflow.ts", "-f", "layout"], { cwd: dir });
      expect(layoutRun.status).toBe(1);
      const layoutOut = layoutRun.stdout.toString("utf8");

      const summaryRun = spawnBin(["check", "ancestor-overflow.ts", "-f", "summary"], { cwd: dir });
      expect(summaryRun.status).toBe(1);
      const summaryOut = summaryRun.stdout.toString("utf8");

      const jsonRun = spawnBin(["check", "ancestor-overflow.ts", "-f", "json"], { cwd: dir });
      expect(jsonRun.status).toBe(1);
      const parsed = parseCheckJsonOutput(jsonRun.stdout.toString("utf8"));

      const renderRun = spawnBin(["render", "ancestor-overflow.ts", "-o", "blocked.pdf"], {
        cwd: dir,
      });
      expect(renderRun.status).toBe(1);
      const renderErr = renderRun.stderr;

      const ancestorDiags = parsed.diagnostics.filter((d) => d.ancestorLabel === "exec-risks-mod");
      expect(ancestorDiags.length).toBeGreaterThan(0);
      for (const diag of ancestorDiags) {
        expect("label" in diag).toBe(false);
        const line = formatDiagnosticLine(diag);
        expect(line).toContain(" (in `exec-risks-mod`): ");
        expect(layoutOut).toContain(`${line}\n`);
        expect(summaryOut).toContain(`${line}\n`);
        expect(renderErr).toContain(`${line}\n`);
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

function walkDirFiles(rootDir: string): readonly string[] {
  const files: string[] = [];
  const visit = (absDir: string, prefix: string): void => {
    for (const name of readdirSync(absDir)) {
      const absPath = join(absDir, name);
      const relPath = prefix === "" ? name : `${prefix}/${name}`;
      const stat = lstatSync(absPath);
      if (stat.isDirectory()) {
        visit(absPath, relPath);
      } else if (stat.isFile()) {
        files.push(relPath);
      }
    }
  };
  visit(rootDir, "");
  return files.toSorted((a, b) => (a < b ? -1 : a > b ? 1 : 0));
}

function makeTopLevelFormatterReportSource(headlineExpr: string, deltaExpr: string): string {
  return [
    `import { box, document, formatNumber, formatSignedDelta, page, stack, text, theme } from "f10-engine";`,
    `const formattedRevenue: string = ${headlineExpr};`,
    `const formattedDelta: string = ${deltaExpr};`,
    `const t = theme({`,
    `  colors: { ink: "#111827", canvas: "#FFFFFF" },`,
    `  fonts: { sans: ["Instrument Sans"] },`,
    `  textStyles: {`,
    `    body: { fontRole: "sans", size: 12, weight: 400, leading: 16, color: "ink" },`,
    `  },`,
    `});`,
    `export default document({`,
    `  metadata: { title: "Top-Level Formatter Report" },`,
    `  defaultPageSize: { width: 400, height: 200 },`,
    `  themes: { light: t },`,
    `  defaultTheme: "light",`,
    `  pages: [`,
    `    page(`,
    `      { id: "p1", fill: "canvas" },`,
    `      box({ padding: 16 }, stack({ gap: 6 }, [text("body", formattedRevenue), text("body", formattedDelta)])),`,
    `    ),`,
    `  ],`,
    `});`,
  ].join("\n");
}

describe("SDK & CLI ergonomics (Scenarios 4, 6, 7 & 8)", () => {
  it("Scenario 4: auto-creates nested parent directories on render -o, skips mkdir on EMIT_BLOCKED, and exits 2 when parent is a regular file", async () => {
    const dir = mkdtempSync(join(tmpdir(), "f10-cli-mkdir-"));
    try {
      const cleanSpec = makeCleanSpec();
      writeFileSync(join(dir, "clean.json"), JSON.stringify(cleanSpec), "utf8");
      writeFileSync(
        join(dir, "overflow.json"),
        JSON.stringify(makeOverflowMultiPageSpec()),
        "utf8",
      );

      using compiled = compile(cleanSpec);
      const expectedBytes = compiled.emitPdf();

      // Nested non-existent parent dirs are created and bytes match emitPdf().
      const nestedOk = await captureCli(["render", "clean.json", "-o", "nested/sub/out.pdf"], {
        cwd: dir,
      });
      expect(nestedOk.exitCode).toBe(0);
      expect(nestedOk.stderr).toBe("");
      const written = new Uint8Array(readFileSync(join(dir, "nested/sub/out.pdf")));
      expect(pdfHeaderOf(written)).toBe(PDF_HEADER);
      expect(written).toEqual(expectedBytes);

      // Strict render EMIT_BLOCKED returns exit 1 without creating parent directory.
      const blocked = await captureCli(["render", "overflow.json", "-o", "blocked-dir/out.pdf"], {
        cwd: dir,
      });
      expect(blocked.exitCode).toBe(1);
      expect(blocked.stdout).toBe("");
      expect(blocked.stderr).toContain("error[EMIT_BLOCKED]:");
      expect(existsSync(join(dir, "blocked-dir"))).toBe(false);

      // Regular file as parent exits 2 with failed-to-write error on stderr.
      const fileParent = await captureCli(["render", "clean.json", "-o", "clean.json/out.pdf"], {
        cwd: dir,
      });
      expect(fileParent.exitCode).toBe(2);
      expect(fileParent.stdout).toBe("");
      expect(fileParent.stderr).toMatch(/^error: failed to write output file /);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("Scenario 6: f10 guide prints SKILL.md, topic list, exact references, concatenated all, help, and exits 2 on invalid args or missing resources", async () => {
    const srcSkillDir = resolve(REPO_ROOT, "ts/skills/f10-reporting");
    const distSkillDir = resolve(REPO_ROOT, "dist/skills/f10-reporting");
    const skillOverview = readFileSync(join(distSkillDir, "SKILL.md"), "utf8");
    expect(skillOverview).toBe(readFileSync(join(srcSkillDir, "SKILL.md"), "utf8"));

    const overview = await captureCli(["guide"]);
    expect(overview.exitCode).toBe(0);
    expect(overview.stderr).toBe("");
    expect(overview.stdout.endsWith("\n")).toBe(true);
    expect(overview.stdout).toBe(skillOverview);
    expect(overview.stdout).toContain("6 containers");
    expect(overview.stdout).toContain("`diagram`");
    expect(overview.stdout).toContain("47 `ErrorCode`s = 43 core + 4 runtime");
    expect(overview.stdout).toContain("compiled.targets()");
    expect(overview.stdout).not.toContain("checkTextFills");
    expect(overview.stdout).not.toContain("textFillSlot");
    expect(overview.stdout).not.toContain("openRasterSession");
    expect(overview.stdout).toContain("emitPng(page, options?)");
    expect(overview.stdout).toContain("emitFrame(page, options?)");
    expect(overview.stdout).toContain("savePng()");
    expect(overview.stdout).not.toContain("checkCaptions");
    expect(overview.stdout).not.toContain("compiled.rasterSession");
    expect(overview.stdout).toContain("8 `DiagnosticCode`s");
    expect(overview.stdout).toContain("CONNECTOR_COLLISION");
    expect(overview.stdout).toContain('"f10-engine/video"');
    expect(overview.stdout).toContain("f10 video check");
    expect(overview.stdout).toContain("f10 video render");
    expect(overview.stdout).toContain("references/tables-and-formatting.md");
    expect(overview.stdout).toContain("references/charts.md");
    expect(overview.stdout).toContain("references/video-storyboards.md");
    expect(overview.stdout).toContain("references/video-motion.md");
    expect(overview.stdout).toContain("references/video-audio-and-cli.md");

    expect(GUIDE_REFERENCE_TOPICS.map((entry) => entry.name)).toStrictEqual([
      "layout",
      "tables",
      "charts",
      "themes",
      "diagnostics",
      "video",
      "video-motion",
      "video-audio",
    ]);
    expect(GUIDE_TOPICS.map((entry) => entry.name)).toStrictEqual([
      "layout",
      "tables",
      "charts",
      "themes",
      "diagnostics",
      "video",
      "video-motion",
      "video-audio",
      "all",
    ]);
    expect(GUIDE_TOPICS.at(-1)?.summary).toContain("all reference guides");

    const list1 = await captureCli(["guide", "--list"]);
    const list2 = await captureCli(["guide", "--list"]);
    expect(list1.exitCode).toBe(0);
    expect(list1.stderr).toBe("");
    expect(list1.stdout).toBe(list2.stdout);
    expect(list1.stdout).not.toContain("consulting");
    let lastIndex = -1;
    for (const entry of GUIDE_TOPICS) {
      const idx = list1.stdout.indexOf(entry.name);
      expect(idx, `missing topic ${entry.name}`).toBeGreaterThan(lastIndex);
      expect(list1.stdout).toContain(entry.summary);
      lastIndex = idx;
    }

    const expectedParts: string[] = [skillOverview.replace(/(?:\r?\n)+$/, "")];
    const topicOutputs = new Map<string, string>();
    for (const entry of GUIDE_REFERENCE_TOPICS) {
      const expectedRef = readFileSync(join(distSkillDir, entry.relativePath), "utf8");
      expect(expectedRef, `dist/skills/${entry.relativePath} out of sync with ts/skills/`).toBe(
        readFileSync(join(srcSkillDir, entry.relativePath), "utf8"),
      );
      expectedParts.push(expectedRef.replace(/(?:\r?\n)+$/, ""));

      const refRun = await captureCli(["guide", entry.name]);
      expect(refRun.exitCode, `topic ${entry.name}`).toBe(0);
      expect(refRun.stderr).toBe("");
      expect(refRun.stdout.endsWith("\n")).toBe(true);
      expect(refRun.stdout).toBe(expectedRef);
      topicOutputs.set(entry.name, refRun.stdout);
    }

    const layoutGuide = topicOutputs.get("layout") ?? "";
    expect(layoutGuide).toContain("20 tagged unions");
    expect(layoutGuide).toContain("## 4. Layout Containers (6)");
    expect(layoutGuide).toContain("### `diagram` & Connectors (`edge`, `bus`)");
    expect(layoutGuide).toContain("EdgeOptions");
    expect(layoutGuide).toContain("BusOptions");
    expect(layoutGuide).toContain("corridorRoute");
    expect(layoutGuide).toContain("busBranch");
    expect(layoutGuide).toContain("DUPLICATE_NODE_ID");
    expect(layoutGuide).toContain("DUPLICATE_ANCHOR");
    expect(layoutGuide).toContain("UNKNOWN_ANCHOR");
    expect(layoutGuide).toContain("INVALID_DIAGRAM");

    const diagnosticsGuide = topicOutputs.get("diagnostics") ?? "";
    expect(diagnosticsGuide).toContain("8 Codes");
    expect(diagnosticsGuide).toContain("CONNECTOR_COLLISION");
    expect(diagnosticsGuide).toContain("47 `ERROR_CODES`");
    expect(diagnosticsGuide).toContain("DUPLICATE_NODE_ID");
    expect(diagnosticsGuide).toContain("DUPLICATE_SPAN_ID");
    expect(diagnosticsGuide).toContain("SpanTargetInfo");
    expect(diagnosticsGuide).toContain("RASTER_EMIT_FAILED");
    expect(diagnosticsGuide).toContain("INVALID_RASTER_OPTIONS");
    expect(diagnosticsGuide).toContain("INVALID_FRAME_STATE");
    expect(diagnosticsGuide).not.toContain("INVALID_CAPTION_OPTIONS");
    expect(diagnosticsGuide).toContain("targets(): DocumentTargets");
    expect(diagnosticsGuide).not.toContain("textFillSlot");
    expect(diagnosticsGuide).toContain("emitPng(page: PageSelector, options?: RasterOptions)");
    expect(diagnosticsGuide).toContain("emitFrame(page: PageSelector, options?: RasterOptions)");
    expect(diagnosticsGuide).not.toContain("openRasterSession");
    expect(diagnosticsGuide).not.toContain("checkTextFills");
    expect(diagnosticsGuide).toContain("straightConnector1");
    expect(diagnosticsGuide).toContain("<a:custGeom>");
    expect(diagnosticsGuide).toContain("f10 video check");
    expect(diagnosticsGuide).toContain("VideoError");
    expect(diagnosticsGuide).toContain("svgElements");
    expect(diagnosticsGuide).toContain("all reference guides");
    expect(diagnosticsGuide).toContain("references/video-storyboards.md");
    expect(diagnosticsGuide).toContain("references/video-motion.md");
    expect(diagnosticsGuide).toContain("references/video-audio-and-cli.md");

    const tablesGuide = topicOutputs.get("tables") ?? "";
    expect(tablesGuide).toContain("`table`");
    expect(tablesGuide).toContain("ValueFormatSpec");
    expect(tablesGuide).toContain("exhibit");
    expect(tablesGuide).toContain("TABLE_FILL_CONFLICT");
    expect(tablesGuide).toContain("formatNumber(");
    expect(tablesGuide).toContain("formatSignedDelta(");

    const chartsGuide = topicOutputs.get("charts") ?? "";
    expect(chartsGuide).toContain("18");
    expect(chartsGuide).toContain("footballField");
    expect(chartsGuide).toContain("sankey");
    expect(chartsGuide).toContain("callout");
    expect(chartsGuide).toContain("lineOverlay");
    expect(chartsGuide).toContain("MISSING_CHART_THEME");
    expect(chartsGuide).toContain("xyLines");

    const themesGuide = topicOutputs.get("themes") ?? "";
    expect(themesGuide).toContain("BuiltDocument");
    expect(themesGuide).toContain("fontDir");
    expect(themesGuide).toContain("assertFiniteDocumentSpec");
    expect(themesGuide).toContain("hasRasterSupport()");
    expect(themesGuide).not.toContain("checkTextFills");
    expect(themesGuide).not.toContain("INVALID_CAPTION_OPTIONS");
    expect(themesGuide).toContain("savePng(");

    const videoGuide = topicOutputs.get("video") ?? "";
    expect(videoGuide).toContain('"f10-engine/video"');
    expect(videoGuide).toContain("VIDEO_PRESETS");
    expect(videoGuide).toContain('"morph"');
    expect(videoGuide).toContain("beat.audioFile");
    expect(videoGuide).toContain("activeDurationSec");
    expect(videoGuide).toContain("target.node(");
    expect(videoGuide).toContain("target.span(");
    expect(videoGuide).toContain("target.svgElement(");
    expect(videoGuide).toContain("target.sankeyPath(");
    expect(videoGuide).toContain("30 Methods");
    expect(videoGuide).toContain("page aspect ratio");

    const videoMotionGuide = topicOutputs.get("video-motion") ?? "";
    expect(videoMotionGuide).toContain('"morph"');
    expect(videoMotionGuide).toContain("MORPH_NO_MATCHED_TARGETS");
    expect(videoMotionGuide).toContain("MORPH_TARGET_HIDDEN_ON_ENTRY");
    expect(videoMotionGuide).toContain("fillMode");
    expect(videoMotionGuide).toContain("revealChart");
    expect(videoMotionGuide).toContain('effect: "revealChart"');
    expect(videoMotionGuide).toContain("RevealChartOrder");
    expect(videoMotionGuide).toContain("stackedArea");
    expect(videoMotionGuide).toContain("footballField");
    expect(videoMotionGuide).toContain("groupedTreemap");
    expect(videoMotionGuide).toContain("sankey");
    expect(videoMotionGuide).toContain('effect: "draw"');
    expect(videoMotionGuide).toContain("revealRows");
    expect(videoMotionGuide).toContain("highlight");
    expect(videoMotionGuide).toContain("emphasisBox");
    expect(videoMotionGuide).toContain("7 Actions");
    expect(videoMotionGuide).toContain('effect: "zoom"');
    expect(videoMotionGuide).toContain("paddingPt");
    expect(videoMotionGuide).toContain("maxZoom");
    expect(videoMotionGuide).toContain("spotlight");

    const videoAudioGuide = topicOutputs.get("video-audio") ?? "";
    expect(videoAudioGuide).toContain('"f10-engine/video"');
    expect(videoAudioGuide).toContain("20 `VIDEO_AUDIT_DIAGNOSTIC_CODES`");
    expect(videoAudioGuide).toContain("MORPH_NO_MATCHED_TARGETS");
    expect(videoAudioGuide).toContain("MORPH_TARGET_HIDDEN_ON_ENTRY");
    expect(videoAudioGuide).toContain("7 `VIDEO_ERROR_CODES`");
    expect(videoAudioGuide).toContain("VIDEO_ERROR_CODES");
    expect(videoAudioGuide).toContain("VIDEO_ABORTED");
    expect(videoAudioGuide).toContain("VideoError");
    expect(videoAudioGuide).toContain("checkVideo(");
    expect(videoAudioGuide).toContain("renderVideo(");
    expect(videoAudioGuide).toContain("captionCues");
    expect(videoAudioGuide).toContain("formatSrt(");
    expect(videoAudioGuide).toContain("formatVtt(");
    expect(videoAudioGuide).toContain("beat.audioFile");
    expect(videoAudioGuide).toContain("activeDurationSec");
    expect(videoAudioGuide).toContain("sidecar-only");
    expect(videoAudioGuide).toContain("StoryboardMusicSpec");

    for (const guide of [videoGuide, videoMotionGuide, videoAudioGuide]) {
      expect(guide).not.toContain("openRasterSession");
      expect(guide).not.toContain("checkTextFills");
      expect(guide).not.toContain("gemini-3.8-flash-tts");
      expect(guide).not.toContain("VoiceSpec");
      expect(guide).not.toContain("F10_TTS_CACHE_DIR");
      expect(guide).not.toContain("--estimate");
      expect(guide).not.toContain("--offline");
      expect(guide).not.toContain('"slot"');
      expect(guide).not.toContain("outerBar");
      expect(guide).not.toContain("safeZone");
      expect(guide).not.toContain("TRANSITION_CAPTION_MODE_MISMATCH");
      expect(guide).not.toContain("growBars");
      expect(guide).not.toContain("stepBridge");
      expect(guide).not.toContain("GrowBarsOrder");
      expect(guide).not.toContain("safe band");
      expect(guide).not.toContain("nodeTarget");
      expect(guide).not.toContain("focusRow");
      expect(guide).not.toContain("drawConnector");
      expect(guide).not.toContain("drawLine");
      expect(guide).not.toContain("typewriter");
      expect(guide).not.toContain("kenBurns");
      expect(guide).not.toContain("popIn");
    }

    const expectedAll = `${expectedParts.join("\n\n---\n\n")}\n`;
    const allTopicRun = await captureCli(["guide", "all"]);
    expect(allTopicRun.exitCode).toBe(0);
    expect(allTopicRun.stderr).toBe("");
    expect(allTopicRun.stdout).toBe(expectedAll);

    for (const args of [
      ["guide", "--help"],
      ["guide", "-h"],
      ["--help", "guide"],
      ["-h", "guide"],
    ]) {
      const helpRun = await captureCli(args);
      expect(helpRun.exitCode).toBe(0);
      expect(helpRun.stderr).toBe("");
      expect(helpRun.stdout).toBe(formatHelp("guide"));
      expect(helpRun.stdout).not.toContain("consulting");
      expect(helpRun.stdout).not.toContain("--all");
    }

    for (const badArgs of [
      ["guide", "bogus"],
      ["guide", "consulting"],
      ["guide", "layout", "charts"],
      ["guide", "--unknown"],
      ["guide", "--all"],
      ["guide", "--list", "--all"],
      ["guide", "--list", "layout"],
      ["guide", "--all", "layout"],
    ]) {
      const badRun = await captureCli(badArgs);
      expect(badRun.exitCode, badArgs.join(" ")).toBe(2);
      expect(badRun.stdout).toBe("");
      expect(badRun.stderr).toMatch(/^error: /);
    }

    // Isolated missing skill directory and missing reference file return exit 2 with error: on stderr.
    const emptyPkgRoot = mkdtempSync(join(tmpdir(), "f10-missing-skill-"));
    try {
      const missingDirRun = await captureCli(["guide"], { packageRoot: emptyPkgRoot });
      expect(missingDirRun.exitCode).toBe(2);
      expect(missingDirRun.stdout).toBe("");
      expect(missingDirRun.stderr).toMatch(/^error: /);

      const partialSkillDir = join(emptyPkgRoot, "dist/skills/f10-reporting/references");
      mkdirSync(partialSkillDir, { recursive: true });
      writeFileSync(join(emptyPkgRoot, "dist/skills/f10-reporting/SKILL.md"), "# Only overview\n");

      const partialOverview = await captureCli(["guide"], { packageRoot: emptyPkgRoot });
      expect(partialOverview.exitCode).toBe(0);
      expect(partialOverview.stdout).toBe("# Only overview\n");

      const missingRef = await captureCli(["guide", "layout"], { packageRoot: emptyPkgRoot });
      expect(missingRef.exitCode).toBe(2);
      expect(missingRef.stdout).toBe("");
      expect(missingRef.stderr).toMatch(/^error: /);

      const missingAll = await captureCli(["guide", "all"], { packageRoot: emptyPkgRoot });
      expect(missingAll.exitCode).toBe(2);
      expect(missingAll.stdout).toBe("");
      expect(missingAll.stderr).toMatch(/^error: /);
    } finally {
      rmSync(emptyPkgRoot, { recursive: true, force: true });
    }
  });

  it("Scenario 7: f10 agent init copies skill bytes, respects empty/non-empty/file/symlink overwrite policy, refuses self-copy, and serves help", async () => {
    const distSkillDir = resolve(REPO_ROOT, "dist/skills/f10-reporting");
    const expectedFiles = walkDirFiles(distSkillDir);

    const assertMatchesDistSkill = (targetDir: string): void => {
      expect(walkDirFiles(targetDir)).toEqual(expectedFiles);
      for (const relPath of expectedFiles) {
        const srcBytes = readFileSync(join(distSkillDir, relPath));
        const dstBytes = readFileSync(join(targetDir, relPath));
        expect(dstBytes.equals(srcBytes), `mismatch in ${relPath}`).toBe(true);
      }
    };

    for (const args of [
      ["agent"],
      ["agent", "--help"],
      ["agent", "-h"],
      ["--help", "agent"],
      ["-h", "agent"],
    ]) {
      const res = await captureCli(args);
      expect(res.exitCode).toBe(0);
      expect(res.stderr).toBe("");
      expect(res.stdout).toBe(formatHelp("agent"));
    }

    for (const args of [
      ["agent", "init", "--help"],
      ["agent", "init", "-h"],
      ["agent", "--help", "init"],
    ]) {
      const res = await captureCli(args);
      expect(res.exitCode).toBe(0);
      expect(res.stderr).toBe("");
      expect(res.stdout).toBe(formatHelp("agent-init"));
    }

    for (const badArgs of [
      ["agent", "bogus"],
      ["agent", "init", "unexpected"],
      ["agent", "init", "--unknown"],
      ["agent", "init", "--dest", ""],
      ["agent", "init", "--dest", "   "],
    ]) {
      const res = await captureCli(badArgs);
      expect(res.exitCode, badArgs.join(" ")).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toMatch(/^error: /);
    }

    const workRoot = mkdtempSync(join(tmpdir(), "f10-agent-init-"));
    try {
      // 1. Default cwd target
      const cwdProj = join(workRoot, "cwd-proj");
      mkdirSync(cwdProj);
      const cwdTarget = join(cwdProj, ".agents/skills/f10-reporting");
      const initCwd = await captureCli(["agent", "init"], { cwd: cwdProj });
      expect(initCwd.exitCode).toBe(0);
      expect(initCwd.stderr).toBe("");
      expect(initCwd.stdout).toBe(`Initialized f10-reporting skill in ${cwdTarget}\n`);
      assertMatchesDistSkill(cwdTarget);

      // 2. Non-empty target refused without --force (existing sentinel preserved)
      const sentinelPath = join(cwdTarget, "stale-extra.md");
      writeFileSync(sentinelPath, "keep me", "utf8");
      const refuseExisting = await captureCli(["agent", "init"], { cwd: cwdProj });
      expect(refuseExisting.exitCode).toBe(2);
      expect(refuseExisting.stdout).toBe("");
      expect(refuseExisting.stderr).toMatch(/^error: /);
      expect(readFileSync(sentinelPath, "utf8")).toBe("keep me");

      // 3. --force and -f remove stale files and write fresh skill tree
      const forceLong = await captureCli(["agent", "init", "--force"], { cwd: cwdProj });
      expect(forceLong.exitCode).toBe(0);
      expect(existsSync(sentinelPath)).toBe(false);
      assertMatchesDistSkill(cwdTarget);

      writeFileSync(sentinelPath, "stale again", "utf8");
      const forceShort = await captureCli(["agent", "init", "-f"], { cwd: cwdProj });
      expect(forceShort.exitCode).toBe(0);
      expect(existsSync(sentinelPath)).toBe(false);
      assertMatchesDistSkill(cwdTarget);

      // 4. --dest creates missing nested destination directory
      const customDest = join(workRoot, "new-proj/nested");
      const customTarget = join(customDest, ".agents/skills/f10-reporting");
      const initDest = await captureCli(["agent", "init", "--dest", customDest], { cwd: workRoot });
      expect(initDest.exitCode).toBe(0);
      expect(initDest.stdout).toBe(`Initialized f10-reporting skill in ${customTarget}\n`);
      assertMatchesDistSkill(customTarget);

      // 5. Existing empty target directory succeeds without --force
      const emptyTargetProj = join(workRoot, "empty-target-proj");
      const emptyTargetDir = join(emptyTargetProj, ".agents/skills/f10-reporting");
      mkdirSync(emptyTargetDir, { recursive: true });
      const initEmpty = await captureCli(["agent", "init", "--dest", emptyTargetProj], {
        cwd: workRoot,
      });
      expect(initEmpty.exitCode).toBe(0);
      assertMatchesDistSkill(emptyTargetDir);

      // 6. Existing regular file at target path -> exit 2 without --force, replaced with --force
      const fileTargetProj = join(workRoot, "file-target-proj");
      const fileTargetPath = join(fileTargetProj, ".agents/skills/f10-reporting");
      mkdirSync(dirname(fileTargetPath), { recursive: true });
      writeFileSync(fileTargetPath, "blocking-file", "utf8");
      const fileRefused = await captureCli(["agent", "init", "--dest", fileTargetProj], {
        cwd: workRoot,
      });
      expect(fileRefused.exitCode).toBe(2);
      expect(readFileSync(fileTargetPath, "utf8")).toBe("blocking-file");

      const fileReplaced = await captureCli(
        ["agent", "init", "--dest", fileTargetProj, "--force"],
        { cwd: workRoot },
      );
      expect(fileReplaced.exitCode).toBe(0);
      expect(lstatSync(fileTargetPath).isDirectory()).toBe(true);
      assertMatchesDistSkill(fileTargetPath);

      // 7. Existing symlink at target path -> exit 2 without --force, unlinked (not dereferenced) with --force
      const externalDir = join(workRoot, "external-keep");
      mkdirSync(externalDir);
      const externalFile = join(externalDir, "preserve.txt");
      writeFileSync(externalFile, "untouched", "utf8");
      const symlinkProj = join(workRoot, "symlink-target-proj");
      const symlinkTargetPath = join(symlinkProj, ".agents/skills/f10-reporting");
      mkdirSync(dirname(symlinkTargetPath), { recursive: true });
      symlinkSync(externalDir, symlinkTargetPath, "dir");

      const symlinkRefused = await captureCli(["agent", "init", "--dest", symlinkProj], {
        cwd: workRoot,
      });
      expect(symlinkRefused.exitCode).toBe(2);
      expect(lstatSync(symlinkTargetPath).isSymbolicLink()).toBe(true);

      const symlinkReplaced = await captureCli(
        ["agent", "init", "--dest", symlinkProj, "--force"],
        { cwd: workRoot },
      );
      expect(symlinkReplaced.exitCode).toBe(0);
      expect(lstatSync(symlinkTargetPath).isSymbolicLink()).toBe(false);
      expect(lstatSync(symlinkTargetPath).isDirectory()).toBe(true);
      assertMatchesDistSkill(symlinkTargetPath);
      expect(readFileSync(externalFile, "utf8")).toBe("untouched");

      // 8. Destination path that is a regular file exits 2
      const fileDest = join(workRoot, "not-a-dir");
      writeFileSync(fileDest, "plain", "utf8");
      const fileDestRun = await captureCli(["agent", "init", "--dest", fileDest], {
        cwd: workRoot,
      });
      expect(fileDestRun.exitCode).toBe(2);
      expect(fileDestRun.stderr).toMatch(/^error: /);

      // 9. Self-copy protection (even with --force) across direct, nested, missing child, and symlink paths
      const linkToRepo = join(workRoot, "repo-link");
      symlinkSync(REPO_ROOT, linkToRepo, "dir");
      const targetSymlinkIntoRepoProj = join(workRoot, "target-into-repo");
      const targetSymlinkIntoRepo = join(targetSymlinkIntoRepoProj, ".agents/skills/f10-reporting");
      mkdirSync(dirname(targetSymlinkIntoRepo), { recursive: true });
      symlinkSync(distSkillDir, targetSymlinkIntoRepo, "dir");

      const selfCopyDests = [
        REPO_ROOT,
        resolve(REPO_ROOT, "dist"),
        distSkillDir,
        resolve(REPO_ROOT, "nonexistent-self-child"),
        linkToRepo,
        join(linkToRepo, "nonexistent-via-link"),
        targetSymlinkIntoRepoProj,
      ];
      for (const badDest of selfCopyDests) {
        for (const extra of [[], ["--force"]] as const) {
          const res = await captureCli(["agent", "init", "--dest", badDest, ...extra], {
            cwd: workRoot,
          });
          expect(res.exitCode, `expected self-copy refusal for ${badDest} ${extra.join(" ")}`).toBe(
            2,
          );
          expect(res.stdout).toBe("");
          expect(res.stderr).toMatch(/^error: refusing to initialize f10-reporting skill/);
          expect(res.stderr).toContain("overlaps");
        }
      }
      expect(existsSync(resolve(REPO_ROOT, "nonexistent-self-child"))).toBe(false);
      expect(existsSync(resolve(REPO_ROOT, ".agents/skills/f10-reporting"))).toBe(false);
      expect(lstatSync(targetSymlinkIntoRepo).isSymbolicLink()).toBe(true);

      // 10. Refuse when skillResourceDir itself falls inside targetDir
      const enclosingDest = join(workRoot, "enclosing");
      const nestedPkgRoot = join(enclosingDest, ".agents/skills/f10-reporting/pkg");
      mkdirSync(join(nestedPkgRoot, "dist/skills"), { recursive: true });
      cpSync(distSkillDir, join(nestedPkgRoot, "dist/skills/f10-reporting"), { recursive: true });
      const enclosingRun = await captureCli(["agent", "init", "--dest", enclosingDest, "--force"], {
        cwd: workRoot,
        packageRoot: nestedPkgRoot,
      });
      expect(enclosingRun.exitCode).toBe(2);
      expect(enclosingRun.stderr).toMatch(/^error: /);
      expect(existsSync(join(nestedPkgRoot, "dist/skills/f10-reporting/SKILL.md"))).toBe(true);

      // 11. Missing packaged skill directory fails cleanly with exit 2 and creates no target
      const missingPkgRoot = join(workRoot, "missing-pkg");
      mkdirSync(missingPkgRoot);
      const cleanDest = join(workRoot, "untouched-dest");
      mkdirSync(cleanDest);
      const missingSkillRun = await captureCli(["agent", "init", "--dest", cleanDest], {
        cwd: workRoot,
        packageRoot: missingPkgRoot,
      });
      expect(missingSkillRun.exitCode).toBe(2);
      expect(missingSkillRun.stderr).toMatch(/^error: /);
      expect(existsSync(join(cleanDest, ".agents"))).toBe(false);
    } finally {
      rmSync(workRoot, { recursive: true, force: true });
    }
  });

  it("Scenario 7 regressions: enforces realpathSync.native overlap checks, symlink entry protection, cpSync dereference, dangling symlink semantics, and ELOOP cycles", async () => {
    const distSkillDir = resolve(REPO_ROOT, "dist/skills/f10-reporting");
    const expectedFiles = walkDirFiles(distSkillDir);
    const workRoot = mkdtempSync(join(tmpdir(), "f10-agent-init-regressions-"));
    try {
      // 1. Existing <symlink>/.. chains caught by realpathSync.native (relative and absolute targets)
      const fakePkgChain = join(workRoot, "pkg-chain");
      const deepSub = join(fakePkgChain, "deep/sub");
      mkdirSync(join(fakePkgChain, "dist/skills"), { recursive: true });
      cpSync(distSkillDir, join(fakePkgChain, "dist/skills/f10-reporting"), { recursive: true });
      mkdirSync(deepSub, { recursive: true });

      const outChain = join(workRoot, "out-chain");
      mkdirSync(outChain, { recursive: true });
      const toPkg = join(outChain, "to-pkg");
      symlinkSync(deepSub, toPkg, "dir");
      const relLinkIntoPkg = join(outChain, "link-into-pkg");
      symlinkSync("to-pkg/..", relLinkIntoPkg, "dir");
      const absLinkIntoPkg = join(outChain, "link-into-pkg-abs");
      symlinkSync(`${outChain}/to-pkg/..`, absLinkIntoPkg, "dir");

      for (const chainDest of [relLinkIntoPkg, absLinkIntoPkg]) {
        for (const extra of [[], ["--force"]] as const) {
          const res = await captureCli(["agent", "init", "--dest", chainDest, ...extra], {
            cwd: workRoot,
            packageRoot: fakePkgChain,
          });
          expect(res.exitCode, `${chainDest} ${extra.join(" ")}`).toBe(2);
          expect(res.stdout).toBe("");
          expect(res.stderr).toMatch(/^error: refusing to initialize f10-reporting skill/);
          expect(res.stderr).toContain("overlaps");
        }
      }
      expect(existsSync(join(fakePkgChain, "deep/.agents"))).toBe(false);
      expect(existsSync(join(fakePkgChain, ".agents"))).toBe(false);

      // 2. <out>/.agents/to-skill -> <pkg>/dist/skills/f10-reporting and <out>/.agents/skills -> to-skill/..
      const outSkillParent = join(workRoot, "out-skill-parent");
      mkdirSync(join(outSkillParent, ".agents"), { recursive: true });
      symlinkSync(
        join(fakePkgChain, "dist/skills/f10-reporting"),
        join(outSkillParent, ".agents/to-skill"),
        "dir",
      );
      symlinkSync("to-skill/..", join(outSkillParent, ".agents/skills"), "dir");
      const origSkillMd = readFileSync(
        join(fakePkgChain, "dist/skills/f10-reporting/SKILL.md"),
        "utf8",
      );

      const chainParentRun = await captureCli(
        ["agent", "init", "--dest", outSkillParent, "--force"],
        { cwd: workRoot, packageRoot: fakePkgChain },
      );
      expect(chainParentRun.exitCode).toBe(2);
      expect(chainParentRun.stdout).toBe("");
      expect(chainParentRun.stderr).toMatch(/^error: refusing to initialize f10-reporting skill/);
      expect(chainParentRun.stderr).toContain("overlaps");
      expect(readFileSync(join(fakePkgChain, "dist/skills/f10-reporting/SKILL.md"), "utf8")).toBe(
        origSkillMd,
      );

      // 3. <dest>/.agents/skills -> <fakePkg>/sub, and <fakePkg>/sub/f10-reporting -> <outsideDir>
      const fakePkgA = join(workRoot, "pkg-a");
      const fakePkgASub = join(fakePkgA, "sub");
      const outsideA = join(workRoot, "outside-a");
      mkdirSync(join(fakePkgA, "dist/skills"), { recursive: true });
      cpSync(distSkillDir, join(fakePkgA, "dist/skills/f10-reporting"), { recursive: true });
      mkdirSync(fakePkgASub, { recursive: true });
      mkdirSync(outsideA, { recursive: true });
      const pkgEntryLink = join(fakePkgASub, "f10-reporting");
      symlinkSync(outsideA, pkgEntryLink, "dir");

      const destA = join(workRoot, "dest-a");
      mkdirSync(join(destA, ".agents"), { recursive: true });
      symlinkSync(fakePkgASub, join(destA, ".agents/skills"), "dir");

      const run1A = await captureCli(["agent", "init", "--dest", destA, "--force"], {
        cwd: workRoot,
        packageRoot: fakePkgA,
      });
      expect(run1A.exitCode).toBe(2);
      expect(run1A.stdout).toBe("");
      expect(run1A.stderr).toMatch(/^error: refusing to initialize f10-reporting skill/);
      expect(run1A.stderr).toContain("overlaps");
      expect(lstatSync(pkgEntryLink).isSymbolicLink()).toBe(true);
      expect(existsSync(join(outsideA, "SKILL.md"))).toBe(false);

      // 4. packageRoot sits inside targetDir while its dist/skills/f10-reporting is symlinked outside
      const externalSkill = join(workRoot, "external-skill-src");
      cpSync(distSkillDir, externalSkill, { recursive: true });
      const destB = join(workRoot, "dest-b");
      const fakePkgB = join(destB, ".agents/skills/f10-reporting/pkg-b");
      const pkgBSentinel = join(fakePkgB, "sentinel.txt");
      mkdirSync(join(fakePkgB, "dist/skills"), { recursive: true });
      writeFileSync(pkgBSentinel, "do-not-delete", "utf8");
      symlinkSync(externalSkill, join(fakePkgB, "dist/skills/f10-reporting"), "dir");

      const run1B = await captureCli(["agent", "init", "--dest", destB, "--force"], {
        cwd: workRoot,
        packageRoot: fakePkgB,
      });
      expect(run1B.exitCode).toBe(2);
      expect(run1B.stdout).toBe("");
      expect(run1B.stderr).toMatch(/^error: refusing to initialize f10-reporting skill/);
      expect(run1B.stderr).toContain("overlaps");
      expect(readFileSync(pkgBSentinel, "utf8")).toBe("do-not-delete");

      // 5. protectedRoots includes non-dereferenced packageRoot symlink entry inside targetDir
      const destPkgLink = join(workRoot, "dest-pkg-link");
      const pkgLinkPath = join(destPkgLink, ".agents/skills/f10-reporting/pkg-link");
      mkdirSync(dirname(pkgLinkPath), { recursive: true });
      symlinkSync(fakePkgA, pkgLinkPath, "dir");

      const pkgLinkRun = await captureCli(["agent", "init", "--dest", destPkgLink, "--force"], {
        cwd: workRoot,
        packageRoot: pkgLinkPath,
      });
      expect(pkgLinkRun.exitCode).toBe(2);
      expect(pkgLinkRun.stdout).toBe("");
      expect(pkgLinkRun.stderr).toMatch(/^error: refusing to initialize f10-reporting skill/);
      expect(pkgLinkRun.stderr).toContain("overlaps");
      expect(lstatSync(pkgLinkPath).isSymbolicLink()).toBe(true);

      // 6. cpSync dereference: true copies real directory and files when skillResourceDir is a symlink
      const derefPkg = join(workRoot, "pkg-deref");
      mkdirSync(join(derefPkg, "dist/skills"), { recursive: true });
      symlinkSync(externalSkill, join(derefPkg, "dist/skills/f10-reporting"), "dir");

      const freshDerefDest = join(workRoot, "deref-fresh");
      const freshDerefTarget = join(freshDerefDest, ".agents/skills/f10-reporting");
      const freshDerefRun = await captureCli(["agent", "init", "--dest", freshDerefDest], {
        cwd: workRoot,
        packageRoot: derefPkg,
      });
      expect(freshDerefRun.exitCode).toBe(0);
      expect(lstatSync(freshDerefTarget).isSymbolicLink()).toBe(false);
      expect(lstatSync(freshDerefTarget).isDirectory()).toBe(true);
      expect(walkDirFiles(freshDerefTarget)).toEqual(expectedFiles);
      for (const relPath of expectedFiles) {
        const dstPath = join(freshDerefTarget, relPath);
        expect(lstatSync(dstPath).isFile()).toBe(true);
        expect(readFileSync(dstPath).equals(readFileSync(join(distSkillDir, relPath)))).toBe(true);
      }

      const emptyDerefDest = join(workRoot, "deref-empty");
      const emptyDerefTarget = join(emptyDerefDest, ".agents/skills/f10-reporting");
      mkdirSync(emptyDerefTarget, { recursive: true });
      const emptyDerefRun = await captureCli(["agent", "init", "--dest", emptyDerefDest], {
        cwd: workRoot,
        packageRoot: derefPkg,
      });
      expect(emptyDerefRun.exitCode).toBe(0);
      expect(lstatSync(emptyDerefTarget).isSymbolicLink()).toBe(false);
      expect(lstatSync(emptyDerefTarget).isDirectory()).toBe(true);
      expect(walkDirFiles(emptyDerefTarget)).toEqual(expectedFiles);

      // 7. Dangling --dest pointing into <pkg>/missing exits 2 (mkdirSync fails) without creating inside <pkg>
      const danglingDest = join(workRoot, "dangling-dest");
      symlinkSync(join(fakePkgA, "missing"), danglingDest, "dir");
      for (const extra of [[], ["--force"]] as const) {
        const danglingDestRun = await captureCli(
          ["agent", "init", "--dest", danglingDest, ...extra],
          { cwd: workRoot, packageRoot: fakePkgA },
        );
        expect(danglingDestRun.exitCode).toBe(2);
        expect(danglingDestRun.stdout).toBe("");
        expect(danglingDestRun.stderr).toMatch(/^error: /);
      }
      expect(existsSync(join(fakePkgA, "missing"))).toBe(false);

      // 8. External dangling target symlink -> <pkg>/missing: refused without --force; --force unlinks only external symlink
      const extDanglingDest = join(workRoot, "ext-dangling-dest");
      const extDanglingTarget = join(extDanglingDest, ".agents/skills/f10-reporting");
      mkdirSync(dirname(extDanglingTarget), { recursive: true });
      symlinkSync(join(fakePkgA, "missing-target"), extDanglingTarget, "dir");

      const extDanglingRefused = await captureCli(["agent", "init", "--dest", extDanglingDest], {
        cwd: workRoot,
        packageRoot: fakePkgA,
      });
      expect(extDanglingRefused.exitCode).toBe(2);
      expect(extDanglingRefused.stdout).toBe("");
      expect(extDanglingRefused.stderr).toMatch(/^error: /);
      expect(lstatSync(extDanglingTarget).isSymbolicLink()).toBe(true);
      expect(existsSync(join(fakePkgA, "missing-target"))).toBe(false);

      const extDanglingReplaced = await captureCli(
        ["agent", "init", "--dest", extDanglingDest, "--force"],
        { cwd: workRoot, packageRoot: fakePkgA },
      );
      expect(extDanglingReplaced.exitCode).toBe(0);
      expect(lstatSync(extDanglingTarget).isSymbolicLink()).toBe(false);
      expect(lstatSync(extDanglingTarget).isDirectory()).toBe(true);
      expect(walkDirFiles(extDanglingTarget)).toEqual(expectedFiles);
      expect(existsSync(join(fakePkgA, "missing-target"))).toBe(false);

      // 9. Symlinked <out>/.agents/skills -> <pkg>/sub with dangling f10-reporting -> ../nonexistent still refuses via canonicalTargetParent
      const fakePkg2B = join(workRoot, "pkg-2b");
      const fakePkg2BSub = join(fakePkg2B, "sub");
      mkdirSync(join(fakePkg2B, "dist/skills"), { recursive: true });
      cpSync(distSkillDir, join(fakePkg2B, "dist/skills/f10-reporting"), { recursive: true });
      mkdirSync(fakePkg2BSub, { recursive: true });
      const danglingEntryLink = join(fakePkg2BSub, "f10-reporting");
      symlinkSync("../nonexistent", danglingEntryLink, "dir");
      const dest2B = join(workRoot, "dest-2b");
      mkdirSync(join(dest2B, ".agents"), { recursive: true });
      symlinkSync(fakePkg2BSub, join(dest2B, ".agents/skills"), "dir");

      const run2B = await captureCli(["agent", "init", "--dest", dest2B, "--force"], {
        cwd: workRoot,
        packageRoot: fakePkg2B,
      });
      expect(run2B.exitCode).toBe(2);
      expect(run2B.stdout).toBe("");
      expect(run2B.stderr).toMatch(/^error: refusing to initialize f10-reporting skill/);
      expect(run2B.stderr).toContain("overlaps");
      expect(lstatSync(danglingEntryLink).isSymbolicLink()).toBe(true);
      expect(existsSync(join(fakePkg2B, "nonexistent"))).toBe(false);

      // 10. Mutual symlink cycle (ELOOP) exits 2 cleanly via CliSkillError
      const cycleDir = join(workRoot, "cycle");
      mkdirSync(cycleDir, { recursive: true });
      symlinkSync("./b", join(cycleDir, "a"), "dir");
      symlinkSync("./a", join(cycleDir, "b"), "dir");
      const cycleRun = await captureCli(
        ["agent", "init", "--dest", join(cycleDir, "a/nested-child")],
        { cwd: workRoot, packageRoot: fakePkgA },
      );
      expect(cycleRun.exitCode).toBe(2);
      expect(cycleRun.stdout).toBe("");
      expect(cycleRun.stderr).toMatch(/^error: failed to resolve path /);
    } finally {
      rmSync(workRoot, { recursive: true, force: true });
    }
  });

  it("Scenario 8: runs f10 check and f10 render -o on a .ts module evaluating formatNumber at top level via 'f10-engine'", () => {
    const dir = mkdtempSync(join(tmpdir(), "f10-cli-top-level-fmt-"));
    try {
      mkdirSync(join(dir, "node_modules"), { recursive: true });
      symlinkSync(REPO_ROOT, join(dir, "node_modules/f10-engine"), "dir");

      writeFileSync(
        join(dir, "report.ts"),
        makeTopLevelFormatterReportSource(
          `formatNumber(1234.56, "\${:,.1f}M")`,
          `formatSignedDelta(38, "\${:(,.0f}M")`,
        ),
        "utf8",
      );
      writeFileSync(
        join(dir, "expected-literal.ts"),
        makeTopLevelFormatterReportSource(`"$1,234.6M"`, `"+$38M"`),
        "utf8",
      );
      writeFileSync(
        join(dir, "different-literal.ts"),
        makeTopLevelFormatterReportSource(`"$0.0M"`, `"$0M"`),
        "utf8",
      );

      const checkRun = spawnBin(["check", "report.ts"], { cwd: dir });
      expect(checkRun.stderr).toBe("");
      expect(checkRun.status).toBe(0);
      expect(checkRun.stdout.toString("utf8")).toContain("Emit PDF: ok");

      const renderRun = spawnBin(["render", "report.ts", "-o", "out/report.pdf"], { cwd: dir });
      expect(renderRun.stderr).toBe("");
      expect(renderRun.status).toBe(0);

      const expectedRun = spawnBin(["render", "expected-literal.ts", "-o", "-"], { cwd: dir });
      expect(expectedRun.stderr).toContain("Wrote stdout");
      expect(expectedRun.status).toBe(0);

      const differentRun = spawnBin(["render", "different-literal.ts", "-o", "-"], { cwd: dir });
      expect(differentRun.status).toBe(0);

      const renderedBytes = readFileSync(join(dir, "out/report.pdf"));
      expect(pdfHeaderOf(new Uint8Array(renderedBytes))).toBe(PDF_HEADER);
      expect(Buffer.compare(renderedBytes, expectedRun.stdout)).toBe(0);
      expect(Buffer.compare(renderedBytes, differentRun.stdout)).not.toBe(0);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("Scenario 9: compiles and renders a variable font end-to-end via unified CLI --font (file and dir)", async () => {
    const dir = mkdtempSync(join(tmpdir(), "f10-cli-variable-font-"));
    try {
      const varFontDir = join(dir, "var-fonts");
      mkdirSync(varFontDir, { recursive: true });
      const varFontPath = join(varFontDir, "TestVariableSans.ttf");
      writeFileSync(varFontPath, buildSyntheticVariableFont());

      const varSpec = document({
        metadata: { title: "Variable CLI Report" },
        defaultPageSize: { width: 420, height: 220 },
        themes: {
          light: theme({
            colors: { canvas: "#FFFFFF", ink: "#0F172A" },
            fonts: { sans: [DEFAULT_SYNTHETIC_VARIABLE_FAMILY] },
            textStyles: {
              body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
              bold: { fontRole: "sans", size: 14, weight: 700, leading: 18, color: "ink" },
            },
          }),
        },
        defaultTheme: "light",
        pages: [
          page(
            { id: "p1", fill: "canvas" },
            box(
              { padding: 16 },
              stack({ gap: 8 }, [
                text("bold", "Variable Heading 700"),
                text("body", "Variable Body 400"),
              ]),
            ),
          ),
        ],
      });
      const specPath = join(dir, "variable.json");
      writeFileSync(
        specPath,
        JSON.stringify(builtDocument({ spec: varSpec, bundledLatin: false }), null, 2),
        "utf8",
      );

      // 1. `--font <file>` via `f10 check` and `f10 render`.
      const checkFile = await captureCli(["check", specPath, "--font", varFontPath], { cwd: dir });
      expect(checkFile.exitCode).toBe(0);
      expect(checkFile.stderr).toBe("");
      expect(checkFile.stdout).toContain("Emit PDF: ok");

      const outByFile = join(dir, "out-file.pdf");
      const renderFile = await captureCli(
        ["render", specPath, "--font", varFontPath, "-o", outByFile],
        { cwd: dir },
      );
      expect(renderFile.exitCode).toBe(0);
      expect(renderFile.stderr).toBe("");
      const pdfByFile = new Uint8Array(readFileSync(outByFile));
      expect(pdfHeaderOf(pdfByFile)).toBe(PDF_HEADER);

      // 2. `--font <dir>` via `f10 check` and `f10 render` (real bin subprocess).
      const checkDir = spawnBin(["check", specPath, "--font", varFontDir], {
        cwd: dir,
      });
      expect(checkDir.status).toBe(0);
      expect(checkDir.stderr).toBe("");
      expect(checkDir.stdout.toString("utf8")).toContain("Emit PDF: ok");

      const outByDir = join(dir, "out-dir.pdf");
      const renderDir = spawnBin(["render", specPath, "--font", varFontDir, "-o", outByDir], {
        cwd: dir,
      });
      expect(renderDir.status).toBe(0);
      expect(renderDir.stderr).toBe("");
      const pdfByDir = new Uint8Array(readFileSync(outByDir));
      expect(pdfHeaderOf(pdfByDir)).toBe(PDF_HEADER);
      expect(Buffer.compare(Buffer.from(pdfByFile), Buffer.from(pdfByDir))).toBe(0);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe("PPTX render CLI: format resolution, --font-map, conflicts, stdout streaming, and exit codes", () => {
  it("resolves PPTX/PDF format from extension or -f override, emits deterministic ZIPs, and streams to stdout", async () => {
    using compiledClean = compile(makeCleanSpec());
    const expectedCleanPptx = compiledClean.emitPptx();
    const expectedCleanPdf = compiledClean.emitPdf();

    using compiledSingle = compile(makeSingleSlideSpec());
    const expectedSinglePptx = compiledSingle.emitPptx();

    // 1. Auto-detected .pptx extension (creates missing parent directories).
    const autoOut = join(fixtureDir, "pptx-out/deck.pptx");
    const autoRun = await captureCli(["render", "clean.json", "-o", "pptx-out/deck.pptx"]);
    expect(autoRun.exitCode, autoRun.stderr).toBe(0);
    expect(autoRun.stderr).toBe("");
    expect(autoRun.stdout).toBe(
      `Wrote PPTX pptx-out/deck.pptx (${expectedCleanPptx.byteLength} bytes, 2 slides)\n`,
    );
    const autoBytes = new Uint8Array(readFileSync(autoOut));
    expect(autoBytes).toEqual(expectedCleanPptx);
    const autoZip = parseZip(autoBytes);
    expect(autoZip.entryNames()).toContain("ppt/slides/slide1.xml");
    expect(autoZip.entryNames()).toContain("ppt/slides/slide2.xml");
    expect(autoZip.readText("ppt/slides/slide1.xml")).toContain('typeface="Instrument Sans"');

    // 2. Case-insensitive .PPTX auto-detection + singular "1 slide" wording.
    const upperOut = join(fixtureDir, "pptx-out/SINGLE.PPTX");
    const upperRun = await captureCli([
      "render",
      "single-slide.json",
      "-o",
      "pptx-out/SINGLE.PPTX",
    ]);
    expect(upperRun.exitCode, upperRun.stderr).toBe(0);
    expect(upperRun.stderr).toBe("");
    expect(upperRun.stdout).toBe(
      `Wrote PPTX pptx-out/SINGLE.PPTX (${expectedSinglePptx.byteLength} bytes, 1 slide)\n`,
    );
    expect(new Uint8Array(readFileSync(upperOut))).toEqual(expectedSinglePptx);

    // 3. Explicit -f pptx overrides non-.pptx extension.
    const binOut = join(fixtureDir, "pptx-out/deck.bin");
    const binRun = await captureCli([
      "render",
      "clean.json",
      "-f",
      "pptx",
      "-o",
      "pptx-out/deck.bin",
    ]);
    expect(binRun.exitCode, binRun.stderr).toBe(0);
    expect(binRun.stderr).toBe("");
    expect(binRun.stdout).toBe(
      `Wrote PPTX pptx-out/deck.bin (${expectedCleanPptx.byteLength} bytes, 2 slides)\n`,
    );
    expect(new Uint8Array(readFileSync(binOut))).toEqual(expectedCleanPptx);

    // 4. Explicit -f pdf overrides .pptx extension and keeps strict PDF status line unchanged.
    const pdfOverrideOut = join(fixtureDir, "pptx-out/actually-pdf.pptx");
    const pdfOverrideRun = await captureCli([
      "render",
      "clean.json",
      "-f",
      "pdf",
      "-o",
      "pptx-out/actually-pdf.pptx",
    ]);
    expect(pdfOverrideRun.exitCode, pdfOverrideRun.stderr).toBe(0);
    expect(pdfOverrideRun.stderr).toBe("");
    expect(pdfOverrideRun.stdout).toBe(
      `Wrote pptx-out/actually-pdf.pptx (${expectedCleanPdf.byteLength} bytes, 2 pages)\n`,
    );
    const pdfOverrideBytes = new Uint8Array(readFileSync(pdfOverrideOut));
    expect(pdfHeaderOf(pdfOverrideBytes)).toBe(PDF_HEADER);
    expect(pdfOverrideBytes).toEqual(expectedCleanPdf);

    // 5. Stdout streaming with -o - -f pptx writes pure ZIP bytes to stdout and status to stderr.
    const stdoutRun = await captureCli(["render", "clean.json", "-o", "-", "-f", "pptx"]);
    expect(stdoutRun.exitCode, stdoutRun.stderr).toBe(0);
    expect(stdoutRun.stdout).toBe("");
    expect(stdoutRun.stderr).toBe(
      `Wrote PPTX stdout (${expectedCleanPptx.byteLength} bytes, 2 slides)\n`,
    );
    expect(new Uint8Array(stdoutRun.stdoutBytes)).toEqual(expectedCleanPptx);

    // 6. Real subprocess verification via dist/node/bin.js for both file and stdout PPTX output.
    const subprocFileOut = join(fixtureDir, "pptx-out/subproc.pptx");
    const subprocFile = spawnBin(["render", "clean.json", "-o", "pptx-out/subproc.pptx"]);
    expect(subprocFile.status, subprocFile.stderr).toBe(0);
    expect(subprocFile.stderr).toBe("");
    expect(subprocFile.stdout.toString("utf8")).toBe(
      `Wrote PPTX pptx-out/subproc.pptx (${expectedCleanPptx.byteLength} bytes, 2 slides)\n`,
    );
    expect(new Uint8Array(readFileSync(subprocFileOut))).toEqual(expectedCleanPptx);

    const subprocStdout = spawnBin(["render", "clean.json", "-o", "-", "-f", "pptx"]);
    expect(subprocStdout.status, subprocStdout.stderr).toBe(0);
    expect(subprocStdout.stderr).toBe(
      `Wrote PPTX stdout (${expectedCleanPptx.byteLength} bytes, 2 slides)\n`,
    );
    expect(new Uint8Array(subprocStdout.stdout)).toEqual(expectedCleanPptx);
  });

  it("applies repeatable --font-map (including '=' in values and prototype keys) into emitted slide/theme XML", async () => {
    using compiledSingle = compile(makeSingleSlideSpec());
    const expectedMapped = compiledSingle.emitPptx({
      fontMap: {
        "Instrument Sans": "Arial",
        "JetBrains Mono": "Consolas=Custom",
      },
    });

    const mappedOut = join(fixtureDir, "pptx-out/mapped.pptx");
    const mappedRun = await captureCli([
      "render",
      "single-slide.json",
      "-o",
      "pptx-out/mapped.pptx",
      "--font-map",
      "Instrument Sans=Arial",
      "--font-map",
      "JetBrains Mono=Consolas=Custom",
    ]);
    expect(mappedRun.exitCode, mappedRun.stderr).toBe(0);
    expect(mappedRun.stderr).toBe("");
    expect(mappedRun.stdout).toBe(
      `Wrote PPTX pptx-out/mapped.pptx (${expectedMapped.byteLength} bytes, 1 slide)\n`,
    );

    const mappedBytes = new Uint8Array(readFileSync(mappedOut));
    expect(mappedBytes).toEqual(expectedMapped);

    const zip = parseZip(mappedBytes);
    const slide1Xml = zip.readText("ppt/slides/slide1.xml");
    const theme1Xml = zip.readText("ppt/theme/theme1.xml");
    expect(slide1Xml).toContain('typeface="Arial"');
    expect(slide1Xml).toContain('typeface="Consolas=Custom"');
    expect(slide1Xml).not.toContain('typeface="Instrument Sans"');
    expect(slide1Xml).not.toContain('typeface="JetBrains Mono"');
    expect(theme1Xml).toContain('typeface="Arial"');
    expect(theme1Xml).not.toContain('typeface="Instrument Sans"');

    // Prototype-name keys in --font-map pass through safely without mutating Object.prototype.
    const protoOut = join(fixtureDir, "pptx-out/proto-keys.pptx");
    const protoRun = await captureCli([
      "render",
      "single-slide.json",
      "-o",
      "pptx-out/proto-keys.pptx",
      "--font-map",
      "__proto__=Arial",
      "--font-map",
      "toString=Calibri",
    ]);
    expect(protoRun.exitCode, protoRun.stderr).toBe(0);
    expect(protoRun.stderr).toBe("");
    expect(existsSync(protoOut)).toBe(true);
    expect(parseZip(new Uint8Array(readFileSync(protoOut))).entryNames()).toContain(
      "ppt/slides/slide1.xml",
    );
  });

  it("enforces exit 1 on EMIT_BLOCKED and exit 2 on mixed-size, invalid --font-map, flag conflicts, and I/O errors without touching disk", async () => {
    // 1. Overflowing doc -> exit 1 with EMIT_BLOCKED + diagnostics; never creates dirs or overwrites existing file.
    const blockedDir = join(fixtureDir, "pptx-blocked-dir");
    const blockedRun = await captureCli([
      "render",
      "overflow.json",
      "-o",
      "pptx-blocked-dir/out.pptx",
    ]);
    expect(blockedRun.exitCode).toBe(1);
    expect(blockedRun.stdout).toBe("");
    expect(blockedRun.stdoutBytes.byteLength).toBe(0);
    expect(blockedRun.stderr).toContain("error[EMIT_BLOCKED]: cannot emit PPTX:");
    expect(blockedRun.stderr).toContain("`OVERFLOW`");
    expect(existsSync(blockedDir)).toBe(false);

    const sentinelOut = join(fixtureDir, "sentinel.pptx");
    writeFileSync(sentinelOut, "PPTX-SENTINEL-UNMODIFIED", "utf8");
    const sentinelRun = await captureCli(["render", "overflow.json", "-o", "sentinel.pptx"]);
    expect(sentinelRun.exitCode).toBe(1);
    expect(sentinelRun.stderr).toContain("error[EMIT_BLOCKED]:");
    expect(readFileSync(sentinelOut, "utf8")).toBe("PPTX-SENTINEL-UNMODIFIED");

    // 2. Mixed page sizes -> exit 2 with PPTX_EMIT_FAILED and zero disk writes.
    const mixedDir = join(fixtureDir, "pptx-mixed-dir");
    const mixedRun = await captureCli([
      "render",
      "mixed-size.json",
      "-o",
      "pptx-mixed-dir/out.pptx",
    ]);
    expect(mixedRun.exitCode).toBe(2);
    expect(mixedRun.stdout).toBe("");
    expect(mixedRun.stderr).toContain("error[PPTX_EMIT_FAILED]:");
    expect(existsSync(mixedDir)).toBe(false);

    // 3. Case-insensitive duplicate and control char --font-map -> f10-core INVALID_PPTX_OPTIONS, exit 2, zero disk writes.
    const coreInvalidDir = join(fixtureDir, "pptx-core-invalid-dir");
    for (const args of [
      [
        "render",
        "clean.json",
        "-o",
        "pptx-core-invalid-dir/dup-case.pptx",
        "--font-map",
        "Instrument Sans=Arial",
        "--font-map",
        "instrument sans=Calibri",
      ],
      [
        "render",
        "clean.json",
        "-o",
        "pptx-core-invalid-dir/ctrl.pptx",
        "--font-map",
        "Instrument Sans=Ari\nal",
      ],
    ]) {
      const res = await captureCli(args);
      expect(res.exitCode, `expected exit 2 for ${args.join(" ")}`).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toContain("error[INVALID_PPTX_OPTIONS]:");
    }
    expect(existsSync(coreInvalidDir)).toBe(false);

    // 4. CLI usage errors (conflicting flags, malformed/exact-duplicate --font-map) -> exit 2, zero disk writes.
    const usageErrDir = join(fixtureDir, "pptx-usage-err-dir");
    const usageCases: readonly (readonly string[])[] = [
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "--debug"],
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "-p", "1"],
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "--wrappers", "expanded"],
      ["render", "clean.json", "-f", "pptx", "-o", "pptx-usage-err-dir/a.bin", "--debug"],
      ["render", "clean.json", "-f", "pptx", "-o", "pptx-usage-err-dir/a.bin", "-p", "1"],
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "--font-dir", "fonts"],
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "--no-bundled-fonts"],
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "--base-dir", "."],
      [
        "render",
        "clean.json",
        "-o",
        "pptx-usage-err-dir/a.pdf",
        "--font-map",
        "Instrument Sans=Arial",
      ],
      [
        "render",
        "clean.json",
        "-f",
        "pdf",
        "-o",
        "pptx-usage-err-dir/a.pptx",
        "--font-map",
        "Instrument Sans=Arial",
      ],
      ["render", "clean.json", "-o", "-", "--font-map", "Instrument Sans=Arial"],
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "--font-map", "no-equals"],
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "--font-map", "=Arial"],
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "--font-map", "   =Arial"],
      ["render", "clean.json", "-o", "pptx-usage-err-dir/a.pptx", "--font-map", "Instrument Sans="],
      [
        "render",
        "clean.json",
        "-o",
        "pptx-usage-err-dir/a.pptx",
        "--font-map",
        "Instrument Sans=   ",
      ],
      [
        "render",
        "clean.json",
        "-o",
        "pptx-usage-err-dir/a.pptx",
        "--font-map",
        "Instrument Sans=Arial",
        "--font-map",
        "Instrument Sans=Calibri",
      ],
      [
        "render",
        "clean.json",
        "-o",
        "pptx-usage-err-dir/a.pptx",
        "--font-map",
        "__proto__=Arial",
        "--font-map",
        "__proto__=Calibri",
      ],
    ];
    for (const args of usageCases) {
      const res = await captureCli(args);
      expect(res.exitCode, `expected exit 2 for ${args.join(" ")}`).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toMatch(/^error: /);
    }
    expect(existsSync(usageErrDir)).toBe(false);

    // 5. Unwritable PPTX destination -> exit 2 with CliIoError.
    const unwritableRun = await captureCli(["render", "clean.json", "-o", "clean.json/out.pptx"]);
    expect(unwritableRun.exitCode).toBe(2);
    expect(unwritableRun.stdout).toBe("");
    expect(unwritableRun.stderr).toMatch(/^error: /);

    // 6. Deterministic WASM handle disposal across all PPTX render paths.
    const fontDisposeSpy = vi.spyOn(FontSet.prototype, "dispose");
    const docDisposeSpy = vi.spyOn(CompiledDocument.prototype, "dispose");
    try {
      const disposeCases: readonly (readonly [readonly string[], number])[] = [
        [["render", "clean.json", "-o", "pptx-out/dispose-ok.pptx"], 0],
        [["render", "overflow.json", "-o", "pptx-out/dispose-blocked.pptx"], 1],
        [["render", "mixed-size.json", "-o", "pptx-out/dispose-mixed.pptx"], 2],
        [
          [
            "render",
            "clean.json",
            "-o",
            "pptx-out/dispose-bad-opt.pptx",
            "--font-map",
            "Instrument Sans=Arial",
            "--font-map",
            "instrument sans=Calibri",
          ],
          2,
        ],
      ];
      for (const [args, expectedCode] of disposeCases) {
        fontDisposeSpy.mockClear();
        docDisposeSpy.mockClear();
        const res = await captureCli(args);
        expect(res.exitCode).toBe(expectedCode);
        expect(fontDisposeSpy).toHaveBeenCalledTimes(1);
        expect(docDisposeSpy).toHaveBeenCalledTimes(1);
      }
    } finally {
      fontDisposeSpy.mockRestore();
      docDisposeSpy.mockRestore();
    }
  });
});

describe("Scenario 13: Advisory CONNECTOR_COLLISION warnings in f10 check and f10 render", () => {
  it("exits 0 on warning-only check/render (PDF, PPTX, --debug) and exits 1 when paired with OVERFLOW", async () => {
    const warnTheme = theme({
      colors: { ink: "#111827", surface: "#f3f4f6" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
    });
    const warnOnlySpec = document({
      metadata: { title: "CLI Warning Diagram" },
      defaultPageSize: { width: 360, height: 140 },
      themes: { light: warnTheme },
      defaultTheme: "light",
      pages: [
        page(
          { id: "diag-warn" },
          diagram(
            {
              label: "cli-diag",
              connectors: [
                edge({
                  from: port("a", "right"),
                  to: port("b", "left"),
                  stroke: { weight: 1, color: "ink" },
                }),
              ],
            },
            box(
              { padding: 20 },
              row({ gap: 30 }, [
                box({ anchor: "a", width: 60, height: 30, fill: "surface" }),
                box({ anchor: "blocker", width: 60, height: 30, fill: "surface" }),
                box({ anchor: "b", width: 60, height: 30, fill: "surface" }),
              ]),
            ),
          ),
        ),
      ],
    });
    const pairedSpec = document({
      metadata: { title: "CLI Mixed Diagram" },
      defaultPageSize: { width: 360, height: 140 },
      themes: { light: warnTheme },
      defaultTheme: "light",
      pages: [
        page(
          { id: "diag-mixed" },
          diagram(
            {
              label: "cli-mixed",
              connectors: [
                edge({
                  from: port("a", "right"),
                  to: port("b", "left"),
                  stroke: { weight: 1, color: "ink" },
                  labels: connectorLabel(
                    { offset: { y: -200 } },
                    box({ width: 30, height: 16 }, text("body", "OOB")),
                  ),
                }),
              ],
            },
            box(
              { padding: 20 },
              row({ gap: 30 }, [
                box({ anchor: "a", width: 60, height: 30, fill: "surface" }),
                box({ anchor: "blocker", width: 60, height: 30, fill: "surface" }),
                box({ anchor: "b", width: 60, height: 30, fill: "surface" }),
              ]),
            ),
          ),
        ),
      ],
    });

    const warnFile = join(fixtureDir, "diagram-warn.json");
    const pairedFile = join(fixtureDir, "diagram-mixed.json");
    writeFileSync(warnFile, JSON.stringify(warnOnlySpec), "utf8");
    writeFileSync(pairedFile, JSON.stringify(pairedSpec), "utf8");

    // 1. Warning-only `f10 check` across layout, summary, and json formats all exit 0.
    const checkLayout = await captureCli(["check", "diagram-warn.json", "-f", "layout"]);
    expect(checkLayout.exitCode, checkLayout.stderr).toBe(0);
    expect(checkLayout.stdout).toContain("CONNECTOR_COLLISION");
    expect(checkLayout.stdout).toContain("| connectors: 1 | anchors: 3 | collisions: 1");

    const checkSummary = await captureCli(["check", "diagram-warn.json", "-f", "summary"]);
    expect(checkSummary.exitCode, checkSummary.stderr).toBe(0);
    expect(checkSummary.stdout).toContain("Errors: 0 | Warnings: 1 | Emit PDF: ok");
    expect(checkSummary.stdout).toContain("Codes: CONNECTOR_COLLISION=1");

    const checkJson = await captureCli(["check", "diagram-warn.json", "-f", "json"]);
    expect(checkJson.exitCode, checkJson.stderr).toBe(0);
    const parsedCheck = parseCheckJsonOutput(checkJson.stdout);
    expect(parsedCheck.summary.errorCount).toBe(0);
    expect(parsedCheck.summary.warningCount).toBe(1);
    expect(parsedCheck.summary.canEmitPdf).toBe(true);
    expect(parsedCheck.summary.diagnosticsByCode).toEqual({ CONNECTOR_COLLISION: 1 });
    expect(parsedCheck.diagnostics).toHaveLength(1);
    expect(parsedCheck.diagnostics[0]?.code).toBe("CONNECTOR_COLLISION");
    expect(parsedCheck.diagnostics[0]?.severity).toBe("warning");

    // 2. Warning-only `f10 render` writes valid PDF, PPTX, and --debug PDF with exit 0.
    const outPdf = join(fixtureDir, "warn-out/doc.pdf");
    const outPptx = join(fixtureDir, "warn-out/doc.pptx");
    const outDebug = join(fixtureDir, "warn-out/debug.pdf");
    const renderPdf = await captureCli(["render", "diagram-warn.json", "-o", "warn-out/doc.pdf"]);
    expect(renderPdf.exitCode, renderPdf.stderr).toBe(0);
    expect(readFileSync(outPdf).subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");

    const renderPptx = await captureCli(["render", "diagram-warn.json", "-o", "warn-out/doc.pptx"]);
    expect(renderPptx.exitCode, renderPptx.stderr).toBe(0);
    expect(parseZip(new Uint8Array(readFileSync(outPptx))).entryNames()).toContain(
      "ppt/slides/slide1.xml",
    );

    const renderDebug = await captureCli([
      "render",
      "diagram-warn.json",
      "--debug",
      "-o",
      "warn-out/debug.pdf",
    ]);
    expect(renderDebug.exitCode, renderDebug.stderr).toBe(0);
    expect(renderDebug.stdout).toContain("0 errors, 1 warning");
    expect(readFileSync(outDebug).subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");

    // 3. Paired CONNECTOR_COLLISION + OVERFLOW exits 1 on check and fails strict render with EMIT_BLOCKED.
    const mixedCheck = await captureCli(["check", "diagram-mixed.json", "-f", "json"]);
    expect(mixedCheck.exitCode).toBe(1);
    const mixedParsed = parseCheckJsonOutput(mixedCheck.stdout);
    expect(mixedParsed.summary.errorCount).toBe(1);
    expect(mixedParsed.summary.warningCount).toBe(1);
    expect(mixedParsed.summary.canEmitPdf).toBe(false);

    const blockedPdf = join(fixtureDir, "warn-out/blocked.pdf");
    const mixedRender = await captureCli([
      "render",
      "diagram-mixed.json",
      "-o",
      "warn-out/blocked.pdf",
    ]);
    expect(mixedRender.exitCode).toBe(1);
    expect(mixedRender.stderr).toContain("error[EMIT_BLOCKED]:");
    expect(existsSync(blockedPdf)).toBe(false);
  });
});

function assertZeroListeners(stream: Writable): void {
  expect(stream.listenerCount("drain")).toBe(0);
  expect(stream.listenerCount("error")).toBe(0);
  expect(stream.listenerCount("close")).toBe(0);
}

describe("writeStreamChunk stream close and listener cleanup", () => {
  it("settles pending writes and detaches all listeners on clean destroy() under backpressure", async () => {
    for (const policy of ["reject", "absorb"] as const) {
      const stream = new Writable({
        highWaterMark: 1,
        write(_chunk, _encoding, _callback) {
          // Intentionally hold callback to simulate stalled backpressured sink.
        },
      });
      const pending = writeStreamChunk(stream, "payload", policy);
      stream.destroy();

      if (policy === "reject") {
        await expect(pending).rejects.toThrow("stream closed before write completed");
      } else {
        await expect(pending).resolves.toBeUndefined();
      }
      assertZeroListeners(stream);
    }
  });

  it("settles cleanly when write callback finishes without drain and stream closes", async () => {
    for (const policy of ["reject", "absorb"] as const) {
      const stream = new Writable({
        highWaterMark: 1,
        write(_chunk, _encoding, callback) {
          queueMicrotask(() => {
            callback();
          });
        },
      });
      // Prevent automatic drain flush by overriding write to return false while calling cb.
      stream.write = (_chunk: unknown, cb?: unknown): boolean => {
        if (typeof cb === "function") {
          queueMicrotask(() => {
            Reflect.apply(cb, stream, [null]);
            stream.emit("close");
          });
        }
        return false;
      };

      const pending = writeStreamChunk(stream, "payload", policy);
      if (policy === "reject") {
        await expect(pending).rejects.toThrow("stream closed before write completed");
      } else {
        await expect(pending).resolves.toBeUndefined();
      }
      assertZeroListeners(stream);
    }
  });

  it("preserves stream error on destroy(err) under backpressure with zero leaked listeners", async () => {
    for (const policy of ["reject", "absorb"] as const) {
      const boom = new Error("broken pipe");
      const stream = new Writable({
        highWaterMark: 1,
        write(_chunk, _encoding, _callback) {
          // Hold pending write until destroy(boom).
        },
      });
      const pending = writeStreamChunk(stream, "payload", policy);
      stream.destroy(boom);

      if (policy === "reject") {
        await expect(pending).rejects.toBe(boom);
      } else {
        await expect(pending).resolves.toBeUndefined();
      }
      assertZeroListeners(stream);
    }
  });

  it("handles synchronous close inside write() cleanly for completed, backpressured, incomplete, and throwing writes", async () => {
    // 1. Synchronous cb(null) + synchronous close returning true resolves cleanly.
    for (const policy of ["reject", "absorb"] as const) {
      const stream = new Writable({
        write(_c, _e, cb) {
          cb();
        },
      });
      stream.write = (_chunk: unknown, cb?: unknown): boolean => {
        if (typeof cb === "function") {
          Reflect.apply(cb, stream, [null]);
        }
        stream.emit("close");
        return true;
      };
      await expect(writeStreamChunk(stream, "ok", policy)).resolves.toBeUndefined();
      assertZeroListeners(stream);
    }

    // 2. Synchronous cb(null) + synchronous close returning false (needs drain) settles per policy.
    for (const policy of ["reject", "absorb"] as const) {
      const stream = new Writable({
        write(_c, _e, cb) {
          cb();
        },
      });
      stream.write = (_chunk: unknown, cb?: unknown): boolean => {
        if (typeof cb === "function") {
          Reflect.apply(cb, stream, [null]);
        }
        stream.emit("close");
        return false;
      };
      const pending = writeStreamChunk(stream, "needs-drain", policy);
      if (policy === "reject") {
        await expect(pending).rejects.toThrow("stream closed before write completed");
      } else {
        await expect(pending).resolves.toBeUndefined();
      }
      assertZeroListeners(stream);
    }

    // 3. Synchronous close without cb settles per policy (both true and false returns).
    for (const retVal of [true, false]) {
      for (const policy of ["reject", "absorb"] as const) {
        const stream = new Writable({
          write(_c, _e, cb) {
            cb();
          },
        });
        stream.write = (): boolean => {
          stream.emit("close");
          return retVal;
        };
        const pending = writeStreamChunk(stream, "no-cb", policy);
        if (policy === "reject") {
          await expect(pending).rejects.toThrow("stream closed before write completed");
        } else {
          await expect(pending).resolves.toBeUndefined();
        }
        assertZeroListeners(stream);
      }
    }

    // 4. Synchronous close followed by synchronous write() throw preserves the thrown error.
    for (const policy of ["reject", "absorb"] as const) {
      const boom = new Error("sync write throw");
      const stream = new Writable({
        write(_c, _e, cb) {
          cb();
        },
      });
      stream.write = (): boolean => {
        stream.emit("close");
        throw boom;
      };
      const pending = writeStreamChunk(stream, "throws", policy);
      if (policy === "reject") {
        await expect(pending).rejects.toBe(boom);
      } else {
        await expect(pending).resolves.toBeUndefined();
      }
      assertZeroListeners(stream);
    }
  });

  it("detaches all listeners after cb(err) + error/close and after normal backpressure drain", async () => {
    // 1. cb(err) followed by error + close preserves err and leaves zero listeners.
    for (const policy of ["reject", "absorb"] as const) {
      const err = new Error("write callback error");
      const stream = new Writable({
        write(_chunk, _encoding, callback) {
          queueMicrotask(() => {
            callback(err);
          });
        },
      });
      const pending = writeStreamChunk(stream, "bad", policy);
      if (policy === "reject") {
        await expect(pending).rejects.toBe(err);
      } else {
        await expect(pending).resolves.toBeUndefined();
      }
      await new Promise<void>((r) => {
        setImmediate(r);
      });
      assertZeroListeners(stream);
    }

    // 2. cb(err) followed only by close (no error event) still detaches all listeners.
    for (const policy of ["reject", "absorb"] as const) {
      const err = new Error("callback-only error");
      const stream = new Writable({
        write(_c, _e, cb) {
          cb();
        },
      });
      stream.write = (_chunk: unknown, cb?: unknown): boolean => {
        if (typeof cb === "function") {
          queueMicrotask(() => {
            Reflect.apply(cb, stream, [err]);
            stream.emit("close");
          });
        }
        return false;
      };
      const pending = writeStreamChunk(stream, "bad", policy);
      if (policy === "reject") {
        await expect(pending).rejects.toBe(err);
      } else {
        await expect(pending).resolves.toBeUndefined();
      }
      await new Promise<void>((r) => {
        setImmediate(r);
      });
      assertZeroListeners(stream);
    }

    // 3. Normal backpressure + drain resolves cleanly with zero remaining listeners.
    let finishWrite: (() => void) | undefined;
    const stream = new Writable({
      highWaterMark: 1,
      write(_chunk, _encoding, callback) {
        finishWrite = () => {
          callback();
        };
      },
    });
    const pending = writeStreamChunk(stream, "backpressured", "reject");
    expect(finishWrite).toBeDefined();
    finishWrite?.();
    await expect(pending).resolves.toBeUndefined();
    assertZeroListeners(stream);
  });
});
