/**
 * FFmpeg-free background music pre-flight readability verification (`assertMusicFileReadable`).
 *
 * Kept strictly separate from `audio.ts` (`node:child_process`) so `check.js` and `bin.js`
 * stay 100% FFmpeg-free and worker-free.
 */

import { access, constants, stat } from "node:fs/promises";

import { describeError } from "../../errors.js";
import { VideoError, isVideoError } from "./errors.js";

/**
 * Verifies that a resolved background music path exists as a regular readable file without
 * spawning FFmpeg, throwing `VideoError("AUDIO_FILE_NOT_FOUND")` on missing, non-file, or
 * unreadable paths.
 *
 * @internal
 */
export async function assertMusicFileReadable(filePath: string): Promise<void> {
  try {
    const info = await stat(filePath);
    if (!info.isFile()) {
      throw new VideoError(
        "AUDIO_FILE_NOT_FOUND",
        `background music path is not a regular file: "${filePath}"`,
      );
    }
    await access(filePath, constants.R_OK);
  } catch (err: unknown) {
    if (isVideoError(err)) {
      throw err;
    }
    throw new VideoError(
      "AUDIO_FILE_NOT_FOUND",
      `background music file not found or unreadable: "${filePath}" (${describeError(err)})`,
      { cause: err },
    );
  }
}
