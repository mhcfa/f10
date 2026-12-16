import { F10Error } from "./errors.js";
import type { DocumentSpec } from "./spec.js";
import { assertAllowedKeys, defineDataProperty, isPlainRecord } from "./validate.js";

export const BUILT_DOCUMENT_KEYS: ReadonlySet<string> = new Set(["spec", "assets"]);

/**
 * Discriminated binary asset source for `BuiltDocument.assets`.
 */
export type AssetSource =
  | { readonly type: "bytes"; readonly bytes: Uint8Array }
  | { readonly type: "file"; readonly path: string };

export type AssetManifest = Readonly<Record<string, AssetSource>>;

/**
 * Browser-safe document envelope pairing a canonical `DocumentSpec` with optional binary or file
 * asset sources.
 */
export interface BuiltDocument {
  readonly spec: DocumentSpec;
  readonly assets?: AssetManifest;
}

export type DocumentInput = DocumentSpec | BuiltDocument;

const EMPTY_UINT8_ARRAY = new Uint8Array(0);
const TYPED_ARRAY_PROTO: unknown = Object.getPrototypeOf(Uint8Array.prototype);

function getIntrinsicTypedArrayDescriptor(key: PropertyKey): PropertyDescriptor | undefined {
  if (typeof TYPED_ARRAY_PROTO !== "object" || TYPED_ARRAY_PROTO === null) {
    return undefined;
  }
  return Object.getOwnPropertyDescriptor(TYPED_ARRAY_PROTO, key);
}

const TYPED_ARRAY_TAG_DESC = getIntrinsicTypedArrayDescriptor(Symbol.toStringTag);
const TYPED_ARRAY_BYTE_LENGTH_DESC = getIntrinsicTypedArrayDescriptor("byteLength");
const TYPED_ARRAY_BYTE_OFFSET_DESC = getIntrinsicTypedArrayDescriptor("byteOffset");
const TYPED_ARRAY_BUFFER_DESC = getIntrinsicTypedArrayDescriptor("buffer");
const TYPED_ARRAY_SET_DESC = getIntrinsicTypedArrayDescriptor("set");

export function isGenuineUint8Array(value: unknown): value is Uint8Array {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  if (
    TYPED_ARRAY_TAG_DESC?.get === undefined ||
    TYPED_ARRAY_BYTE_LENGTH_DESC?.get === undefined ||
    TYPED_ARRAY_BYTE_OFFSET_DESC?.get === undefined ||
    TYPED_ARRAY_BUFFER_DESC?.get === undefined
  ) {
    return value instanceof Uint8Array;
  }

  try {
    if (TYPED_ARRAY_TAG_DESC.get.call(value) !== "Uint8Array") {
      return false;
    }
    const byteLength: unknown = TYPED_ARRAY_BYTE_LENGTH_DESC.get.call(value);
    if (
      typeof byteLength !== "number" ||
      !Number.isFinite(byteLength) ||
      byteLength < 0 ||
      !Number.isInteger(byteLength) ||
      byteLength > 0xffffffff
    ) {
      return false;
    }
    if (byteLength === 0) {
      const setFn: unknown = TYPED_ARRAY_SET_DESC?.value;
      if (typeof setFn !== "function") {
        return false;
      }
      Reflect.apply(setFn, EMPTY_UINT8_ARRAY, [value]);
      return true;
    }
    const byteOffset: unknown = TYPED_ARRAY_BYTE_OFFSET_DESC.get.call(value);
    if (
      typeof byteOffset !== "number" ||
      !Number.isFinite(byteOffset) ||
      byteOffset < 0 ||
      !Number.isInteger(byteOffset)
    ) {
      return false;
    }
    const buffer: unknown = TYPED_ARRAY_BUFFER_DESC.get.call(value);
    Reflect.construct(Uint8Array, [buffer, byteOffset, byteLength]);
    return true;
  } catch {
    return false;
  }
}

/**
 * Wraps an in-memory `Uint8Array` into a discriminated `AssetSource`.
 */
export function assetBytes(bytes: Uint8Array): AssetSource {
  if (!isGenuineUint8Array(bytes)) {
    throw new F10Error("INVALID_VALUE", "assetBytes expects a valid Uint8Array");
  }
  return { type: "bytes", bytes };
}

/**
 * Wraps a non-empty file path string into a discriminated `AssetSource`.
 */
export function assetFile(path: string): AssetSource {
  if (typeof path !== "string" || path.trim().length === 0) {
    throw new F10Error("INVALID_VALUE", "assetFile path must not be empty or whitespace-only");
  }
  return { type: "file", path };
}

/**
 * Constructs a canonical `BuiltDocument` envelope without `undefined` own properties.
 */
export function builtDocument(input: BuiltDocument): BuiltDocument {
  if (!isPlainRecord(input)) {
    throw new F10Error("INVALID_VALUE", "builtDocument expects an object with `{ spec, assets? }`");
  }
  if (!Object.hasOwn(input, "spec")) {
    throw new F10Error(
      "INVALID_VALUE",
      "builtDocument requires a `spec` object (pass `{ spec, assets? }`)",
    );
  }
  const spec = input.spec;
  if (!isPlainRecord(spec)) {
    throw new F10Error(
      "INVALID_VALUE",
      "builtDocument requires a `spec` object (pass `{ spec, assets? }`)",
    );
  }
  assertAllowedKeys(input, BUILT_DOCUMENT_KEYS, "builtDocument");

  const result: {
    spec: DocumentSpec;
    assets?: AssetManifest;
  } = {
    spec,
  };

  if (Object.hasOwn(input, "assets")) {
    const rawAssets = input.assets;
    if (rawAssets !== undefined) {
      if (!isPlainRecord(rawAssets)) {
        throw new F10Error("INVALID_VALUE", "builtDocument `assets` must be an object");
      }
      const assets: Record<string, AssetSource> = {};
      for (const [key, source] of Object.entries(rawAssets)) {
        if (source === undefined) continue;
        defineDataProperty(assets, key, source);
      }
      result.assets = assets;
    }
  }
  return result;
}

/**
 * Deterministically distinguishes `BuiltDocument` envelopes from raw `DocumentSpec` inputs.
 */
export function isBuiltDocument(input: unknown): input is BuiltDocument {
  return (
    isPlainRecord(input) &&
    Object.hasOwn(input, "spec") &&
    isPlainRecord(Reflect.get(input, "spec"))
  );
}
