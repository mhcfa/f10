import type { Rect, Size } from "../../audit.js";
import { clamp01, easeInOutCubic, lerp, normalizeZero } from "../easing.js";
import type { CameraRect } from "../runtime.js";
import { TIMING_EPS_SEC } from "./types.js";
import type { CameraPose, CameraSegment, CameraViewport, RawZoomAction } from "./types.js";

// ---------------------------------------------------------------------------
// Camera framing & piecewise continuous camera choreography
// ---------------------------------------------------------------------------

export function createCameraViewport(
  pageSize: Size,
  vpW: number,
  vpH: number,
): CameraViewport | undefined {
  const pageW = pageSize.width;
  const pageH = pageSize.height;
  if (
    !Number.isFinite(pageW) ||
    !Number.isFinite(pageH) ||
    pageW <= 0 ||
    pageH <= 0 ||
    !Number.isFinite(vpW) ||
    !Number.isFinite(vpH) ||
    vpW <= 0 ||
    vpH <= 0
  ) {
    return undefined;
  }
  const scaleX = vpW / pageW;
  const scaleY = vpH / pageH;
  const restScale = Math.min(scaleX, scaleY);
  if (!Number.isFinite(restScale) || restScale <= 0) {
    return undefined;
  }
  const vwRest = scaleX <= scaleY ? pageW : vpW / restScale;
  const vhRest = scaleY <= scaleX ? pageH : vpH / restScale;
  const restX0 = scaleX <= scaleY ? 0 : normalizeZero(Math.min(0, (pageW - vwRest) * 0.5));
  const restY0 = scaleY <= scaleX ? 0 : normalizeZero(Math.min(0, (pageH - vhRest) * 0.5));
  const restX1 = scaleX <= scaleY ? pageW : normalizeZero(pageW - restX0);
  const restY1 = scaleY <= scaleX ? pageH : normalizeZero(pageH - restY0);
  return {
    pageW,
    pageH,
    vpW,
    vpH,
    restScale,
    vwRest,
    vhRest,
    restX0,
    restY0,
    restX1,
    restY1,
  };
}

function restingCameraPose(vp: CameraViewport): CameraPose {
  return {
    viewX: vp.restX0,
    viewY: vp.restY0,
    zoom: 1,
  };
}

function cameraPosesEqual(a: CameraPose, b: CameraPose): boolean {
  return a.viewX === b.viewX && a.viewY === b.viewY && a.zoom === b.zoom;
}

function clampSettledCameraPose(
  cx: number,
  cy: number,
  rawZoom: number,
  vp: CameraViewport,
): CameraPose {
  const zoom = rawZoom <= 1 + 1e-9 ? 1 : rawZoom;
  if (zoom === 1) {
    return restingCameraPose(vp);
  }
  const vw = vp.vwRest / zoom;
  const vh = vp.vhRest / zoom;
  const viewX =
    vw >= vp.pageW ? (vp.pageW - vw) * 0.5 : Math.min(Math.max(0, cx - vw * 0.5), vp.pageW - vw);
  const viewY =
    vh >= vp.pageH ? (vp.pageH - vh) * 0.5 : Math.min(Math.max(0, cy - vh * 0.5), vp.pageH - vh);
  return {
    viewX: normalizeZero(viewX),
    viewY: normalizeZero(viewY),
    zoom: normalizeZero(zoom),
  };
}

export function cameraPoseToRect(pose: CameraPose, vp: CameraViewport): CameraRect {
  if (pose.zoom <= 1 + 1e-9) {
    return {
      x: 0,
      y: 0,
      width: normalizeZero(vp.pageW),
      height: normalizeZero(vp.pageH),
    };
  }
  const width = normalizeZero(vp.vwRest / pose.zoom);
  const height = normalizeZero(vp.vhRest / pose.zoom);
  return {
    x: normalizeZero(pose.viewX),
    y: normalizeZero(pose.viewY),
    width,
    height,
  };
}

export function computeZoomTargetPose(
  vp: CameraViewport,
  targetRect: Rect,
  paddingPt: number,
  maxZoom: number,
): CameraPose {
  const px0 = Math.max(0, targetRect.x - paddingPt);
  const py0 = Math.max(0, targetRect.y - paddingPt);
  const px1 = Math.min(vp.pageW, targetRect.x + targetRect.width + paddingPt);
  const py1 = Math.min(vp.pageH, targetRect.y + targetRect.height + paddingPt);
  const pw = px1 - px0;
  const ph = py1 - py0;
  if (!Number.isFinite(pw) || !Number.isFinite(ph) || pw <= 0 || ph <= 0) {
    return restingCameraPose(vp);
  }

  const pcx = (px0 + px1) * 0.5;
  const pcy = (py0 + py1) * 0.5;
  const effScaleRaw = Math.min(vp.vpW / pw, vp.vpH / ph);
  const zoomRaw = effScaleRaw / vp.restScale;
  const zoom = Math.min(maxZoom, Math.max(1, zoomRaw));
  if (!Number.isFinite(zoom) || zoom <= 1 + 1e-9) {
    return restingCameraPose(vp);
  }

  return clampSettledCameraPose(pcx, pcy, zoom, vp);
}

