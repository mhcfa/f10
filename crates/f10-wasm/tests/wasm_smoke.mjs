import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { after, before, describe, test } from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";
import vm from "node:vm";

const WORKSPACE_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../../..",
);

let tempRoot = null;
let defaultPkgDir = null;
let minimalPkgDir = null;
let oracleDir = null;
let defaultMod = null;
let defaultWasmExports = null;
let minimalMod = null;

function runChecked(command, args) {
  execFileSync(command, args, {
    cwd: WORKSPACE_ROOT,
    stdio: "pipe",
  });
}

async function loadWasmModule(pkgDir) {
  const jsPath = path.join(pkgDir, "f10_wasm.js");
  const wasmPath = path.join(pkgDir, "f10_wasm_bg.wasm");
  const mod = await import(pathToFileURL(jsPath).href);
  const wasmBytes = fs.readFileSync(wasmPath);
  const wasmExports = mod.initSync({ module: wasmBytes });
  return { mod, wasmExports };
}

function readOracleBytes(...segments) {
  return new Uint8Array(fs.readFileSync(path.join(oracleDir, ...segments)));
}

function readOracleUtf8(...segments) {
  return fs.readFileSync(path.join(oracleDir, ...segments), "utf8");
}

function readTargetFeatures(wasmBytes) {
  const wasmModule = new WebAssembly.Module(wasmBytes);
  const sections = WebAssembly.Module.customSections(
    wasmModule,
    "target_features",
  );
  const features = [];
  const decoder = new TextDecoder();
  for (const buf of sections) {
    const bytes = new Uint8Array(buf);
    let offset = 0;
    const readUleb128 = () => {
      let result = 0;
      let shift = 0;
      while (offset < bytes.length) {
        const byte = bytes[offset++];
        result |= (byte & 0x7f) << shift;
        if ((byte & 0x80) === 0) {
          return result >>> 0;
        }
        shift += 7;
      }
      throw new Error("truncated LEB128 in target_features section");
    };
    const count = readUleb128();
    for (let i = 0; i < count; i += 1) {
      const prefix = String.fromCharCode(bytes[offset++]);
      const len = readUleb128();
      const name = decoder.decode(bytes.subarray(offset, offset + len));
      offset += len;
      features.push({ prefix, name });
    }
  }
  return features;
}

function assertBytesEqual(actual, expected, label) {
  assert.ok(actual instanceof Uint8Array, `${label}: expected Uint8Array`);
  assert.strictEqual(
    Buffer.compare(Buffer.from(actual), Buffer.from(expected)),
    0,
    `${label}: byte mismatch (actual=${actual.byteLength}B, expected=${expected.byteLength}B)`,
  );
}

function assertF10Error(fn, expectedCode, expectedAstPath = undefined) {
  let caught = null;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  assert.ok(caught !== null, `expected F10Error(${expectedCode}) to be thrown`);
  assert.ok(
    caught instanceof Error,
    `expected Error instance, got ${Object.prototype.toString.call(caught)}`,
  );
  assert.strictEqual(caught.name, "F10Error");
  assert.strictEqual(typeof caught.message, "string");
  assert.ok(caught.message.length > 0, "expected non-empty error message");
  assert.strictEqual(caught.code, expectedCode);
  if (expectedAstPath === undefined) {
    assert.strictEqual(caught.astPath, undefined);
    assert.strictEqual(
      Object.hasOwn(caught, "astPath"),
      false,
      "astPath property must be omitted when None",
    );
  } else {
    assert.strictEqual(caught.astPath, expectedAstPath);
  }
}

class ThrowingLengthUint8Array extends Uint8Array {
  get length() {
    throw new Error("overridden subclass length getter should not be called");
  }
}

function makeDetachedUint8Array() {
  const ab = new ArrayBuffer(8);
  const view = new Uint8Array(ab);
  ab.transfer();
  return view;
}

function makeDetachedWithFakeLength() {
  const view = makeDetachedUint8Array();
  Object.defineProperty(view, "length", { value: 4 });
  return view;
}

function makeResizedOobFixedUint8Array() {
  const rab = new ArrayBuffer(16, { maxByteLength: 32 });
  const view = new Uint8Array(rab, 8, 4);
  rab.resize(10);
  return view;
}

function makeResizedOobTrackingUint8Array() {
  const rab = new ArrayBuffer(16, { maxByteLength: 32 });
  const view = new Uint8Array(rab, 8);
  rab.resize(4);
  return view;
}

function makeResizedOobWithFakeLength() {
  const view = makeResizedOobTrackingUint8Array();
  Object.defineProperty(view, "length", { value: 4 });
  return view;
}

function makeValidZeroResizableUint8Array() {
  const rab = new ArrayBuffer(16, { maxByteLength: 32 });
  const view = new Uint8Array(rab);
  rab.resize(0);
  return view;
}

function copyIntoSharedArrayBufferSubarray(srcBytes) {
  const sab = new SharedArrayBuffer(srcBytes.byteLength + 16);
  const full = new Uint8Array(sab);
  full.set(srcBytes, 8);
  return full.subarray(8, 8 + srcBytes.byteLength);
}

function copyIntoCrossRealmUint8Array(srcBytes) {
  const target = vm.runInNewContext(`new Uint8Array(${srcBytes.byteLength})`);
  target.set(srcBytes);
  return target;
}

function makeWithOverriddenLength(srcBytes, fakeLength) {
  const copy = new Uint8Array(srcBytes);
  Object.defineProperty(copy, "length", { value: fakeLength });
  return copy;
}

function makeWithThrowingLengthGetter(srcBytes) {
  const copy = new Uint8Array(srcBytes);
  Object.defineProperty(copy, "length", {
    get() {
      throw new Error("overridden instance length getter should not be called");
    },
  });
  return copy;
}

function makeInvalidByteInputs() {
  return [
    [1, 2, 3],
    "raw",
    null,
    undefined,
    new Uint16Array([1, 2]),
    new Int8Array([1, 2]),
    Object.create(Uint8Array.prototype),
    Object.setPrototypeOf(new DataView(new ArrayBuffer(4)), Uint8Array.prototype),
    Object.setPrototypeOf(new BigInt64Array([1n, 2n]), Uint8Array.prototype),
    Object.setPrototypeOf(new Uint16Array([1, 2]), Uint8Array.prototype),
    Object.setPrototypeOf(new Int8Array([1, 2]), Uint8Array.prototype),
    Object.setPrototypeOf(new Uint8ClampedArray([1, 2]), Uint8Array.prototype),
    new Proxy(new Uint8Array([1, 2, 3]), {}),
    makeDetachedUint8Array(),
    makeDetachedWithFakeLength(),
    makeResizedOobFixedUint8Array(),
    makeResizedOobTrackingUint8Array(),
    makeResizedOobWithFakeLength(),
  ];
}

function buildMinimalThemeSpec(pageRoot, overrides = {}) {
  return JSON.stringify({
    defaultPageSize: { width: 400, height: 300 },
    themes: overrides.themes ?? {
      light: {
        colors: { ink: "#111827" },
        fonts: { sans: ["Instrument Sans"] },
        textStyles: {
          body: {
            fontRole: "sans",
            size: 10,
            weight: 400,
            leading: 14,
            color: "ink",
          },
        },
        tableStyles: {},
      },
    },
    defaultTheme: overrides.defaultTheme ?? "light",
    pages: [
      {
        type: "page",
        id: "p1",
        root: pageRoot,
      },
    ],
  });
}

function populateCleanImages(mod, includeSvg) {
  const images = new mod.ImageAssets();
  images.insert("photo_png", readOracleBytes("assets", "photo_png.png"));
  images.insert(
    "photo_jpeg_exif6",
    readOracleBytes("assets", "photo_jpeg_exif6.jpg"),
  );
  images.insert("photo_webp", readOracleBytes("assets", "photo_webp.webp"));
  if (includeSvg) {
    images.insert("diagram_svg", readOracleBytes("assets", "diagram_svg.svg"));
  }
  return images;
}

before(async () => {
  const needsTemp =
    !process.env.F10_WASM_PKG_DEFAULT ||
    !process.env.F10_WASM_PKG_MINIMAL ||
    !process.env.F10_WASM_ORACLE_DIR;

  if (needsTemp) {
    tempRoot = fs.mkdtempSync(path.join(os.tmpdir(), "f10-wasm-smoke-"));
  }

  defaultPkgDir =
    process.env.F10_WASM_PKG_DEFAULT ?? path.join(tempRoot, "pkg-default");
  minimalPkgDir =
    process.env.F10_WASM_PKG_MINIMAL ?? path.join(tempRoot, "pkg-minimal");
  oracleDir = process.env.F10_WASM_ORACLE_DIR ?? path.join(tempRoot, "oracle");

  if (!process.env.F10_WASM_PKG_DEFAULT) {
    runChecked("wasm-pack", [
      "build",
      "crates/f10-wasm",
      "--target",
      "web",
      "--dev",
      "--no-opt",
      "--out-dir",
      defaultPkgDir,
    ]);
  }

  if (!process.env.F10_WASM_PKG_MINIMAL) {
    runChecked("wasm-pack", [
      "build",
      "crates/f10-wasm",
      "--target",
      "web",
      "--dev",
      "--no-opt",
      "--out-dir",
      minimalPkgDir,
      "--",
      "--no-default-features",
    ]);
  }

  if (!process.env.F10_WASM_ORACLE_DIR) {
    runChecked("cargo", [
      "run",
      "--quiet",
      "--example",
      "parity_oracle",
      "-p",
      "f10-wasm",
      "--",
      oracleDir,
    ]);
  }

  ({ mod: defaultMod, wasmExports: defaultWasmExports } =
    await loadWasmModule(defaultPkgDir));
  ({ mod: minimalMod } = await loadWasmModule(minimalPkgDir));
});

after(() => {
  if (tempRoot !== null) {
    fs.rmSync(tempRoot, { recursive: true, force: true });
  }
});

