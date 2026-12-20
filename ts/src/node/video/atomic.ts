/**
 * Internal atomic file-commit helper shared by `cache.ts` and `audio.ts`.
 *
 * Writes `<targetPath>.tmp-<pid>-<uuid>` then renames atomically into place, creating parent
 * directories lazily and removing temporary files on failure.
 *
 * @internal
 */

import { randomUUID } from "node:crypto";
import { mkdir, rename, rm, writeFile } from "node:fs/promises";
import { dirname } from "node:path";

export async function writeFileAtomic(
  targetPath: string,
  data: Uint8Array | string,
): Promise<void> {
  await mkdir(dirname(targetPath), { recursive: true });
  const tmpPath = `${targetPath}.tmp-${process.pid}-${randomUUID()}`;
  try {
    if (typeof data === "string") {
      await writeFile(tmpPath, data, "utf8");
    } else {
      await writeFile(tmpPath, data);
    }
    await rename(tmpPath, targetPath);
  } catch (err: unknown) {
    await rm(tmpPath, { force: true }).catch(() => undefined);
    throw err;
  }
}
