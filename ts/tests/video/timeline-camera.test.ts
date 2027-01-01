import { describe, expect, it } from "vitest";

import type { DocumentTargets, Rect } from "../../src/audit.js";
import { auditVideoTimeline } from "../../src/video/audit.js";
import { scene, storyboard, target } from "../../src/video/builders.js";
import { easeInOutCubic, lerp } from "../../src/video/easing.js";
import { computeRectsUnion, resolveStoryboard } from "../../src/video/resolver/index.js";
import type { ResolvedStoryboardResult } from "../../src/video/resolver/index.js";
import {
  analyzeResolvedVideoTimeline,
  solveVideoTimeline,
} from "../../src/video/timeline/index.js";
import { assertMonotonic } from "../helpers/video-timeline.js";

describe("Camera framing, optical dolly, intra-beat zoom, and pre-framed zoom", () => {
  it("computes full-page camera framing, piecewise continuous A->B pans, interrupted releases, FrameRun dedup, warnings, and zoomed transitions", () => {
    const pageW = 960;
    const pageH = 540;
    const aspect = pageW / pageH;
    const fps10 = { widthPx: 960, heightPx: 540, fps: 10 };

    const makeTargets = (): DocumentTargets => ({
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "card-a",
              kind: "box",
              astPath: "a",
              rect: { x: 60, y: 120, width: 320, height: 180 },
            },
            {
              id: "card-b",
              kind: "box",
              astPath: "b",
              rect: { x: 560, y: 140, width: 300, height: 180 },
            },
            {
              id: "full-bg",
              kind: "box",
              astPath: "bg",
              rect: { x: 0, y: 0, width: pageW, height: pageH },
            },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "p2",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "next-card",
              kind: "box",
              astPath: "n",
              rect: { x: 100, y: 100, width: 300, height: 200 },
            },
          ],
          spans: [],
        },
      ],
    });

    const assertValidCameraRect = (r: {
      readonly x: number;
      readonly y: number;
      readonly width: number;
      readonly height: number;
    }): void => {
      expect(r.x).toBeGreaterThanOrEqual(0);
      expect(r.y).toBeGreaterThanOrEqual(0);
      expect(r.width).toBeGreaterThan(0);
      expect(r.height).toBeGreaterThan(0);
      expect(r.x + r.width).toBeLessThanOrEqual(pageW + 1e-6);
      expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
      expect(Math.abs(r.width / r.height - aspect)).toBeLessThan(1e-6);
    };

    // 1. Full-page zoom framing (no pinnedNodes); zooming to full-page smoothly returns to resting `{}`.
    const fullPageTl = solveVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                caption: "Zoom to card-a",
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [{ effect: "zoom", target: target.node("card-a"), until: "sceneEnd" }],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [{ effect: "zoom", target: target.node("full-bg"), durationSec: 0.4 }],
              },
            ],
          }),
        ],
      }),
      targets: makeTargets(),
      video: fps10,
    });
    const fullPageZoomed = fullPageTl.stateAt(8);
    const fullPageZoomedOut = fullPageTl.stateAt(16); // after 0.4s zoom-out to full-bg
    expect(fullPageZoomed.type).toBe("frame");
    expect(fullPageZoomedOut.type).toBe("frame");
    if (fullPageZoomed.type === "frame" && fullPageZoomedOut.type === "frame") {
      const cam = fullPageZoomed.state.camera;
      expect(cam).toBeDefined();
      if (cam !== undefined) {
        assertValidCameraRect(cam.rect);
        const zoom = pageW / cam.rect.width;
        expect(zoom).toBeLessThanOrEqual(3.5 + 1e-9);
        const screenTop = (96 - cam.rect.y) * zoom;
        const screenBottom = (324 - cam.rect.y) * zoom;
        expect(screenTop).toBeGreaterThanOrEqual(-1e-6);
        expect(screenBottom).toBeLessThanOrEqual(pageH + 1e-6);
      }
      // Explicit zoom to full-page smoothly returns to resting `{}` with camera omitted!
      expect(fullPageZoomedOut.state).toEqual({});
    }
    // Mid-zoom-out frame at t=1.2s is strictly between card-a rect and full page!
    const fullPageMidOut = fullPageTl.stateAt(12);
    if (
      fullPageZoomed.type === "frame" &&
      fullPageMidOut.type === "frame" &&
      fullPageZoomed.state.camera !== undefined &&
      fullPageMidOut.state.camera !== undefined
    ) {
      expect(fullPageMidOut.state.camera.rect.width).toBeGreaterThan(
        fullPageZoomed.state.camera.rect.width,
      );
      expect(fullPageMidOut.state.camera.rect.width).toBeLessThan(pageW);
    }

    // 2. Single zoom (`until: "nextBeat"`): easeInOutCubic geometric scale, static-hold FrameRun dedup,
    //    smooth release over `defaults.releaseDurationSec`, and final-beat release before transitionStartSec.
    const singleZoomTl = solveVideoTimeline({
      storyboard: storyboard({
        defaults: { releaseDurationSec: 0.4 },
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "fade", durationSec: 0.3 },
            beats: [
              {
                durationSec: 1.2,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-a"),
                    durationSec: 0.6,
                    until: "nextBeat",
                  },
                ],
              },
              {
                // Unzoomed beat: releases [1.2, 1.6], then rests [1.6, 2.2]
                durationSec: 1.0,
                pauseAfter: 0,
              },
              {
                // Final beat with until: "nextBeat": zooms [2.2, 2.6], holds, releases [3.1, 3.5] before transition [3.5, 3.8]
                durationSec: 1.3,
                pauseAfter: 0.3,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-b"),
                    durationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
            ],
          }),
          scene({
            pageId: "p2",
            beats: [{ durationSec: 0.5, pauseAfter: 0 }],
          }),
        ],
      }),
      targets: makeTargets(),
      video: fps10,
    });
    // Frame 0 (t=0) is unzoomed `{}`.
    const sz0 = singleZoomTl.stateAt(0);
    expect(sz0.type === "frame" && sz0.state.camera === undefined).toBe(true);
    // Frame 3 (t=0.3s, u=0.5, easeInOutCubic(0.5)=0.5): geometric midpoint sqrt(pageW * targetW)!
    const szMid = singleZoomTl.stateAt(3);
    const szHold = singleZoomTl.stateAt(8);
    if (
      szMid.type === "frame" &&
      szHold.type === "frame" &&
      szMid.state.camera !== undefined &&
      szHold.state.camera !== undefined
    ) {
      assertValidCameraRect(szMid.state.camera.rect);
      const expectedGeomW = Math.sqrt(pageW * szHold.state.camera.rect.width);
      expect(Math.abs(szMid.state.camera.rect.width - expectedGeomW)).toBeLessThan(1e-6);
    }
    // Static hold frames [6..12] coalesce into a single static-hold FrameRun!
    const holdRun = singleZoomTl.renderPlan.find(
      (r) => r.startFrame === 6 && r.unit.type === "frame",
    );
    expect(holdRun?.isStaticHold).toBe(true);
    expect(holdRun?.repeatCount).toBe(7); // frames 6,7,8,9,10,11,12 (t=1.2 snaps to startSec of release = fromRect = R_A!)
    // Release mid frame 14 (t=1.4s) is strictly between hold width and pageW; frame 16 (t=1.6s) omits camera!
    const szRelMid = singleZoomTl.stateAt(14);
    const szRelDone = singleZoomTl.stateAt(16);
    expect(szRelMid.type === "frame" && szRelMid.state.camera !== undefined).toBe(true);
    expect(szRelDone.type === "frame" && szRelDone.state.camera === undefined).toBe(true);
    // Outgoing transition at frame 35 (t=3.5s) omits fromState because final-beat until:"nextBeat" released cleanly!
    const szTr = singleZoomTl.stateAt(35);
    expect(szTr.type).toBe("transition");
    if (szTr.type === "transition") {
      expect(szTr.transition.fromState).toBeUndefined();
    }

    // 3. Consecutive zoom beats A -> B:
    //    (a) until:"nextBeat" + delaySec:0 pans directly R_A -> R_B with zero zoom-out bounce.
    //    (b) mid-release delaySec:0.2 (releaseDurationSec=0.4) transitions continuously from mid-release pose.
    //    (c) until:"sceneEnd" preserves fromState.camera across outgoing slide/fade transition even with empty overrides!
    const panTl = solveVideoTimeline({
      storyboard: storyboard({
        defaults: { releaseDurationSec: 0.4 },
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "slide", direction: "left", durationSec: 0.3 },
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-a"),
                    durationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                // Immediate A -> B pan (delaySec: 0)
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-b"),
                    durationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                // Interrupted release: beat 1 releases [2.0, 2.4], beat 2 zooms back to card-a at t=2.2 (delaySec: 0.2)!
                durationSec: 1.0,
                pauseAfter: 0.3,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-a"),
                    delaySec: 0.2,
                    durationSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
          scene({
            pageId: "p2",
            beats: [{ durationSec: 0.5, pauseAfter: 0 }],
          }),
        ],
      }),
      targets: makeTargets(),
      video: fps10,
    });

    const poseA = panTl.stateAt(6);
    const poseB = panTl.stateAt(16);
    expect(poseA.type === "frame" && poseB.type === "frame").toBe(true);
    if (
      poseA.type === "frame" &&
      poseB.type === "frame" &&
      poseA.state.camera !== undefined &&
      poseB.state.camera !== undefined
    ) {
      const maxABWidth = Math.max(poseA.state.camera.rect.width, poseB.state.camera.rect.width);
      // Every frame during direct A -> B pan [10..14] must stay <= max(wA, wB) (zero zoom-out bounce!)
      for (let f = 10; f <= 14; f += 1) {
        const u = panTl.stateAt(f);
        expect(u.type).toBe("frame");
        if (u.type === "frame" && u.state.camera !== undefined) {
          assertValidCameraRect(u.state.camera.rect);
          expect(u.state.camera.rect.width).toBeLessThanOrEqual(maxABWidth + 1e-6);
        }
      }
      // Mid-release interruption at frame 21 (t=2.1, releasing), frame 22 (t=2.2, exact handoff), frame 23 (zooming to A)
      const f21 = panTl.stateAt(21);
      const f22 = panTl.stateAt(22);
      const f23 = panTl.stateAt(23);
      if (
        f21.type === "frame" &&
        f22.type === "frame" &&
        f23.type === "frame" &&
        f21.state.camera !== undefined &&
        f22.state.camera !== undefined &&
        f23.state.camera !== undefined
      ) {
        // At t=2.1 width is growing toward pageW; at t=2.2 it reaches mid-release width sqrt(wB * pageW);
        // at t=2.3 it starts zooming back down toward wA smoothly (width strictly < f22 width)!
        expect(f21.state.camera.rect.width).toBeGreaterThan(poseB.state.camera.rect.width);
        const expectedMidRelW = Math.sqrt(poseB.state.camera.rect.width * pageW);
        expect(Math.abs(f22.state.camera.rect.width - expectedMidRelW)).toBeLessThan(1e-6);
        expect(f23.state.camera.rect.width).toBeLessThan(f22.state.camera.rect.width);
      }
      // Outgoing slide transition preserves fromState.camera even with empty overrides & emphasisBoxes!
      const tr = panTl.stateAt(31);
      expect(tr.type).toBe("transition");
      if (tr.type === "transition") {
        expect(tr.transition.fromState?.overrides).toBeUndefined();
        expect(tr.transition.fromState?.emphasisBoxes).toBeUndefined();
        expect(tr.transition.fromState?.camera).toEqual(poseA.state.camera);
      }
    }

    // 4. Timing warnings: ACTION_EXCEEDS_BEAT (vs beat end / transitionStartSec) & ATTENTION_BEFORE_ENTRANCE.
    const warnAudit = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "fade", durationSec: 0.3 },
            beats: [
              {
                durationSec: 0.4,
                pauseAfter: 0,
                actions: [{ effect: "zoom", target: target.node("card-a"), durationSec: 0.6 }],
              },
              {
                durationSec: 0.6,
                pauseAfter: 0.3,
                actions: [
                  { effect: "reveal", target: target.node("card-a"), durationSec: 0.3 },
                  {
                    effect: "zoom",
                    target: target.node("card-b"),
                    delaySec: 0.3,
                    durationSec: 0.5,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
          scene({
            pageId: "p2",
            beats: [{ durationSec: 0.5, pauseAfter: 0 }],
          }),
        ],
      }),
      targets: makeTargets(),
      video: fps10,
    });
    expect(warnAudit.hasErrors).toBe(false);
    expect(warnAudit.diagnostics.filter((d) => d.code === "ACTION_EXCEEDS_BEAT")).toHaveLength(2);
    expect(
      warnAudit.diagnostics.filter((d) => d.code === "ATTENTION_BEFORE_ENTRANCE"),
    ).toHaveLength(1);
  });

  it("Scenario 4: canvas-aspect widescreen framing (>2.0x), kink-free geometric (cx, cy, logScale) interpolation, boundary clamping, and resting omission", () => {
    const pageW = 612;
    const pageH = 792;
    const vpW = 1920;
    const vpH = 1080;
    const restScale = Math.min(vpW / pageW, vpH / pageH);

    const letterTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "tearsheet",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "exhibit",
              kind: "box",
              astPath: "exhibit",
              rect: { x: 32, y: 240, width: 548, height: 260 },
            },
            {
              id: "corner",
              kind: "box",
              astPath: "corner",
              rect: { x: 480, y: 660, width: 100, height: 80 },
            },
          ],
          spans: [],
        },
      ],
    };

    const sb = storyboard({
      defaults: { releaseDurationSec: 0.6 },
      scenes: [
        scene({
          pageId: "tearsheet",
          beats: [
            {
              id: "hold-rest",
              durationSec: 0.2,
              pauseAfter: 0,
              actions: [],
            },
            {
              id: "zoom-exhibit",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("exhibit"),
                  durationSec: 0.6,
                  paddingPt: 24,
                  maxZoom: 3.5,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "release-to-rest",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [],
            },
            {
              id: "zoom-corner",
              durationSec: 0.8,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("corner"),
                  durationSec: 0.4,
                  paddingPt: 16,
                  maxZoom: 3.5,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({
      storyboard: sb,
      targets: letterTargets,
      video: { widthPx: vpW, heightPx: vpH, fps: 30 },
    });

    const recoverEffScale = (rect: { width: number; height: number }): number =>
      Math.min(vpW / rect.width, vpH / rect.height);

    // 1. Resting beat omits camera completely.
    const fRestStart = tl.stateAt(0);
    expect(fRestStart.type).toBe("frame");
    if (fRestStart.type === "frame") {
      expect(fRestStart.state).toEqual({});
    }

    // 2. Target hold frame on 548pt exhibit zooms > 2.0x relative to restScale (and > 3.0px/pt effScale).
    // Beat 1 starts at 0.2s (frame 6), zoom duration 0.6s -> settled at 0.8s (frame 24).
    const fHold = tl.stateAt(24);
    expect(fHold.type).toBe("frame");
    let holdZoom = 1;
    if (fHold.type === "frame") {
      const rect = fHold.state.camera?.rect;
      expect(rect).toBeDefined();
      if (rect !== undefined) {
        const effScale = recoverEffScale(rect);
        holdZoom = effScale / restScale;
        expect(holdZoom).toBeGreaterThan(2.3);
        expect(effScale).toBeCloseTo(vpW / 596, 6);
        expect(rect.x).toBeGreaterThanOrEqual(0);
        expect(rect.y).toBeGreaterThanOrEqual(0);
        expect(rect.x + rect.width).toBeLessThanOrEqual(pageW + 1e-6);
        expect(rect.y + rect.height).toBeLessThanOrEqual(pageH + 1e-6);
      }
    }

    // 3. Zoom-in [6..24] and release [36..54]: verify resting matte-envelope bounds & page intersection,
    //    monotonic geometric effScale, and exact log-scale match to easeInOutCubic (zero aspect-switch kink).
    const vwRest = vpW / restScale;
    const restX0 = (pageW - vwRest) * 0.5;
    const restX1 = pageW - restX0;
    const zoomInScales: number[] = [];
    for (let f = 7; f <= 24; f += 1) {
      const unit = tl.stateAt(f);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const r = unit.state.camera?.rect;
        expect(r).toBeDefined();
        if (r !== undefined) {
          expect(r.x).toBeGreaterThanOrEqual(restX0 - 1e-6);
          expect(r.y).toBeGreaterThanOrEqual(-1e-6);
          expect(r.width).toBeGreaterThan(0);
          expect(r.height).toBeGreaterThan(0);
          expect(r.x + r.width).toBeLessThanOrEqual(restX1 + 1e-6);
          expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
          expect(r.x).toBeLessThan(pageW);
          expect(r.x + r.width).toBeGreaterThan(0);
          const effScale = recoverEffScale(r);
          const u = (f / 30 - 0.2) / 0.6;
          const expectedZoom = Math.pow(holdZoom, easeInOutCubic(Math.min(1, Math.max(0, u))));
          expect(effScale / restScale).toBeCloseTo(expectedZoom, 6);
          zoomInScales.push(effScale);
        }
      }
    }
    const zoomInFirst = zoomInScales[0];
    const zoomInLast = zoomInScales.at(-1);
    expect(zoomInFirst).toBeDefined();
    expect(zoomInLast).toBeDefined();
    if (zoomInFirst !== undefined && zoomInLast !== undefined) {
      assertMonotonic(zoomInScales, zoomInFirst, zoomInLast, "zoomInEffScale");
    }

    // Release beat starts at 1.2s (frame 36) and completes at 1.8s (frame 54).
    const releaseScales: number[] = [];
    for (let f = 36; f <= 53; f += 1) {
      const unit = tl.stateAt(f);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const r = unit.state.camera?.rect;
        expect(r).toBeDefined();
        if (r !== undefined) {
          expect(r.x).toBeGreaterThanOrEqual(restX0 - 1e-6);
          expect(r.y).toBeGreaterThanOrEqual(-1e-6);
          expect(r.x + r.width).toBeLessThanOrEqual(restX1 + 1e-6);
          expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
          expect(r.x).toBeLessThan(pageW);
          expect(r.x + r.width).toBeGreaterThan(0);
          const effScale = recoverEffScale(r);
          const u = (f / 30 - 1.2) / 0.6;
          const expectedZoom =
            holdZoom * Math.pow(1 / holdZoom, easeInOutCubic(Math.min(1, Math.max(0, u))));
          expect(effScale / restScale).toBeCloseTo(expectedZoom, 6);
          releaseScales.push(effScale);
        }
      }
    }
    const releaseFirst = releaseScales[0];
    const releaseLast = releaseScales.at(-1);
    expect(releaseFirst).toBeDefined();
    expect(releaseLast).toBeDefined();
    if (releaseFirst !== undefined && releaseLast !== undefined) {
      assertMonotonic(releaseScales, releaseFirst, releaseLast, "releaseEffScale");
    }

    // Resting frame after release (frame 54 = 1.8s) omits camera completely!
    const fAfterRelease = tl.stateAt(54);
    expect(fAfterRelease.type).toBe("frame");
    if (fAfterRelease.type === "frame") {
      expect(fAfterRelease.state).toEqual({});
    }

    // 4. Bottom-right corner zoom clamps wire rect strictly inside [0..612, 0..792].
    const fCorner = tl.stateAt(84); // 2.8s (beat 3 started at 2.2s, 0.4s zoom -> settled by 2.6s)
    expect(fCorner.type).toBe("frame");
    if (fCorner.type === "frame") {
      const r = fCorner.state.camera?.rect;
      expect(r).toBeDefined();
      if (r !== undefined) {
        expect(r.x).toBeGreaterThan(0);
        expect(r.y).toBeGreaterThan(0);
        expect(r.x + r.width).toBeCloseTo(pageW, 6);
        expect(r.y + r.height).toBeCloseTo(pageH, 6);
      }
    }
  });

  it("optical camera dolly tracks exact straight screen trajectories with zero page-edge overshoot across widescreen 16:9, native portrait, landscape-on-portrait, equal-zoom pans, time-reversal, and interrupted releases", () => {
    // 1. Widescreen 16:9 (1920x1080) on US Letter (612x792):
    //    - top-left corner zoom (`p5-stack`-like): includes `vw < pageW && viewX < 0` mid-flight,
    //      exact straight diagonal trajectory, exact time-reversal symmetry on release
    //    - top-band zoom (`p1-call`-like): `pageTop` stays pinned at `0.0px` on every frame
    //    - bottom-right corner zoom: asymmetric right matte mid-flight, settled strictly in-page
    //    - equal-zoom pan between two identical-size cards
    //    - interrupted mid-release pan
    {
      const pageW = 612;
      const pageH = 792;
      const vpW = 1920;
      const vpH = 1080;
      const restScale = Math.min(vpW / pageW, vpH / pageH);
      const vwRest = vpW / restScale;
      const restX0 = (pageW - vwRest) * 0.5;
      const restX1 = pageW - restX0;

      const targets: DocumentTargets = {
        pages: [
          {
            page: 1,
            pageId: "p1",
            size: { width: pageW, height: pageH },
            nodes: [
              {
                id: "top-left",
                kind: "box",
                astPath: "tl",
                rect: { x: 32, y: 50, width: 260, height: 156 },
              },
              {
                id: "top-band",
                kind: "box",
                astPath: "tb",
                rect: { x: 32, y: 20, width: 548, height: 220 },
              },
              {
                id: "bot-right",
                kind: "box",
                astPath: "br",
                rect: { x: 340, y: 590, width: 240, height: 170 },
              },
              {
                id: "peer-left",
                kind: "box",
                astPath: "pl",
                rect: { x: 32, y: 340, width: 220, height: 160 },
              },
              {
                id: "peer-right",
                kind: "box",
                astPath: "pr",
                rect: { x: 360, y: 340, width: 220, height: 160 },
              },
            ],
            spans: [],
          },
        ],
      };

      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.6 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "tl-zoom",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-left"),
                      paddingPt: 14,
                      durationSec: 0.6,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "tl-release",
                  durationSec: 0.8,
                  pauseAfter: 0,
                  actions: [],
                },
                {
                  id: "tb-zoom",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-band"),
                      paddingPt: 8,
                      durationSec: 0.6,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "tb-release",
                  durationSec: 0.8,
                  pauseAfter: 0,
                  actions: [],
                },
                {
                  id: "br-zoom",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("bot-right"),
                      paddingPt: 14,
                      durationSec: 0.6,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "pl-zoom",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("peer-left"),
                      paddingPt: 14,
                      durationSec: 0.5,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "pr-equal-pan",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("peer-right"),
                      paddingPt: 14,
                      durationSec: 0.5,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "interrupted-release",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-left"),
                      paddingPt: 14,
                      delaySec: 0.3,
                      durationSec: 0.5,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: { widthPx: vpW, heightPx: vpH, fps: 30 },
      });

      const collect = (startF: number, endF: number): CameraScreenSample[] => {
        const out: CameraScreenSample[] = [];
        for (let f = startF; f <= endF; f += 1) {
          const u = tl.stateAt(f);
          expect(u.type).toBe("frame");
          if (u.type === "frame") {
            const r = u.state.camera?.rect;
            if (r !== undefined) {
              expect(r.x).toBeGreaterThanOrEqual(restX0 - 1e-6);
              expect(r.x + r.width).toBeLessThanOrEqual(restX1 + 1e-6);
              expect(r.y).toBeGreaterThanOrEqual(-1e-6);
              expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
              expect(r.width / r.height).toBeCloseTo(vpW / vpH, 6);
            }
            out.push(decodeCameraSample(r, pageW, pageH, vpW, vpH));
          }
        }
        return out;
      };

      // Top-left zoom [0..18] (0..0.6s) and release [30..48] (1.0..1.6s):
      const tlIn = collect(0, 18);
      const tlOut = collect(30, 48);
      assertStraightAndMonotonic(
        tlIn,
        [
          [0, 0],
          [pageW, 0],
          [0, pageH],
          [162, 128],
        ],
        pageW,
        pageH,
        "16:9 top-left zoom-in",
      );
      assertStraightAndMonotonic(
        tlOut,
        [
          [0, 0],
          [pageW, 0],
          [0, pageH],
          [162, 128],
        ],
        pageW,
        pageH,
        "16:9 top-left release",
      );
      // Must include mid-flight frames where `vw < pageW` AND `viewX < 0` (no kink at vw == pageW!).
      expect(tlIn.some((s) => s.vw < pageW && s.viewX < -1)).toBe(true);
      // Exact time-reversal symmetry: frame `i` of zoom-in matches frame `18 - i` of release!
      for (let i = 0; i <= 18; i += 1) {
        const a = tlIn[i];
        const b = tlOut[18 - i];
        expect(a).toBeDefined();
        expect(b).toBeDefined();
        if (a !== undefined && b !== undefined) {
          expect(a.effScale).toBeCloseTo(b.effScale, 6);
          expect(a.viewX).toBeCloseTo(b.viewX, 6);
          expect(a.viewY).toBeCloseTo(b.viewY, 6);
        }
      }

      // Top-band zoom [54..72] (1.8..2.4s): `pageTop` stays pinned at `0.0px` on EVERY frame!
      const tbIn = collect(54, 72);
      assertStraightAndMonotonic(
        tbIn,
        [
          [0, 0],
          [306, 130],
        ],
        pageW,
        pageH,
        "16:9 top-band zoom",
      );
      for (const sm of tbIn) {
        expect(-sm.viewY * sm.effScale).toBeCloseTo(0, 6);
      }

      // Bottom-right corner zoom [108..126] (3.6..4.2s): right matte mid-flight, settled strictly in-page.
      const brIn = collect(108, 126);
      assertStraightAndMonotonic(
        brIn,
        [
          [0, 0],
          [pageW, pageH],
          [460, 675],
        ],
        pageW,
        pageH,
        "16:9 bottom-right zoom",
      );
      expect(brIn.some((s) => s.vw < pageW && s.viewX + s.vw > pageW + 1)).toBe(true);
      const brSettled = brIn.at(-1);
      expect(brSettled?.viewX).toBeGreaterThanOrEqual(0);
      expect((brSettled?.viewX ?? 0) + (brSettled?.vw ?? 0)).toBeCloseTo(pageW, 6);

      // Equal-zoom pan [168..183] (5.6..6.1s): constant scale, exact straight horizontal pan.
      const eqPan = collect(168, 183);
      assertStraightAndMonotonic(
        eqPan,
        [
          [0, 0],
          [306, 420],
        ],
        pageW,
        pageH,
        "16:9 equal-zoom pan",
      );
      for (const sm of eqPan) {
        expect(sm.effScale).toBeCloseTo(eqPan[0]?.effScale ?? 0, 6);
      }

      // Interrupted mid-release [207..222] (6.9..7.4s): smooth optical dolly from mid-release pose.
      const intPan = collect(207, 222);
      assertStraightAndMonotonic(
        intPan,
        [
          [0, 0],
          [162, 128],
        ],
        pageW,
        pageH,
        "16:9 interrupted release",
      );
    }

    // 2. Native portrait (1080x1398) on US Letter (612x792): beat-to-beat zoom change with zero overshoot.
    {
      const pageW = 612;
      const pageH = 792;
      const vpW = 1080;
      const vpH = 1398;
      const targets: DocumentTargets = {
        pages: [
          {
            page: 1,
            pageId: "p1",
            size: { width: pageW, height: pageH },
            nodes: [
              {
                id: "top-card",
                kind: "box",
                astPath: "a",
                rect: { x: 32, y: 20, width: 260, height: 220 },
              },
              {
                id: "wide-table",
                kind: "box",
                astPath: "b",
                rect: { x: 32, y: 360, width: 548, height: 180 },
              },
            ],
            spans: [],
          },
        ],
      };
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "b0",
                  durationSec: 0.8,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-card"),
                      paddingPt: 14,
                      durationSec: 0.5,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "b1",
                  durationSec: 0.8,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("wide-table"),
                      paddingPt: 8,
                      durationSec: 0.5,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: { widthPx: vpW, heightPx: vpH, fps: 30 },
      });

      const s0Samples: CameraScreenSample[] = [];
      for (let f = 0; f <= 15; f += 1) {
        const u = tl.stateAt(f);
        if (u.type === "frame") {
          s0Samples.push(decodeCameraSample(u.state.camera?.rect, pageW, pageH, vpW, vpH));
        }
      }
      assertStraightAndMonotonic(
        s0Samples,
        [
          [0, 0],
          [pageW, pageH],
          [162, 130],
        ],
        pageW,
        pageH,
        "portrait beat 0",
      );

      const s1Samples: CameraScreenSample[] = [];
      for (let f = 24; f <= 39; f += 1) {
        const u = tl.stateAt(f);
        if (u.type === "frame") {
          s1Samples.push(decodeCameraSample(u.state.camera?.rect, pageW, pageH, vpW, vpH));
        }
      }
      assertStraightAndMonotonic(
        s1Samples,
        [
          [0, 0],
          [pageW, pageH],
          [306, 450],
        ],
        pageW,
        pageH,
        "portrait beat 1",
      );
    }

    // 3. Landscape page (792x612) on Portrait canvas (1080x1920): symmetric vertical letterboxing.
    {
      const pageW = 792;
      const pageH = 612;
      const vpW = 1080;
      const vpH = 1920;
      const restScale = Math.min(vpW / pageW, vpH / pageH);
      const vhRest = vpH / restScale;
      const restY0 = (pageH - vhRest) * 0.5;
      const restY1 = pageH - restY0;

      const targets: DocumentTargets = {
        pages: [
          {
            page: 1,
            pageId: "p1",
            size: { width: pageW, height: pageH },
            nodes: [
              {
                id: "top-box",
                kind: "box",
                astPath: "t",
                rect: { x: 40, y: 20, width: 180, height: 180 },
              },
            ],
            spans: [],
          },
        ],
      };
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "v0",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-box"),
                      paddingPt: 10,
                      durationSec: 0.6,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: { widthPx: vpW, heightPx: vpH, fps: 30 },
      });

      const vSamples: CameraScreenSample[] = [];
      for (let f = 0; f <= 18; f += 1) {
        const u = tl.stateAt(f);
        if (u.type === "frame") {
          const r = u.state.camera?.rect;
          if (r !== undefined) {
            expect(r.x).toBeGreaterThanOrEqual(-1e-6);
            expect(r.x + r.width).toBeLessThanOrEqual(pageW + 1e-6);
            expect(r.y).toBeGreaterThanOrEqual(restY0 - 1e-6);
            expect(r.y + r.height).toBeLessThanOrEqual(restY1 + 1e-6);
          }
          vSamples.push(decodeCameraSample(r, pageW, pageH, vpW, vpH));
        }
      }
      assertStraightAndMonotonic(
        vSamples,
        [
          [0, 0],
          [pageW, pageH],
          [130, 110],
        ],
        pageW,
        pageH,
        "9:16 vertical letterbox",
      );
      expect(vSamples.some((s) => s.vh < pageH && s.viewY < -1)).toBe(true);
    }
  });

  it("Intra-beat Zoom Scenario 3: 3-stop abutting pan (A -> B -> C) scales with activeDurationSec, preserves equal-zoom horizontal motion with zero bounce, is order-independent, and avoids LONG_STATIC_HOLD", () => {
    const pageW = 612;
    const pageH = 792;
    const targets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "node-a",
              kind: "box",
              astPath: "a",
              rect: { x: 32, y: 80, width: 160, height: 100 },
            },
            {
              id: "node-b",
              kind: "box",
              astPath: "b",
              rect: { x: 180, y: 180, width: 320, height: 360 },
            },
            {
              id: "node-c",
              kind: "box",
              astPath: "c",
              rect: { x: 400, y: 520, width: 140, height: 90 },
            },
          ],
          spans: [],
        },
      ],
    };

    const slice1 = { x: 32, y: 80, width: 290, height: 252 } as const;
    const slice2 = { x: 161, y: 80, width: 290, height: 252 } as const;
    const slice3 = { x: 290, y: 80, width: 290, height: 252 } as const;

    const orderedActions = [
      {
        effect: "zoom" as const,
        rect: slice1,
        paddingPt: 10,
        at: 0,
        untilAt: 0.35,
        durationSec: 0.5,
      },
      {
        effect: "zoom" as const,
        rect: slice2,
        paddingPt: 10,
        at: 0.35,
        untilAt: 0.68,
        durationSec: 0.5,
      },
      {
        effect: "zoom" as const,
        rect: slice3,
        paddingPt: 10,
        at: 0.68,
        until: "nextBeat" as const,
        durationSec: 0.5,
      },
    ] as const;
    const shuffledActions = [orderedActions[2], orderedActions[0], orderedActions[1]] as const;

    for (const video of [
      { widthPx: 1920, heightPx: 1080, fps: 30 },
      { widthPx: 1080, heightPx: 1398, fps: 30 },
    ] as const) {
      for (const speechSec of [4.0, 8.0] as const) {
        const tlOrdered = solveVideoTimeline({
          storyboard: storyboard({
            defaults: { releaseDurationSec: 0.3 },
            scenes: [
              scene({
                pageId: "p1",
                beats: [
                  {
                    id: "pan",
                    caption: "Left to right flow.",
                    durationSec: speechSec,
                    pauseAfter: 0.5,
                    actions: orderedActions,
                  },
                ],
              }),
            ],
          }),
          targets,
          video,
        });

        const tlShuffled = solveVideoTimeline({
          storyboard: storyboard({
            defaults: { releaseDurationSec: 0.3 },
            scenes: [
              scene({
                pageId: "p1",
                beats: [
                  {
                    id: "pan",
                    caption: "Left to right flow.",
                    durationSec: speechSec,
                    pauseAfter: 0.5,
                    actions: shuffledActions,
                  },
                ],
              }),
            ],
          }),
          targets,
          video,
        });

        // Order-independence: bit-identical renderPlan and every frame state
        expect(tlShuffled.renderPlan).toEqual(tlOrdered.renderPlan);

        const t1 = 0.35 * speechSec;
        const t2 = 0.68 * speechSec;
        const fHold1 = Math.round((t1 - 0.1) * video.fps);
        const fHandoff1Start = Math.floor(t1 * video.fps);
        const fHandoff1End = Math.ceil((t1 + 0.5) * video.fps);
        const fHold2 = Math.round((t2 - 0.1) * video.fps);
        const fHandoff2Start = Math.floor(t2 * video.fps);
        const fHandoff2End = Math.ceil((t2 + 0.5) * video.fps);
        const fHold3 = Math.round((t2 + 0.6) * video.fps);

        const sampleAt = (frame: number): CameraScreenSample => {
          const u = tlOrdered.stateAt(frame);
          expect(u.type).toBe("frame");
          return decodeCameraSample(
            u.type === "frame" ? u.state.camera?.rect : undefined,
            pageW,
            pageH,
            video.widthPx,
            video.heightPx,
          );
        };

        const sA = sampleAt(fHold1);
        const sB = sampleAt(fHold2);
        const sC = sampleAt(fHold3);

        // Equal-zoom horizontal pan: identical scale and viewY, strictly increasing viewX
        expect(sB.effScale).toBeCloseTo(sA.effScale, 6);
        expect(sC.effScale).toBeCloseTo(sA.effScale, 6);
        expect(sB.viewY).toBeCloseTo(sA.viewY, 6);
        expect(sC.viewY).toBeCloseTo(sA.viewY, 6);
        expect(sB.viewX).toBeGreaterThan(sA.viewX + 20);
        expect(sC.viewX).toBeGreaterThan(sB.viewX + 20);

        // Verify handoff A -> B at exactly 0.35 * speechSec with zero zoom-out bounce
        const pan1: CameraScreenSample[] = [];
        for (let f = fHandoff1Start; f <= fHandoff1End; f += 1) {
          const s = sampleAt(f);
          expect(s.effScale).toBeCloseTo(sA.effScale, 6);
          expect(s.viewY).toBeCloseTo(sA.viewY, 6);
          pan1.push(s);
        }
        expect(pan1[0]?.viewX).toBeCloseTo(sA.viewX, 5);
        expect(pan1[1]?.viewX).toBeGreaterThan(sA.viewX + 1e-4);
        expect(pan1.at(-2)?.viewX).toBeLessThan(sB.viewX - 1e-4);
        expect(pan1.at(-1)?.viewX).toBeCloseTo(sB.viewX, 5);
        assertStraightAndMonotonic(
          pan1,
          [
            [306, 206],
            [0, 0],
          ],
          pageW,
          pageH,
          `pan1 ${video.widthPx}x${video.heightPx} speech=${speechSec}`,
        );

        // Verify handoff B -> C at exactly 0.68 * speechSec with zero zoom-out bounce
        const pan2: CameraScreenSample[] = [];
        for (let f = fHandoff2Start; f <= fHandoff2End; f += 1) {
          const s = sampleAt(f);
          expect(s.effScale).toBeCloseTo(sA.effScale, 6);
          expect(s.viewY).toBeCloseTo(sA.viewY, 6);
          pan2.push(s);
        }
        expect(pan2[0]?.viewX).toBeCloseTo(sB.viewX, 5);
        expect(pan2[1]?.viewX).toBeGreaterThan(sB.viewX + 1e-4);
        expect(pan2.at(-2)?.viewX).toBeLessThan(sC.viewX - 1e-4);
        expect(pan2.at(-1)?.viewX).toBeCloseTo(sC.viewX, 5);
        assertStraightAndMonotonic(
          pan2,
          [
            [306, 206],
            [pageW, pageH],
          ],
          pageW,
          pageH,
          `pan2 ${video.widthPx}x${video.heightPx} speech=${speechSec}`,
        );
      }
    }

    // Unequal-zoom A -> B -> C abutting pan stays strictly within [min(z_from, z_to), max(z_from, z_to)]
    {
      const video = { widthPx: 1920, heightPx: 1080, fps: 30 } as const;
      const tlUnequal = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "unequal-pan",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("node-a"),
                      paddingPt: 12,
                      at: 0,
                      untilAt: 0.35,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("node-b"),
                      paddingPt: 12,
                      at: 0.35,
                      untilAt: 0.68,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("node-c"),
                      paddingPt: 12,
                      at: 0.68,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      const sampleAt = (frame: number): CameraScreenSample => {
        const u = tlUnequal.stateAt(frame);
        expect(u.type).toBe("frame");
        return decodeCameraSample(
          u.type === "frame" ? u.state.camera?.rect : undefined,
          pageW,
          pageH,
          video.widthPx,
          video.heightPx,
        );
      };

      const zA = sampleAt(36).effScale;
      const zB = sampleAt(72).effScale;
      const zC = sampleAt(110).effScale;
      expect(zA).toBeGreaterThan(zB + 0.1);
      expect(zC).toBeGreaterThan(zB + 0.1);

      const seg1: CameraScreenSample[] = [];
      for (let f = 42; f <= 57; f += 1) {
        const s = sampleAt(f);
        expect(s.effScale).toBeGreaterThanOrEqual(Math.min(zA, zB) - 1e-6);
        expect(s.effScale).toBeLessThanOrEqual(Math.max(zA, zB) + 1e-6);
        seg1.push(s);
      }
      assertStraightAndMonotonic(seg1, [[200, 200]], pageW, pageH, "unequal A->B");

      const seg2: CameraScreenSample[] = [];
      for (let f = 81; f <= 97; f += 1) {
        const s = sampleAt(f);
        expect(s.effScale).toBeGreaterThanOrEqual(Math.min(zB, zC) - 1e-6);
        expect(s.effScale).toBeLessThanOrEqual(Math.max(zB, zC) + 1e-6);
        seg2.push(s);
      }
      assertStraightAndMonotonic(seg2, [[350, 400]], pageW, pageH, "unequal B->C");
    }

    // Long 10s beat: single zoom triggers LONG_STATIC_HOLD, while 3-stop pan deduplicates static holds & clears LONG_STATIC_HOLD
    {
      const video = { widthPx: 1920, heightPx: 1080, fps: 30 } as const;
      const singleAudit = auditVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "long-single",
                  durationSec: 10.0,
                  pauseAfter: 0.4,
                  actions: [
                    {
                      effect: "zoom",
                      rect: slice1,
                      paddingPt: 10,
                      durationSec: 0.5,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });
      expect(singleAudit.diagnostics.some((d) => d.code === "LONG_STATIC_HOLD")).toBe(true);

      const panSb = storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                id: "long-pan",
                durationSec: 10.0,
                pauseAfter: 0.4,
                actions: orderedActions,
              },
            ],
          }),
        ],
      });
      const panAudit = auditVideoTimeline({ storyboard: panSb, targets, video });
      expect(panAudit.hasErrors).toBe(false);
      expect(panAudit.diagnostics.some((d) => d.code === "LONG_STATIC_HOLD")).toBe(false);

      const panTl = solveVideoTimeline({ storyboard: panSb, targets, video });
      const staticRuns = panTl.renderPlan.filter((r) => r.isStaticHold && r.repeatCount > 10);
      expect(staticRuns.length).toBeGreaterThanOrEqual(3);
      expect(panTl.uniqueRenderUnits).toBeLessThan(panTl.totalFrames);
    }
  });

  it("Intra-beat Zoom Scenario 4: handles mid-beat release, gapped re-zoom, mid-release interrupt, A -> B -> A return, and identical-pose A -> A steady hold", () => {
    const pageW = 612;
    const pageH = 792;
    const video = { widthPx: 1920, heightPx: 1080, fps: 30 } as const;
    const targets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "card-a",
              kind: "box",
              astPath: "a",
              rect: { x: 40, y: 100, width: 220, height: 140 },
            },
            {
              id: "card-b",
              kind: "box",
              astPath: "b",
              rect: { x: 340, y: 420, width: 220, height: 140 },
            },
          ],
          spans: [],
        },
      ],
    };

    // 1. Single mid-beat release (`at: 0, untilAt: 0.5`) zooms in, holds, releases over [2.0, 2.3], and holds `{}`
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "mid-release",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.5,
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      const holdUnit = tl.stateAt(30); // t=1.0s
      expect(holdUnit.type).toBe("frame");
      if (holdUnit.type === "frame") {
        expect(holdUnit.state.camera).toBeDefined();
      }
      // Mid-release (t=2.15s = frame 64..65): strictly between zoomed and resting
      const relMidUnit = tl.stateAt(65);
      expect(relMidUnit.type).toBe("frame");
      if (relMidUnit.type === "frame" && holdUnit.type === "frame") {
        expect(relMidUnit.state.camera).toBeDefined();
        expect(relMidUnit.state.camera?.rect.width).toBeGreaterThan(
          holdUnit.state.camera?.rect.width ?? 0,
        );
      }
      // Post-release [t=2.3s (frame 69) .. end]: exact resting `{}` (`camera === undefined`)
      for (let f = 69; f < tl.totalFrames; f += 1) {
        const u = tl.stateAt(f);
        expect(u.type).toBe("frame");
        if (u.type === "frame") {
          expect(u.state).toEqual({});
          expect(u.state.camera).toBeUndefined();
        }
      }
    }

    // 2. Gapped re-zoom (`at: 0, untilAt: 0.3` and `at: 0.7`) returns cleanly to resting `{}` between stops
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "gapped",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.3,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-b"),
                      paddingPt: 16,
                      at: 0.7,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      // Stop 1 settled at t=0.8s (frame 24)
      const s1 = tl.stateAt(24);
      expect(s1.type === "frame" && s1.state.camera !== undefined).toBe(true);
      // Gap resting hold [t=1.5s (frame 45) .. t=2.8s (frame 84)]: exact `{}`
      for (let f = 45; f <= 84; f += 1) {
        const u = tl.stateAt(f);
        expect(u.type).toBe("frame");
        if (u.type === "frame") {
          expect(u.state).toEqual({});
        }
      }
      // Stop 2 zooms in over [2.8s..3.3s] and holds at t=3.5s (frame 105)
      const s2 = tl.stateAt(105);
      expect(s2.type).toBe("frame");
      if (s2.type === "frame" && s1.type === "frame") {
        expect(s2.state.camera).toBeDefined();
        expect(s2.state.camera?.rect.y).toBeGreaterThan((s1.state.camera?.rect.y ?? 0) + 100);
      }
    }

    // 3. Mid-release interruption (`untilAt: 0.3` with `at: 0.35` inside [1.2s, 1.6s] release -> exact t=1.4s = frame 42)
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.4 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "mid-release-int",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.3,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-b"),
                      paddingPt: 16,
                      at: 0.35,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      const sampleAt = (f: number): CameraScreenSample => {
        const u = tl.stateAt(f);
        expect(u.type).toBe("frame");
        return decodeCameraSample(
          u.type === "frame" ? u.state.camera?.rect : undefined,
          pageW,
          pageH,
          video.widthPx,
          video.heightPx,
        );
      };

      // Exact C0 continuity at the midpoint of release (t=1.4s = frame 42, u=0.5 => zoom = sqrt(zoomA * 1))
      const restScale = video.heightPx / pageH;
      const stop1Scale = sampleAt(24).effScale;
      const atInt = sampleAt(42);
      const expectedMidReleaseScale = restScale * Math.sqrt(stop1Scale / restScale);
      expect(atInt.effScale).toBeCloseTo(expectedMidReleaseScale, 5);
      expect(atInt.effScale).toBeLessThan(stop1Scale - 0.1);
      expect(atInt.effScale).toBeGreaterThan(restScale + 0.1);

      const preIntSamples: CameraScreenSample[] = [];
      for (let f = 36; f <= 42; f += 1) {
        preIntSamples.push(sampleAt(f));
      }
      assertStraightAndMonotonic(preIntSamples, [[306, 396]], pageW, pageH, "mid-release pre-int");

      const postIntSamples: CameraScreenSample[] = [];
      for (let f = 42; f <= 57; f += 1) {
        postIntSamples.push(sampleAt(f));
      }
      assertStraightAndMonotonic(
        postIntSamples,
        [[306, 396]],
        pageW,
        pageH,
        "mid-release post-int",
      );
      // Smooth reversal at frame 42 without discontinuity: releasing down into frame 42, then zooming back up
      expect(preIntSamples.at(-2)?.effScale).toBeGreaterThan(atInt.effScale);
      expect(postIntSamples[1]?.effScale).toBeGreaterThan(atInt.effScale);
    }

    // 4. A -> B -> A return pan within one beat
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "aba",
                  durationSec: 3.0,
                  pauseAfter: 0.3,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.33,
                      durationSec: 0.4,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-b"),
                      paddingPt: 16,
                      at: 0.33,
                      untilAt: 0.66,
                      durationSec: 0.4,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0.66,
                      until: "sceneEnd",
                      durationSec: 0.4,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      const uA1 = tl.stateAt(20); // t=0.67s
      const uB = tl.stateAt(50); // t=1.67s
      const uA2 = tl.stateAt(85); // t=2.83s
      expect(uA1.type).toBe("frame");
      expect(uB.type).toBe("frame");
      expect(uA2.type).toBe("frame");
      if (uA1.type === "frame" && uB.type === "frame" && uA2.type === "frame") {
        expect(uA1.state.camera).toBeDefined();
        expect(uB.state.camera).not.toEqual(uA1.state.camera);
        expect(uA2.state.camera).toEqual(uA1.state.camera);
      }
    }

    // 5. Identical-pose A -> A abutting handoff holds steadily with zero bounce and zero redundant move segments
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "aa",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.5,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0.5,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      // After initial 0.5s zoom-in (frame 15), ALL remaining frames [15..134] coalesce into ONE static hold!
      const settledUnit = tl.stateAt(15);
      expect(settledUnit.type).toBe("frame");
      for (let f = 15; f < tl.totalFrames; f += 1) {
        expect(tl.stateAt(f)).toEqual(settledUnit);
      }
      const lastRun = tl.renderPlan.at(-1);
      expect(lastRun?.isStaticHold).toBe(true);
      expect(lastRun?.startFrame).toBe(15);
      expect(lastRun?.repeatCount).toBe(tl.totalFrames - 15);
    }
  });

  it("Intra-beat Zoom Scenario 5: handles mid-flight interruption, cross-beat pauseAfter=0 handoffs, final-beat transition semantics (sceneEnd/nextBeat/untilAt=1.0), and timing diagnostics", () => {
    const pageW = 612;
    const pageH = 792;
    const video16x9 = { widthPx: 1920, heightPx: 1080, fps: 30 } as const;
    const restScale = Math.min(video16x9.widthPx / pageW, video16x9.heightPx / pageH);
    const vwRest = video16x9.widthPx / restScale;
    const restX0 = (pageW - vwRest) * 0.5;
    const restX1 = pageW - restX0;

    const targets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "left-card",
              kind: "box",
              astPath: "l",
              rect: { x: 32, y: 60, width: 200, height: 140 },
            },
            {
              id: "right-card",
              kind: "box",
              astPath: "r",
              rect: { x: 380, y: 560, width: 200, height: 140 },
            },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "p2",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "p2-box",
              kind: "box",
              astPath: "p2",
              rect: { x: 100, y: 100, width: 200, height: 120 },
            },
          ],
          spans: [],
        },
      ],
    };

    // 1. Mid-flight interruption: Stop 1 (durationSec: 0.6) interrupted at at=0.1 (t=0.4s) across 16:9 side mattes
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "mid-flight",
                  durationSec: 4.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      paddingPt: 14,
                      at: 0,
                      untilAt: 0.1,
                      durationSec: 0.6,
                    },
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      paddingPt: 14,
                      at: 0.1,
                      until: "sceneEnd",
                      durationSec: 0.6,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: video16x9,
      });

      const collect = (a: number, b: number): CameraScreenSample[] => {
        const out: CameraScreenSample[] = [];
        for (let f = a; f <= b; f += 1) {
          const u = tl.stateAt(f);
          expect(u.type).toBe("frame");
          if (u.type === "frame") {
            const r = u.state.camera?.rect;
            if (r !== undefined) {
              expect(r.x).toBeGreaterThanOrEqual(restX0 - 1e-6);
              expect(r.x + r.width).toBeLessThanOrEqual(restX1 + 1e-6);
              expect(r.y).toBeGreaterThanOrEqual(-1e-6);
              expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
              expect(r.x).toBeLessThan(pageW);
              expect(r.x + r.width).toBeGreaterThan(0);
            }
            out.push(decodeCameraSample(r, pageW, pageH, video16x9.widthPx, video16x9.heightPx));
          }
        }
        return out;
      };

      const preSeg = collect(0, 12); // [0..0.4s]
      const postSeg = collect(12, 30); // [0.4..1.0s]
      assertStraightAndMonotonic(
        preSeg,
        [
          [0, 0],
          [132, 130],
        ],
        pageW,
        pageH,
        "mid-flight pre-interrupt",
      );
      assertStraightAndMonotonic(
        postSeg,
        [
          [pageW, pageH],
          [480, 630],
        ],
        pageW,
        pageH,
        "mid-flight post-interrupt",
      );

      // Pin exact analytical optical-dolly pose at interrupt instant t = 0.4s (u = 2/3 along rest -> left-card)
      const intPose = preSeg.at(-1);
      const nextPose = postSeg[1];
      const settledRight = postSeg.at(-1);
      expect(intPose).toBeDefined();
      expect(nextPose).toBeDefined();
      expect(settledRight).toBeDefined();
      if (intPose !== undefined && nextPose !== undefined && settledRight !== undefined) {
        const stop1MaxZoom = 3.5;
        const stop1Vh = pageH / stop1MaxZoom;
        const stop1ViewY = 130 - stop1Vh * 0.5;
        const eMid = easeInOutCubic(0.4 / 0.6);
        const logRatio = Math.log(stop1MaxZoom);
        const expectedZoomMid = Math.exp(eMid * logRatio);
        const alphaMid = Math.expm1(-eMid * logRatio) / Math.expm1(-logRatio);
        const expectedViewXMid = lerp(restX0, 0, alphaMid);
        const expectedViewYMid = lerp(0, stop1ViewY, alphaMid);

        expect(intPose.effScale).toBeCloseTo(restScale * expectedZoomMid, 5);
        expect(intPose.viewX).toBeCloseTo(expectedViewXMid, 5);
        expect(intPose.viewY).toBeCloseTo(expectedViewYMid, 5);
        // Still inside the asymmetric left matte at t = 0.4s while progressed significantly from rest
        expect(intPose.effScale).toBeGreaterThan(restScale + 0.1);
        expect(intPose.viewX).toBeGreaterThan(restX0 + 1);
        expect(intPose.viewX).toBeLessThan(0);

        // Next frame advances smoothly toward right-card from that exact mid-flight pose (no jump at frame 12)
        expect(nextPose.viewX).toBeGreaterThan(intPose.viewX + 1e-4);
        expect(nextPose.viewY).toBeGreaterThan(intPose.viewY + 1e-4);
        expect(nextPose.effScale).toBeGreaterThan(intPose.effScale + 1e-4);

        // Final settled pose lands strictly inside [0, pageW] framing right-card
        expect(settledRight.viewX).toBeGreaterThan(0);
        expect(settledRight.viewX + settledRight.vw).toBeLessThanOrEqual(pageW + 1e-6);
        expect(settledRight.viewY).toBeGreaterThan(0);
        expect(settledRight.viewY + settledRight.vh).toBeLessThanOrEqual(pageH + 1e-6);
      }
    }

    // 2. Cross-beat abutting handoff with pauseAfter === 0 (`untilAt: 1.0` -> `at: 0`): zero zoom-out bounce
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "cb-0",
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      paddingPt: 14,
                      at: 0,
                      untilAt: 1.0,
                      durationSec: 0.5,
                    },
                  ],
                },
                {
                  id: "cb-1",
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      paddingPt: 14,
                      at: 0,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: video16x9,
      });

      const sampleAt = (f: number): CameraScreenSample => {
        const u = tl.stateAt(f);
        expect(u.type).toBe("frame");
        return decodeCameraSample(
          u.type === "frame" ? u.state.camera?.rect : undefined,
          pageW,
          pageH,
          video16x9.widthPx,
          video16x9.heightPx,
        );
      };

      const zLeft = sampleAt(45).effScale;
      const zRight = sampleAt(90).effScale;
      const crossSamples: CameraScreenSample[] = [];
      for (let f = 60; f <= 75; f += 1) {
        const s = sampleAt(f);
        expect(s.effScale).toBeGreaterThanOrEqual(Math.min(zLeft, zRight) - 1e-6);
        expect(s.effScale).toBeLessThanOrEqual(Math.max(zLeft, zRight) + 1e-6);
        crossSamples.push(s);
      }
      assertStraightAndMonotonic(crossSamples, [[306, 396]], pageW, pageH, "cross-beat pause=0");
    }

    // 3. Final beat outgoing fade & slide transition semantics: until: "sceneEnd" vs "nextBeat" vs untilAt: 1.0
    for (const transition of [
      { type: "fade" as const, durationSec: 0.3 },
      { type: "slide" as const, direction: "left" as const, durationSec: 0.3 },
    ]) {
      // 3a. until: "sceneEnd" preserves Stop 2 camera on fromState without premature earlier-stop dip
      const tlSceneEnd = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              transition,
              beats: [
                {
                  id: "fin-se",
                  durationSec: 2.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      paddingPt: 14,
                      at: 0,
                      untilAt: 0.5,
                      durationSec: 0.4,
                    },
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      paddingPt: 14,
                      at: 0.5,
                      until: "sceneEnd",
                      durationSec: 0.4,
                    },
                  ],
                },
              ],
            }),
            scene({ pageId: "p2", beats: [{ id: "next", durationSec: 1.0, pauseAfter: 0 }] }),
          ],
        }),
        targets,
        video: video16x9,
      });

      const sc0 = tlSceneEnd.scenes[0];
      expect(sc0).toBeDefined();
      if (sc0 !== undefined) {
        const settled2 = tlSceneEnd.stateAt(sc0.transitionStartFrame - 1);
        const trUnit = tlSceneEnd.stateAt(sc0.transitionStartFrame);
        expect(settled2.type).toBe("frame");
        expect(trUnit.type).toBe("transition");
        if (settled2.type === "frame" && trUnit.type === "transition") {
          expect(settled2.state.camera).toBeDefined();
          expect(trUnit.transition.fromState?.camera).toEqual(settled2.state.camera);
        }
        // Zero premature dip at handoff t=1.0s (frames 28..44)
        for (let f = 28; f <= 44; f += 1) {
          const u = tlSceneEnd.stateAt(f);
          expect(u.type === "frame" && u.state.camera !== undefined).toBe(true);
        }
      }

      // 3b. until: "nextBeat" releases cleanly before transitionStartSec -> fromState.camera === undefined
      const tlNextBeat = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              transition,
              beats: [
                {
                  id: "fin-nb",
                  durationSec: 2.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      paddingPt: 14,
                      at: 0,
                      untilAt: 0.5,
                      durationSec: 0.4,
                    },
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      paddingPt: 14,
                      at: 0.5,
                      until: "nextBeat",
                      durationSec: 0.4,
                    },
                  ],
                },
              ],
            }),
            scene({ pageId: "p2", beats: [{ id: "next", durationSec: 1.0, pauseAfter: 0 }] }),
          ],
        }),
        targets,
        video: video16x9,
      });
      const trNb = tlNextBeat.stateAt(tlNextBeat.scenes[0]?.transitionStartFrame ?? 0);
      expect(trNb.type).toBe("transition");
      if (trNb.type === "transition") {
        expect(trNb.transition.fromState?.camera).toBeUndefined();
      }

      // 3c. untilAt: 1.0 clamps relEnd to transitionStartSec -> fromState.camera === undefined
      //     (verify both pauseAfter > transitionDur and exact pauseAfter === transitionDur)
      for (const pauseAfter of [0.5, 0.3] as const) {
        const tlUntilAt1 = solveVideoTimeline({
          storyboard: storyboard({
            defaults: { releaseDurationSec: 0.4 },
            scenes: [
              scene({
                pageId: "p1",
                transition,
                beats: [
                  {
                    id: `fin-u1-${pauseAfter}`,
                    durationSec: 2.0,
                    pauseAfter,
                    actions: [
                      {
                        effect: "zoom",
                        target: target.node("left-card"),
                        paddingPt: 14,
                        at: 0,
                        untilAt: 0.5,
                        durationSec: 0.4,
                      },
                      {
                        effect: "zoom",
                        target: target.node("right-card"),
                        paddingPt: 14,
                        at: 0.5,
                        untilAt: 1.0,
                        durationSec: 0.4,
                      },
                    ],
                  },
                ],
              }),
              scene({ pageId: "p2", beats: [{ id: "next", durationSec: 1.0, pauseAfter: 0 }] }),
            ],
          }),
          targets,
          video: video16x9,
        });
        const trU1 = tlUntilAt1.stateAt(tlUntilAt1.scenes[0]?.transitionStartFrame ?? 0);
        expect(trU1.type).toBe("transition");
        if (trU1.type === "transition") {
          expect(trU1.transition.fromState?.camera).toBeUndefined();
        }
      }
    }

    // 4. Timing diagnostics: INVALID_BEAT_TIMING on silent beat, ACTION_EXCEEDS_BEAT on late fractional zoom,
    //    and ATTENTION_BEFORE_ENTRANCE when fractional zoom precedes target entrance
    {
      const silentAtAudit = auditVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "silent-at",
                  pauseAfter: 1.0,
                  actions: [{ effect: "zoom", target: target.node("left-card"), at: 0.2 }],
                },
                {
                  id: "silent-until-at",
                  pauseAfter: 1.0,
                  actions: [{ effect: "zoom", target: target.node("right-card"), untilAt: 0.5 }],
                },
              ],
            }),
          ],
        }),
        targets,
        video: video16x9,
      });
      expect(silentAtAudit.hasErrors).toBe(true);
      const timingErrs = silentAtAudit.diagnostics.filter(
        (d) => d.code === "INVALID_BEAT_TIMING" && d.severity === "error",
      );
      expect(timingErrs).toHaveLength(2);

      const warnAudit = auditVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "warn-beat",
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    // Starts at 0.2 * 2.0 = 0.4s before reveal at delaySec = 0.8s -> ATTENTION_BEFORE_ENTRANCE
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      at: 0.2,
                      untilAt: 0.85,
                      durationSec: 0.3,
                    },
                    {
                      effect: "reveal",
                      target: target.node("left-card"),
                      delaySec: 0.8,
                      durationSec: 0.3,
                    },
                    // Starts at 0.85 * 2.0 = 1.7s, duration 0.6s -> ends 2.3s > beatLimit 2.0s -> ACTION_EXCEEDS_BEAT
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      at: 0.85,
                      until: "sceneEnd",
                      durationSec: 0.6,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: video16x9,
      });
      expect(warnAudit.hasErrors).toBe(false);
      expect(
        warnAudit.diagnostics.filter(
          (d) => d.code === "ACTION_EXCEEDS_BEAT" && d.severity === "warning",
        ),
      ).toHaveLength(1);
      expect(
        warnAudit.diagnostics.filter(
          (d) => d.code === "ATTENTION_BEFORE_ENTRANCE" && d.severity === "warning",
        ),
      ).toHaveLength(1);
    }
  });

  it("Scenario 1 & 2: solves pre-framed zoom (durationSec: 0) across transitions, mid-scene hard cuts, and immediate-release edge cases", () => {
    const camTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "intro",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "title",
              kind: "box",
              astPath: "title",
              rect: { x: 80, y: 180, width: 400, height: 120 },
            },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "memo",
          size: { width: 612, height: 792 },
          nodes: [
            {
              id: "hero-band",
              kind: "box",
              astPath: "hero-band",
              rect: { x: 36, y: 36, width: 540, height: 180 },
            },
            {
              id: "lower-band",
              kind: "box",
              astPath: "lower-band",
              rect: { x: 36, y: 460, width: 540, height: 180 },
            },
          ],
          spans: [],
        },
      ],
    };

    const video16x9 = { widthPx: 1920, heightPx: 1080, fps: 10 } as const;

    // 1. Pre-framed entry on both `slide` and `fade` transitions into portrait page on 16:9 canvas
    for (const transition of [
      { type: "slide" as const, direction: "left" as const, durationSec: 0.3 },
      { type: "fade" as const, durationSec: 0.3 },
    ]) {
      const sb = storyboard({
        scenes: [
          scene({
            pageId: "intro",
            transition,
            beats: [{ id: "b0", durationSec: 0.5, pauseAfter: 0.4 }],
          }),
          scene({
            pageId: "memo",
            beats: [
              {
                id: "b1",
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("hero-band"),
                    paddingPt: 8,
                    delaySec: 0,
                    durationSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      });
      const tl = solveVideoTimeline({ storyboard: sb, targets: camTargets, video: video16x9 });
      const sc0 = tl.scenes[0];
      const sc1 = tl.scenes[1];
      expect(sc0).toBeDefined();
      expect(sc1).toBeDefined();
      if (sc0 === undefined || sc1 === undefined) {
        return;
      }

      const trUnit = tl.stateAt(sc0.transitionStartFrame);
      const sc1Frame0 = tl.stateAt(sc1.startFrame);
      expect(trUnit.type).toBe("transition");
      expect(sc1Frame0.type).toBe("frame");
      if (trUnit.type === "transition" && sc1Frame0.type === "frame") {
        // transition.toState.camera matches Scene 1 frame 0's zoomed camera (NOT resting 1x)
        expect(trUnit.transition.toState?.camera).toBeDefined();
        expect(trUnit.transition.toState?.camera).toEqual(sc1Frame0.state.camera);
        // Zoomed full-bleed across 16:9 canvas (width <= 612, > 2.0x zoom over portrait rest scale)
        const cam = sc1Frame0.state.camera?.rect;
        expect(cam).toBeDefined();
        if (cam !== undefined) {
          expect(cam.x).toBeGreaterThanOrEqual(0);
          expect(cam.x + cam.width).toBeLessThanOrEqual(612 + 1e-5);
          const restScale = Math.min(1920 / 612, 1080 / 792);
          const effScale = Math.min(1920 / cam.width, 1080 / cam.height);
          expect(effScale / restScale).toBeGreaterThan(2.0);
        }
      }

      // All frames of Scene 1 coalesce into ONE static hold run
      const sc1Runs = tl.renderPlan.filter(
        (run) => run.unit.type === "frame" && run.unit.sceneIndex === 1,
      );
      expect(sc1Runs).toHaveLength(1);
      expect(sc1Runs[0]?.isStaticHold).toBe(true);
      expect(sc1Runs[0]?.repeatCount).toBe(sc1.endFrame - sc1.startFrame);
    }

    // 2a. Mid-scene hard camera cut (`durationSec: 0`) at Beat 1 & mid-beat `at`: zero interpolation frames
    const hardCutSb = storyboard({
      scenes: [
        scene({
          pageId: "memo",
          beats: [
            {
              id: "cut-0",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("hero-band"),
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "cut-1",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("lower-band"),
                  at: 0,
                  untilAt: 0.5,
                  durationSec: 0,
                },
                {
                  effect: "zoom",
                  target: target.node("hero-band"),
                  at: 0.5,
                  durationSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const hardCutTl = solveVideoTimeline({
      storyboard: hardCutSb,
      targets: camTargets,
      video: video16x9,
    });
    // 3 exact static holds: [0..9] hero-band, [10..14] lower-band, [15..19] hero-band (zero transition frames!)
    expect(hardCutTl.renderPlan).toHaveLength(3);
    expect(hardCutTl.renderPlan.map((r) => r.repeatCount)).toEqual([10, 5, 5]);
    const uBeforeCut = hardCutTl.stateAt(9);
    const uAtCut1 = hardCutTl.stateAt(10);
    const uAtCut2 = hardCutTl.stateAt(15);
    if (uBeforeCut.type === "frame" && uAtCut1.type === "frame" && uAtCut2.type === "frame") {
      expect(uAtCut1.state.camera?.rect.y).toBeGreaterThan(
        (uBeforeCut.state.camera?.rect.y ?? 0) + 200,
      );
      expect(uAtCut2.state.camera).toEqual(uBeforeCut.state.camera);
    }

    // 2b. Short final beat where `durationSec: 0` release begins immediately at tStart (`targetPose !== restPose`):
    //     snaps to `targetPose` at tStart and smoothly interpolates back to `restPose` over [tStart, relEnd].
    const shortReleaseSb = storyboard({
      defaults: { releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "memo",
          beats: [
            {
              id: "short-final",
              durationSec: 0.3, // < releaseDurationSec (0.4), so effRelStart === tStart (0)
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("hero-band"),
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
          ],
        }),
      ],
    });
    const shortReleaseTl = solveVideoTimeline({
      storyboard: shortReleaseSb,
      targets: camTargets,
      video: { widthPx: 960, heightPx: 540, fps: 20 },
    });
    const sr0 = shortReleaseTl.stateAt(0); // t = 0.00 -> targetPose
    const sr3 = shortReleaseTl.stateAt(3); // t = 0.15 -> midpoint between targetPose and restPose
    const sr5 = shortReleaseTl.stateAt(5); // t = 0.25 -> closer to restPose than midpoint
    expect(sr0.type).toBe("frame");
    expect(sr3.type).toBe("frame");
    expect(sr5.type).toBe("frame");
    if (sr0.type === "frame" && sr3.type === "frame" && sr5.type === "frame") {
      expect(sr0.state.camera).toBeDefined();
      expect(sr3.state.camera).toBeDefined();
      expect(sr5.state.camera).toBeDefined();
      expect(sr3.state.camera?.rect.height ?? 0).toBeGreaterThan(
        sr0.state.camera?.rect.height ?? 0,
      );
      expect(sr5.state.camera?.rect.height ?? 0).toBeGreaterThan(
        sr3.state.camera?.rect.height ?? 0,
      );
      expect(sr5.state.camera?.rect.height ?? 9999).toBeLessThan(792);
    }

    // 2c. Zoomed Beat 0 hard-cutting back to full-page resting view (`targetPose === restPose`)
    //     on a short final beat (`effRelStart === tStart`): must snap to resting view, NOT stay zoomed!
    const cutToRestSb = storyboard({
      defaults: { releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "memo",
          beats: [
            {
              id: "zoomed-0",
              durationSec: 0.5,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("hero-band"),
                  durationSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
            {
              id: "cut-rest-short",
              durationSec: 0.2, // < releaseDurationSec (0.4) -> effRelStart === tStart (0.5)
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  rect: { x: 0, y: 0, width: 612, height: 792 },
                  paddingPt: 0,
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
          ],
        }),
      ],
    });
    const cutToRestTl = solveVideoTimeline({
      storyboard: cutToRestSb,
      targets: camTargets,
      video: video16x9,
    });
    const uZoomed = cutToRestTl.stateAt(4); // t = 0.4s: zoomed on hero-band
    const uRest = cutToRestTl.stateAt(5); // t = 0.5s: hard cut back to resting full-page view
    expect(uZoomed.type).toBe("frame");
    expect(uRest.type).toBe("frame");
    if (uZoomed.type === "frame" && uRest.type === "frame") {
      expect(uZoomed.state.camera).toBeDefined();
      expect(uRest.state.camera).toBeUndefined();
      expect(uRest.state).toEqual({});
    }
  });

  it("Scenario 4: solves camera framing for single chart sub-targets, sankeyPath, multi-sankeyPath, and mixed targets[], and emits ATTENTION_BEFORE_ENTRANCE", () => {
    const chartCamTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "kpi-note",
              kind: "box",
              astPath: "pages[0].root.children[0].node",
              rect: { x: 620, y: 60, width: 220, height: 80 },
            },
            {
              id: "sk",
              kind: "chart",
              astPath: "pages[0].root.children[1].node",
              rect: { x: 40, y: 60, width: 520, height: 220 },
              detail: {
                type: "chart",
                preset: "sankey",
                categories: [],
                series: [],
                marks: [],
                sankeyStages: [
                  { stageIndex: 0, label: "In", nodeIds: ["rev"] },
                  { stageIndex: 1, label: "Mid", nodeIds: ["gp"] },
                  { stageIndex: 2, label: "Out", nodeIds: ["rd", "sga"] },
                ],
                targets: [
                  {
                    target: { kind: "sankeyStage", stageIndex: 0 },
                    label: "In",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 50, y: 70, width: 60, height: 190 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "rev" },
                    label: "Revenue",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 60, y: 90, width: 30, height: 140 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "gp" },
                    label: "Gross Profit",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 240, y: 100, width: 30, height: 120 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "rd" },
                    label: "R&D",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 440, y: 90, width: 30, height: 70 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "sga" },
                    label: "SG&A",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 440, y: 180, width: 30, height: 60 },
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "rev", targetId: "gp" },
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 90, y: 95, width: 150, height: 125 },
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "gp", targetId: "rd" },
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 270, y: 95, width: 170, height: 65 },
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "gp", targetId: "sga" },
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 270, y: 165, width: 170, height: 70 },
                  },
                ],
              },
            },
            {
              id: "tm",
              kind: "chart",
              astPath: "pages[0].root.children[2].node",
              rect: { x: 40, y: 310, width: 300, height: 180 },
              detail: {
                type: "chart",
                preset: "groupedTreemap",
                categories: [],
                series: ["Software"],
                marks: [],
                targets: [
                  {
                    target: { kind: "treemapGroup", groupIndex: 0 },
                    label: "Software",
                    hasShape: true,
                    hasLabel: true,
                    layoutOrder: 0,
                    rect: { x: 60, y: 330, width: 180, height: 140 },
                  },
                  {
                    target: { kind: "tile", groupIndex: 0, itemIndex: 0 },
                    label: "Core",
                    hasShape: true,
                    hasLabel: true,
                    layoutOrder: 0,
                    rect: { x: 64, y: 344, width: 172, height: 122 },
                  },
                ],
              },
            },
            {
              id: "bars",
              kind: "chart",
              astPath: "pages[0].root.children[3].node",
              rect: { x: 400, y: 310, width: 460, height: 180 },
              detail: {
                type: "chart",
                preset: "timelineBars",
                categories: ["Q1", "Q2"],
                series: [],
                marks: [{ markIndex: 0, kind: "referenceLine", label: "Target" }],
                targets: [
                  {
                    target: { kind: "bar", categoryIndex: 0 },
                    label: "Q1",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 460, y: 340, width: 60, height: 120 },
                  },
                  {
                    target: { kind: "bar", categoryIndex: 1 },
                    label: "Q2",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 600, y: 320, width: 60, height: 140 },
                  },
                  {
                    target: { kind: "mark", markIndex: 0 },
                    label: "Target",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 440, y: 360, width: 380, height: 14 },
                  },
                ],
              },
            },
          ],
          spans: [],
        },
      ],
    };

    const video = { widthPx: 960, heightPx: 540, fps: 10 } as const;

    // 1. Verify exact settled CameraSpec.rect for single, sankeyPath, multi-sankeyPath, and mixed zooms.
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b-node",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.sankeyNode("sk", "rev"),
                  paddingPt: 10,
                  maxZoom: 3.0,
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b-path",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.sankeyPath("sk", ["rev", "gp", "rd"]),
                  paddingPt: 20,
                  maxZoom: 3.0,
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b-multi-path",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  targets: [
                    target.sankeyPath("sk", ["gp", "rd"]),
                    target.sankeyPath("sk", ["gp", "sga"]),
                  ],
                  paddingPt: 10,
                  maxZoom: 3.0,
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b-mixed",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  targets: [target.sankeyNode("sk", "rev"), target.node("kpi-note")],
                  paddingPt: 0,
                  maxZoom: 3.0,
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b-bar-mark-tm",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  targets: [
                    target.treemapGroup("tm", "Software"),
                    target.bar("bars", "Q1"),
                    target.mark("bars", { label: "Target" }),
                  ],
                  paddingPt: 0,
                  maxZoom: 3.0,
                  durationSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const audit = auditVideoTimeline({ storyboard: sb, targets: chartCamTargets, video });
    expect(audit.hasErrors).toBe(false);

    const tl = solveVideoTimeline({ storyboard: sb, targets: chartCamTargets, video });

    // Beat 0: rev rect [60, 90, 30x140] padded by 10 -> [50, 80, 50x160], zoom = min(3.0, min(960/50, 540/160)) = 3.0
    // vw = 320, vh = 180, centered at (75, 160) -> x clamped to 0, y = 160 - 90 = 70.
    const u0 = tl.stateAt(0);
    expect(u0.type).toBe("frame");
    if (u0.type === "frame") {
      expect(u0.state.camera?.rect.x).toBeCloseTo(0, 4);
      expect(u0.state.camera?.rect.y).toBeCloseTo(70, 4);
      expect(u0.state.camera?.rect.width).toBeCloseTo(320, 4);
      expect(u0.state.camera?.rect.height).toBeCloseTo(180, 4);
    }

    // Beat 1: sankeyPath(rev->gp->rd) union = [60, 90]..[470, 230] (410x140), padded by 20 -> [40, 70, 450x180]
    // zoom = min(3.0, min(960/450, 540/180)) = 960/450 = 2.1333..., vw = 450, vh = 253.125
    // center = (265, 160) -> x = 265 - 225 = 40, y = 160 - 126.5625 = 33.4375.
    const u1 = tl.stateAt(10);
    expect(u1.type).toBe("frame");
    if (u1.type === "frame") {
      expect(u1.state.camera?.rect.x).toBeCloseTo(40, 4);
      expect(u1.state.camera?.rect.y).toBeCloseTo(33.4375, 4);
      expect(u1.state.camera?.rect.width).toBeCloseTo(450, 4);
      expect(u1.state.camera?.rect.height).toBeCloseTo(253.125, 4);
    }

    // Beat 2: [gp->rd, gp->sga] union = [240, 90]..[470, 240] (230x150), padded by 10 -> [230, 80, 250x170]
    // zoom = min(3.0, min(960/250, 540/170)) = 3.0 -> vw = 320, vh = 180
    // center = (355, 165) -> x = 355 - 160 = 195, y = 165 - 90 = 75.
    const u2 = tl.stateAt(20);
    expect(u2.type).toBe("frame");
    if (u2.type === "frame") {
      expect(u2.state.camera?.rect.x).toBeCloseTo(195, 4);
      expect(u2.state.camera?.rect.y).toBeCloseTo(75, 4);
      expect(u2.state.camera?.rect.width).toBeCloseTo(320, 4);
      expect(u2.state.camera?.rect.height).toBeCloseTo(180, 4);
    }

    // Beat 3: mixed [rev (60..90, 90..230), kpi-note (620..840, 60..140)] -> union [60, 60]..[840, 230] (780x170)
    // zoom = min(3.0, min(960/780, 540/170)) = 960/780 -> vw = 780, vh = 438.75
    // center = (450, 145) -> x = 450 - 390 = 60, y clamped to 0.
    const u3 = tl.stateAt(30);
    expect(u3.type).toBe("frame");
    if (u3.type === "frame") {
      expect(u3.state.camera?.rect.x).toBeCloseTo(60, 4);
      expect(u3.state.camera?.rect.y).toBeCloseTo(0, 4);
      expect(u3.state.camera?.rect.width).toBeCloseTo(780, 4);
      expect(u3.state.camera?.rect.height).toBeCloseTo(438.75, 4);
    }

    // Beat 4: [treemapGroup, bar, mark] union = [60, 330]..[820, 470] (760x140) -> vw = 760, vh = 427.5.
    const u4 = tl.stateAt(40);
    expect(u4.type).toBe("frame");
    if (u4.type === "frame") {
      expect(u4.state.camera?.rect.width).toBeCloseTo(760, 4);
      expect(u4.state.camera?.rect.height).toBeCloseTo(427.5, 4);
    }

    // 2. ATTENTION_BEFORE_ENTRANCE triggers when zoom starts before chart sub-target or sankeyPath entrance.
    const earlyZoomSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b-early-zoom",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.sankeyPath("sk", ["rev", "gp"]),
                  at: 0,
                  untilAt: 0.5,
                },
                {
                  effect: "zoom",
                  target: target.bar("bars", "Q1"),
                  at: 0.5,
                  untilAt: 1.0,
                },
              ],
            },
            {
              id: "b-late-enter",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                { effect: "revealChart", target: target.sankeyPath("sk", ["rev", "gp"]) },
                { effect: "revealChart", target: target.bar("bars", "Q1") },
              ],
            },
          ],
        }),
      ],
    });
    const earlyAudit = auditVideoTimeline({
      storyboard: earlyZoomSb,
      targets: chartCamTargets,
      video,
    });
    expect(earlyAudit.hasErrors).toBe(false);
    const earlyWarnings = earlyAudit.diagnostics.filter(
      (d) => d.code === "ATTENTION_BEFORE_ENTRANCE",
    );
    expect(earlyWarnings).toHaveLength(2);
  });

  it("handles missing, zero-area, and NaN zoom target rects via shared computeRectsUnion without NaN leakage", () => {
    // 1. Direct computeRectsUnion boundary tests
    expect(computeRectsUnion([])).toBeUndefined();
    expect(
      computeRectsUnion([
        { x: 10, y: 20, width: 0, height: 100 },
        { x: 30, y: 40, width: 100, height: 0 },
        { x: 50, y: 60, width: -10, height: 50 },
      ]),
    ).toBeUndefined();
    expect(computeRectsUnion([{ x: Number.NaN, y: 10, width: 100, height: 50 }])).toBeUndefined();
    expect(
      computeRectsUnion([
        { x: Number.NaN, y: 0, width: 100, height: 100 },
        { x: 40, y: 60, width: 200, height: 100 },
      ]),
    ).toEqual({ x: 40, y: 60, width: 200, height: 100 });

    // 2. Synthetic ResolvedStoryboardResult zoom targets passed to analyzeResolvedVideoTimeline
    const video = { widthPx: 960, heightPx: 540, fps: 10 };
    const validRect: Rect = { x: 60, y: 120, width: 320, height: 180 };
    const baseTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "card-a", kind: "box", astPath: "pages[0].root.children[0]", rect: validRect },
            {
              id: "card-b",
              kind: "box",
              astPath: "pages[0].root.children[1]",
              rect: { x: 440, y: 120, width: 200, height: 180 },
            },
          ],
          spans: [],
        },
      ],
    };

    const singleSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "z-single",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [{ effect: "zoom", target: target.node("card-a"), until: "sceneEnd" }],
            },
          ],
        }),
      ],
    });
    const pairSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "z-pair",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  targets: [target.node("card-a"), target.node("card-b")],
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const baselineSingle = solveVideoTimeline({
      storyboard: singleSb,
      targets: baseTargets,
      video,
    });
    const baseResolvedPair = resolveStoryboard(pairSb, baseTargets, video);

    // (a) Missing rect on any target -> returns undefined and omits zoom camera segments
    const missingRectAnalyzed = analyzeResolvedVideoTimeline({
      resolved: withPatchedZoomRects(baseResolvedPair, [validRect, undefined]),
      video,
    });
    const missingUnit = missingRectAnalyzed.timeline?.stateAt(8);
    expect(missingUnit?.type).toBe("frame");
    if (missingUnit?.type === "frame") {
      expect(missingUnit.state.camera).toBeUndefined();
    }

    // (b) Zero-area-only rects -> computeRectsUnion yields undefined and omits zoom camera segments
    const zeroAreaAnalyzed = analyzeResolvedVideoTimeline({
      resolved: withPatchedZoomRects(baseResolvedPair, [
        { x: 60, y: 120, width: 0, height: 180 },
        { x: 440, y: 120, width: 200, height: 0 },
      ]),
      video,
    });
    const zeroUnit = zeroAreaAnalyzed.timeline?.stateAt(8);
    expect(zeroUnit?.type).toBe("frame");
    if (zeroUnit?.type === "frame") {
      expect(zeroUnit.state.camera).toBeUndefined();
    }

    // (c) Partial-NaN rect alongside valid rect -> skips NaN rect without leaking y=0 into minY,
    //     producing exact same camera pose as zooming solely on card-a!
    const nanPairAnalyzed = analyzeResolvedVideoTimeline({
      resolved: withPatchedZoomRects(baseResolvedPair, [
        validRect,
        { x: Number.NaN, y: 0, width: 100, height: 100 },
      ]),
      video,
    });
    const nanUnit = nanPairAnalyzed.timeline?.stateAt(8);
    const baseUnit = baselineSingle.stateAt(8);
    expect(nanUnit?.type).toBe("frame");
    expect(baseUnit.type).toBe("frame");
    if (nanUnit?.type === "frame" && baseUnit.type === "frame") {
      expect(nanUnit.state.camera).toEqual(baseUnit.state.camera);
    }
  });
});

