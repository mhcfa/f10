import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import type { AssetManifest } from "../built.js";
import { F10Error } from "../errors.js";
import { assertLiveImageAssets, ImageAssets, resolveAssetManifestEntries } from "../runtime.js";
import { assertOptionalBaseDir, parseBaseDirOptions } from "../validate.js";
import type { BaseDirOptions } from "./fonts.js";
import { initNode } from "./wasm.js";

export function readImageFileBytes(key: string, filePath: string, baseDir?: string): Uint8Array {
  if (typeof filePath !== "string") {
    throw new F10Error("INVALID_VALUE", `image file path for asset "${key}" must be a string`);
  }
  if (filePath.trim().length === 0) {
    throw new F10Error(
      "INVALID_IMAGE_ASSET",
      `image file path for asset "${key}" must not be empty or whitespace-only`,
    );
  }
  const validatedBaseDir = assertOptionalBaseDir(baseDir);
  const resolvedPath = resolve(validatedBaseDir ?? process.cwd(), filePath);
  try {
    return readFileSync(resolvedPath);
  } catch (err: unknown) {
    throw new F10Error(
      "INVALID_IMAGE_ASSET",
      `failed to read image asset "${key}" from "${filePath}" (resolved: "${resolvedPath}")`,
      { cause: err },
    );
  }
}

/**
 * Reads an image file from disk and inserts its raw bytes under `key` into an existing `ImageAssets`.
 */
export function loadImageFile(
  images: ImageAssets,
  key: string,
  filePath: string,
  options?: BaseDirOptions,
): void {
  initNode();
  assertLiveImageAssets(images);
  const baseDir = parseBaseDirOptions(options, "loadImageFile options");
  const bytes = readImageFileBytes(key, filePath, baseDir);
  images.insert(key, bytes);
}

/**
 * Internal helper hydrating an already-validated raw `AssetManifest` object into a fresh
 * `ImageAssets` handle relative to `baseDir ?? process.cwd()`.
 *
 * @internal
 */
export function hydrateRawAssetManifest(
  manifest: unknown,
  baseDir?: string,
  context = "AssetManifest",
): ImageAssets {
  initNode();
  const hydratedEntries = resolveAssetManifestEntries(
    manifest,
    (key, filePath) => readImageFileBytes(key, filePath, baseDir),
    context,
  );

  const images = new ImageAssets();
  try {
    for (const [key, bytes] of hydratedEntries) {
      images.insert(key, bytes);
    }
    return images;
  } catch (err: unknown) {
    images.dispose();
    throw err;
  }
}

/**
 * Hydrates an `AssetManifest` (mixing `assetBytes` and `assetFile` entries) into a fresh
 * `ImageAssets` handle. Resolves `assetFile` paths relative to `options.baseDir ?? process.cwd()`,
 * fails fast with `F10Error("INVALID_IMAGE_ASSET")` preserving `cause` on disk errors, and frees
 * the WASM handle deterministically on any failure.
 */
export function hydrateAssetManifest(
  manifest: AssetManifest,
  options?: BaseDirOptions,
): ImageAssets {
  initNode();
  const baseDir = parseBaseDirOptions(options, "hydrateAssetManifest options");
  return hydrateRawAssetManifest(manifest, baseDir, "AssetManifest");
}