function interpolateCameraPose(
  a: CameraPose,
  b: CameraPose,
  e: number,
  vp: CameraViewport,
): CameraPose {
  const maxZoom = Math.max(a.zoom, b.zoom);
  let zoom: number;
  let alpha: number;
  if (Math.abs(b.zoom - a.zoom) <= 1e-12 * maxZoom) {
    zoom = a.zoom;
    alpha = e;
  } else {
    const logRatio = Math.log(b.zoom / a.zoom);
    zoom = a.zoom * Math.exp(e * logRatio);
    alpha = Math.abs(logRatio) <= 1e-7 ? e : Math.expm1(-e * logRatio) / Math.expm1(-logRatio);
  }
  if (zoom <= 1 + 1e-9) {
    return restingCameraPose(vp);
  }
  const vw = vp.vwRest / zoom;
  const vh = vp.vhRest / zoom;
  const maxVx = Math.max(vp.restX0, vp.restX1 - vw);
  const maxVy = Math.max(vp.restY0, vp.restY1 - vh);
  const viewX = Math.min(Math.max(vp.restX0, lerp(a.viewX, b.viewX, alpha)), maxVx);
  const viewY = Math.min(Math.max(vp.restY0, lerp(a.viewY, b.viewY, alpha)), maxVy);
  return {
    viewX: normalizeZero(viewX),
    viewY: normalizeZero(viewY),
    zoom: normalizeZero(zoom),
  };
}

export function evaluateCameraSegments(
  segments: readonly CameraSegment[],
  vp: CameraViewport,
  t: number,
): CameraPose {
  let active: CameraSegment | undefined;
  for (let i = segments.length - 1; i >= 0; i -= 1) {
    const seg = segments[i];
    if (seg !== undefined && seg.startSec <= t + TIMING_EPS_SEC) {
      active = seg;
      break;
    }
  }
  if (active === undefined) {
    return restingCameraPose(vp);
  }
  if (t >= active.endSec - TIMING_EPS_SEC) {
    return active.toPose;
  }
  if (t <= active.startSec + TIMING_EPS_SEC) {
    return active.fromPose;
  }
  const span = active.endSec - active.startSec;
  if (span <= TIMING_EPS_SEC) {
    return active.toPose;
  }
  const u = clamp01((t - active.startSec) / span);
  const e = easeInOutCubic(u);
  return interpolateCameraPose(active.fromPose, active.toPose, e, vp);
}

export function compileCameraSegments(
  rawZooms: readonly RawZoomAction[],
  vp: CameraViewport,
): readonly CameraSegment[] {
  const activeZooms = rawZooms
    .filter((z) => !(Number.isFinite(z.relStart) && z.tStart >= z.relEnd - TIMING_EPS_SEC))
    .toSorted(
      (a, b) => a.tStart - b.tStart || a.beatIndex - b.beatIndex || a.actionIndex - b.actionIndex,
    );

  const restPose = restingCameraPose(vp);
  const segments: CameraSegment[] = [];
  const pushSegment = (
    segStart: number,
    segEnd: number,
    toPose: CameraPose,
    explicitFromPose?: CameraPose,
  ): void => {
    while (segments.length > 0) {
      const last = segments[segments.length - 1];
      if (last !== undefined && last.startSec >= segStart - TIMING_EPS_SEC) {
        segments.pop();
      } else {
        break;
      }
    }
    const fromPose = explicitFromPose ?? evaluateCameraSegments(segments, vp, segStart);
    if (!cameraPosesEqual(fromPose, toPose)) {
      segments.push({
        startSec: normalizeZero(segStart),
        endSec: normalizeZero(Math.max(segStart, segEnd)),
        fromPose,
        toPose,
      });
    }
  };

  for (const z of activeZooms) {
    const effRelStart = Number.isFinite(z.relStart)
      ? Math.max(z.tStart, z.relStart)
      : Number.POSITIVE_INFINITY;
    if (
      z.durationSec === 0 &&
      Number.isFinite(effRelStart) &&
      effRelStart <= z.tStart + TIMING_EPS_SEC
    ) {
      if (!cameraPosesEqual(z.targetPose, restPose)) {
        pushSegment(z.tStart, z.relEnd, restPose, z.targetPose);
      } else {
        pushSegment(z.tStart, z.tStart, restPose);
      }
    } else {
      pushSegment(z.tStart, z.tStart + z.durationSec, z.targetPose);
      if (Number.isFinite(effRelStart)) {
        pushSegment(effRelStart, z.relEnd, restPose);
      }
    }
  }

  return segments;
}