interface CameraScreenSample {
  readonly effScale: number;
  readonly viewX: number;
  readonly viewY: number;
  readonly vw: number;
  readonly vh: number;
}

function decodeCameraSample(
  rect:
    | {
        readonly x: number;
        readonly y: number;
        readonly width: number;
        readonly height: number;
      }
    | undefined,
  pageW: number,
  pageH: number,
  vpW: number,
  vpH: number,
): CameraScreenSample {
  const scaleX = vpW / pageW;
  const scaleY = vpH / pageH;
  const restScale = Math.min(scaleX, scaleY);
  const vwRest = scaleX <= scaleY ? pageW : vpW / restScale;
  const vhRest = scaleY <= scaleX ? pageH : vpH / restScale;
  const restX0 = scaleX <= scaleY ? 0 : (pageW - vwRest) * 0.5;
  const restY0 = scaleY <= scaleX ? 0 : (pageH - vhRest) * 0.5;
  if (rect === undefined) {
    return { effScale: restScale, viewX: restX0, viewY: restY0, vw: vwRest, vh: vhRest };
  }
  const effScale = Math.min(vpW / rect.width, vpH / rect.height);
  const vw = vpW / effScale;
  const vh = vpH / effScale;
  const cx = rect.x + rect.width * 0.5;
  const cy = rect.y + rect.height * 0.5;
  const restX1 = pageW - restX0;
  const restY1 = pageH - restY0;
  const viewX = Math.min(Math.max(restX0, cx - vw * 0.5), Math.max(restX0, restX1 - vw));
  const viewY = Math.min(Math.max(restY0, cy - vh * 0.5), Math.max(restY0, restY1 - vh));
  return { effScale, viewX, viewY, vw, vh };
}

