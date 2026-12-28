import type { ChartTarget, DiagramTargets } from "../../audit.js";
import { F10Error } from "../../errors.js";
import { clamp01, easeInOutCubic, easeOutCubic, lateFade, lerp, normalizeZero } from "../easing.js";
import { LINE_DRAW_PRESETS, chartTargetKey, frameTargetKey } from "../resolver/index.js";
import type {
  CameraSpec,
  ChartPart,
  ChartRole,
  EmphasisBox,
  FrameState,
  FrameTarget,
  SpotlightCutout,
  SpotlightSpec,
  StrokeReveal,
  Transform2D,
} from "../runtime.js";
import { DEFAULT_REVEAL_DISTANCE_PT, DEFAULT_REVEAL_ROWS_DISTANCE_PT } from "../spec.js";
import {
  FrameOverrideComposer,
  compensatePoolDim,
  computeMembershipShare,
  computePoolDim,
  evaluateAttentionWeight,
  evaluateEmphasisKinematics,
  evaluateNodePageSpotlightCoverage,
} from "./attention.js";
import type { ActiveSpotlightSample } from "./attention.js";
import { cameraPoseToRect, evaluateCameraSegments } from "./camera.js";
import { emitChartOpacitiesForNode, evaluateChartSpotlightState } from "./chart-opacity.js";
import type { ChartEntranceState } from "./chart-opacity.js";
import { TIMING_EPS_SEC, assertExhaustive, isAutoChartMarkOwned } from "./types.js";
import type { CompiledSceneEvaluatorData, TimedPageSpotlightAction } from "./types.js";

// ---------------------------------------------------------------------------
// Per-frame scene evaluation (`stateAt` core)
// ---------------------------------------------------------------------------

