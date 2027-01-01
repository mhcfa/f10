/**
 * Token-efficient plain-text formatter for `VideoAuditReport`.
 *
 * Pure ES2023 browser-safe TypeScript with zero resolver, timeline, or WASM runtime coupling.
 */

import { F10Error, formatUnknownValue } from "../errors.js";
import type { VideoAuditReport, VideoAuditSceneEntry } from "./spec.js";

function formatClock(sec: number): string {
  const totalCs = Math.round(Math.max(0, sec) * 100);
  const mins = Math.floor(totalCs / 6000);
  const remSec = (totalCs % 6000) / 100;
  return `${String(mins).padStart(2, "0")}:${remSec.toFixed(2).padStart(5, "0")}`;
}

function formatTransitionLabel(tr: VideoAuditSceneEntry["transition"]): string {
  switch (tr.type) {
    case "cut":
      return "cut";
    case "fade":
      return tr.durationSec !== undefined ? `fade(${tr.durationSec}s)` : "fade";
    case "slide":
      return tr.durationSec !== undefined
        ? `slide(${tr.direction}, ${tr.durationSec}s)`
        : `slide(${tr.direction})`;
    case "morph": {
      const parts: string[] = [];
      if (tr.durationSec !== undefined) {
        parts.push(`${tr.durationSec}s`);
      }
      if (tr.pairs !== undefined && tr.pairs.length > 0) {
        parts.push(`${tr.pairs.length} ${tr.pairs.length === 1 ? "pair" : "pairs"}`);
      }
      if (tr.exclude !== undefined && tr.exclude.length > 0) {
        parts.push(`${tr.exclude.length} exclude`);
      }
      return parts.length > 0 ? `morph(${parts.join(", ")})` : "morph";
    }
    default: {
      const unreachable: never = tr;
      throw new F10Error(
        "INVALID_VALUE",
        `unexpected SceneTransitionSpec: ${formatUnknownValue(unreachable)}`,
      );
    }
  }
}

/** Formats a `VideoAuditReport` into a concise, deterministic plain-text audit view. */
export function formatVideoAuditText(report: VideoAuditReport): string {
  const lines: string[] = [];
  const status = report.hasErrors ? "FAIL" : "OK";
  lines.push(
    `Video Audit [${status}] ${report.video.widthPx}x${report.video.heightPx} @ ${report.video.fps}fps | errors=${report.errorCount} warnings=${report.warningCount}`,
  );

  if (
    report.totalDurationSec !== undefined &&
    report.totalFrames !== undefined &&
    report.uniqueRenderUnits !== undefined &&
    report.activeFrames !== undefined &&
    report.staticHoldFrames !== undefined &&
    report.transitionFrames !== undefined
  ) {
    lines.push(
      `Timeline: ${report.totalDurationSec.toFixed(2)}s | frames=${report.totalFrames} (unique=${report.uniqueRenderUnits}, active=${report.activeFrames}, staticHold=${report.staticHoldFrames}, transition=${report.transitionFrames})`,
    );
  }

  for (const sc of report.scenes) {
    const pagePart = sc.page !== undefined ? `page ${sc.page} ` : "";
    const rangePart =
      sc.startSec !== undefined && sc.endSec !== undefined
        ? ` [${formatClock(sc.startSec)} - ${formatClock(sc.endSec)}]`
        : "";
    lines.push(
      `Scene ${sc.sceneIndex} (${pagePart}pageId="${sc.pageId}", transition=${formatTransitionLabel(sc.transition)})${rangePart}`,
    );
    for (const b of sc.beats) {
      const timePrefix =
        b.startSec !== undefined && b.endSec !== undefined
          ? `[${formatClock(b.startSec)} - ${formatClock(b.endSec)}] `
          : "";
      const timingLabel = b.audioFile !== undefined ? "audio" : "duration";
      const timingDetail =
        b.activeDurationSec !== undefined && b.exactSilencePadSec !== undefined
          ? ` (${timingLabel} ${b.activeDurationSec.toFixed(2)}s + pad ${b.exactSilencePadSec.toFixed(2)}s)`
          : "";
      const actionsDetail = b.actions.length > 0 ? ` | actions: ${b.actions.join(", ")}` : "";
      const captionDetail =
        b.captionText !== undefined ? ` | caption: ${JSON.stringify(b.captionText)}` : "";
      lines.push(
        `  ${timePrefix}beat "${b.beatKey}"${timingDetail}${actionsDetail}${captionDetail}`,
      );
    }
  }

  if (report.unreferencedTargets.length > 0) {
    const items = report.unreferencedTargets.map((u) => `${u.pageId}#${u.nodeId}`).join(", ");
    lines.push(`Unreferenced targets (${report.unreferencedTargets.length}): ${items}`);
  }

  if (report.diagnostics.length > 0) {
    lines.push(`Diagnostics (${report.diagnostics.length}):`);
    for (const d of report.diagnostics) {
      const sev = d.severity === "error" ? "ERROR" : "WARN";
      const locParts: string[] = [];
      if (d.sceneIndex !== undefined) {
        locParts.push(`scene ${d.sceneIndex}`);
      }
      if (d.beatIndex !== undefined) {
        locParts.push(`beat ${d.beatIndex}`);
      }
      if (d.pageId !== undefined) {
        locParts.push(`pageId="${d.pageId}"`);
      }
      if (d.target !== undefined) {
        locParts.push(`target="${d.target}"`);
      }
      const loc = locParts.length > 0 ? ` (${locParts.join(", ")})` : "";
      lines.push(`  ${sev} [${d.code}]${loc}: ${d.message}`);
    }
  }

  return `${lines.join("\n")}\n`;
}