function assertStraightAndMonotonic(
  samples: readonly CameraScreenSample[],
  points: readonly (readonly [number, number])[],
  pageW: number,
  pageH: number,
  label: string,
): void {
  const s0 = samples[0];
  const s1 = samples.at(-1);
  expect(s0, `${label}: missing start sample`).toBeDefined();
  expect(s1, `${label}: missing end sample`).toBeDefined();
  if (s0 === undefined || s1 === undefined) return;

  for (const [px, py] of points) {
    const sx0 = (px - s0.viewX) * s0.effScale;
    const sy0 = (py - s0.viewY) * s0.effScale;
    const sx1 = (px - s1.viewX) * s1.effScale;
    const sy1 = (py - s1.viewY) * s1.effScale;
    const dx = sx1 - sx0;
    const dy = sy1 - sy0;
    const len = Math.hypot(dx, dy);
    const minX = Math.min(sx0, sx1);
    const maxX = Math.max(sx0, sx1);
    const minY = Math.min(sy0, sy1);
    const maxY = Math.max(sy0, sy1);

    for (const sm of samples) {
      const sx = (px - sm.viewX) * sm.effScale;
      const sy = (py - sm.viewY) * sm.effScale;
      expect(sx, `${label} (${px},${py}) x overshoot`).toBeGreaterThanOrEqual(minX - 1e-4);
      expect(sx, `${label} (${px},${py}) x overshoot`).toBeLessThanOrEqual(maxX + 1e-4);
      expect(sy, `${label} (${px},${py}) y overshoot`).toBeGreaterThanOrEqual(minY - 1e-4);
      expect(sy, `${label} (${px},${py}) y overshoot`).toBeLessThanOrEqual(maxY + 1e-4);
      if (len > 1e-6) {
        const perpDev = Math.abs((sx - sx0) * dy - (sy - sy0) * dx) / len;
        expect(perpDev, `${label} (${px},${py}) straight-line deviation`).toBeLessThan(1e-4);
      }
    }
  }

  // Page edges [0, pageW] x [0, pageH] must intersect every sample.
  for (const sm of samples) {
    expect(sm.viewX).toBeLessThan(pageW);
    expect(sm.viewX + sm.vw).toBeGreaterThan(0);
    expect(sm.viewY).toBeLessThan(pageH);
    expect(sm.viewY + sm.vh).toBeGreaterThan(0);
  }
}

function withPatchedZoomRects(
  resolved: ResolvedStoryboardResult,
  rects: readonly (Rect | undefined)[],
): ResolvedStoryboardResult {
  return {
    ...resolved,
    scenes: resolved.scenes.map((sc) => ({
      ...sc,
      actions: sc.actions.map((act) =>
        act.action.effect === "zoom" && act.resolvedTargets !== undefined
          ? {
              ...act,
              resolvedTargets: act.resolvedTargets.map((rt, idx) => {
                const patched = rects[idx];
                if (patched === undefined) {
                  if (rt.selectorType === "sankeyPath") {
                    return {
                      ok: rt.ok,
                      selectorType: rt.selectorType,
                      ownerNode: rt.ownerNode,
                      nodeIds: rt.nodeIds,
                      pathTargets: rt.pathTargets,
                    };
                  }
                  return {
                    ok: rt.ok,
                    frameTarget: rt.frameTarget,
                    selectorType: rt.selectorType,
                    ...(rt.ownerNode !== undefined ? { ownerNode: rt.ownerNode } : {}),
                  };
                }
                return { ...rt, rect: patched };
              }),
            }
          : act,
      ),
    })),
  };
}