describe("f10-wasm S15 acceptance scenarios", () => {
  test("Scenario 1: bundled font loading, face inspection, and atomic registration rollback", () => {
    assert.strictEqual(defaultMod.hasBundledFonts(), true);
    assert.strictEqual(defaultMod.hasSvgSupport(), true);
    assert.strictEqual(defaultMod.hasPptxSupport(), true);
    assert.strictEqual(defaultMod.hasRasterSupport(), true);

    const bundled = defaultMod.FontSet.withBundledLatin();
    try {
      assert.strictEqual(bundled.blobCount(), 6);
      assert.strictEqual(bundled.faceCount(), 6);
      assert.deepStrictEqual(bundled.familyNames(), [
        "Instrument Sans",
        "JetBrains Mono",
        "Newsreader",
      ]);
      assert.strictEqual(bundled.hasFamily("Instrument Sans"), true);
      assert.strictEqual(bundled.hasFamily("instrument sans"), true);
      assert.strictEqual(bundled.hasFamily("JetBrains Mono"), true);
      assert.strictEqual(bundled.hasFamily("Newsreader"), true);
      assert.strictEqual(bundled.hasFamily("newsreader"), true);
      assert.strictEqual(bundled.hasFamily("Arial"), false);

      const instrumentAxes = [
        { tag: "wdth", min: 75, default: 100, max: 100 },
        { tag: "wght", min: 400, default: 400, max: 700 },
      ];
      const jetBrainsAxes = [{ tag: "wght", min: 100, default: 400, max: 800 }];
      const newsreaderAxes = [
        { tag: "wght", min: 200, default: 400, max: 800 },
        { tag: "opsz", min: 6, default: 18, max: 72 },
      ];

      const bundledFaces = JSON.parse(bundled.faces());
      assert.strictEqual(bundledFaces.length, 6);
      assert.deepStrictEqual(Object.keys(bundledFaces[0]), [
        "id",
        "blobId",
        "faceIndex",
        "family",
        "weight",
        "slant",
        "axes",
      ]);
      assert.deepStrictEqual(bundledFaces, [
        {
          id: 0,
          blobId: 0,
          faceIndex: 0,
          family: "Instrument Sans",
          weight: 400,
          slant: "normal",
          axes: instrumentAxes,
        },
        {
          id: 1,
          blobId: 1,
          faceIndex: 0,
          family: "Instrument Sans",
          weight: 400,
          slant: "italic",
          axes: instrumentAxes,
        },
        {
          id: 2,
          blobId: 2,
          faceIndex: 0,
          family: "JetBrains Mono",
          weight: 400,
          slant: "normal",
          axes: jetBrainsAxes,
        },
        {
          id: 3,
          blobId: 3,
          faceIndex: 0,
          family: "JetBrains Mono",
          weight: 400,
          slant: "italic",
          axes: jetBrainsAxes,
        },
        {
          id: 4,
          blobId: 4,
          faceIndex: 0,
          family: "Newsreader",
          weight: 400,
          slant: "normal",
          axes: newsreaderAxes,
        },
        {
          id: 5,
          blobId: 5,
          faceIndex: 0,
          family: "Newsreader",
          weight: 400,
          slant: "italic",
          axes: newsreaderAxes,
        },
      ]);

      // On-demand FontSet.blobBytes(index): exact bytes, plain Uint8Array isolation, -0/u32::MAX bounds, and strict index validation.
      const manifest = JSON.parse(readOracleUtf8("fonts", "manifest.json"));
      const negZeroBlob = bundled.blobBytes(-0);
      assert.strictEqual(Buffer.isBuffer(negZeroBlob), false);
      assertBytesEqual(
        negZeroBlob,
        readOracleBytes("fonts", manifest[0]),
        "bundled blobBytes(-0)",
      );
      negZeroBlob.fill(0);
      for (let i = 0; i < manifest.length; i += 1) {
        const blob = bundled.blobBytes(i);
        assert.strictEqual(Buffer.isBuffer(blob), false);
        assertBytesEqual(
          blob,
          readOracleBytes("fonts", manifest[i]),
          `bundled blobBytes(${i})`,
        );
      }
      assert.strictEqual(bundled.blobBytes(manifest.length), undefined);
      assert.strictEqual(bundled.blobBytes(0xffffffff), undefined);
      for (const badIndex of [
        -1,
        -0.5,
        0.5,
        1.5,
        Number.NaN,
        Number.POSITIVE_INFINITY,
        Number.NEGATIVE_INFINITY,
        2 ** 32,
        undefined,
      ]) {
        assertF10Error(() => bundled.blobBytes(badIndex), "INVALID_VALUE");
      }
    } finally {
      bundled.free();
    }

    const manual = new defaultMod.FontSet();
    try {
      assert.strictEqual(manual.blobCount(), 0);
      assert.strictEqual(manual.blobBytes(0), undefined);
      assert.strictEqual(manual.blobBytes(-0), undefined);
      assert.strictEqual(manual.blobBytes(0xffffffff), undefined);
      assert.strictEqual(manual.faceCount(), 0);
      assert.deepStrictEqual(manual.familyNames(), []);
      assert.strictEqual(manual.faces(), "[]");

      // Exercise a non-zero byteOffset subarray view to prove exact slice copy semantics.
      const regularBytes = readOracleBytes(
        "fonts",
        "InstrumentSans-Variable.ttf",
      );
      const padded = new Uint8Array(regularBytes.byteLength + 16);
      padded.set(regularBytes, 8);
      const slicedView = padded.subarray(8, 8 + regularBytes.byteLength);

      const addedFirst = JSON.parse(manual.register(slicedView));
      assert.deepStrictEqual(addedFirst, [
        {
          id: 0,
          blobId: 0,
          faceIndex: 0,
          family: "Instrument Sans",
          weight: 400,
          slant: "normal",
          axes: [
            { tag: "wdth", min: 75, default: 100, max: 100 },
            { tag: "wght", min: 400, default: 400, max: 700 },
          ],
        },
      ]);
      assert.deepStrictEqual(JSON.parse(manual.faces()), addedFirst);

      // Exercise Node Buffer (Uint8Array subclass) with stripped static fixture omitting `axes`.
      const staticMonoBytes = readOracleBytes("fonts", "static_mono.ttf");
      const staticMonoBuffer = Buffer.from(staticMonoBytes);
      const addedSecond = JSON.parse(manual.register(staticMonoBuffer));
      assert.deepStrictEqual(addedSecond, [
        {
          id: 1,
          blobId: 1,
          faceIndex: 0,
          family: "JetBrains Mono",
          weight: 400,
          slant: "normal",
        },
      ]);
      assert.strictEqual(Object.hasOwn(addedSecond[0], "axes"), false);
      assert.deepStrictEqual(JSON.parse(manual.faces()), [
        ...addedFirst,
        ...addedSecond,
      ]);

      const exportedFirst = manual.blobBytes(0);
      const exportedSecond = manual.blobBytes(1);
      assert.strictEqual(Buffer.isBuffer(exportedFirst), false);
      assert.strictEqual(Buffer.isBuffer(exportedSecond), false);
      assertBytesEqual(exportedFirst, regularBytes, "manual blobBytes(0)");
      assertBytesEqual(exportedSecond, staticMonoBytes, "manual blobBytes(1)");
      assert.strictEqual(manual.blobBytes(2), undefined);

      const snapshotBlobs = manual.blobCount();
      const snapshotFacesCount = manual.faceCount();
      const snapshotFamilies = manual.familyNames();
      const snapshotFacesJson = manual.faces();

      const assertUnchanged = () => {
        assert.strictEqual(manual.blobCount(), snapshotBlobs);
        assert.strictEqual(manual.faceCount(), snapshotFacesCount);
        assert.deepStrictEqual(manual.familyNames(), snapshotFamilies);
        assert.strictEqual(manual.faces(), snapshotFacesJson);
      };

      assertF10Error(() => manual.register(new Uint8Array(0)), "EMPTY_FONT_DATA");
      assertUnchanged();

      assertF10Error(() => manual.register(Buffer.alloc(0)), "EMPTY_FONT_DATA");
      assertUnchanged();

      assertF10Error(
        () => manual.register(makeValidZeroResizableUint8Array()),
        "EMPTY_FONT_DATA",
      );
      assertUnchanged();

      assertF10Error(
        () => manual.register(makeWithThrowingLengthGetter(new Uint8Array(0))),
        "EMPTY_FONT_DATA",
      );
      assertUnchanged();

      assertF10Error(
        () => manual.register(new ThrowingLengthUint8Array(0)),
        "EMPTY_FONT_DATA",
      );
      assertUnchanged();

      assertF10Error(
        () => manual.register(new TextEncoder().encode("not-a-font")),
        "INVALID_FONT",
      );
      assertUnchanged();

      for (const badArg of makeInvalidByteInputs()) {
        assertF10Error(() => manual.register(badArg), "INVALID_VALUE");
        assertUnchanged();
      }

      // View aliasing wasm.memory.buffer large enough to trigger memory.grow must not detach or poison FontSet.
      assertF10Error(
        () => manual.register(new Uint8Array(defaultWasmExports.memory.buffer)),
        "INVALID_FONT",
      );
      assertUnchanged();

      // Confirm FontSet RefCell borrow was not poisoned and exotic valid Uint8Array views copy exact bytes.
      const monoItalicBytes = readOracleBytes(
        "fonts",
        "JetBrainsMono-Italic-Variable.ttf",
      );
      const exoticValidFonts = [
        makeWithOverriddenLength(monoItalicBytes, 1),
        makeWithOverriddenLength(
          monoItalicBytes,
          monoItalicBytes.byteLength + 32,
        ),
        makeWithThrowingLengthGetter(monoItalicBytes),
        new ThrowingLengthUint8Array(monoItalicBytes),
        copyIntoSharedArrayBufferSubarray(monoItalicBytes),
        copyIntoCrossRealmUint8Array(monoItalicBytes),
      ];
      let expectedBlobs = snapshotBlobs;
      let expectedFaces = snapshotFacesCount;
      for (const exoticBytes of exoticValidFonts) {
        const added = JSON.parse(manual.register(exoticBytes));
        assert.strictEqual(added.length, 1);
        assert.strictEqual(added[0].family, "JetBrains Mono");
        assert.strictEqual(added[0].weight, 400);
        assert.strictEqual(added[0].slant, "italic");
        assert.deepStrictEqual(added[0].axes, [
          { tag: "wght", min: 100, default: 400, max: 800 },
        ]);
        expectedBlobs += 1;
        expectedFaces += 1;
        assert.strictEqual(manual.blobCount(), expectedBlobs);
        assert.strictEqual(manual.faceCount(), expectedFaces);
      }

      // Variable font (`variable_wght.ttf`) registers atomically with `axes` metadata while
      // static faces (`static_mono.ttf` at index 1) continue to omit `axes`.
      const variableAdded = JSON.parse(
        manual.register(readOracleBytes("fonts", "variable_wght.ttf")),
      );
      assert.deepStrictEqual(variableAdded, [
        {
          id: expectedFaces,
          blobId: expectedBlobs,
          faceIndex: 0,
          family: "JetBrains Mono",
          weight: 400,
          slant: "normal",
          axes: [{ tag: "wght", min: 100, default: 400, max: 900 }],
        },
      ]);
      const allManualFaces = JSON.parse(manual.faces());
      assert.strictEqual(Object.hasOwn(allManualFaces[1], "axes"), false);
      assert.deepStrictEqual(allManualFaces[allManualFaces.length - 1].axes, [
        { tag: "wght", min: 100, default: 400, max: 900 },
      ]);
    } finally {
      manual.free();
    }

    // End-to-end WASM compile + emitPdf with variable font only.
    const varOnly = new defaultMod.FontSet();
    const emptyImages = new defaultMod.ImageAssets();
    try {
      const varFaces = JSON.parse(
        varOnly.register(readOracleBytes("fonts", "variable_wght.ttf")),
      );
      assert.strictEqual(varFaces.length, 1);
      assert.deepStrictEqual(varFaces[0].axes, [
        { tag: "wght", min: 100, default: 400, max: 900 },
      ]);
      const varSpec = buildMinimalThemeSpec(
        {
          type: "text",
          textStyle: "body",
          runs: [
            { type: "text", text: "Var 400 " },
            { type: "strong", runs: [{ type: "text", text: "Var 700" }] },
          ],
        },
        {
          themes: {
            light: {
              colors: { ink: "#111827" },
              fonts: { mono: ["JetBrains Mono"] },
              textStyles: {
                body: {
                  fontRole: "mono",
                  size: 11,
                  weight: 400,
                  leading: 15,
                  color: "ink",
                },
              },
              tableStyles: {},
            },
          },
        },
      );
      const varDoc = defaultMod.compile(varSpec, varOnly, emptyImages);
      try {
        assert.strictEqual(varDoc.diagnostics(), "[]");
        const varPdf = varDoc.emitPdf();
        assert.strictEqual(
          new TextDecoder().decode(varPdf.subarray(0, 8)),
          "%PDF-1.7",
        );
      } finally {
        varDoc.free();
      }
    } finally {
      emptyImages.free();
      varOnly.free();
    }
  });

  test("Scenario 2: ImageAssets raw-buffer transfer, overwrite semantics, and type guard", () => {
    const images = new defaultMod.ImageAssets();
    const fonts = defaultMod.FontSet.withBundledLatin();
    try {
      assert.strictEqual(images.len(), 0);
      assert.strictEqual(images.isEmpty(), true);
      assert.strictEqual(images.containsKey("hero"), false);
      assert.strictEqual(images.get("hero"), undefined);
      assert.deepStrictEqual(images.keys(), []);

      const pngBytes = readOracleBytes("assets", "photo_png.png");
      const jpegBytes = readOracleBytes("assets", "photo_jpeg_exif6.jpg");
      const webpBuffer = Buffer.from(
        readOracleBytes("assets", "photo_webp.webp"),
      );

      images.insert("hero", pngBytes);
      assert.strictEqual(images.len(), 1);
      assert.strictEqual(images.isEmpty(), false);
      assert.strictEqual(images.containsKey("hero"), true);
      assert.deepStrictEqual(images.keys(), ["hero"]);
      const firstHero = images.get("hero");
      assert.strictEqual(Buffer.isBuffer(firstHero), false);
      assertBytesEqual(firstHero, pngBytes, "ImageAssets.get('hero') PNG");
      firstHero.fill(0);
      assertBytesEqual(
        images.get("hero"),
        pngBytes,
        "ImageAssets.get('hero') isolated from caller mutation",
      );

      images.insert("badge", webpBuffer);
      images.insert("unused-raw", new Uint8Array([1, 2, 3]));
      assert.strictEqual(images.len(), 3);
      assert.deepStrictEqual(images.keys(), ["hero", "badge", "unused-raw"]);

      // Overwrite replaces bytes in place without duplicating key or changing insertion order.
      images.insert("hero", jpegBytes);
      assert.strictEqual(images.len(), 3);
      assert.deepStrictEqual(images.keys(), ["hero", "badge", "unused-raw"]);
      assertBytesEqual(
        images.get("hero"),
        jpegBytes,
        "ImageAssets.get('hero') after overwrite",
      );
      assert.strictEqual(images.get("missing"), undefined);

      for (const badArg of makeInvalidByteInputs()) {
        assertF10Error(() => images.insert("bad", badArg), "INVALID_VALUE");
        assert.strictEqual(images.len(), 3);
        assert.strictEqual(images.containsKey("bad"), false);
        assert.deepStrictEqual(images.keys(), ["hero", "badge", "unused-raw"]);
      }

      // Confirm ImageAssets RefCell borrow was not poisoned and exotic valid Uint8Array views copy exact bytes.
      images.insert("empty-valid", Buffer.alloc(0));
      images.insert("empty-rab", makeValidZeroResizableUint8Array());
      images.insert(
        "empty-throwing-len",
        makeWithThrowingLengthGetter(new Uint8Array(0)),
      );
      images.insert("empty-subclass", new ThrowingLengthUint8Array(0));
      assert.strictEqual(images.len(), 7);
      assert.strictEqual(images.containsKey("empty-valid"), true);
      assert.strictEqual(images.containsKey("empty-rab"), true);

      // 0-byte entry must return standalone Uint8Array(0), distinct from missing-key `undefined`.
      const emptyGot = images.get("empty-valid");
      assert.ok(emptyGot instanceof Uint8Array);
      assert.strictEqual(Buffer.isBuffer(emptyGot), false);
      assert.strictEqual(emptyGot.byteLength, 0);

      // Prototype and empty-string keys remain prototype-safe and preserve insertion order.
      const specialEntries = [
        ["", new Uint8Array([11])],
        ["__proto__", new Uint8Array([22, 23])],
        ["toString", new Uint8Array([33])],
        ["constructor", new Uint8Array([44, 45])],
      ];
      for (const [k, v] of specialEntries) {
        images.insert(k, v);
      }
      for (const [k, v] of specialEntries) {
        assert.strictEqual(images.containsKey(k), true);
        const got = images.get(k);
        assert.strictEqual(Buffer.isBuffer(got), false);
        assertBytesEqual(got, v, `ImageAssets.get(${JSON.stringify(k)})`);
      }
      assert.deepStrictEqual(
        images.keys().slice(-specialEntries.length),
        specialEntries.map(([k]) => k),
      );

      const heroSpec = readOracleUtf8("fixtures", "hero_spec.json");
      const expectedHeroPdf = readOracleBytes("fixtures", "hero_jpeg.pdf");
      const exoticValidJpegs = [
        ["smaller-len", makeWithOverriddenLength(jpegBytes, 1)],
        [
          "larger-len",
          makeWithOverriddenLength(jpegBytes, jpegBytes.byteLength + 32),
        ],
        ["throwing-len-getter", makeWithThrowingLengthGetter(jpegBytes)],
        ["throwing-len-subclass", new ThrowingLengthUint8Array(jpegBytes)],
        ["shared-array-buffer", copyIntoSharedArrayBufferSubarray(jpegBytes)],
        ["cross-realm", copyIntoCrossRealmUint8Array(jpegBytes)],
      ];
      for (const [label, exoticJpeg] of exoticValidJpegs) {
        images.insert("hero", exoticJpeg);
        const doc = defaultMod.compile(heroSpec, fonts, images);
        try {
          assertBytesEqual(
            doc.emitPdf(),
            expectedHeroPdf,
            `hero JPEG PDF parity via ${label}`,
          );
        } finally {
          doc.free();
        }
      }

      // View aliasing wasm.memory.buffer large enough to trigger memory.grow must copy safely without poisoning ImageAssets.
      images.insert(
        "wasm-mem-alias",
        new Uint8Array(defaultWasmExports.memory.buffer),
      );
      assert.strictEqual(images.containsKey("wasm-mem-alias"), true);

      images.insert("post-error-png", pngBytes);
      assert.strictEqual(images.len(), 13);
      assert.strictEqual(images.containsKey("post-error-png"), true);
    } finally {
      images.free();
      fonts.free();
    }
  });

  test("Scenario 3: end-to-end live bit-for-bit parity with native f10-core (clean rich document)", () => {
    // Verify CompiledDocument exports strictly the facade methods plus wasm-bindgen lifecycle hooks.
    const protoMethods = Object.getOwnPropertyNames(
      defaultMod.CompiledDocument.prototype,
    ).sort();
    assert.deepStrictEqual(protoMethods, [
      "__destroy_into_raw",
      "constructor",
      "diagnostics",
      "emitDebugPdf",
      "emitPdf",
      "emitPptx",
      "free",
      "rasterSession",
      "summary",
      "targets",
      "toMarkdown",
    ]);
    assert.strictEqual(
      typeof defaultMod.CompiledDocument.prototype[Symbol.dispose],
      "function",
    );

    const fonts = defaultMod.FontSet.withBundledLatin();
    const images = populateCleanImages(defaultMod, true);
    const specJson = readOracleUtf8("fixtures", "clean", "spec.json");
    const doc = defaultMod.compile(specJson, fonts, images);
    try {
      const expectedDiagnostics = readOracleUtf8(
        "fixtures",
        "clean",
        "diagnostics.json",
      );
      const expectedSummary = readOracleUtf8(
        "fixtures",
        "clean",
        "summary.json",
      );
      const expectedCollapsed = readOracleUtf8(
        "fixtures",
        "clean",
        "layout_collapsed.md",
      );
      const expectedExpanded = readOracleUtf8(
        "fixtures",
        "clean",
        "layout_expanded.md",
      );
      const expectedPdf = readOracleBytes("fixtures", "clean", "output.pdf");
      const expectedDebugDefault = readOracleBytes(
        "fixtures",
        "clean",
        "debug_default.pdf",
      );
      const debugFilteredOpts = readOracleUtf8(
        "fixtures",
        "clean",
        "debug_filtered_options.json",
      );
      const expectedDebugFiltered = readOracleBytes(
        "fixtures",
        "clean",
        "debug_filtered.pdf",
      );

      assert.strictEqual(doc.diagnostics(), expectedDiagnostics);
      assert.strictEqual(doc.diagnostics(), "[]");
      assert.strictEqual(doc.summary(), expectedSummary);
      assert.strictEqual(JSON.parse(doc.summary()).canEmitPdf, true);

      assert.strictEqual(doc.toMarkdown("layout"), expectedCollapsed);
      assert.strictEqual(doc.toMarkdown("layout", null), expectedCollapsed);
      assert.strictEqual(
        doc.toMarkdown("layout", '{"wrappers":"expanded"}'),
        expectedExpanded,
      );
      assert.notStrictEqual(expectedCollapsed, expectedExpanded);

      // Explicit empty allowlist in toMarkdown emits 2-line header only.
      const emptyFilterMd = doc.toMarkdown("layout", '{"pages":[]}');
      assert.strictEqual(emptyFilterMd.trimEnd().split("\n").length, 2);

      const pdf1 = doc.emitPdf();
      const pdf2 = doc.emitPdf();
      assertBytesEqual(pdf1, expectedPdf, "clean emitPdf()");
      assertBytesEqual(pdf2, pdf1, "repeated emitPdf()");

      const debugDefault = doc.emitDebugPdf();
      assertBytesEqual(
        debugDefault,
        expectedDebugDefault,
        "clean emitDebugPdf() default",
      );
      const debugFiltered = doc.emitDebugPdf(debugFilteredOpts);
      assertBytesEqual(
        debugFiltered,
        expectedDebugFiltered,
        "clean emitDebugPdf(filtered)",
      );
    } finally {
      doc.free();
      images.free();
      fonts.free();
    }
  });

  test("Scenario 4: handle reuse, font snapshot isolation, and deterministic disposal", () => {
    const fonts = defaultMod.FontSet.withBundledLatin();
    const images = populateCleanImages(defaultMod, true);
    const cleanSpec = readOracleUtf8("fixtures", "clean", "spec.json");
    const rasterSpec = readOracleUtf8("fixtures", "raster", "spec.json");
    const expectedRasterPdf = readOracleBytes(
      "fixtures",
      "raster",
      "output.pdf",
    );

    const doc1 = defaultMod.compile(cleanSpec, fonts, images);
    const pdf1Initial = doc1.emitPdf();

    // Reuse same FontSet and ImageAssets for a second compile.
    const doc2 = defaultMod.compile(rasterSpec, fonts, images);
    assertBytesEqual(
      doc2.emitPdf(),
      expectedRasterPdf,
      "reused handles second compile",
    );

    // Mutate FontSet and ImageAssets after compile; doc1 snapshot remains isolated.
    fonts.register(readOracleBytes("fonts", "late_added.ttf"));
    assert.strictEqual(fonts.blobCount(), 7);
    images.insert("photo_png", new Uint8Array([9, 9, 9]));
    assertBytesEqual(
      doc1.emitPdf(),
      pdf1Initial,
      "emitPdf() after post-compile FontSet/ImageAssets mutation",
    );

    // Free FontSet and ImageAssets; doc1 remains valid and byte-identical.
    fonts.free();
    images.free();
    assert.throws(() => fonts.blobCount(), Error);
    assert.throws(() => fonts.blobBytes(0), Error);
    assert.throws(() => images.len(), Error);
    assert.throws(() => images.get("photo_png"), Error);
    assertBytesEqual(
      doc1.emitPdf(),
      pdf1Initial,
      "emitPdf() after freeing FontSet and ImageAssets",
    );

    // Free doc1 via free() and doc2 via [Symbol.dispose]().
    doc1.free();
    assert.throws(() => doc1.diagnostics(), Error);

    doc2[Symbol.dispose]();
    assert.throws(() => doc2.diagnostics(), Error);

    // Exercise TC39 `using` deterministic disposal across all 3 handle types.
    let leakedFonts = null;
    let leakedImages = null;
    let leakedDoc = null;
    {
      using scopedFonts = defaultMod.FontSet.withBundledLatin();
      using scopedImages = populateCleanImages(defaultMod, true);
      using scopedDoc = defaultMod.compile(
        cleanSpec,
        scopedFonts,
        scopedImages,
      );
      leakedFonts = scopedFonts;
      leakedImages = scopedImages;
      leakedDoc = scopedDoc;
      assert.strictEqual(scopedDoc.diagnostics(), "[]");
    }
    assert.throws(() => leakedFonts.blobCount(), Error);
    assert.throws(() => leakedImages.len(), Error);
    assert.throws(() => leakedDoc.diagnostics(), Error);
  });

  test("Scenario 5: Pass 3 hard errors block emitPdf() while emitDebugPdf() and audit facade match native", () => {
    const fonts = defaultMod.FontSet.withBundledLatin();
    const images = new defaultMod.ImageAssets();
    const failingSpec = readOracleUtf8("fixtures", "failing", "spec.json");
    const doc = defaultMod.compile(failingSpec, fonts, images);
    try {
      const expectedDiagnostics = readOracleUtf8(
        "fixtures",
        "failing",
        "diagnostics.json",
      );
      const expectedSummary = readOracleUtf8(
        "fixtures",
        "failing",
        "summary.json",
      );
      const expectedMarkdown = readOracleUtf8(
        "fixtures",
        "failing",
        "layout_collapsed.md",
      );
      const expectedDebugPdf = readOracleBytes(
        "fixtures",
        "failing",
        "debug_default.pdf",
      );

      const actualDiagnostics = doc.diagnostics();
      assert.strictEqual(actualDiagnostics, expectedDiagnostics);
      const codes = new Set(JSON.parse(actualDiagnostics).map((d) => d.code));
      for (const expectedCode of [
        "OVERFLOW",
        "MISSING_GLYPH",
        "UNBOUNDED_SIZE",
        "GRID_COLLISION",
        "GRID_OUT_OF_BOUNDS",
      ]) {
        assert.ok(
          codes.has(expectedCode),
          `expected diagnostic code ${expectedCode} in ${[...codes].join(", ")}`,
        );
      }

      const actualSummary = doc.summary();
      assert.strictEqual(actualSummary, expectedSummary);
      const parsedSummary = JSON.parse(actualSummary);
      assert.strictEqual(parsedSummary.canEmitPdf, false);
      assert.ok(parsedSummary.errorCount >= 5);

      assert.strictEqual(doc.toMarkdown("layout"), expectedMarkdown);

      assertF10Error(() => doc.emitPdf(), "EMIT_BLOCKED");
      assertF10Error(() => doc.emitPptx(), "EMIT_BLOCKED");
      assertF10Error(() => doc.rasterSession(), "EMIT_BLOCKED");
      // Malformed JSON and invalid options fail ahead of EMIT_BLOCKED.
      assertF10Error(() => doc.emitPptx('{"unknown":true}'), "INVALID_JSON");
      assertF10Error(
        () => doc.emitPptx('{"fontMap":{"":"Arial"}}'),
        "INVALID_PPTX_OPTIONS",
      );
      assertF10Error(
        () => doc.rasterSession('{"unknown":true}'),
        "INVALID_JSON",
      );
      assertF10Error(
        () => doc.rasterSession('{"size":{"type":"scale","scale":0}}'),
        "INVALID_RASTER_OPTIONS",
      );

      const debugPdf = doc.emitDebugPdf();
      assertBytesEqual(
        debugPdf,
        expectedDebugPdf,
        "failing emitDebugPdf() parity",
      );
    } finally {
      doc.free();
      images.free();
      fonts.free();
    }
  });

  test("Scenario 6: fail-fast Pass 1-2 and Pass 4 options/view error contract", () => {
    const fonts = defaultMod.FontSet.withBundledLatin();
    const images = new defaultMod.ImageAssets();
    images.insert("corrupt", new Uint8Array([0x01, 0x02, 0x03, 0x04]));

    try {
      // Pass 1-2 errors.
      assertF10Error(
        () => defaultMod.compile("{bad", fonts, images),
        "INVALID_JSON",
      );

      assertF10Error(
        () =>
          defaultMod.compile(
            buildMinimalThemeSpec(
              {
                type: "text",
                textStyle: "body",
                runs: [{ type: "text", text: "Hi" }],
              },
              { defaultTheme: "missing" },
            ),
            fonts,
            images,
          ),
        "UNKNOWN_THEME",
        "defaultTheme",
      );

      assertF10Error(
        () =>
          defaultMod.compile(
            buildMinimalThemeSpec(
              {
                type: "text",
                textStyle: "body",
                runs: [{ type: "text", text: "Hi" }],
              },
              {
                themes: {
                  light: {
                    colors: { ink: "#111827" },
                    fonts: { sans: ["Missing Family"] },
                    textStyles: {
                      body: {
                        fontRole: "sans",
                        size: 10,
                        weight: 400,
                        leading: 14,
                        color: "ink",
                      },
                    },
                    tableStyles: {},
                  },
                },
              },
            ),
            fonts,
            images,
          ),
        "UNKNOWN_FONT_FAMILY",
        'themes["light"].fonts["sans"][0]',
      );

      assertF10Error(
        () =>
          defaultMod.compile(
            buildMinimalThemeSpec({ type: "image", key: "does_not_exist" }),
            fonts,
            images,
          ),
        "UNKNOWN_IMAGE_ASSET",
        "pages[0].root.key",
      );

      assertF10Error(
        () =>
          defaultMod.compile(
            buildMinimalThemeSpec({ type: "image", key: "corrupt" }),
            fonts,
            images,
          ),
        "INVALID_IMAGE_ASSET",
        "pages[0].root.key",
      );

      // Pass 4 options/view errors.
      const doc = defaultMod.compile(
        buildMinimalThemeSpec({
          type: "text",
          textStyle: "body",
          runs: [{ type: "text", text: "Valid" }],
        }),
        fonts,
        images,
      );
      try {
        assertF10Error(() => doc.toMarkdown("html"), "INVALID_VALUE");
        assertF10Error(() => doc.toMarkdown("layout", "{bad"), "INVALID_JSON");
        assertF10Error(
          () => doc.toMarkdown("layout", '{"unknown":true}'),
          "INVALID_JSON",
        );
        assertF10Error(
          () => doc.toMarkdown("layout", '{"pages":[0]}'),
          "INVALID_JSON",
        );
        assertF10Error(
          () => doc.toMarkdown("layout", '{"pages":[99]}'),
          "INVALID_PAGE_SELECTOR",
        );
        assertF10Error(
          () => doc.emitDebugPdf('{"pages":[]}'),
          "INVALID_PAGE_SELECTOR",
        );
        assertF10Error(
          () => doc.emitDebugPdf('{"pages":["missing"]}'),
          "INVALID_PAGE_SELECTOR",
        );
        assertF10Error(
          () => doc.emitDebugPdf('{"unknown":true}'),
          "INVALID_JSON",
        );
      } finally {
        doc.free();
      }
    } finally {
      images.free();
      fonts.free();
    }
  });

  test("Scenario 7: --no-default-features capability probes, hermeticity, raster parity, and SVG rejection", () => {
    // Generated --target web JS glue must contain zero `fs` imports in both builds.
    for (const pkgDir of [defaultPkgDir, minimalPkgDir]) {
      const jsGlue = fs.readFileSync(path.join(pkgDir, "f10_wasm.js"), "utf8");
      assert.doesNotMatch(
        jsGlue,
        /(?:from\s+['"](?:node:)?fs['"]|require\s*\(\s*['"](?:node:)?fs['"]\s*\)|import\s*\(\s*['"](?:node:)?fs['"]\s*\))/,
        `${pkgDir}/f10_wasm.js must not import fs`,
      );
    }

    // Verify .d.ts feature gating for withBundledLatin.
    const defaultDts = fs.readFileSync(
      path.join(defaultPkgDir, "f10_wasm.d.ts"),
      "utf8",
    );
    const minimalDts = fs.readFileSync(
      path.join(minimalPkgDir, "f10_wasm.d.ts"),
      "utf8",
    );
    assert.match(defaultDts, /static withBundledLatin\(\): FontSet;/);
    assert.doesNotMatch(minimalDts, /withBundledLatin/);
    assert.match(defaultDts, /blobBytes\(index: number\): Uint8Array \| undefined;/);
    assert.match(minimalDts, /blobBytes\(index: number\): Uint8Array \| undefined;/);
    assert.match(defaultDts, /get\(key: string\): Uint8Array \| undefined;/);
    assert.match(minimalDts, /get\(key: string\): Uint8Array \| undefined;/);
    assert.match(defaultDts, /export function hasPptxSupport\(\): boolean;/);
    assert.match(minimalDts, /export function hasPptxSupport\(\): boolean;/);
    assert.match(defaultDts, /export function hasRasterSupport\(\): boolean;/);
    assert.match(minimalDts, /export function hasRasterSupport\(\): boolean;/);
    assert.match(defaultDts, /emitPptx\(optionsJson\?: string \| null\): Uint8Array;/);
    assert.match(minimalDts, /emitPptx\(optionsJson\?: string \| null\): Uint8Array;/);
    assert.match(defaultDts, /rasterSession\(optionsJson\?: string \| null\): RasterSession;/);
    assert.match(minimalDts, /rasterSession\(optionsJson\?: string \| null\): RasterSession;/);
    assert.doesNotMatch(defaultDts, /checkTextFills/);
    assert.doesNotMatch(minimalDts, /checkTextFills/);
    assert.match(defaultDts, /export class RasterSession/);
    assert.match(minimalDts, /export class RasterSession/);
    assert.match(defaultDts, /renderFrame\(pageJson: string, stateJson\?: string \| null\): Uint8Array;/);
    assert.match(defaultDts, /renderPng\(pageJson: string, stateJson\?: string \| null\): Uint8Array;/);
    assert.match(defaultDts, /renderTransition\(fromPageJson: string, toPageJson: string, transitionJson: string\): Uint8Array;/);
    assert.match(defaultDts, /renderTransitionPng\(fromPageJson: string, toPageJson: string, transitionJson: string\): Uint8Array;/);

    assert.strictEqual(minimalMod.hasBundledFonts(), false);
    assert.strictEqual(minimalMod.hasSvgSupport(), false);
    assert.strictEqual(minimalMod.hasPptxSupport(), false);
    assert.strictEqual(minimalMod.hasRasterSupport(), false);
    assert.strictEqual(minimalMod.FontSet.withBundledLatin, undefined);
    assert.strictEqual("withBundledLatin" in minimalMod.FontSet, false);

    // Manually register Latin fonts into --no-default-features FontSet.
    const manifest = JSON.parse(readOracleUtf8("fonts", "manifest.json"));
    const fonts = new minimalMod.FontSet();
    const images = populateCleanImages(minimalMod, false);
    try {
      for (const fileName of manifest) {
        fonts.register(readOracleBytes("fonts", fileName));
      }
      assert.strictEqual(fonts.blobCount(), 6);
      assert.strictEqual(fonts.faceCount(), 6);
      assertBytesEqual(
        fonts.blobBytes(0),
        readOracleBytes("fonts", manifest[0]),
        "minimal FontSet.blobBytes(0)",
      );
      assert.strictEqual(fonts.blobBytes(6), undefined);
      assertBytesEqual(
        images.get("photo_png"),
        readOracleBytes("assets", "photo_png.png"),
        "minimal ImageAssets.get('photo_png')",
      );
      assert.strictEqual(images.get("missing"), undefined);

      const rasterSpec = readOracleUtf8("fixtures", "raster", "spec.json");
      const doc = minimalMod.compile(rasterSpec, fonts, images);
      try {
        assert.strictEqual(
          doc.diagnostics(),
          readOracleUtf8("fixtures", "raster", "diagnostics.json"),
        );
        assert.strictEqual(
          doc.summary(),
          readOracleUtf8("fixtures", "raster", "summary.json"),
        );
        assert.strictEqual(
          doc.toMarkdown("layout"),
          readOracleUtf8("fixtures", "raster", "layout_collapsed.md"),
        );
        assertBytesEqual(
          doc.emitPdf(),
          readOracleBytes("fixtures", "raster", "output.pdf"),
          "--no-default-features raster emitPdf() parity",
        );
        assertBytesEqual(
          doc.emitDebugPdf(),
          readOracleBytes("fixtures", "raster", "debug_default.pdf"),
          "--no-default-features raster emitDebugPdf() parity",
        );
        // PPTX emission is gated cleanly behind the `pptx` feature even with valid fontMap JSON.
        assertF10Error(() => doc.emitPptx(), "PPTX_EMIT_FAILED");
        assertF10Error(
          () => doc.emitPptx('{"fontMap":{"Instrument Sans":"Arial"}}'),
          "PPTX_EMIT_FAILED",
        );
        assertF10Error(
          () => doc.emitPptx('{"fontMap":{"":"Arial"}}'),
          "PPTX_EMIT_FAILED",
        );
        assertF10Error(() => doc.emitPptx('{"unknown":true}'), "INVALID_JSON");
        // Rasterization is gated cleanly behind the `raster` feature; JSON parse still precedes feature gate.
        assertF10Error(() => doc.rasterSession(), "RASTER_EMIT_FAILED");
        assertF10Error(
          () => doc.rasterSession('{"size":{"type":"scale","scale":1}}'),
          "RASTER_EMIT_FAILED",
        );
        assertF10Error(
          () => doc.rasterSession('{"size":{"type":"scale","scale":0}}'),
          "RASTER_EMIT_FAILED",
        );
        assertF10Error(
          () => doc.rasterSession('{"unknown":true}'),
          "INVALID_JSON",
        );
      } finally {
        doc.free();
      }

      // SVG image asset must be rejected with INVALID_IMAGE_ASSET at the image node's astPath.
      images.insert("diagram_svg", readOracleBytes("assets", "diagram_svg.svg"));
      const svgOnlySpec = readOracleUtf8("fixtures", "svg_only_spec.json");
      assertF10Error(
        () => minimalMod.compile(svgOnlySpec, fonts, images),
        "INVALID_IMAGE_ASSET",
        "pages[0].root.key",
      );
    } finally {
      images.free();
      fonts.free();
    }
  });

  test("Scenario 8: native bit-for-bit PPTX parity, fontMap, mixed-size rejection, and options contracts", () => {
    assert.strictEqual(defaultMod.hasPptxSupport(), true);

    const fonts = defaultMod.FontSet.withBundledLatin();
    const images = populateCleanImages(defaultMod, true);
    const pptxSpec = readOracleUtf8("fixtures", "pptx", "spec.json");
    const expectedPptx = readOracleBytes("fixtures", "pptx", "output.pptx");
    const mappedOptionsJson = readOracleUtf8(
      "fixtures",
      "pptx",
      "mapped_options.json",
    );
    const expectedMappedPptx = readOracleBytes(
      "fixtures",
      "pptx",
      "output_mapped.pptx",
    );

    const doc = defaultMod.compile(pptxSpec, fonts, images);
    try {
      assert.strictEqual(doc.diagnostics(), "[]");

      const pptx1 = doc.emitPptx();
      const pptx2 = doc.emitPptx();
      assertBytesEqual(pptx1, expectedPptx, "uniform emitPptx() parity");
      assertBytesEqual(pptx2, pptx1, "repeated emitPptx()");
      assertBytesEqual(
        doc.emitPptx(null),
        expectedPptx,
        "emitPptx(null) parity",
      );
      assertBytesEqual(
        doc.emitPptx("{}"),
        expectedPptx,
        "emitPptx('{}') parity",
      );
      assertBytesEqual(
        doc.emitPptx('{"fontMap":{}}'),
        expectedPptx,
        "emitPptx(empty fontMap) parity",
      );

      const mappedPptx = doc.emitPptx(mappedOptionsJson);
      assertBytesEqual(
        mappedPptx,
        expectedMappedPptx,
        "uniform emitPptx(fontMap) parity",
      );
      assert.notStrictEqual(
        Buffer.compare(Buffer.from(mappedPptx), Buffer.from(pptx1)),
        0,
        "mapped PPTX output must differ from unmapped output",
      );

      // Malformed / unknown / wrong-type options JSON -> INVALID_JSON (no astPath).
      for (const badJson of [
        "",
        "{bad",
        "null",
        "42",
        '"str"',
        '{"unknown":true}',
        '{"font_map":{"Instrument Sans":"Arial"}}',
        '{"fontMap":["Arial"]}',
        '{"fontMap":{"Instrument Sans":123}}',
        '{"fontMap":null}',
      ]) {
        assertF10Error(() => doc.emitPptx(badJson), "INVALID_JSON");
      }

      // Invalid fontMap entries -> INVALID_PPTX_OPTIONS (no astPath).
      for (const badOptions of [
        '{"fontMap":{"":"Arial"}}',
        '{"fontMap":{"   ":"Arial"}}',
        '{"fontMap":{"Instrument Sans":""}}',
        '{"fontMap":{"Instrument Sans":"   "}}',
        '{"fontMap":{"Instrument Sans":"Arial","instrument sans":"Calibri"}}',
        '{"fontMap":{"Instrument Sans":"Ari\\nal"}}',
        '{"fontMap":{"Instrument Sans":"Ari\\uFFFEal"}}',
        '{"fontMap":{"Instrument Sans":"Ari\\uFFFFal"}}',
      ]) {
        assertF10Error(() => doc.emitPptx(badOptions), "INVALID_PPTX_OPTIONS");
      }
    } finally {
      doc.free();
    }

    // Disposed handle throws Error on emitPptx().
    assert.throws(() => doc.emitPptx(), Error);

    // Mixed page sizes (cover 792x612 + exhibit 595x842) -> PPTX_EMIT_FAILED (no astPath).
    const mixedSpec = readOracleUtf8("fixtures", "clean", "spec.json");
    const mixedDoc = defaultMod.compile(mixedSpec, fonts, images);
    try {
      assertF10Error(() => mixedDoc.emitPptx(), "PPTX_EMIT_FAILED");
      assertF10Error(
        () => mixedDoc.emitPptx(mappedOptionsJson),
        "PPTX_EMIT_FAILED",
      );
    } finally {
      mixedDoc.free();
      images.free();
      fonts.free();
    }
  });

  test("Scenario 9: targets() compact JSON inventory, DUPLICATE_NODE_ID payload, and disposed handle guard", () => {
    const fonts = defaultMod.FontSet.withBundledLatin();
    const images = new defaultMod.ImageAssets();
    try {
      const spec = buildMinimalThemeSpec({
        type: "diagram",
        id: "arch",
        child: {
          type: "row",
          id: "boxes",
          gap: 24,
          children: [
            {
              node: {
                type: "box",
                id: "left-box",
                anchor: "left",
                width: 60,
                height: 30,
              },
            },
            {
              node: {
                type: "box",
                id: "right-box",
                anchor: "right",
                width: 60,
                height: 30,
              },
            },
          ],
        },
        connectors: [
          {
            type: "edge",
            from: { anchor: "left", side: "right" },
            to: { anchor: "right", side: "left" },
            stroke: { weight: 1, color: "ink" },
            labels: [
              {
                node: {
                  type: "text",
                  id: "edge-lbl",
                  textStyle: "body",
                  runs: [{ type: "text", text: "flow" }],
                },
              },
            ],
          },
        ],
      });

      const doc = defaultMod.compile(spec, fonts, images);
      try {
        const raw = doc.targets();
        assert.strictEqual(raw.includes("\n"), false, "targets() must return compact JSON");
        const parsed = JSON.parse(raw);
        assert.strictEqual(parsed.pages.length, 1);
        assert.strictEqual(parsed.pages[0].page, 1);
        assert.strictEqual(parsed.pages[0].pageId, "p1");
        assert.deepStrictEqual(
          parsed.pages[0].nodes.map((node) => node.id),
          ["arch", "boxes", "left-box", "right-box", "edge-lbl"],
        );
        const diagramNode = parsed.pages[0].nodes[0];
        assert.strictEqual(diagramNode.kind, "diagram");
        assert.strictEqual(diagramNode.detail.type, "diagram");
        assert.strictEqual(diagramNode.detail.connectors.length, 1);
        const [conn0] = diagramNode.detail.connectors;
        assert.strictEqual(conn0.kind, "edge");
        assert.strictEqual(conn0.index, 0);
        assert.strictEqual(conn0.fromAnchor, "left");
        assert.strictEqual(conn0.toAnchor, "right");
        assert.strictEqual(conn0.labels.length, 1);
        assert.strictEqual(conn0.labels[0].index, 0);
        assert.strictEqual(conn0.labels[0].elementId, "edge-lbl");
        assert.ok(
          conn0.labels[0].rect &&
            Number.isFinite(conn0.labels[0].rect.x) &&
            Number.isFinite(conn0.labels[0].rect.y) &&
            conn0.labels[0].rect.width > 0 &&
            conn0.labels[0].rect.height > 0,
          `expected positive label rect, got ${JSON.stringify(conn0.labels[0].rect)}`,
        );
      } finally {
        doc.free();
      }

      // Disposed handle throws Error on targets().
      assert.throws(() => doc.targets(), Error);

      // Duplicate node ID on same page -> DUPLICATE_NODE_ID with exact 0-based astPath.
      const dupSpec = buildMinimalThemeSpec({
        type: "stack",
        children: [
          {
            node: {
              type: "text",
              id: "dup",
              textStyle: "body",
              runs: [{ type: "text", text: "A" }],
            },
          },
          {
            node: {
              type: "text",
              id: "dup",
              textStyle: "body",
              runs: [{ type: "text", text: "B" }],
            },
          },
        ],
      });
      assertF10Error(
        () => defaultMod.compile(dupSpec, fonts, images),
        "DUPLICATE_NODE_ID",
        "pages[0].root.children[1].node.id",
      );
    } finally {
      images.free();
      fonts.free();
    }
  });

  test("Scenario 10: WASM SIMD128 verification, bit-for-bit RGBA8/PNG parity, lifetime independence, and raster error contracts", () => {
    assert.strictEqual(defaultMod.hasRasterSupport(), true);

    // Verify `simd128` is recorded in the compiled .wasm `target_features` custom section.
    const defaultWasmBytes = fs.readFileSync(
      path.join(defaultPkgDir, "f10_wasm_bg.wasm"),
    );
    const targetFeatures = readTargetFeatures(defaultWasmBytes);
    assert.ok(
      targetFeatures.some((f) => f.prefix === "+" && f.name === "simd128"),
      `expected +simd128 in target_features, got ${JSON.stringify(targetFeatures)}`,
    );

    // Verify RasterSession prototype surface and disposal hooks.
    const rasterProtoMethods = Object.getOwnPropertyNames(
      defaultMod.RasterSession.prototype,
    ).sort();
    assert.deepStrictEqual(rasterProtoMethods, [
      "__destroy_into_raw",
      "constructor",
      "free",
      "lastFrameHeight",
      "lastFrameWidth",
      "pagePixelSize",
      "renderFrame",
      "renderPng",
      "renderTransition",
      "renderTransitionPng",
    ]);
    assert.strictEqual(
      typeof defaultMod.RasterSession.prototype[Symbol.dispose],
      "function",
    );

    const assertOracleParity = (session, fixture, prefix, pageJson, label) => {
      const expectedSizeJson = readOracleUtf8(
        "fixtures",
        fixture,
        `${prefix}_size.json`,
      );
      const expectedSize = JSON.parse(expectedSizeJson);
      const expectedRgba = readOracleBytes("fixtures", fixture, `${prefix}.rgba`);
      const expectedPng = readOracleBytes("fixtures", fixture, `${prefix}.png`);

      assert.strictEqual(session.pagePixelSize(pageJson), expectedSizeJson);
      const actualRgba = session.renderFrame(pageJson);
      assert.strictEqual(session.lastFrameWidth(), expectedSize.width);
      assert.strictEqual(session.lastFrameHeight(), expectedSize.height);
      assertBytesEqual(actualRgba, expectedRgba, `${label} RGBA8 parity`);

      const actualPng = session.renderPng(pageJson);
      assertBytesEqual(actualPng, expectedPng, `${label} PNG parity`);
    };

    // 1. Clean rich document (SVG, EXIF 6 cover+rounded clip, gradients, opacity, tables, lists, text)
    //    under both Scale and Canvas letterboxing modes, plus lifetime independence after freeing doc/fonts/images.
    let detachedSession = null;
    {
      const fonts = defaultMod.FontSet.withBundledLatin();
      const images = populateCleanImages(defaultMod, true);
      const cleanSpec = readOracleUtf8("fixtures", "clean", "spec.json");
      const doc = defaultMod.compile(cleanSpec, fonts, images);
      try {
        using scaleSession = doc.rasterSession(
          '{"size":{"type":"scale","scale":1}}',
        );
        assert.strictEqual(scaleSession.lastFrameWidth(), 0);
        assert.strictEqual(scaleSession.lastFrameHeight(), 0);
        assertOracleParity(
          scaleSession,
          "clean",
          "raster_cover_scale1",
          "1",
          "clean cover scale=1",
        );
        assertOracleParity(
          scaleSession,
          "clean",
          "raster_exhibit_scale1",
          '"exhibit"',
          "clean exhibit scale=1",
        );

        using canvasSession = doc.rasterSession(
          '{"size":{"type":"canvas","width":960,"height":540}}',
        );
        assertOracleParity(
          canvasSession,
          "clean",
          "raster_cover_canvas",
          "1",
          "clean cover canvas 960x540",
        );

        detachedSession = doc.rasterSession(
          '{"size":{"type":"scale","scale":1}}',
        );
      } finally {
        doc.free();
        images.free();
        fonts.free();
      }
    }

    // `doc`, `fonts`, and `images` are all freed; `detachedSession` must still render identically twice!
    try {
      assertOracleParity(
        detachedSession,
        "clean",
        "raster_cover_scale1",
        "1",
        "detached session render 1",
      );
      assertOracleParity(
        detachedSession,
        "clean",
        "raster_cover_scale1",
        "1",
        "detached session render 2",
      );
    } finally {
      detachedSession.free();
    }
    assert.throws(() => detachedSession.pagePixelSize("1"), Error);
    assert.throws(() => detachedSession.renderFrame("1"), Error);
    assert.throws(() => detachedSession.renderPng("1"), Error);

    // 2. Raster-only fixture (no SVG) + PPTX chart fixture under Scale & Canvas letterboxing.
    {
      using fonts = defaultMod.FontSet.withBundledLatin();
      using rasterImages = populateCleanImages(defaultMod, false);
      using rasterDoc = defaultMod.compile(
        readOracleUtf8("fixtures", "raster", "spec.json"),
        fonts,
        rasterImages,
      );
      using rScale = rasterDoc.rasterSession(
        '{"size":{"type":"scale","scale":1}}',
      );
      assertOracleParity(
        rScale,
        "raster",
        "raster_cover_scale1",
        "1",
        "raster cover scale=1",
      );
      using rCanvas = rasterDoc.rasterSession(
        '{"size":{"type":"canvas","width":640,"height":480}}',
      );
      assertOracleParity(
        rCanvas,
        "raster",
        "raster_exhibit_canvas",
        '"exhibit"',
        "raster exhibit canvas 640x480",
      );

      using fullImages = populateCleanImages(defaultMod, true);
      using pptxDoc = defaultMod.compile(
        readOracleUtf8("fixtures", "pptx", "spec.json"),
        fonts,
        fullImages,
      );
      using pScale = pptxDoc.rasterSession(
        '{"size":{"type":"scale","scale":1}}',
      );
      assertOracleParity(
        pScale,
        "pptx",
        "raster_exhibit_scale1",
        '"exhibit"',
        "pptx chart exhibit scale=1",
      );
      using pCanvas = pptxDoc.rasterSession(
        '{"size":{"type":"canvas","width":800,"height":450}}',
      );
      assertOracleParity(
        pCanvas,
        "pptx",
        "raster_exhibit_canvas",
        '"exhibit"',
        "pptx chart exhibit canvas 800x450",
      );

      // Verify validation and error contracts across rasterSession / pagePixelSize / renderFrame / renderPng.
      for (const badJson of [
        "",
        "{bad",
        "null",
        '{"unknown":true}',
        '{"size":null}',
        '{"size":{"type":"pixel","width":100}}',
        '{"size":{"type":"scale","scale":null}}',
      ]) {
        assertF10Error(() => pptxDoc.rasterSession(badJson), "INVALID_JSON");
      }

      for (const badOpts of [
        '{"size":{"type":"scale","scale":0}}',
        '{"size":{"type":"scale","scale":-1}}',
        '{"size":{"type":"scale","scale":100}}',
        '{"size":{"type":"canvas","width":0,"height":100}}',
        '{"size":{"type":"canvas","width":100,"height":0}}',
        '{"size":{"type":"canvas","width":20000,"height":100}}',
        '{"size":{"type":"canvas","width":16384,"height":16384}}',
      ]) {
        assertF10Error(
          () => pptxDoc.rasterSession(badOpts),
          "INVALID_RASTER_OPTIONS",
        );
      }

      for (const badSelectorJson of ["", "{bad", "0", "-1", "null", "{}"]) {
        assertF10Error(
          () => pScale.pagePixelSize(badSelectorJson),
          "INVALID_JSON",
        );
        assertF10Error(
          () => pScale.renderFrame(badSelectorJson),
          "INVALID_JSON",
        );
        assertF10Error(
          () => pScale.renderPng(badSelectorJson),
          "INVALID_JSON",
        );
      }

      for (const missingSelector of ["99", '""', '"missing"']) {
        assertF10Error(
          () => pScale.pagePixelSize(missingSelector),
          "INVALID_PAGE_SELECTOR",
        );
        assertF10Error(
          () => pScale.renderFrame(missingSelector),
          "INVALID_PAGE_SELECTOR",
        );
        assertF10Error(
          () => pScale.renderPng(missingSelector),
          "INVALID_PAGE_SELECTOR",
        );
      }

      // Valid Scale { scale: 25 } on 792x612pt page overflows MAX_RASTER_EDGE_PX (19800 > 16384) -> RASTER_EMIT_FAILED.
      using overflowSess = pptxDoc.rasterSession(
        '{"size":{"type":"scale","scale":25}}',
      );
      assertF10Error(
        () => overflowSess.pagePixelSize("1"),
        "RASTER_EMIT_FAILED",
      );
      assertF10Error(() => overflowSess.renderFrame("1"), "RASTER_EMIT_FAILED");
      assertF10Error(() => overflowSess.renderPng("1"), "RASTER_EMIT_FAILED");

      // Explicit [Symbol.dispose]() disposal test.
      const disposableSess = pptxDoc.rasterSession();
      disposableSess[Symbol.dispose]();
      assert.throws(() => disposableSess.pagePixelSize("1"), Error);
    }
  });

  test("Scenario 11: Animated FrameState, SpotlightSpec, CameraSpec, transitions, and error contracts", () => {
    using fonts = defaultMod.FontSet.withBundledLatin();
    using images = new defaultMod.ImageAssets();
    const animSpec = readOracleUtf8("fixtures", "animation", "spec.json");
    const frameStateJson = readOracleUtf8("fixtures", "animation", "frame_state.json");
    const expectedAnimSize = JSON.parse(
      readOracleUtf8("fixtures", "animation", "anim_frame_size.json"),
    );
    const expectedAnimRgba = readOracleBytes("fixtures", "animation", "anim_frame.rgba");
    const expectedAnimPng = readOracleBytes("fixtures", "animation", "anim_frame.png");
    const fadeJson = readOracleUtf8("fixtures", "animation", "transition_fade.json");
    const expectedFadeRgba = readOracleBytes("fixtures", "animation", "transition_fade.rgba");
    const expectedFadePng = readOracleBytes("fixtures", "animation", "transition_fade.png");
    const slideJson = readOracleUtf8("fixtures", "animation", "transition_slide.json");
    const expectedSlideRgba = readOracleBytes("fixtures", "animation", "transition_slide.rgba");
    const expectedSlidePng = readOracleBytes("fixtures", "animation", "transition_slide.png");
    const cameraStateJson = readOracleUtf8("fixtures", "animation", "camera_state.json");
    const expectedCameraRgba = readOracleBytes("fixtures", "animation", "camera_frame.rgba");
    const expectedCameraPng = readOracleBytes("fixtures", "animation", "camera_frame.png");
    const camFadeJson = readOracleUtf8("fixtures", "animation", "transition_camera_fade.json");
    const expectedCamFadeRgba = readOracleBytes("fixtures", "animation", "transition_camera_fade.rgba");
    const expectedCamFadePng = readOracleBytes("fixtures", "animation", "transition_camera_fade.png");

    using doc = defaultMod.compile(animSpec, fonts, images);
    assert.strictEqual("checkTextFills" in doc, false);

    // 1. Animated renderFrame / renderPng (with SpotlightSpec) & resting identity parity.
    using sess = doc.rasterSession('{"size":{"type":"canvas","width":640,"height":360}}');
    const restingDefault = sess.renderFrame("1");
    const restingNull = sess.renderFrame("1", null);
    const restingEmpty = sess.renderFrame("1", "{}");
    const restingSpotZero = sess.renderFrame(
      "1",
      '{"spotlight":{"cutouts":[{"region":{"type":"target","target":{"type":"node","id":"rev-chart"}}}],"dimOpacity":0.25,"opacity":0}}',
    );
    const restingSpotDim1 = sess.renderFrame(
      "1",
      '{"spotlight":{"cutouts":[{"region":{"type":"target","target":{"type":"node","id":"rev-chart"}}}],"dimOpacity":1,"opacity":1}}',
    );
    assertBytesEqual(restingNull, restingDefault, "renderFrame(1, null) resting identity");
    assertBytesEqual(restingEmpty, restingDefault, "renderFrame(1, '{}') resting identity");
    assertBytesEqual(restingSpotZero, restingDefault, "spotlight opacity=0 resting identity");
    assertBytesEqual(restingSpotDim1, restingDefault, "spotlight dimOpacity=1 resting identity");

    const actualAnimRgba = sess.renderFrame("1", frameStateJson);
    assert.strictEqual(sess.lastFrameWidth(), expectedAnimSize.width);
    assert.strictEqual(sess.lastFrameHeight(), expectedAnimSize.height);
    assertBytesEqual(actualAnimRgba, expectedAnimRgba, "animated renderFrame RGBA8 parity");
    assertBytesEqual(
      sess.renderPng("1", frameStateJson),
      expectedAnimPng,
      "animated renderPng parity",
    );

    // 2. Cross-page renderTransition / renderTransitionPng parity (fade & slide).
    const actualFadeRgba = sess.renderTransition("1", '"scene2"', fadeJson);
    assert.strictEqual(sess.lastFrameWidth(), 640);
    assert.strictEqual(sess.lastFrameHeight(), 360);
    assertBytesEqual(actualFadeRgba, expectedFadeRgba, "transition fade RGBA8 parity");
    assertBytesEqual(
      sess.renderTransitionPng("1", '"scene2"', fadeJson),
      expectedFadePng,
      "transition fade PNG parity",
    );

    const actualSlideRgba = sess.renderTransition("1", '"scene2"', slideJson);
    assert.strictEqual(sess.lastFrameWidth(), 640);
    assert.strictEqual(sess.lastFrameHeight(), 360);
    assertBytesEqual(actualSlideRgba, expectedSlideRgba, "transition slide RGBA8 parity");
    assertBytesEqual(
      sess.renderTransitionPng("1", '"scene2"', slideJson),
      expectedSlidePng,
      "transition slide PNG parity",
    );

    // 3. Vector camera zoom + spotlight frame & transition parity.
    assertBytesEqual(
      sess.renderFrame("1", cameraStateJson),
      expectedCameraRgba,
      "camera renderFrame RGBA8 parity",
    );
    assertBytesEqual(
      sess.renderPng("1", cameraStateJson),
      expectedCameraPng,
      "camera renderPng parity",
    );
    assertBytesEqual(
      sess.renderTransition("1", '"scene2"', camFadeJson),
      expectedCamFadeRgba,
      "camera transition fade RGBA8 parity",
    );
    assertBytesEqual(
      sess.renderTransitionPng("1", '"scene2"', camFadeJson),
      expectedCamFadePng,
      "camera transition fade PNG parity",
    );

    // Full-page identity camera matches resting frame byte-for-byte.
    assertBytesEqual(
      sess.renderFrame(
        "1",
        '{"camera":{"rect":{"x":0,"y":0,"width":640,"height":360}}}',
      ),
      restingDefault,
      "identity camera resting parity",
    );

    // Unknown/removed fields -> INVALID_JSON; invalid camera/spotlight bounds -> INVALID_FRAME_STATE.
    for (const badJson of [
      '{"camera":{"rect":{"x":0,"y":0,"width":320,"height":180,"extra":1}}}',
      '{"camera":{"rect":{"x":0,"y":0,"width":320,"height":180},"extra":true}}',
      '{"camera":{"rect":{"x":0,"y":0,"width":320,"height":180},"pinnedNodes":["headline"]}}',
      '{"overrides":[{"target":{"type":"node","id":"headline"},"textFill":{"text":"removed"}}]}',
      '{"spotlight":{"cutouts":[{"region":{"type":"rect","x":0,"y":0,"width":20,"height":20},"extra":1}],"dimOpacity":0.25}}',
    ]) {
      assertF10Error(() => sess.renderFrame("1", badJson), "INVALID_JSON");
    }
    for (const invalidState of [
      '{"camera":{"rect":{"x":-1,"y":0,"width":320,"height":180}}}',
      '{"camera":{"rect":{"x":0,"y":0,"width":650,"height":180}}}',
      '{"camera":{"rect":{"x":0,"y":0,"width":5,"height":2}}}',
      '{"spotlight":{"cutouts":[],"dimOpacity":0.25}}',
      '{"spotlight":{"cutouts":[{"region":{"type":"rect","x":0,"y":0,"width":20,"height":20}}],"dimOpacity":1.5}}',
      '{"spotlight":{"cutouts":[{"region":{"type":"rect","x":0,"y":0,"width":20,"height":20},"weight":2}],"dimOpacity":0.25}}',
      '{"spotlight":{"cutouts":[{"region":{"type":"target","target":{"type":"node","id":"missing"}}}],"dimOpacity":0.25}}',
    ]) {
      assertF10Error(() => sess.renderFrame("1", invalidState), "INVALID_FRAME_STATE");
    }

    // 4. Error contracts on animated frames & transitions.
    assertF10Error(() => sess.renderFrame("1", "{bad"), "INVALID_JSON");
    assertF10Error(() => sess.renderFrame("1", '{"unknown":1}'), "INVALID_JSON");
    // Removed Increment-1 FrameState fields must fail fast with INVALID_JSON over WASM.
    for (const removedFieldJson of [
      '{"overrides":[{"target":{"type":"node","id":"headline"},"textReveal":{"cutoff":{"type":"progress","progress":0.5}}}]}',
      '{"overrides":[{"target":{"type":"node","id":"headline"},"imageTransform":{"scale":1.1}}]}',
      '{"overrides":[{"target":{"type":"node","id":"headline"},"clip":{"type":"wipe","direction":"leftToRight","progress":0.5}}]}',
      '{"overrides":[{"target":{"type":"node","id":"headline"},"transform":{"rotateDeg":15}}]}',
      '{"overrides":[{"target":{"type":"node","id":"headline"},"transform":{"anchor":{"type":"topLeft"}}}]}',
      '{"overrides":[{"target":{"type":"node","id":"headline"},"transform":{"anchor":{"type":"point","x":0,"y":0}}}]}',
      '{"overrides":[{"target":{"type":"node","id":"sep"},"strokeReveal":{"progress":0.5,"mode":"sequential"}}]}',
      '{"overrides":[{"target":{"type":"node","id":"sep"},"strokeReveal":{"progress":0.5,"arrowhead":"lateFade"}}]}',
      '{"overrides":[{"target":{"type":"node","id":"sep"},"strokeReveal":{"progress":0.5,"markers":"alongStroke"}}]}',
      '{"emphasisBoxes":[{"region":{"type":"rect","x":0,"y":0,"width":20,"height":20},"strokeColor":"#dc2626","scale":1.0}]}',
      '{"emphasisBoxes":[{"region":{"type":"rect","x":0,"y":0,"width":20,"height":20},"strokeColor":"#dc2626","strokeStyle":"dashed"}]}',
    ]) {
      assertF10Error(() => sess.renderFrame("1", removedFieldJson), "INVALID_JSON");
    }
    // `fillColor` is supported on EmphasisBox (Wash / Box fill).
    const fillEmphFrame = sess.renderFrame(
      "1",
      '{"emphasisBoxes":[{"region":{"type":"rect","x":0,"y":0,"width":20,"height":20},"strokeColor":"#dc2626","fillColor":"#ffffff"}]}',
    );
    assert.ok(fillEmphFrame instanceof Uint8Array && fillEmphFrame.byteLength > 0);
    // Chart-only wipe is rejected on non-chart targets (including Node targeting a chart).
    assertF10Error(
      () =>
        sess.renderFrame(
          "1",
          '{"overrides":[{"target":{"type":"node","id":"headline"},"wipe":{"progress":0.5}}]}',
        ),
      "INVALID_FRAME_STATE",
    );
    assertF10Error(
      () =>
        sess.renderFrame(
          "1",
          '{"overrides":[{"target":{"type":"node","id":"rev-chart"},"wipe":{"progress":0.5}}]}',
        ),
      "INVALID_FRAME_STATE",
    );
    assertF10Error(
      () =>
        sess.renderFrame(
          "1",
          '{"overrides":[{"target":{"type":"node","id":"missing"},"opacity":0.5}]}',
        ),
      "INVALID_FRAME_STATE",
    );
    assertF10Error(
      () => sess.renderTransition("1", '"scene2"', "{bad"),
      "INVALID_JSON",
    );
    assertF10Error(
      () =>
        sess.renderTransition(
          "1",
          '"scene2"',
          '{"kind":{"type":"fade"},"progress":1.5}',
        ),
      "INVALID_FRAME_STATE",
    );
    assertF10Error(
      () =>
        sess.renderTransition(
          "1",
          '"scene2"',
          '{"kind":{"type":"fade"},"progress":0.0,"caption":{"mode":"outerBar"}}',
        ),
      "INVALID_JSON",
    );
    assertF10Error(
      () =>
        sess.renderTransition(
          "99",
          '"scene2"',
          '{"kind":{"type":"fade"},"progress":0.5}',
        ),
      "INVALID_PAGE_SELECTOR",
    );

    // Mixed-size document under Scale mode rejects renderTransition with RASTER_EMIT_FAILED.
    const cleanSpec = readOracleUtf8("fixtures", "clean", "spec.json");
    using cleanImgs = populateCleanImages(defaultMod, true);
    using cleanDoc = defaultMod.compile(cleanSpec, fonts, cleanImgs);
    using cleanScale = cleanDoc.rasterSession('{"size":{"type":"scale","scale":1}}');
    assertF10Error(
      () =>
        cleanScale.renderTransition(
          "1",
          '"exhibit"',
          '{"kind":{"type":"fade"},"progress":0.5}',
        ),
      "RASTER_EMIT_FAILED",
    );
    assertF10Error(
      () =>
        cleanScale.renderTransitionPng(
          "1",
          '"exhibit"',
          '{"kind":{"type":"fade"},"progress":0.5}',
        ),
      "RASTER_EMIT_FAILED",
    );
  });

  test("Scenario 12: Slide-to-slide Morph transition native-vs-WASM SIMD128 byte parity and error contracts", () => {
    using fonts = defaultMod.FontSet.withBundledLatin();
    using images = new defaultMod.ImageAssets();
    const morphSpec = readOracleUtf8("fixtures", "morph", "spec.json");
    const basicJson = readOracleUtf8("fixtures", "morph", "morph_basic.json");
    const expectedBasicRgba = readOracleBytes(
      "fixtures",
      "morph",
      "morph_basic.rgba",
    );
    const expectedBasicPng = readOracleBytes(
      "fixtures",
      "morph",
      "morph_basic.png",
    );
    const camJson = readOracleUtf8("fixtures", "morph", "morph_camera.json");
    const expectedCamRgba = readOracleBytes(
      "fixtures",
      "morph",
      "morph_camera.rgba",
    );
    const expectedCamPng = readOracleBytes(
      "fixtures",
      "morph",
      "morph_camera.png",
    );
    const zeroMatchJson = readOracleUtf8(
      "fixtures",
      "morph",
      "morph_zero_match.json",
    );
    const expectedZeroMatchRgba = readOracleBytes(
      "fixtures",
      "morph",
      "morph_zero_match.rgba",
    );
    const expectedZeroMatchPng = readOracleBytes(
      "fixtures",
      "morph",
      "morph_zero_match.png",
    );

    using doc = defaultMod.compile(morphSpec, fonts, images);
    using sess = doc.rasterSession(
      '{"size":{"type":"canvas","width":640,"height":360}}',
    );

    // 1. Matched actors + foreground Layer badge + split stroked Box parity.
    const actualBasicRgba = sess.renderTransition(
      '"morph-a"',
      '"morph-b"',
      basicJson,
    );
    assert.strictEqual(sess.lastFrameWidth(), 640);
    assert.strictEqual(sess.lastFrameHeight(), 360);
    assertBytesEqual(
      actualBasicRgba,
      expectedBasicRgba,
      "morph basic RGBA8 parity",
    );
    assertBytesEqual(
      sess.renderTransitionPng('"morph-a"', '"morph-b"', basicJson),
      expectedBasicPng,
      "morph basic PNG parity",
    );

    // 2. Active CameraSpec + SpotlightSpec + EmphasisBox (Auto blend) parity.
    const actualCamRgba = sess.renderTransition(
      '"morph-a"',
      '"morph-b"',
      camJson,
    );
    assertBytesEqual(
      actualCamRgba,
      expectedCamRgba,
      "morph camera + overlays RGBA8 parity",
    );
    assertBytesEqual(
      sess.renderTransitionPng('"morph-a"', '"morph-b"', camJson),
      expectedCamPng,
      "morph camera + overlays PNG parity",
    );

    // 3. Zero-match Fade fallback parity.
    const actualZeroMatchRgba = sess.renderTransition(
      '"no-match-a"',
      '"no-match-b"',
      zeroMatchJson,
    );
    assertBytesEqual(
      actualZeroMatchRgba,
      expectedZeroMatchRgba,
      "morph zero-match fallback RGBA8 parity",
    );
    assertBytesEqual(
      sess.renderTransitionPng('"no-match-a"', '"no-match-b"', zeroMatchJson),
      expectedZeroMatchPng,
      "morph zero-match fallback PNG parity",
    );

    // 4. Reject unknown fields on morph TransitionKind with INVALID_JSON.
    assertF10Error(
      () =>
        sess.renderTransition(
          '"morph-a"',
          '"morph-b"',
          '{"kind":{"type":"morph","extra":1},"progress":0.5}',
        ),
      "INVALID_JSON",
    );
    assertF10Error(
      () =>
        sess.renderTransitionPng(
          '"morph-a"',
          '"morph-b"',
          '{"kind":{"type":"morph","extra":1},"progress":0.5}',
        ),
      "INVALID_JSON",
    );

    // 5. Vector-primitives morph parity (VectorBox PerSide+clip, VectorImage raster+SVG Cover<->Contain,
    //    VectorTextDirect with link_spans, VectorTextCrossFade Newsreader opsz, VectorRule arrowheads).
    const morphVecSpec = readOracleUtf8("fixtures", "morph_vector", "spec.json");
    const morphVecJson = readOracleUtf8(
      "fixtures",
      "morph_vector",
      "morph_vector.json",
    );
    const expectedVecRgba = readOracleBytes(
      "fixtures",
      "morph_vector",
      "morph_vector.rgba",
    );
    const expectedVecPng = readOracleBytes(
      "fixtures",
      "morph_vector",
      "morph_vector.png",
    );
    using vecImages = populateCleanImages(defaultMod, true);
    using vecDoc = defaultMod.compile(morphVecSpec, fonts, vecImages);
    using vecSess = vecDoc.rasterSession(
      '{"size":{"type":"canvas","width":640,"height":360}}',
    );
    const actualVecRgba = vecSess.renderTransition(
      '"vec-a"',
      '"vec-b"',
      morphVecJson,
    );
    assert.strictEqual(vecSess.lastFrameWidth(), 640);
    assert.strictEqual(vecSess.lastFrameHeight(), 360);
    assertBytesEqual(
      actualVecRgba,
      expectedVecRgba,
      "morph vector primitives RGBA8 parity",
    );
    assertBytesEqual(
      vecSess.renderTransitionPng('"vec-a"', '"vec-b"', morphVecJson),
      expectedVecPng,
      "morph vector primitives PNG parity",
    );

    // 6. Semantic Chart Morph parity (rank reorder + highlight + corner legend + smooth Solid->Dashed
    //    lines + grouped->stacked + pie->donut + bar->lollipop + stackedArea wipe:0 + sankey stage).
    const morphChartSpec = readOracleUtf8("fixtures", "morph_chart", "spec.json");
    const chartSemJson = readOracleUtf8(
      "fixtures",
      "morph_chart",
      "morph_chart_semantic.json",
    );
    const expectedChartSemRgba = readOracleBytes(
      "fixtures",
      "morph_chart",
      "morph_chart_semantic.rgba",
    );
    const expectedChartSemPng = readOracleBytes(
      "fixtures",
      "morph_chart",
      "morph_chart_semantic.png",
    );
    const chartCrossJson = readOracleUtf8(
      "fixtures",
      "morph_chart",
      "morph_chart_cross_sankey.json",
    );
    const expectedChartCrossRgba = readOracleBytes(
      "fixtures",
      "morph_chart",
      "morph_chart_cross_sankey.rgba",
    );
    const expectedChartCrossPng = readOracleBytes(
      "fixtures",
      "morph_chart",
      "morph_chart_cross_sankey.png",
    );
    using chartDoc = defaultMod.compile(morphChartSpec, fonts, images);
    using chartSess = chartDoc.rasterSession(
      '{"size":{"type":"canvas","width":640,"height":360}}',
    );
    const actualChartSemRgba = chartSess.renderTransition(
      '"chart-a"',
      '"chart-b"',
      chartSemJson,
    );
    assert.strictEqual(chartSess.lastFrameWidth(), 640);
    assert.strictEqual(chartSess.lastFrameHeight(), 360);
    assertBytesEqual(
      actualChartSemRgba,
      expectedChartSemRgba,
      "morph chart semantic RGBA8 parity",
    );
    assertBytesEqual(
      chartSess.renderTransitionPng('"chart-a"', '"chart-b"', chartSemJson),
      expectedChartSemPng,
      "morph chart semantic PNG parity",
    );
    const actualChartCrossRgba = chartSess.renderTransition(
      '"chart-c"',
      '"chart-d"',
      chartCrossJson,
    );
    assertBytesEqual(
      actualChartCrossRgba,
      expectedChartCrossRgba,
      "morph chart cross-family + sankey RGBA8 parity",
    );
    assertBytesEqual(
      chartSess.renderTransitionPng('"chart-c"', '"chart-d"', chartCrossJson),
      expectedChartCrossPng,
      "morph chart cross-family + sankey PNG parity",
    );

    // 6b. Closed-contour cross-family chart morph (bar<->pie, bar<->lollipop, 1-slice hollow
    //     donut fallback) + semantic Diagram morph (anchored boxes, Edge + Bus with exiting/
    //     entering drops, connector labels, diagram_overrides) parity.
    const morphCdSpec = readOracleUtf8(
      "fixtures",
      "morph_contour_diagram",
      "spec.json",
    );
    const morphCdJson = readOracleUtf8(
      "fixtures",
      "morph_contour_diagram",
      "morph_contour_diagram.json",
    );
    const expectedCdRgba = readOracleBytes(
      "fixtures",
      "morph_contour_diagram",
      "morph_contour_diagram.rgba",
    );
    const expectedCdPng = readOracleBytes(
      "fixtures",
      "morph_contour_diagram",
      "morph_contour_diagram.png",
    );
    using cdDoc = defaultMod.compile(morphCdSpec, fonts, images);
    using cdSess = cdDoc.rasterSession(
      '{"size":{"type":"canvas","width":640,"height":360}}',
    );
    const actualCdRgba = cdSess.renderTransition(
      '"cd-a"',
      '"cd-b"',
      morphCdJson,
    );
    assert.strictEqual(cdSess.lastFrameWidth(), 640);
    assert.strictEqual(cdSess.lastFrameHeight(), 360);
    assertBytesEqual(
      actualCdRgba,
      expectedCdRgba,
      "morph contour + diagram RGBA8 parity",
    );
    assertBytesEqual(
      cdSess.renderTransitionPng('"cd-a"', '"cd-b"', morphCdJson),
      expectedCdPng,
      "morph contour + diagram PNG parity",
    );

    // 6c. Morph pair overrides (`exclude` + `pairs`) native-vs-WASM SIMD128 parity & error contracts (Scenario 11).
    const morphPoSpec = readOracleUtf8(
      "fixtures",
      "morph_pair_overrides",
      "spec.json",
    );
    const crossOvJson = readOracleUtf8(
      "fixtures",
      "morph_pair_overrides",
      "morph_cross_overrides.json",
    );
    const expectedCrossOvRgba = readOracleBytes(
      "fixtures",
      "morph_pair_overrides",
      "morph_cross_overrides.rgba",
    );
    const expectedCrossOvPng = readOracleBytes(
      "fixtures",
      "morph_pair_overrides",
      "morph_cross_overrides.png",
    );
    const sameAsymJson = readOracleUtf8(
      "fixtures",
      "morph_pair_overrides",
      "morph_same_page_asymmetric.json",
    );
    const expectedSameAsymRgba = readOracleBytes(
      "fixtures",
      "morph_pair_overrides",
      "morph_same_page_asymmetric.rgba",
    );
    const expectedSameAsymPng = readOracleBytes(
      "fixtures",
      "morph_pair_overrides",
      "morph_same_page_asymmetric.png",
    );
    using poDoc = defaultMod.compile(morphPoSpec, fonts, images);
    using poSess = poDoc.rasterSession(
      '{"size":{"type":"canvas","width":640,"height":360}}',
    );
    const actualCrossOvRgba = poSess.renderTransition(
      '"po-a"',
      '"po-b"',
      crossOvJson,
    );
    assert.strictEqual(poSess.lastFrameWidth(), 640);
    assert.strictEqual(poSess.lastFrameHeight(), 360);
    assertBytesEqual(
      actualCrossOvRgba,
      expectedCrossOvRgba,
      "morph cross-page exclude+pairs RGBA8 parity",
    );
    assertBytesEqual(
      poSess.renderTransitionPng('"po-a"', '"po-b"', crossOvJson),
      expectedCrossOvPng,
      "morph cross-page exclude+pairs PNG parity",
    );
    const actualSameAsymRgba = poSess.renderTransition(
      '"po-same"',
      '"po-same"',
      sameAsymJson,
    );
    assertBytesEqual(
      actualSameAsymRgba,
      expectedSameAsymRgba,
      "morph same-page asymmetric pairs RGBA8 parity",
    );
    assertBytesEqual(
      poSess.renderTransitionPng('"po-same"', '"po-same"', sameAsymJson),
      expectedSameAsymPng,
      "morph same-page asymmetric pairs PNG parity",
    );

    // Reject unknown keys on MorphPair with INVALID_JSON.
    assertF10Error(
      () =>
        poSess.renderTransition(
          '"po-a"',
          '"po-b"',
          '{"kind":{"type":"morph","pairs":[{"from":"hero-card","to":"topology-bar","extra":1}]},"progress":0.5}',
        ),
      "INVALID_JSON",
    );
    assertF10Error(
      () =>
        poSess.renderTransitionPng(
          '"po-a"',
          '"po-b"',
          '{"kind":{"type":"morph","pairs":[{"from":"hero-card","to":"topology-bar","extra":1}]},"progress":0.5}',
        ),
      "INVALID_JSON",
    );

    // Reject invalid exclude/pairs with INVALID_FRAME_STATE at progress = 0.0 and 0.5.
    for (const progress of [0.0, 0.5]) {
      for (const badKind of [
        '{"type":"morph","exclude":["missing-id"]}',
        '{"type":"morph","pairs":[{"from":"missing-from","to":"topology-bar"}]}',
        '{"type":"morph","pairs":[{"from":"hero-card","to":"missing-to"}]}',
        '{"type":"morph","exclude":["hero-card"],"pairs":[{"from":"hero-card","to":"topology-bar"}]}',
        '{"type":"morph","exclude":["hdr","hdr"]}',
      ]) {
        const specPayload = `{"kind":${badKind},"progress":${progress}}`;
        assertF10Error(
          () => poSess.renderTransition('"po-a"', '"po-b"', specPayload),
          "INVALID_FRAME_STATE",
        );
        assertF10Error(
          () => poSess.renderTransitionPng('"po-a"', '"po-b"', specPayload),
          "INVALID_FRAME_STATE",
        );
      }
    }

    // 6d. Morph chart numeric ticking native-vs-WASM SIMD128 parity (Spec 7 Scenario 9).
    const morphTickSpec = readOracleUtf8(
      "fixtures",
      "morph_chart_ticking",
      "spec.json",
    );
    using tickDoc = defaultMod.compile(morphTickSpec, fonts, images);
    using tickSess = tickDoc.rasterSession(
      '{"size":{"type":"canvas","width":640,"height":360}}',
    );
    for (const caseName of ["morph_tick_mid", "morph_tick_wide"]) {
      const transJson = readOracleUtf8(
        "fixtures",
        "morph_chart_ticking",
        `${caseName}.json`,
      );
      const expectedRgba = readOracleBytes(
        "fixtures",
        "morph_chart_ticking",
        `${caseName}.rgba`,
      );
      const expectedPng = readOracleBytes(
        "fixtures",
        "morph_chart_ticking",
        `${caseName}.png`,
      );
      const actualRgba = tickSess.renderTransition(
        '"tick-a"',
        '"tick-b"',
        transJson,
      );
      assert.strictEqual(tickSess.lastFrameWidth(), 640);
      assert.strictEqual(tickSess.lastFrameHeight(), 360);
      assertBytesEqual(
        actualRgba,
        expectedRgba,
        `${caseName} RGBA8 parity`,
      );
      assertBytesEqual(
        tickSess.renderTransitionPng('"tick-a"', '"tick-b"', transJson),
        expectedPng,
        `${caseName} PNG parity`,
      );
    }

    // 6e. Morph chart 1-to-N rect split & N-to-1 merge native-vs-WASM SIMD128 parity (Spec 8 Scenario 9).
    const morphSplitRectSpec = readOracleUtf8(
      "fixtures",
      "morph_chart_split_rect",
      "spec.json",
    );
    using splitRectDoc = defaultMod.compile(morphSplitRectSpec, fonts, images);
    using splitRectSess = splitRectDoc.rasterSession(
      '{"size":{"type":"canvas","width":640,"height":360}}',
    );
    for (const [caseName, fromPage, toPage] of [
      ["split_axis1_mid", '"split-a"', '"split-b"'],
      ["split_axis1_dimmed", '"split-a"', '"split-b"'],
      ["merge_axis1_rev", '"split-b"', '"split-a"'],
      ["split_axis2_mid", '"axis2-a"', '"axis2-b"'],
      ["merge_axis2_rev", '"axis2-b"', '"axis2-a"'],
    ]) {
      const transJson = readOracleUtf8(
        "fixtures",
        "morph_chart_split_rect",
        `${caseName}.json`,
      );
      const expectedRgba = readOracleBytes(
        "fixtures",
        "morph_chart_split_rect",
        `${caseName}.rgba`,
      );
      const expectedPng = readOracleBytes(
        "fixtures",
        "morph_chart_split_rect",
        `${caseName}.png`,
      );
      const actualRgba = splitRectSess.renderTransition(
        fromPage,
        toPage,
        transJson,
      );
      assert.strictEqual(splitRectSess.lastFrameWidth(), 640);
      assert.strictEqual(splitRectSess.lastFrameHeight(), 360);
      assertBytesEqual(
        actualRgba,
        expectedRgba,
        `${caseName} RGBA8 parity`,
      );
      assertBytesEqual(
        splitRectSess.renderTransitionPng(fromPage, toPage, transJson),
        expectedPng,
        `${caseName} PNG parity`,
      );
    }

    // 6f. Morph chart 1-to-N contour split & N-to-1 merge native-vs-WASM SIMD128 parity (Spec 9 Scenario 6).
    const morphSplitContourSpec = readOracleUtf8(
      "fixtures",
      "morph_chart_split_contour",
      "spec.json",
    );
    using splitContourDoc = defaultMod.compile(
      morphSplitContourSpec,
      fonts,
      images,
    );
    using splitContourSess = splitContourDoc.rasterSession(
      '{"size":{"type":"canvas","width":640,"height":360}}',
    );
    const contourRgbaByCase = new Map();
    for (const [caseName, fromPage, toPage] of [
      ["split_polar_early", '"polar-a"', '"polar-b"'],
      ["split_polar_mid", '"polar-a"', '"polar-b"'],
      ["merge_polar_rev", '"polar-b"', '"polar-a"'],
      ["split_bubble_mid", '"bubble-a"', '"bubble-b"'],
      ["split_bubble_dimmed", '"bubble-a"', '"bubble-b"'],
      ["merge_bubble_rev", '"bubble-b"', '"bubble-a"'],
    ]) {
      const transJson = readOracleUtf8(
        "fixtures",
        "morph_chart_split_contour",
        `${caseName}.json`,
      );
      const expectedRgba = readOracleBytes(
        "fixtures",
        "morph_chart_split_contour",
        `${caseName}.rgba`,
      );
      const expectedPng = readOracleBytes(
        "fixtures",
        "morph_chart_split_contour",
        `${caseName}.png`,
      );
      const actualRgba = splitContourSess.renderTransition(
        fromPage,
        toPage,
        transJson,
      );
      assert.strictEqual(splitContourSess.lastFrameWidth(), 640);
      assert.strictEqual(splitContourSess.lastFrameHeight(), 360);
      assertBytesEqual(
        actualRgba,
        expectedRgba,
        `${caseName} RGBA8 parity`,
      );
      assertBytesEqual(
        splitContourSess.renderTransitionPng(fromPage, toPage, transJson),
        expectedPng,
        `${caseName} PNG parity`,
      );
      contourRgbaByCase.set(caseName, actualRgba);
    }
    // Verify time-reversal symmetry inside WASM SIMD128 as well.
    assertBytesEqual(
      contourRgbaByCase.get("split_polar_mid"),
      contourRgbaByCase.get("merge_polar_rev"),
      "WASM polar Split(0.5) == Merge(0.5) symmetry",
    );
    assertBytesEqual(
      contourRgbaByCase.get("split_bubble_dimmed"),
      contourRgbaByCase.get("merge_bubble_rev"),
      "WASM dimmed bubble Split(0.75) == Merge(0.25) symmetry",
    );

    // 7. Minimal (--no-default-features) build still compiles and rejects rasterSession with RASTER_EMIT_FAILED.
    assert.strictEqual(minimalMod.hasRasterSupport(), false);
    using minFonts = new minimalMod.FontSet();
    using minImages = new minimalMod.ImageAssets();
    const manifest = JSON.parse(readOracleUtf8("fonts", "manifest.json"));
    for (const file of manifest) {
      minFonts.register(readOracleBytes("fonts", file));
    }
    using minDoc = minimalMod.compile(morphSpec, minFonts, minImages);
    assertF10Error(() => minDoc.rasterSession(), "RASTER_EMIT_FAILED");
  });

  test("Scenario 13: charts_parity 6-preset + log10 native-vs-WASM bit-for-bit parity across default and minimal builds", () => {
    const specJson = readOracleUtf8("fixtures", "charts_parity", "spec.json");
    const expectedDiagnostics = readOracleUtf8(
      "fixtures",
      "charts_parity",
      "diagnostics.json",
    );
    const expectedSummary = readOracleUtf8(
      "fixtures",
      "charts_parity",
      "summary.json",
    );
    const expectedTargets = readOracleUtf8(
      "fixtures",
      "charts_parity",
      "targets.json",
    );
    const expectedPdf = readOracleBytes(
      "fixtures",
      "charts_parity",
      "output.pdf",
    );
    const expectedPptx = readOracleBytes(
      "fixtures",
      "charts_parity",
      "output.pptx",
    );
    const expectedSizeJson = readOracleUtf8(
      "fixtures",
      "charts_parity",
      "raster_scale1_size.json",
    );
    const expectedSize = JSON.parse(expectedSizeJson);
    const expectedRgba = readOracleBytes(
      "fixtures",
      "charts_parity",
      "raster_scale1.rgba",
    );
    const expectedPng = readOracleBytes(
      "fixtures",
      "charts_parity",
      "raster_scale1.png",
    );

    // 1. Default build: audit, targets, PDF, PPTX, and SIMD128 RGBA8/PNG parity.
    using fonts = defaultMod.FontSet.withBundledLatin();
    using images = new defaultMod.ImageAssets();
    using doc = defaultMod.compile(specJson, fonts, images);
    assert.strictEqual(doc.diagnostics(), expectedDiagnostics);
    assert.strictEqual(doc.diagnostics(), "[]");
    assert.strictEqual(doc.summary(), expectedSummary);
    const actualTargets = doc.targets();
    assert.strictEqual(actualTargets, expectedTargets);
    const parsedTargets = JSON.parse(actualTargets);
    const chartPresets = parsedTargets.pages[0].nodes
      .filter((n) => n.kind === "chart")
      .map((n) => n.detail.preset);
    assert.deepStrictEqual(chartPresets, [
      "horizontalBars",
      "groupedHorizontalBars",
      "stackedHorizontalBars",
      "footballField",
      "scatter",
      "xyLines",
    ]);

    assertBytesEqual(doc.emitPdf(), expectedPdf, "charts_parity emitPdf()");
    assertBytesEqual(doc.emitPptx(), expectedPptx, "charts_parity emitPptx()");

    using sess = doc.rasterSession('{"size":{"type":"scale","scale":1}}');
    assert.strictEqual(sess.pagePixelSize("1"), expectedSizeJson);
    const actualRgba = sess.renderFrame("1");
    assert.strictEqual(sess.lastFrameWidth(), expectedSize.width);
    assert.strictEqual(sess.lastFrameHeight(), expectedSize.height);
    assertBytesEqual(actualRgba, expectedRgba, "charts_parity RGBA8 parity");
    assertBytesEqual(
      sess.renderPng("1"),
      expectedPng,
      "charts_parity PNG parity",
    );

    // 2. Minimal (--no-default-features) build: audit, targets, PDF parity + feature-gate rejections.
    using minFonts = new minimalMod.FontSet();
    using minImages = new minimalMod.ImageAssets();
    const manifest = JSON.parse(readOracleUtf8("fonts", "manifest.json"));
    for (const fileName of manifest) {
      minFonts.register(readOracleBytes("fonts", fileName));
    }
    using minDoc = minimalMod.compile(specJson, minFonts, minImages);
    assert.strictEqual(minDoc.diagnostics(), expectedDiagnostics);
    assert.strictEqual(minDoc.summary(), expectedSummary);
    assert.strictEqual(minDoc.targets(), expectedTargets);
    assertBytesEqual(
      minDoc.emitPdf(),
      expectedPdf,
      "minimal charts_parity emitPdf()",
    );
    assertF10Error(() => minDoc.emitPptx(), "PPTX_EMIT_FAILED");
    assertF10Error(() => minDoc.rasterSession(), "RASTER_EMIT_FAILED");
  });
});
