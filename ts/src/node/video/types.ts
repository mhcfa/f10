/**
 * Foundational pure type-only DTO leaf for Node video modules (`ts/src/node/video/`).
 *
 * Imports strictly upstream browser-safe DTOs with zero runtime code or sibling Node imports,
 * breaking all circular type edges across `errors.ts`, `config.ts`, `preflight.ts`, `check.ts`,
 * `beat-audio.ts`, `audio.ts`, `mux.ts`, `pool.ts`, `render.ts`, and `cli/video.ts`.
 */

import type { DocumentSummary } from "../../audit.js";
import type { Diagnostic } from "../../diagnostics.js";
import type { CaptionCue, VideoAuditReport } from "../../video/spec.js";

/**
 * Minimal structural `AbortSignal` interface avoiding ambient `@types/node` or DOM lib coupling
 * in published `.d.ts` declarations.
 *
 * Runtime functions validate native `AbortSignal` instances via `instanceof AbortSignal`.
 */
export interface AbortSignalLike {
  readonly aborted: boolean;
  readonly reason?: unknown;
  addEventListener(
    type: "abort",
    listener: () => void,
    options?: { readonly once?: boolean },
  ): void;
  removeEventListener(type: "abort", listener: () => void): void;
}

export type VideoQuality = "final" | "draft";

export interface LoadedBeatAudio {
  readonly beatKey: string;
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly wavPath: string;
  readonly wavBytes: Uint8Array;
  readonly durationSec: number;
  readonly sampleRate: number;
  readonly channels: 1 | 2;
  readonly frameCount: number;
}

export interface ResolvedStoryboardAudio {
  readonly clips: ReadonlyMap<string, LoadedBeatAudio>;
  readonly beatDurations: ReadonlyMap<string, number>;
  readonly stats: {
    readonly totalBeats: number;
    readonly audioBeats: number;
    readonly silentBeats: number;
  };
}

export interface VideoCheckResult {
  readonly hasErrors: boolean;
  readonly spatialSummary: DocumentSummary;
  readonly spatialDiagnostics: readonly Diagnostic[];
  readonly captionCues?: readonly CaptionCue[];
  readonly videoReport: VideoAuditReport;
  readonly audio?: ResolvedStoryboardAudio;
  readonly musicPath?: string;
}

export interface LoudnessStats {
  readonly inputLufs: number | null;
  readonly outputLufs: number | null;
  readonly outputTruePeakDbtp: number | null;
  readonly outputLraLu: number | null;
  readonly normalizationType: "linear" | "dynamic" | "bypass" | "silent";
}