export function evaluateSceneFrameState(
  sceneData: CompiledSceneEvaluatorData,
  t: number,
): FrameState {
  const composer = new FrameOverrideComposer();
  const { resolvedPlan } = sceneData;

  // Track un-entered non-chart targets (e.g. diagram connector labels) so spotlights never unhide them
  const unenteredKeys = new Set<string>();
  // Per-chart entrance opacity factors (< 1) resolved uniformly in Step 2 via the 5-tier resolver
  const chartEntrances = new Map<string, ChartEntranceState>();

  const getOrCreateChartEntrance = (chartId: string): ChartEntranceState => {
    let state = chartEntrances.get(chartId);
    if (state === undefined) {
      state = {
        roleFactor: new Map(),
        targets: new Map(),
        wholeFactor: new Map(),
        partFactors: new Map(),
      };
      chartEntrances.set(chartId, state);
    }
    return state;
  };

  const recordChartRoleEntrance = (chartId: string, role: ChartRole, factor: number): void => {
    const f = clamp01(factor);
    if (f >= 1) {
      return;
    }
    const state = getOrCreateChartEntrance(chartId);
    const prev = state.roleFactor.get(role);
    state.roleFactor.set(role, prev === undefined ? f : clamp01(prev * f));
  };

  const recordChartEntrance = (
    chartId: string,
    target: ChartTarget,
    part: ChartPart | undefined,
    factor: number,
  ): void => {
    const f = clamp01(factor);
    if (f >= 1) {
      return;
    }
    const state = getOrCreateChartEntrance(chartId);
    const tk = chartTargetKey(target);
    state.targets.set(tk, target);
    if (part === undefined) {
      const prev = state.wholeFactor.get(tk);
      state.wholeFactor.set(tk, prev === undefined ? f : clamp01(prev * f));
    } else {
      let pm = state.partFactors.get(tk);
      if (pm === undefined) {
        pm = new Map<ChartPart, number>();
        state.partFactors.set(tk, pm);
      }
      const prev = pm.get(part);
      pm.set(part, prev === undefined ? f : clamp01(prev * f));
    }
  };

  const markUnentered = (item: {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
  }): void => {
    if (item.frameTarget.type === "chart") {
      recordChartEntrance(item.frameTarget.id, item.frameTarget.target, item.frameTarget.part, 0);
    } else if (item.frameTarget.type === "chartRole") {
      recordChartRoleEntrance(item.frameTarget.id, item.frameTarget.role, 0);
    } else {
      composer.multiplyOpacity(item.frameTarget, 0);
    }
    unenteredKeys.add(item.targetKey);
  };

  const applySankeyNodeParts = (cid: string, ct: ChartTarget, u: number, e: number): void => {
    composer.addTransform({ type: "chart", id: cid, target: ct, part: "shape" }, { scaleY: e });
    recordChartEntrance(cid, ct, "shape", e);
    const fade = lateFade(u, 0.5, 1.0);
    recordChartEntrance(cid, ct, "leader", fade);
    recordChartEntrance(cid, ct, "backdrop", fade);
    recordChartEntrance(cid, ct, "label", fade);
  };

  // 1. Evaluate all 4 entrance actions (non-opacity overrides compose directly; chart opacities
  //    record into `chartEntrances` for unified 5-tier emission in Step 2)
  for (const rec of sceneData.entrances) {
    const { entry, tStart, itemDurationSec, staggerSec } = rec;
    const action = entry.action;

    switch (action.effect) {
      case "reveal": {
        const from = action.from ?? "up";
        const dist = from === "none" ? 0 : DEFAULT_REVEAL_DISTANCE_PT;
        for (const item of entry.entranceItems) {
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;
          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const e = easeOutCubic(u);
            if (item.frameTarget.type === "chart") {
              recordChartEntrance(
                item.frameTarget.id,
                item.frameTarget.target,
                item.frameTarget.part,
                e,
              );
            } else if (item.frameTarget.type === "chartRole") {
              recordChartRoleEntrance(item.frameTarget.id, item.frameTarget.role, e);
            } else {
              composer.multiplyOpacity(item.frameTarget, e);
            }
            const offset = normalizeZero((1 - e) * dist);
            if (offset !== 0 && from !== "none") {
              if (from === "up") {
                composer.addTransform(item.frameTarget, { translateY: offset });
              } else if (from === "down") {
                composer.addTransform(item.frameTarget, { translateY: -offset });
              } else if (from === "left") {
                composer.addTransform(item.frameTarget, { translateX: -offset });
              } else {
                composer.addTransform(item.frameTarget, { translateX: offset });
              }
            }
          }
        }
        break;
      }

      case "revealChart": {
        const targetsMap = rec.revealChartTargets;
        if (targetsMap === undefined) {
          break;
        }

        for (const item of entry.entranceItems) {
          if (item.frameTarget.type !== "chart") {
            continue;
          }
          const targetInfo = targetsMap.get(item.targetIndex);
          if (targetInfo === undefined) {
            continue;
          }
          const ct = item.frameTarget.target;
          const cid = item.frameTarget.id;
          const preset = item.chartPreset ?? targetInfo.preset;
          const itemDur = targetInfo.itemDurationSec;

          if (targetInfo.wholeSankeyTiming !== undefined) {
            if (ct.kind === "sankeyStage") {
              const { start, end } = targetInfo.wholeSankeyTiming.stageWindow(ct.stageIndex);
              if (t < start - TIMING_EPS_SEC) {
                markUnentered(item);
              } else if (t < end - TIMING_EPS_SEC) {
                const u = (t - start) / itemDur;
                applySankeyNodeParts(cid, ct, u, easeOutCubic(u));
              }
            } else if (ct.kind === "sankeyLink") {
              const { start, end } = targetInfo.wholeSankeyTiming.linkWindow(
                ct.sourceId,
                ct.targetId,
              );
              if (t < start - TIMING_EPS_SEC) {
                markUnentered(item);
              } else if (end > start + TIMING_EPS_SEC && t < end - TIMING_EPS_SEC) {
                const lu = (t - start) / (end - start);
                composer.setWipe(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { progress: easeInOutCubic(lu) },
                );
              }
            }
            continue;
          }

          const itemStart = targetInfo.isSankeyPath
            ? targetInfo.targetStartSec + (item.sankeyPathHopIndex ?? 0) * itemDur
            : targetInfo.targetStartSec + item.staggerSlot * targetInfo.internalStaggerSec;
          const itemEnd = itemStart + itemDur;

          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDur;
            const e = easeOutCubic(u);

            switch (preset) {
              case "timelineBars": {
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { scaleY: e, anchor: { type: "baseline" } },
                );
                if (u < 0.35) {
                  recordChartEntrance(cid, ct, "marker", 0);
                } else {
                  const mp = easeOutCubic((u - 0.35) / 0.65);
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "marker" },
                    { scaleX: mp, scaleY: mp },
                  );
                }
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "groupedBars":
              case "stackedTimelineBars": {
                const scaleTr: Transform2D = { scaleY: e, anchor: { type: "baseline" } };
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  scaleTr,
                );
                if (ct.kind === "stackCategory") {
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "stroke" },
                    scaleTr,
                  );
                }
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                if (preset === "stackedTimelineBars") {
                  recordChartEntrance(cid, ct, "leader", lblFade);
                }
                break;
              }
              case "horizontalBars": {
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { scaleX: e, anchor: { type: "baseline" } },
                );
                if (u < 0.35) {
                  recordChartEntrance(cid, ct, "marker", 0);
                } else {
                  const mp = easeOutCubic((u - 0.35) / 0.65);
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "marker" },
                    { scaleX: mp, scaleY: mp },
                  );
                }
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "groupedHorizontalBars":
              case "stackedHorizontalBars": {
                const scaleTr: Transform2D = { scaleX: e, anchor: { type: "baseline" } };
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  scaleTr,
                );
                if (ct.kind === "stackCategory") {
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "stroke" },
                    scaleTr,
                  );
                }
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "varianceBridge": {
                if (ct.kind === "bridgeStep") {
                  if (ct.stepIndex === 0) {
                    composer.addTransform(
                      { type: "chart", id: cid, target: ct, part: "shape" },
                      { scaleY: e, anchor: { type: "baseline" } },
                    );
                  } else {
                    if (u < 0.35) {
                      composer.setStrokeReveal(
                        { type: "chart", id: cid, target: ct, part: "connector" },
                        { progress: easeOutCubic(u / 0.35) },
                      );
                    }
                    if (u < 0.15) {
                      recordChartEntrance(cid, ct, "shape", 0);
                    } else {
                      const p = easeOutCubic((u - 0.15) / 0.85);
                      composer.addTransform(
                        { type: "chart", id: cid, target: ct, part: "shape" },
                        { scaleY: p, anchor: { type: "baseline" } },
                      );
                    }
                  }
                  const lblFade = lateFade(u, 0.6, 1.0);
                  recordChartEntrance(cid, ct, "label", lblFade);
                  recordChartEntrance(cid, ct, "backdrop", lblFade);
                }
                break;
              }
              case "multiScenarioLines":
              case "xyLines": {
                composer.setStrokeReveal(
                  { type: "chart", id: cid, target: ct, part: "stroke" },
                  { progress: e },
                );
                const lblFade = lateFade(u, 0.85, 1.0);
                recordChartEntrance(cid, ct, "leader", lblFade);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "stackedArea": {
                composer.setWipe(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { progress: e, bounds: "plotBox" },
                );
                composer.setWipe(
                  { type: "chart", id: cid, target: ct, part: "stroke" },
                  { progress: e, bounds: "plotBox" },
                );
                const lblFade = lateFade(u, 0.85, 1.0);
                recordChartEntrance(cid, ct, "leader", lblFade);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "footballField": {
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { scaleX: e, anchor: { type: "baseline" } },
                );
                if (u < 0.35) {
                  recordChartEntrance(cid, ct, "marker", 0);
                } else {
                  const mp = easeOutCubic((u - 0.35) / 0.65);
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "marker" },
                    { scaleX: mp, scaleY: mp },
                  );
                }
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "scatter":
              case "bubble": {
                const bodyPart: ChartPart = preset === "scatter" ? "marker" : "shape";
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: bodyPart },
                  { scaleX: e, scaleY: e },
                );
                recordChartEntrance(cid, ct, bodyPart, e);
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "leader", lblFade);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "pie":
              case "donut": {
                if (ct.kind === "slice") {
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "shape" },
                    { scaleX: e, scaleY: e },
                  );
                  recordChartEntrance(cid, ct, "shape", e);
                  if (u < 0.5) {
                    recordChartEntrance(cid, ct, "leader", 0);
                  } else {
                    composer.setStrokeReveal(
                      { type: "chart", id: cid, target: ct, part: "leader" },
                      { progress: easeOutCubic((u - 0.5) / 0.5) },
                    );
                  }
                  recordChartEntrance(cid, ct, "label", lateFade(u, 0.65, 1.0));
                } else if (ct.kind === "donutCenter") {
                  const s = lerp(0.85, 1.0, e);
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "label" },
                    { scaleX: s, scaleY: s },
                  );
                  recordChartEntrance(cid, ct, "label", e);
                }
                break;
              }
              case "treemap": {
                const s = lerp(0.85, 1.0, e);
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { scaleX: s, scaleY: s },
                );
                recordChartEntrance(cid, ct, "shape", e);
                recordChartEntrance(cid, ct, "label", lateFade(u, 0.6, 1.0));
                break;
              }
              case "groupedTreemap": {
                if (ct.kind === "treemapGroup") {
                  recordChartEntrance(cid, ct, "shape", e);
                  recordChartEntrance(cid, ct, "label", lateFade(u, 0.5, 1.0));
                } else {
                  const s = lerp(0.85, 1.0, e);
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "shape" },
                    { scaleX: s, scaleY: s },
                  );
                  recordChartEntrance(cid, ct, "shape", e);
                  recordChartEntrance(cid, ct, "label", lateFade(u, 0.6, 1.0));
                }
                break;
              }
              case "sankey": {
                if (ct.kind === "sankeyLink") {
                  composer.setWipe(
                    { type: "chart", id: cid, target: ct, part: "shape" },
                    { progress: easeInOutCubic(u) },
                  );
                } else {
                  applySankeyNodeParts(cid, ct, u, e);
                }
                break;
              }
              default:
                assertExhaustive(preset, "ChartPreset");
            }
          }
        }

        // Stacked chart `order: "series"` holds StackCategory separators (stroke) & totals (label/backdrop)
        // hidden until late-fading [0.6, 1.0] with each chart's final series S - 1.
        for (const sco of entry.stackedCategoryOwners) {
          const ownerNode = resolvedPlan.nodeById.get(sco.ownerNodeId);
          const targetInfo = targetsMap.get(sco.targetIndex);
          if (ownerNode?.detail?.type !== "chart" || targetInfo === undefined) {
            continue;
          }
          const chart = ownerNode.detail;
          const finalSeriesSlot = Math.max(0, chart.series.length - 1);
          const finalStart =
            targetInfo.targetStartSec + finalSeriesSlot * targetInfo.internalStaggerSec;
          const finalEnd = finalStart + targetInfo.itemDurationSec;

          if (t < finalEnd - TIMING_EPS_SEC) {
            const fade =
              t < finalStart - TIMING_EPS_SEC
                ? 0
                : lateFade((t - finalStart) / targetInfo.itemDurationSec, 0.6, 1.0);
            for (let c = 0; c < chart.categories.length; c += 1) {
              const catTarget: ChartTarget = { kind: "stackCategory", categoryIndex: c };
              recordChartEntrance(sco.ownerNodeId, catTarget, "stroke", fade);
              recordChartEntrance(sco.ownerNodeId, catTarget, "label", fade);
              recordChartEntrance(sco.ownerNodeId, catTarget, "backdrop", fade);
              if (chart.preset === "stackedTimelineBars") {
                recordChartEntrance(sco.ownerNodeId, catTarget, "leader", fade);
              }
            }
          }
        }

        // Whole-chart `revealChart` auto-late-fades unowned overlay marks over each chart's own
        // `[max(targetStart_k, targetEnd_k - 0.4 * itemDur_k), targetEnd_k]`.
        for (const autoMark of entry.autoChartMarks) {
          if (!isAutoChartMarkOwned(autoMark, resolvedPlan)) {
            continue;
          }
          if (autoMark.frameTarget.type !== "chart") {
            continue;
          }
          const targetInfo = targetsMap.get(autoMark.targetIndex);
          if (targetInfo === undefined) {
            continue;
          }
          const fadeStart = normalizeZero(
            Math.max(
              targetInfo.targetStartSec,
              targetInfo.targetEndSec - 0.4 * targetInfo.itemDurationSec,
            ),
          );
          const fadeDur = targetInfo.targetEndSec - fadeStart;
          if (t < fadeStart - TIMING_EPS_SEC) {
            markUnentered(autoMark);
          } else if (t < targetInfo.targetEndSec - TIMING_EPS_SEC) {
            const alpha = fadeDur > TIMING_EPS_SEC ? clamp01((t - fadeStart) / fadeDur) : 1;
            recordChartEntrance(
              autoMark.frameTarget.id,
              autoMark.frameTarget.target,
              undefined,
              alpha,
            );
          }
        }
        break;
      }

      case "draw": {
        for (const item of entry.entranceItems) {
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;

          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const p = easeOutCubic(u);
            const lblFade = lateFade(u, 0.85, 1.0);

            if (item.frameTarget.type === "chart") {
              const cid = item.frameTarget.id;
              const ct = item.frameTarget.target;
              const explicitPart = item.frameTarget.part;

              if (ct.kind === "mark" && item.chartMarkKind === "callout") {
                composer.setStrokeReveal(
                  { type: "chart", id: cid, target: ct, part: "leader" },
                  { progress: p },
                );
                if (explicitPart === undefined) {
                  recordChartEntrance(cid, ct, "marker", p > 0 ? 1 : 0);
                  recordChartEntrance(cid, ct, "backdrop", lblFade);
                  recordChartEntrance(cid, ct, "arrowhead", lblFade);
                  recordChartEntrance(cid, ct, "label", lblFade);
                }
              } else {
                // multiScenarioLines/xyLines series or referenceLine / categoryLine / growthArrow / lineOverlay mark
                composer.setStrokeReveal(
                  { type: "chart", id: cid, target: ct, part: "stroke" },
                  { progress: p },
                );
                if (explicitPart === undefined) {
                  recordChartEntrance(cid, ct, "label", lblFade);
                  recordChartEntrance(cid, ct, "backdrop", lblFade);
                  if (
                    ct.kind === "series" &&
                    item.chartPreset !== undefined &&
                    LINE_DRAW_PRESETS.has(item.chartPreset)
                  ) {
                    recordChartEntrance(cid, ct, "leader", lblFade);
                  }
                }
              }
            } else {
              // Rule node, SVG node, SvgElement, diagramConnector, or diagramBusBranch
              const sr: StrokeReveal = {
                progress: p,
                ...(action.fillMode !== undefined ? { fillMode: action.fillMode } : {}),
                ...(action.order !== undefined ? { order: action.order } : {}),
              };
              composer.setStrokeReveal(item.frameTarget, sr);
            }
          }
        }

        // Auto-enter attached diagram connector labels that do NOT have their own explicit entrance
        for (const autoLbl of entry.autoConnectorLabels) {
          if (resolvedPlan.explicitEntranceKeys.has(autoLbl.targetKey)) {
            continue;
          }
          const lblStart = tStart + autoLbl.staggerSlot * staggerSec;
          const lblEnd = lblStart + itemDurationSec;
          if (t < lblStart - TIMING_EPS_SEC) {
            markUnentered(autoLbl);
          } else if (t < lblEnd - TIMING_EPS_SEC) {
            const u = (t - lblStart) / itemDurationSec;
            composer.multiplyOpacity(autoLbl.frameTarget, lateFade(u, 0.85, 1.0));
          }
        }
        break;
      }

      case "revealRows": {
        for (const item of entry.entranceItems) {
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;
          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const e = easeOutCubic(u);
            composer.multiplyOpacity(item.frameTarget, e);
            const offset = normalizeZero((1 - e) * DEFAULT_REVEAL_ROWS_DISTANCE_PT);
            if (offset !== 0) {
              composer.addTransform(item.frameTarget, { translateY: offset });
            }
          }
        }
        break;
      }

      case "highlight":
      case "emphasisBox":
      case "zoom":
        break;

      default: {
        const exhaustive: never = action;
        throw new F10Error("INVALID_VALUE", `unexpected ActionSpec: ${String(exhaustive)}`);
      }
    }
  }

  // 2. Evaluate page-level spotlight dimming first (pooled mask wash) so sub-target pools can
  //    apply monotonic cross-pool effective-visibility compensation during cutout entry/exit.
  let spotlight: SpotlightSpec | undefined;
  if (sceneData.pageSpotlights.length > 0) {
    const active: ActiveSpotlightSample<TimedPageSpotlightAction>[] = [];
    for (const act of sceneData.pageSpotlights) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length > 0) {
      const pool = computePoolDim(active);
      if (pool.W > 0 && pool.effDim < 1) {
        const seenKeys = new Set<string>();
        const cutouts: SpotlightCutout[] = [];
        for (const { act } of active) {
          if (seenKeys.has(act.cutoutKey)) {
            continue;
          }
          seenKeys.add(act.cutoutKey);
          const share = computeMembershipShare(
            active,
            pool.W,
            (candidate) => candidate.cutoutKey === act.cutoutKey,
          );
          if (share > 0) {
            cutouts.push({
              region: act.region,
              padding: act.padding,
              radius: act.radius,
              weight: normalizeZero(share),
            });
          }
        }
        if (cutouts.length > 0) {
          spotlight = {
            cutouts,
            dimOpacity: pool.effDim,
            opacity: normalizeZero(pool.W),
          };
        }
      }
    }
  }

  // 3. Unified 5-tier chart opacity resolution across all affected charts
  const affectedChartIds = new Set<string>(chartEntrances.keys());
  for (const chartId of sceneData.chartSpotlightsByNode.keys()) {
    affectedChartIds.add(chartId);
  }
  for (const chartId of affectedChartIds) {
    const chartNode = resolvedPlan.nodeById.get(chartId);
    const chart = chartNode?.detail?.type === "chart" ? chartNode.detail : undefined;
    const entrance = chartEntrances.get(chartId);
    const spotActs = sceneData.chartSpotlightsByNode.get(chartId);
    const pageCoverage =
      spotActs !== undefined
        ? evaluateNodePageSpotlightCoverage(
            chartId,
            spotlight,
            resolvedPlan.nodeById,
            resolvedPlan.spanById,
          )
        : undefined;
    const chartSpotlight =
      spotActs !== undefined ? evaluateChartSpotlightState(spotActs, t, pageCoverage) : undefined;
    emitChartOpacitiesForNode(chartId, chart, entrance, chartSpotlight, composer);
  }

  // 4. Apply unified table row + cell spotlights (top-down relative opacity; body cells keep headers crisp)
  for (const [tableId, acts] of sceneData.tableRowSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(tableId);
    if (node?.detail?.type !== "table") {
      continue;
    }
    const tbl = node.detail;
    const active: ActiveSpotlightSample[] = [];
    const activeHeader: ActiveSpotlightSample[] = [];

    for (const act of acts) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w <= 0) {
        continue;
      }
      active.push({ act, w });
      if (
        act.target.type === "tableHeaderRow" ||
        (act.target.type === "tableCell" && (act.target.section ?? "body") === "header")
      ) {
        activeHeader.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }

    const pageCoverage = evaluateNodePageSpotlightCoverage(
      tableId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const bodyPool = computePoolDim(active);
    const bodyDimLevel = compensatePoolDim(bodyPool, pageCoverage);
    for (const br of tbl.bodyRows) {
      const hasActiveCellOnRow = active.some(
        ({ act }) =>
          act.target.type === "tableCell" &&
          (act.target.section ?? "body") === "body" &&
          act.target.rowIndex === br.index,
      );
      const shareRow = computeMembershipShare(
        active,
        bodyPool.W,
        (act) =>
          (act.target.type === "tableBodyRow" && act.target.index === br.index) ||
          (act.target.type === "tableCell" &&
            (act.target.section ?? "body") === "body" &&
            act.target.rowIndex === br.index),
      );
      const opRow = lerp(bodyDimLevel, 1, shareRow);
      if (opRow < 1) {
        composer.multiplyOpacity({ type: "tableBodyRow", id: tableId, index: br.index }, opRow);
      }
      if (hasActiveCellOnRow) {
        for (const cell of br.cells) {
          const shareCell = computeMembershipShare(
            active,
            bodyPool.W,
            (act) =>
              (act.target.type === "tableBodyRow" && act.target.index === br.index) ||
              (act.target.type === "tableCell" &&
                (act.target.section ?? "body") === "body" &&
                act.target.rowIndex === br.index &&
                act.target.colIndex === cell.colStart),
          );
          const desiredCellOp = lerp(bodyDimLevel, 1, shareCell);
          const relCellOp = opRow > 0 ? clamp01(desiredCellOp / opRow) : 1;
          if (relCellOp < 1) {
            composer.multiplyOpacity(
              {
                type: "tableCell",
                id: tableId,
                section: "body",
                rowIndex: br.index,
                colIndex: cell.colStart,
              },
              relCellOp,
            );
          }
        }
      }
    }

    if (activeHeader.length > 0) {
      const headerPool = computePoolDim(activeHeader);
      const headerDimLevel = compensatePoolDim(headerPool, pageCoverage);
      for (const hr of tbl.headerRows) {
        const hasActiveCellOnRow = activeHeader.some(
          ({ act }) =>
            act.target.type === "tableCell" &&
            (act.target.section ?? "body") === "header" &&
            act.target.rowIndex === hr.index,
        );
        const shareRow = computeMembershipShare(
          activeHeader,
          headerPool.W,
          (act) =>
            (act.target.type === "tableHeaderRow" && act.target.index === hr.index) ||
            (act.target.type === "tableCell" &&
              (act.target.section ?? "body") === "header" &&
              act.target.rowIndex === hr.index),
        );
        const opRow = lerp(headerDimLevel, 1, shareRow);
        if (opRow < 1) {
          composer.multiplyOpacity({ type: "tableHeaderRow", id: tableId, index: hr.index }, opRow);
        }
        if (hasActiveCellOnRow) {
          for (const cell of hr.cells) {
            const shareCell = computeMembershipShare(
              activeHeader,
              headerPool.W,
              (act) =>
                (act.target.type === "tableHeaderRow" && act.target.index === hr.index) ||
                (act.target.type === "tableCell" &&
                  (act.target.section ?? "body") === "header" &&
                  act.target.rowIndex === hr.index &&
                  act.target.colIndex === cell.colStart),
            );
            const desiredCellOp = lerp(headerDimLevel, 1, shareCell);
            const relCellOp = opRow > 0 ? clamp01(desiredCellOp / opRow) : 1;
            if (relCellOp < 1) {
              composer.multiplyOpacity(
                {
                  type: "tableCell",
                  id: tableId,
                  section: "header",
                  rowIndex: hr.index,
                  colIndex: cell.colStart,
                },
                relCellOp,
              );
            }
          }
        }
      }
    }
  }

  // 5. Apply table column spotlights (independent dim pool)
  for (const [tableId, acts] of sceneData.tableColSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(tableId);
    if (node?.detail?.type !== "table") {
      continue;
    }
    const active: ActiveSpotlightSample[] = [];
    for (const act of acts) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }
    const pageCoverage = evaluateNodePageSpotlightCoverage(
      tableId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const pool = computePoolDim(active);
    const dimLevel = compensatePoolDim(pool, pageCoverage);
    for (const col of node.detail.columns) {
      const share = computeMembershipShare(
        active,
        pool.W,
        (act) => act.target.type === "tableColumn" && act.target.index === col.index,
      );
      const op = lerp(dimLevel, 1, share);
      if (op < 1) {
        composer.multiplyOpacity({ type: "tableColumn", id: tableId, index: col.index }, op);
      }
    }
  }

  // 6. Apply list item spotlights
  for (const [listId, acts] of sceneData.listSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(listId);
    if (node?.detail?.type !== "list") {
      continue;
    }
    const active: ActiveSpotlightSample[] = [];
    for (const act of acts) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }
    const pageCoverage = evaluateNodePageSpotlightCoverage(
      listId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const pool = computePoolDim(active);
    const dimLevel = compensatePoolDim(pool, pageCoverage);
    for (const item of node.detail.items) {
      const share = computeMembershipShare(
        active,
        pool.W,
        (act) => act.target.type === "listItem" && act.target.index === item.index,
      );
      const op = lerp(dimLevel, 1, share);
      if (op < 1) {
        composer.multiplyOpacity({ type: "listItem", id: listId, index: item.index }, op);
      }
    }
  }

  // 7. Apply diagram connector / bus-branch spotlights (multiplicative connector x bus-branch)
  for (const [diagId, acts] of sceneData.diagramSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(diagId);
    if (node?.detail?.type !== "diagram") {
      continue;
    }
    const diag: DiagramTargets = node.detail;
    const active: ActiveSpotlightSample[] = [];
    for (const act of acts) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }
    const pageCoverage = evaluateNodePageSpotlightCoverage(
      diagId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const pool = computePoolDim(active);
    const dimLevel = compensatePoolDim(pool, pageCoverage);

    const dimLabel = (
      connIndex: number,
      branchIndex: number | undefined,
      labelIndex: number,
      elementId: string | undefined,
      factor: number,
    ): void => {
      if (factor >= 1) {
        return;
      }
      const lblTarget: FrameTarget =
        elementId !== undefined
          ? { type: "node", id: elementId }
          : branchIndex !== undefined
            ? {
                type: "diagramConnectorLabel",
                id: diagId,
                connectorIndex: connIndex,
                branchIndex,
                labelIndex,
              }
            : {
                type: "diagramConnectorLabel",
                id: diagId,
                connectorIndex: connIndex,
                labelIndex,
              };
      if (unenteredKeys.has(frameTargetKey(lblTarget))) {
        return;
      }
      composer.multiplyOpacity(lblTarget, factor);
    };

    for (const conn of diag.connectors) {
      const hasActiveBranchOnConn = active.some(
        ({ act }) =>
          act.target.type === "diagramBusBranch" && act.target.connectorIndex === conn.index,
      );
      const shareConnAny = computeMembershipShare(
        active,
        pool.W,
        (act) =>
          (act.target.type === "diagramConnector" && act.target.index === conn.index) ||
          (act.target.type === "diagramBusBranch" && act.target.connectorIndex === conn.index),
      );
      const opConn = lerp(dimLevel, 1, shareConnAny);
      if (opConn < 1) {
        composer.multiplyOpacity(
          { type: "diagramConnector", id: diagId, index: conn.index },
          opConn,
        );
      }
      for (const lbl of conn.labels) {
        dimLabel(conn.index, undefined, lbl.index, lbl.elementId, opConn);
      }

      if (conn.kind === "bus") {
        for (const br of conn.branches) {
          let desiredBranchOp = opConn;
          if (hasActiveBranchOnConn) {
            const shareBranch = computeMembershipShare(
              active,
              pool.W,
              (act) =>
                (act.target.type === "diagramConnector" && act.target.index === conn.index) ||
                (act.target.type === "diagramBusBranch" &&
                  act.target.connectorIndex === conn.index &&
                  act.target.branchIndex === br.index),
            );
            desiredBranchOp = lerp(dimLevel, 1, shareBranch);
            const relBranchOp = opConn > 0 ? clamp01(desiredBranchOp / opConn) : 1;
            if (relBranchOp < 1) {
              composer.multiplyOpacity(
                {
                  type: "diagramBusBranch",
                  id: diagId,
                  connectorIndex: conn.index,
                  branchIndex: br.index,
                },
                relBranchOp,
              );
            }
          }
          for (const lbl of br.labels) {
            dimLabel(conn.index, br.index, lbl.index, lbl.elementId, desiredBranchOp);
          }
        }
      }
    }
  }

  // 7b. Apply independent diagram lexical anchor spotlights (nested-anchor top-down relative opacity)
  for (const [diagId, acts] of sceneData.diagramAnchorSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(diagId);
    if (node?.detail?.type !== "diagram") {
      continue;
    }
    const diag: DiagramTargets = node.detail;
    const active: ActiveSpotlightSample[] = [];
    for (const act of acts) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }
    const pageCoverage = evaluateNodePageSpotlightCoverage(
      diagId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const pool = computePoolDim(active);
    const dimLevel = compensatePoolDim(pool, pageCoverage);

    const parentOf = new Map<string, string | undefined>();
    for (const anchor of diag.anchors) {
      parentOf.set(anchor.name, anchor.parentAnchor);
    }
    const isAncestorOrSelf = (ancestor: string, candidate: string): boolean => {
      let cur: string | undefined = candidate;
      let steps = 0;
      const limit = parentOf.size + 1;
      while (cur !== undefined && steps < limit) {
        if (cur === ancestor) {
          return true;
        }
        cur = parentOf.get(cur);
        steps += 1;
      }
      return false;
    };
    const anchorActionCovers = (targetAnchor: string, candidate: string): boolean =>
      candidate === targetAnchor ||
      isAncestorOrSelf(targetAnchor, candidate) ||
      isAncestorOrSelf(candidate, targetAnchor);

    const intendedByAnchor = new Map<string, number>();
    for (const anchor of diag.anchors) {
      const share = computeMembershipShare(
        active,
        pool.W,
        (act) =>
          act.diagramAnchorName !== undefined &&
          anchorActionCovers(act.diagramAnchorName, anchor.name),
      );
      const intendedOp = lerp(dimLevel, 1, share);
      intendedByAnchor.set(anchor.name, intendedOp);
      const parentOp =
        anchor.parentAnchor !== undefined ? (intendedByAnchor.get(anchor.parentAnchor) ?? 1) : 1;
      const relOp = parentOp > 0 ? clamp01(intendedOp / parentOp) : 1;
      if (relOp < 1) {
        const anchorTarget: FrameTarget =
          anchor.elementId !== undefined
            ? { type: "node", id: anchor.elementId }
            : { type: "diagramAnchor", id: diagId, anchor: anchor.name };
        if (!unenteredKeys.has(frameTargetKey(anchorTarget))) {
          composer.multiplyOpacity(anchorTarget, relOp);
        }
      }
    }
  }

  // 8. Evaluate active EmphasisBox overlays (ink-drawn entry, steady hold, opacity release fade)
  const emphasisBoxes: EmphasisBox[] = [];
  for (const eb of sceneData.emphasisBoxes) {
    const kin = evaluateEmphasisKinematics(
      t,
      eb.tStart,
      eb.drawDurationSec,
      eb.relStart,
      eb.relEnd,
    );
    if (kin === undefined) {
      continue;
    }
    emphasisBoxes.push({
      region: eb.region,
      style: eb.style,
      ...(eb.strokeColor !== undefined ? { strokeColor: eb.strokeColor } : {}),
      ...(eb.style !== "wash" ? { strokeWidth: eb.strokeWidth } : {}),
      ...(eb.fillColor !== undefined ? { fillColor: eb.fillColor, fillBlend: eb.fillBlend } : {}),
      padding: eb.padding,
      radius: eb.radius,
      progress: kin.progress,
      opacity: kin.opacity,
    });
  }

  // 9. Evaluate piecewise continuous camera track (omitted when at full-page resting view)
  let camera: CameraSpec | undefined;
  if (sceneData.cameraSegments.length > 0 && sceneData.cameraViewport !== undefined) {
    const pose = evaluateCameraSegments(sceneData.cameraSegments, sceneData.cameraViewport, t);
    if (pose.zoom > 1 + 1e-9) {
      camera = { rect: cameraPoseToRect(pose, sceneData.cameraViewport) };
    }
  }

  const overrides = composer.build();

  // Resting-state identity: exact `{}` when zero overrides, zero emphasisBoxes, no spotlight, and no camera
  if (
    overrides.length === 0 &&
    emphasisBoxes.length === 0 &&
    spotlight === undefined &&
    camera === undefined
  ) {
    return {};
  }

  return {
    ...(overrides.length > 0 ? { overrides } : {}),
    ...(emphasisBoxes.length > 0 ? { emphasisBoxes } : {}),
    ...(spotlight !== undefined ? { spotlight } : {}),
    ...(camera !== undefined ? { camera } : {}),
  };
}

export function isEmptyFrameState(state: FrameState): boolean {
  return (
    (state.overrides === undefined || state.overrides.length === 0) &&
    (state.emphasisBoxes === undefined || state.emphasisBoxes.length === 0) &&
    state.spotlight === undefined &&
    state.camera === undefined
  );
}
