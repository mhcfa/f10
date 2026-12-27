import type {
  ChartTarget,
  ChartTargets,
  DiagramConnectorLabelTargetInfo,
  Rect,
  Size,
  TableTargets,
} from "../../audit.js";
import type { FrameTarget } from "../runtime.js";
import { CAMERA_BOUNDS_EPS_PT } from "../spec.js";
import type { ActionSpec } from "../spec.js";
import {
  DRAW_STROKE_MARKS,
  GROUPED_OR_STACKED_BAR_PRESETS,
  LINE_DRAW_PRESETS,
  ZOOMABLE_SELECTOR_TYPES,
  assertExhaustive,
  describeTargetSelector,
  frameTargetKey,
} from "./types.js";
import type {
  AutoChartMarkEntry,
  AutoConnectorLabelEntry,
  EntranceOwnershipEntry,
  ResolvedTargetResult,
  StackedCategoryOwnerEntry,
} from "./types.js";

// ---------------------------------------------------------------------------
// Action-target compatibility validation & entrance expansion
// ---------------------------------------------------------------------------

function makeLabelFrameTarget(
  diagramId: string,
  connectorIndex: number,
  branchIndex: number | undefined,
  label: DiagramConnectorLabelTargetInfo,
): FrameTarget {
  if (label.elementId !== undefined) {
    return { type: "node", id: label.elementId };
  }
  return branchIndex !== undefined
    ? {
        type: "diagramConnectorLabel",
        id: diagramId,
        connectorIndex,
        branchIndex,
        labelIndex: label.index,
      }
    : {
        type: "diagramConnectorLabel",
        id: diagramId,
        connectorIndex,
        labelIndex: label.index,
      };
}

export interface ActionCompatibilityResult {
  readonly ok: true;
  readonly entranceItems: readonly EntranceOwnershipEntry[];
  readonly autoConnectorLabels: readonly AutoConnectorLabelEntry[];
  readonly autoChartMarks: readonly AutoChartMarkEntry[];
  readonly stackedCategoryOwners: readonly StackedCategoryOwnerEntry[];
}

export interface ActionCompatibilityError {
  readonly ok: false;
  readonly message: string;
}

function isPositiveFiniteRect(r: Rect | undefined): boolean {
  return (
    r !== undefined &&
    Number.isFinite(r.x) &&
    Number.isFinite(r.y) &&
    Number.isFinite(r.width) &&
    Number.isFinite(r.height) &&
    r.width > 0 &&
    r.height > 0
  );
}

export function checkAndExpandAction(
  action: ActionSpec,
  resolved: ResolvedTargetResult | undefined,
  resolvedTargets: readonly ResolvedTargetResult[] | undefined,
  pageSize: Size,
): ActionCompatibilityResult | ActionCompatibilityError {
  const emptyAuto: readonly AutoConnectorLabelEntry[] = [];
  const emptyAutoMarks: readonly AutoChartMarkEntry[] = [];
  const emptyStackedOwners: readonly StackedCategoryOwnerEntry[] = [];

  if (action.effect === "highlight") {
    const hasTarget = action.target !== undefined;
    const hasTargets = action.targets !== undefined;
    const hasRect = action.rect !== undefined;
    if ((hasTarget ? 1 : 0) + (hasTargets ? 1 : 0) + (hasRect ? 1 : 0) !== 1) {
      return {
        ok: false,
        message: "highlight requires exactly one of `target`, `targets`, or `rect`",
      };
    }
    if (action.rect !== undefined) {
      const r = action.rect;
      if (
        !Number.isFinite(r.x) ||
        !Number.isFinite(r.y) ||
        !Number.isFinite(r.width) ||
        !Number.isFinite(r.height) ||
        Math.fround(r.width) <= 0 ||
        Math.fround(r.height) <= 0
      ) {
        return {
          ok: false,
          message: `highlight rect (${r.x}, ${r.y}, ${r.width}x${r.height}) must be finite with positive f32 width and height`,
        };
      }
      return {
        ok: true,
        entranceItems: [],
        autoConnectorLabels: emptyAuto,
        autoChartMarks: emptyAutoMarks,
        stackedCategoryOwners: emptyStackedOwners,
      };
    }
    if (hasTargets && action.targets.length === 0) {
      return {
        ok: false,
        message: "highlight `targets` must not be empty",
      };
    }
    const resolvedList = resolvedTargets ?? (resolved !== undefined ? [resolved] : []);
    if (resolvedList.length === 0) {
      return {
        ok: false,
        message: "missing target for highlight",
      };
    }
    const allPageSpotlight = resolvedList.every(
      (item) =>
        item.selectorType === "node" ||
        item.selectorType === "span" ||
        item.selectorType === "svgElement",
    );
    if (!allPageSpotlight && (action.padding !== undefined || action.radius !== undefined)) {
      const nonPageSpot = resolvedList.find(
        (item) =>
          item.selectorType !== "node" &&
          item.selectorType !== "span" &&
          item.selectorType !== "svgElement",
      );
      return {
        ok: false,
        message: `highlight padding/radius is valid only on target.node(id), target.span(id), target.svgElement(id, elementId), node/span/svgElement targets, or rect (got "${nonPageSpot?.selectorType ?? "unknown"}")`,
      };
    }
    for (const item of resolvedList) {
      if (item.selectorType === "sankeyPath") {
        continue;
      }
      if (item.selectorType === "node") {
        const r = item.ownerNode?.rect;
        if (!isPositiveFiniteRect(r)) {
          return {
            ok: false,
            message: `highlight target node "${item.ownerNode?.id ?? item.frameTarget.id}" has zero area (${r?.width ?? 0}x${r?.height ?? 0}pt)`,
          };
        }
        continue;
      }
      if (item.selectorType === "span") {
        if (
          item.spanInfo === undefined ||
          item.spanInfo.rects.length === 0 ||
          !isPositiveFiniteRect(item.rect)
        ) {
          return {
            ok: false,
            message: `highlight target span "${item.frameTarget.id}" has no visible rects`,
          };
        }
        continue;
      }
      if (item.selectorType === "svgElement") {
        if (!isPositiveFiniteRect(item.rect)) {
          const elemId = item.frameTarget.type === "svgElement" ? item.frameTarget.elementId : "";
          return {
            ok: false,
            message: `highlight target svgElement "${item.frameTarget.id}#${elemId}" has zero area (${item.rect?.width ?? 0}x${item.rect?.height ?? 0}pt)`,
          };
        }
        continue;
      }
      if (
        item.selectorType === "chart" ||
        item.selectorType === "tableHeaderRow" ||
        item.selectorType === "tableBodyRow" ||
        item.selectorType === "tableColumn" ||
        item.selectorType === "tableCell" ||
        item.selectorType === "listItem" ||
        item.selectorType === "diagramAnchor" ||
        item.selectorType === "diagramConnector" ||
        item.selectorType === "diagramBusBranch"
      ) {
        continue;
      }
      return {
        ok: false,
        message: `highlight requires target.node(id), target.span(id), target.svgElement(id, elementId), explicit rect, chart sub-target, sankeyPath, table row/column/cell, listItem, diagramAnchor, diagramConnector, or diagramBusBranch (got "${item.selectorType}")`,
      };
    }
    return {
      ok: true,
      entranceItems: [],
      autoConnectorLabels: emptyAuto,
      autoChartMarks: emptyAutoMarks,
      stackedCategoryOwners: emptyStackedOwners,
    };
  }

  if (action.effect === "emphasisBox") {
    const hasTarget = action.target !== undefined;
    const hasRect = action.rect !== undefined;
    if (hasTarget === hasRect) {
      return {
        ok: false,
        message: "emphasisBox requires exactly one of `target` or `rect`",
      };
    }
    if (resolved !== undefined && resolved.selectorType === "sankeyPath") {
      return {
        ok: false,
        message: `emphasisBox does not support "sankeyPath" target on "${resolved.ownerNode.id}"`,
      };
    }
    if (action.rect !== undefined) {
      const r = action.rect;
      if (
        !Number.isFinite(r.x) ||
        !Number.isFinite(r.y) ||
        !Number.isFinite(r.width) ||
        !Number.isFinite(r.height) ||
        Math.fround(r.width) <= 0 ||
        Math.fround(r.height) <= 0
      ) {
        return {
          ok: false,
          message: `emphasisBox rect (${r.x}, ${r.y}, ${r.width}x${r.height}) must be finite with positive f32 width and height`,
        };
      }
    }
    if (resolved !== undefined && resolved.selectorType === "span") {
      if (
        resolved.spanInfo === undefined ||
        resolved.spanInfo.rects.length === 0 ||
        !isPositiveFiniteRect(resolved.rect)
      ) {
        return {
          ok: false,
          message: `emphasisBox target span "${resolved.frameTarget.id}" has no visible rects`,
        };
      }
    }
    if (resolved !== undefined && resolved.selectorType === "svgElement") {
      if (!isPositiveFiniteRect(resolved.rect)) {
        const elemId =
          resolved.frameTarget.type === "svgElement" ? resolved.frameTarget.elementId : "";
        return {
          ok: false,
          message: `emphasisBox target svgElement "${resolved.frameTarget.id}#${elemId}" has zero area (${resolved.rect?.width ?? 0}x${resolved.rect?.height ?? 0}pt)`,
        };
      }
    }
    return {
      ok: true,
      entranceItems: [],
      autoConnectorLabels: emptyAuto,
      autoChartMarks: emptyAutoMarks,
      stackedCategoryOwners: emptyStackedOwners,
    };
  }

  if (action.effect === "zoom") {
    const hasTarget = action.target !== undefined;
    const hasTargets = action.targets !== undefined;
    const hasRect = action.rect !== undefined;
    if ((hasTarget ? 1 : 0) + (hasTargets ? 1 : 0) + (hasRect ? 1 : 0) !== 1) {
      return {
        ok: false,
        message: "zoom requires exactly one of `target`, `targets`, or `rect`",
      };
    }
    if (hasTargets && action.targets.length === 0) {
      return {
        ok: false,
        message: "zoom `targets` must not be empty",
      };
    }
    if (hasTarget || hasTargets) {
      const resolvedList = resolvedTargets ?? (resolved !== undefined ? [resolved] : []);
      if (resolvedList.length === 0) {
        return {
          ok: false,
          message: "missing target for zoom",
        };
      }
      for (const item of resolvedList) {
        const itemId =
          item.selectorType === "sankeyPath"
            ? item.ownerNode.id
            : (item.ownerNode?.id ?? item.frameTarget.id);
        if (!ZOOMABLE_SELECTOR_TYPES.has(item.selectorType)) {
          return {
            ok: false,
            message: `zoom does not support "${item.selectorType}" target on "${itemId}" (supported: node, span, chart, sankeyPath, svgElement, diagramAnchor, tableHeaderRow, tableBodyRow, tableColumn, tableCell, listItem, diagramConnectorLabel, or explicit rect)`,
          };
        }
        if (
          item.selectorType === "chart" &&
          item.frameTarget.type === "chart" &&
          item.frameTarget.part !== undefined
        ) {
          return {
            ok: false,
            message: `zoom requires a chart target without explicit part on "${itemId}" (got "${item.frameTarget.part}")`,
          };
        }
        const r = item.rect;
        if (!isPositiveFiniteRect(r)) {
          return {
            ok: false,
            message:
              r === undefined
                ? `zoom target "${itemId}" (${item.selectorType}) has no bounding rect`
                : `zoom target "${itemId}" (${item.selectorType}) has zero area (${r.width}x${r.height}pt)`,
          };
        }
      }
    } else if (action.rect !== undefined) {
      const r = action.rect;
      const pageW = pageSize.width;
      const pageH = pageSize.height;
      if (
        !Number.isFinite(r.x) ||
        !Number.isFinite(r.y) ||
        !Number.isFinite(r.width) ||
        !Number.isFinite(r.height) ||
        Math.fround(r.width) <= 0 ||
        Math.fround(r.height) <= 0 ||
        r.x < 0 ||
        r.y < 0 ||
        r.x >= pageW ||
        r.y >= pageH ||
        r.x + r.width > pageW + CAMERA_BOUNDS_EPS_PT ||
        r.y + r.height > pageH + CAMERA_BOUNDS_EPS_PT
      ) {
        return {
          ok: false,
          message: `zoom rect (${r.x}, ${r.y}, ${r.width}x${r.height}) is out of page bounds (${pageW}x${pageH}pt)`,
        };
      }
    }
    return {
      ok: true,
      entranceItems: [],
      autoConnectorLabels: emptyAuto,
      autoChartMarks: emptyAutoMarks,
      stackedCategoryOwners: emptyStackedOwners,
    };
  }

  // All 4 entrance actions (`reveal`, `revealRows`, `revealChart`, `draw`) accept `target` or non-empty `targets[]`
  const hasTarget = action.target !== undefined;
  const hasTargets = action.targets !== undefined;
  if ((hasTarget ? 1 : 0) + (hasTargets ? 1 : 0) !== 1) {
    return {
      ok: false,
      message: `${action.effect} requires exactly one of \`target\` or \`targets\``,
    };
  }
  if (hasTargets && action.targets.length === 0) {
    return {
      ok: false,
      message: `${action.effect} \`targets\` must not be empty`,
    };
  }
  const resolvedList = resolvedTargets ?? (resolved !== undefined ? [resolved] : []);
  const selectorList = action.targets ?? (action.target !== undefined ? [action.target] : []);
  if (resolvedList.length === 0) {
    return {
      ok: false,
      message: `missing target for ${action.effect}`,
    };
  }
  const describeAt = (idx: number): string => {
    const sel = selectorList[idx];
    return sel !== undefined ? describeTargetSelector(sel) : action.effect;
  };

  switch (action.effect) {
    case "reveal": {
      const items: EntranceOwnershipEntry[] = [];
      for (let targetIndex = 0; targetIndex < resolvedList.length; targetIndex += 1) {
        const item = resolvedList[targetIndex];
        if (item === undefined) {
          continue;
        }
        if (item.selectorType === "sankeyPath") {
          for (const pt of item.pathTargets) {
            items.push({
              frameTarget: pt,
              targetKey: frameTargetKey(pt),
              ownerNodeId: item.ownerNode.id,
              staggerSlot: targetIndex,
              targetIndex,
              chartPreset: "sankey",
            });
          }
          continue;
        }
        if (item.selectorType === "span" || item.ownerNode === undefined) {
          return {
            ok: false,
            message: `reveal does not support inline span target "${describeAt(targetIndex)}"`,
          };
        }
        const owner = item.ownerNode;
        items.push({
          frameTarget: item.frameTarget,
          targetKey: frameTargetKey(item.frameTarget),
          ownerNodeId: owner.id,
          staggerSlot: targetIndex,
          targetIndex,
          ...(owner.detail?.type === "chart" ? { chartPreset: owner.detail.preset } : {}),
          ...(item.chartMarkKind !== undefined ? { chartMarkKind: item.chartMarkKind } : {}),
        });
      }
      return {
        ok: true,
        entranceItems: items,
        autoConnectorLabels: emptyAuto,
        autoChartMarks: emptyAutoMarks,
        stackedCategoryOwners: emptyStackedOwners,
      };
    }

    case "revealChart": {
      const items: EntranceOwnershipEntry[] = [];
      const autoChartMarks: AutoChartMarkEntry[] = [];
      const stackedCategoryOwners: StackedCategoryOwnerEntry[] = [];

      const expandGroupedTreemapGroup = (
        ownerId: string,
        chart: ChartTargets,
        groupIndex: number,
        startSlot: number,
        targetIndex: number,
      ): number => {
        let slot = startSlot;
        const groupFt: FrameTarget = {
          type: "chart",
          id: ownerId,
          target: { kind: "treemapGroup", groupIndex },
        };
        items.push({
          frameTarget: groupFt,
          targetKey: frameTargetKey(groupFt),
          ownerNodeId: ownerId,
          staggerSlot: slot,
          targetIndex,
          chartPreset: chart.preset,
        });
        slot += 1;

        const childTiles = chart.targets
          .filter(
            (
              e,
            ): e is typeof e & {
              readonly target: Extract<ChartTarget, { readonly kind: "tile" }>;
            } => e.target.kind === "tile" && e.target.groupIndex === groupIndex,
          )
          .toSorted(
            (a, b) =>
              (a.layoutOrder ?? a.target.itemIndex) - (b.layoutOrder ?? b.target.itemIndex) ||
              a.target.itemIndex - b.target.itemIndex,
          );
        for (const tile of childTiles) {
          const tileFt: FrameTarget = { type: "chart", id: ownerId, target: tile.target };
          items.push({
            frameTarget: tileFt,
            targetKey: frameTargetKey(tileFt),
            ownerNodeId: ownerId,
            staggerSlot: slot,
            targetIndex,
            chartPreset: chart.preset,
          });
          slot += 1;
        }
        return slot;
      };

      for (let targetIndex = 0; targetIndex < resolvedList.length; targetIndex += 1) {
        const item = resolvedList[targetIndex];
        if (item === undefined) {
          continue;
        }
        if (item.selectorType === "sankeyPath") {
          const owner = item.ownerNode;
          if (action.order !== undefined) {
            return {
              ok: false,
              message: `revealChart "order" option is valid only on whole-chart grouped or stacked bar presets (got "${describeAt(targetIndex)}" on preset "sankey")`,
            };
          }
          for (const pt of item.pathTargets) {
            items.push({
              frameTarget: pt,
              targetKey: frameTargetKey(pt),
              ownerNodeId: owner.id,
              staggerSlot: 0,
              targetIndex,
              chartPreset: "sankey",
            });
          }
          continue;
        }
        if (item.selectorType === "span" || item.ownerNode === undefined) {
          return {
            ok: false,
            message: `revealChart does not support inline span target "${describeAt(targetIndex)}"`,
          };
        }
        const owner = item.ownerNode;
        const ft = item.frameTarget;
        if (owner.kind !== "chart" || owner.detail?.type !== "chart") {
          return {
            ok: false,
            message: `revealChart requires a chart node or chart data sub-target (got "${owner.kind}")`,
          };
        }
        const chart = owner.detail;
        if (ft.type === "chartRole") {
          return {
            ok: false,
            message: `revealChart does not support chartRole target "${describeAt(targetIndex)}"; use reveal instead`,
          };
        }
        if (
          action.order !== undefined &&
          (ft.type !== "node" || !GROUPED_OR_STACKED_BAR_PRESETS.has(chart.preset))
        ) {
          return {
            ok: false,
            message: `revealChart "order" option is valid only on whole-chart grouped or stacked bar presets (got "${describeAt(targetIndex)}" on preset "${chart.preset}")`,
          };
        }

        if (ft.type === "node") {
          for (const m of chart.marks) {
            const mft: FrameTarget = {
              type: "chart",
              id: owner.id,
              target: { kind: "mark", markIndex: m.markIndex },
            };
            autoChartMarks.push({
              frameTarget: mft,
              targetKey: frameTargetKey(mft),
              ownerNodeId: owner.id,
              targetIndex,
            });
          }

          switch (chart.preset) {
            case "timelineBars":
            case "horizontalBars": {
              if (chart.categories.length === 0) {
                return { ok: false, message: `revealChart "${owner.id}" has no categories` };
              }
              for (let c = 0; c < chart.categories.length; c += 1) {
                const target: FrameTarget = {
                  type: "chart",
                  id: owner.id,
                  target: { kind: "bar", categoryIndex: c },
                };
                items.push({
                  frameTarget: target,
                  targetKey: frameTargetKey(target),
                  ownerNodeId: owner.id,
                  staggerSlot: c,
                  targetIndex,
                  chartPreset: chart.preset,
                });
              }
              break;
            }
            case "groupedBars":
            case "groupedHorizontalBars": {
              if (chart.categories.length === 0 || chart.series.length === 0) {
                return {
                  ok: false,
                  message: `revealChart grouped chart "${owner.id}" has no categories or series`,
                };
              }
              const order = action.order ?? "category";
              if (order === "series") {
                for (let s = 0; s < chart.series.length; s += 1) {
                  const target: FrameTarget = {
                    type: "chart",
                    id: owner.id,
                    target: { kind: "series", seriesIndex: s },
                  };
                  items.push({
                    frameTarget: target,
                    targetKey: frameTargetKey(target),
                    ownerNodeId: owner.id,
                    staggerSlot: s,
                    targetIndex,
                    chartPreset: chart.preset,
                  });
                }
              } else {
                for (let c = 0; c < chart.categories.length; c += 1) {
                  for (let s = 0; s < chart.series.length; s += 1) {
                    const target: FrameTarget = {
                      type: "chart",
                      id: owner.id,
                      target: { kind: "groupedBar", categoryIndex: c, seriesIndex: s },
                    };
                    items.push({
                      frameTarget: target,
                      targetKey: frameTargetKey(target),
                      ownerNodeId: owner.id,
                      staggerSlot: c,
                      targetIndex,
                      chartPreset: chart.preset,
                    });
                  }
                }
              }
              break;
            }
            case "stackedTimelineBars":
            case "stackedHorizontalBars": {
              if (chart.categories.length === 0 || chart.series.length === 0) {
                return {
                  ok: false,
                  message: `revealChart stacked chart "${owner.id}" has no categories or series`,
                };
              }
              const order = action.order ?? "category";
              if (order === "series") {
                for (let s = 0; s < chart.series.length; s += 1) {
                  const target: FrameTarget = {
                    type: "chart",
                    id: owner.id,
                    target: { kind: "series", seriesIndex: s },
                  };
                  items.push({
                    frameTarget: target,
                    targetKey: frameTargetKey(target),
                    ownerNodeId: owner.id,
                    staggerSlot: s,
                    targetIndex,
                    chartPreset: chart.preset,
                  });
                }
                stackedCategoryOwners.push({ ownerNodeId: owner.id, targetIndex });
              } else {
                for (let c = 0; c < chart.categories.length; c += 1) {
                  const target: FrameTarget = {
                    type: "chart",
                    id: owner.id,
                    target: { kind: "stackCategory", categoryIndex: c },
                  };
                  items.push({
                    frameTarget: target,
                    targetKey: frameTargetKey(target),
                    ownerNodeId: owner.id,
                    staggerSlot: c,
                    targetIndex,
                    chartPreset: chart.preset,
                  });
                }
              }
              break;
            }
            case "varianceBridge": {
              if (chart.categories.length === 0) {
                return { ok: false, message: `revealChart "${owner.id}" has no bridge steps` };
              }
              for (let i = 0; i < chart.categories.length; i += 1) {
                const target: FrameTarget = {
                  type: "chart",
                  id: owner.id,
                  target: { kind: "bridgeStep", stepIndex: i },
                };
                items.push({
                  frameTarget: target,
                  targetKey: frameTargetKey(target),
                  ownerNodeId: owner.id,
                  staggerSlot: i,
                  targetIndex,
                  chartPreset: chart.preset,
                });
              }
              break;
            }
            case "multiScenarioLines":
            case "stackedArea":
            case "scatter":
            case "bubble":
            case "xyLines": {
              if (chart.series.length === 0) {
                return { ok: false, message: `revealChart "${owner.id}" has no series` };
              }
              for (let s = 0; s < chart.series.length; s += 1) {
                const target: FrameTarget = {
                  type: "chart",
                  id: owner.id,
                  target: { kind: "series", seriesIndex: s },
                };
                items.push({
                  frameTarget: target,
                  targetKey: frameTargetKey(target),
                  ownerNodeId: owner.id,
                  staggerSlot: s,
                  targetIndex,
                  chartPreset: chart.preset,
                });
              }
              break;
            }
            case "footballField": {
              if (chart.categories.length === 0) {
                return { ok: false, message: `revealChart "${owner.id}" has no ranges` };
              }
              for (let r = 0; r < chart.categories.length; r += 1) {
                const target: FrameTarget = {
                  type: "chart",
                  id: owner.id,
                  target: { kind: "range", rangeIndex: r },
                };
                items.push({
                  frameTarget: target,
                  targetKey: frameTargetKey(target),
                  ownerNodeId: owner.id,
                  staggerSlot: r,
                  targetIndex,
                  chartPreset: chart.preset,
                });
              }
              break;
            }
            case "pie":
            case "donut": {
              if (chart.categories.length === 0) {
                return { ok: false, message: `revealChart "${owner.id}" has no slices` };
              }
              for (let k = 0; k < chart.categories.length; k += 1) {
                const target: FrameTarget = {
                  type: "chart",
                  id: owner.id,
                  target: { kind: "slice", sliceIndex: k },
                };
                items.push({
                  frameTarget: target,
                  targetKey: frameTargetKey(target),
                  ownerNodeId: owner.id,
                  staggerSlot: k,
                  targetIndex,
                  chartPreset: chart.preset,
                });
              }
              if (
                chart.preset === "donut" &&
                chart.targets.some((e) => e.target.kind === "donutCenter")
              ) {
                const centerTarget: FrameTarget = {
                  type: "chart",
                  id: owner.id,
                  target: { kind: "donutCenter" },
                };
                items.push({
                  frameTarget: centerTarget,
                  targetKey: frameTargetKey(centerTarget),
                  ownerNodeId: owner.id,
                  staggerSlot: chart.categories.length,
                  targetIndex,
                  chartPreset: chart.preset,
                });
              }
              break;
            }
            case "treemap": {
              const tiles = chart.targets
                .filter(
                  (
                    e,
                  ): e is typeof e & {
                    readonly target: Extract<ChartTarget, { readonly kind: "tile" }>;
                  } => e.target.kind === "tile" && e.target.groupIndex === undefined,
                )
                .toSorted(
                  (a, b) =>
                    (a.layoutOrder ?? a.target.itemIndex) - (b.layoutOrder ?? b.target.itemIndex) ||
                    a.target.itemIndex - b.target.itemIndex,
                );
              if (tiles.length === 0) {
                return { ok: false, message: `revealChart "${owner.id}" has no tiles` };
              }
              for (let rank = 0; rank < tiles.length; rank += 1) {
                const tile = tiles[rank];
                if (tile === undefined) {
                  continue;
                }
                const target: FrameTarget = { type: "chart", id: owner.id, target: tile.target };
                items.push({
                  frameTarget: target,
                  targetKey: frameTargetKey(target),
                  ownerNodeId: owner.id,
                  staggerSlot: rank,
                  targetIndex,
                  chartPreset: chart.preset,
                });
              }
              break;
            }
            case "groupedTreemap": {
              const groups = chart.targets
                .filter(
                  (
                    e,
                  ): e is typeof e & {
                    readonly target: Extract<ChartTarget, { readonly kind: "treemapGroup" }>;
                  } => e.target.kind === "treemapGroup",
                )
                .toSorted(
                  (a, b) =>
                    (a.layoutOrder ?? a.target.groupIndex) -
                      (b.layoutOrder ?? b.target.groupIndex) ||
                    a.target.groupIndex - b.target.groupIndex,
                );
              if (groups.length === 0) {
                return { ok: false, message: `revealChart "${owner.id}" has no groups` };
              }
              let slot = 0;
              for (const grp of groups) {
                slot = expandGroupedTreemapGroup(
                  owner.id,
                  chart,
                  grp.target.groupIndex,
                  slot,
                  targetIndex,
                );
              }
              break;
            }
            case "sankey": {
              const stages = chart.sankeyStages ?? [];
              if (stages.length === 0) {
                return { ok: false, message: `revealChart "${owner.id}" has no sankey stages` };
              }
              const nodeToStage = new Map<string, number>();
              for (const st of stages) {
                const stageFt: FrameTarget = {
                  type: "chart",
                  id: owner.id,
                  target: { kind: "sankeyStage", stageIndex: st.stageIndex },
                };
                items.push({
                  frameTarget: stageFt,
                  targetKey: frameTargetKey(stageFt),
                  ownerNodeId: owner.id,
                  staggerSlot: st.stageIndex,
                  targetIndex,
                  chartPreset: chart.preset,
                });
                for (const nodeId of st.nodeIds) {
                  nodeToStage.set(nodeId, st.stageIndex);
                }
              }
              for (const entry of chart.targets) {
                if (entry.target.kind !== "sankeyLink") {
                  continue;
                }
                const linkFt: FrameTarget = { type: "chart", id: owner.id, target: entry.target };
                items.push({
                  frameTarget: linkFt,
                  targetKey: frameTargetKey(linkFt),
                  ownerNodeId: owner.id,
                  staggerSlot: nodeToStage.get(entry.target.sourceId) ?? 0,
                  targetIndex,
                  chartPreset: chart.preset,
                });
              }
              break;
            }
            default:
              return assertExhaustive(chart.preset, "ChartPreset");
          }
          continue;
        }

        if (ft.type === "chart") {
          if (ft.part !== undefined) {
            return {
              ok: false,
              message: `revealChart requires a chart data target without explicit part (got "${ft.part}")`,
            };
          }
          switch (ft.target.kind) {
            case "mark":
              return {
                ok: false,
                message: `revealChart does not support mark target "${describeAt(targetIndex)}"; use draw or reveal instead`,
              };
            case "treemapGroup":
              expandGroupedTreemapGroup(owner.id, chart, ft.target.groupIndex, 0, targetIndex);
              break;
            case "bar":
            case "groupedBar":
            case "stackedSegment":
            case "stackCategory":
            case "bridgeStep":
            case "series":
            case "range":
            case "xyPoint":
            case "slice":
            case "donutCenter":
            case "tile":
            case "sankeyStage":
            case "sankeyNode":
            case "sankeyLink":
              items.push({
                frameTarget: ft,
                targetKey: frameTargetKey(ft),
                ownerNodeId: owner.id,
                staggerSlot: 0,
                targetIndex,
                chartPreset: chart.preset,
              });
              break;
            default:
              return assertExhaustive(ft.target, "ChartTarget");
          }
          continue;
        }

        return {
          ok: false,
          message: `revealChart does not support target "${describeAt(targetIndex)}"`,
        };
      }

      return {
        ok: true,
        entranceItems: items,
        autoConnectorLabels: emptyAuto,
        autoChartMarks,
        stackedCategoryOwners,
      };
    }

    case "draw": {
      const items: EntranceOwnershipEntry[] = [];
      const autoLabels: AutoConnectorLabelEntry[] = [];
      let slot = 0;

      const pushDiagramLabels = (
        ownerId: string,
        connIdx: number,
        branchIdx: number | undefined,
        labels: readonly DiagramConnectorLabelTargetInfo[],
        labelSlot: number,
      ): void => {
        for (const lbl of labels) {
          const lft = makeLabelFrameTarget(ownerId, connIdx, branchIdx, lbl);
          autoLabels.push({
            frameTarget: lft,
            targetKey: frameTargetKey(lft),
            ownerNodeId: ownerId,
            ...(lbl.elementId !== undefined ? { labelElementId: lbl.elementId } : {}),
            staggerSlot: labelSlot,
          });
        }
      };

      const hasSvgDrawOptions = action.fillMode !== undefined || action.order !== undefined;

      for (let targetIndex = 0; targetIndex < resolvedList.length; targetIndex += 1) {
        const item = resolvedList[targetIndex];
        if (item === undefined) {
          continue;
        }
        if (item.selectorType === "sankeyPath") {
          return {
            ok: false,
            message: `draw does not support "sankeyPath" target "${describeAt(targetIndex)}"`,
          };
        }
        if (item.selectorType === "span" || item.ownerNode === undefined) {
          return {
            ok: false,
            message: `draw does not support inline span target "${describeAt(targetIndex)}"`,
          };
        }

        const ft = item.frameTarget;
        const owner = item.ownerNode;
        const isSvgNodeTarget =
          item.selectorType === "node" &&
          owner.kind === "image" &&
          owner.detail?.type === "image" &&
          owner.detail.format === "svg";

        if (ft.type === "svgElement" || isSvgNodeTarget) {
          items.push({
            frameTarget: ft,
            targetKey: frameTargetKey(ft),
            ownerNodeId: owner.id,
            staggerSlot: slot,
            targetIndex,
          });
          slot += 1;
          continue;
        }

        if (hasSvgDrawOptions) {
          return {
            ok: false,
            message: `draw "fillMode"/"order" options are valid only on SVG image nodes or target.svgElement(...) (got "${describeAt(targetIndex)}")`,
          };
        }

        if (item.selectorType === "node") {
          if (owner.kind === "rule") {
            items.push({
              frameTarget: ft,
              targetKey: frameTargetKey(ft),
              ownerNodeId: owner.id,
              staggerSlot: slot,
              targetIndex,
            });
            slot += 1;
            continue;
          }
          if (
            owner.kind === "chart" &&
            owner.detail?.type === "chart" &&
            LINE_DRAW_PRESETS.has(owner.detail.preset)
          ) {
            if (owner.detail.series.length === 0) {
              return {
                ok: false,
                message: `draw chart "${owner.id}" has no series`,
              };
            }
            for (let s = 0; s < owner.detail.series.length; s += 1) {
              const target: FrameTarget = {
                type: "chart",
                id: owner.id,
                target: { kind: "series", seriesIndex: s },
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: slot,
                targetIndex,
                chartPreset: owner.detail.preset,
              });
              slot += 1;
            }
            continue;
          }
          if (owner.kind === "diagram" && owner.detail?.type === "diagram") {
            const diagram = owner.detail;
            if (diagram.connectors.length === 0) {
              return {
                ok: false,
                message: `draw requires diagram "${owner.id}" to have at least 1 connector`,
              };
            }
            for (const conn of diagram.connectors) {
              const target: FrameTarget = {
                type: "diagramConnector",
                id: owner.id,
                index: conn.index,
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: slot,
                targetIndex,
              });
              pushDiagramLabels(owner.id, conn.index, undefined, conn.labels, slot);
              if (conn.kind === "bus") {
                for (const br of conn.branches) {
                  pushDiagramLabels(owner.id, conn.index, br.index, br.labels, slot);
                }
              }
              slot += 1;
            }
            continue;
          }
          return {
            ok: false,
            message: `draw on a node requires "rule", SVG "image", "multiScenarioLines" or "xyLines" chart, or "diagram" (got "${owner.kind}")`,
          };
        }

        if (ft.type === "chart" && owner.detail?.type === "chart") {
          if (
            ft.target.kind === "series" &&
            LINE_DRAW_PRESETS.has(owner.detail.preset) &&
            (ft.part === undefined || ft.part === "stroke")
          ) {
            items.push({
              frameTarget: ft,
              targetKey: frameTargetKey(ft),
              ownerNodeId: owner.id,
              staggerSlot: slot,
              targetIndex,
              chartPreset: owner.detail.preset,
            });
            slot += 1;
            continue;
          }
          if (ft.target.kind === "mark" && item.chartMarkKind !== undefined) {
            if (
              (DRAW_STROKE_MARKS.has(item.chartMarkKind) &&
                (ft.part === undefined || ft.part === "stroke")) ||
              (item.chartMarkKind === "callout" && (ft.part === undefined || ft.part === "leader"))
            ) {
              items.push({
                frameTarget: ft,
                targetKey: frameTargetKey(ft),
                ownerNodeId: owner.id,
                staggerSlot: slot,
                targetIndex,
                chartPreset: owner.detail.preset,
                chartMarkKind: item.chartMarkKind,
              });
              slot += 1;
              continue;
            }
          }
        }

        if (ft.type === "diagramConnector" && item.diagramConnector !== undefined) {
          const conn = item.diagramConnector;
          pushDiagramLabels(owner.id, conn.index, undefined, conn.labels, slot);
          if (conn.kind === "bus") {
            for (const br of conn.branches) {
              pushDiagramLabels(owner.id, conn.index, br.index, br.labels, slot);
            }
          }
          items.push({
            frameTarget: ft,
            targetKey: frameTargetKey(ft),
            ownerNodeId: owner.id,
            staggerSlot: slot,
            targetIndex,
          });
          slot += 1;
          continue;
        }

        if (
          ft.type === "diagramBusBranch" &&
          item.diagramConnector !== undefined &&
          item.diagramConnector.kind === "bus"
        ) {
          const branch = item.diagramConnector.branches.find((b) => b.index === ft.branchIndex);
          if (branch !== undefined) {
            pushDiagramLabels(
              owner.id,
              item.diagramConnector.index,
              branch.index,
              branch.labels,
              slot,
            );
          }
          items.push({
            frameTarget: ft,
            targetKey: frameTargetKey(ft),
            ownerNodeId: owner.id,
            staggerSlot: slot,
            targetIndex,
          });
          slot += 1;
          continue;
        }

        return {
          ok: false,
          message: `draw does not support target "${describeAt(targetIndex)}"`,
        };
      }

      return {
        ok: true,
        entranceItems: items,
        autoConnectorLabels: autoLabels,
        autoChartMarks: emptyAutoMarks,
        stackedCategoryOwners: emptyStackedOwners,
      };
    }

    case "revealRows": {
      const items: EntranceOwnershipEntry[] = [];
      let slot = 0;

      for (let targetIndex = 0; targetIndex < resolvedList.length; targetIndex += 1) {
        const item = resolvedList[targetIndex];
        if (item === undefined) {
          continue;
        }
        if (item.selectorType === "sankeyPath") {
          return {
            ok: false,
            message: `revealRows does not support "sankeyPath" target "${describeAt(targetIndex)}"`,
          };
        }
        if (item.selectorType === "span" || item.ownerNode === undefined) {
          return {
            ok: false,
            message: `revealRows does not support inline span target "${describeAt(targetIndex)}"`,
          };
        }
        const ft = item.frameTarget;
        const owner = item.ownerNode;
        if (item.selectorType === "node") {
          if (owner.kind === "table" && owner.detail?.type === "table") {
            const tbl: TableTargets = owner.detail;
            const startLen = items.length;
            if (action.includeHeader === true) {
              for (const hr of tbl.headerRows) {
                const target: FrameTarget = {
                  type: "tableHeaderRow",
                  id: owner.id,
                  index: hr.index,
                };
                items.push({
                  frameTarget: target,
                  targetKey: frameTargetKey(target),
                  ownerNodeId: owner.id,
                  staggerSlot: slot,
                  targetIndex,
                });
                slot += 1;
              }
            }
            for (const br of tbl.bodyRows) {
              const target: FrameTarget = {
                type: "tableBodyRow",
                id: owner.id,
                index: br.index,
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: slot,
                targetIndex,
              });
              slot += 1;
            }
            if (items.length === startLen) {
              return {
                ok: false,
                message: `revealRows on table "${owner.id}" resolved to 0 target rows`,
              };
            }
            continue;
          }
          if (owner.kind === "list" && owner.detail?.type === "list") {
            const list = owner.detail;
            if (list.items.length === 0) {
              return {
                ok: false,
                message: `revealRows on list "${owner.id}" resolved to 0 items`,
              };
            }
            for (const it of list.items) {
              const target: FrameTarget = {
                type: "listItem",
                id: owner.id,
                index: it.index,
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: slot,
                targetIndex,
              });
              slot += 1;
            }
            continue;
          }
          return {
            ok: false,
            message: `revealRows on a node requires "table" or "list" (got "${owner.kind}")`,
          };
        }
        if (ft.type === "tableHeaderRow" || ft.type === "tableBodyRow" || ft.type === "listItem") {
          items.push({
            frameTarget: ft,
            targetKey: frameTargetKey(ft),
            ownerNodeId: owner.id,
            staggerSlot: slot,
            targetIndex,
          });
          slot += 1;
          continue;
        }
        return {
          ok: false,
          message: `revealRows does not support target "${describeAt(targetIndex)}"`,
        };
      }

      return {
        ok: true,
        entranceItems: items,
        autoConnectorLabels: emptyAuto,
        autoChartMarks: emptyAutoMarks,
        stackedCategoryOwners: emptyStackedOwners,
      };
    }

    default:
      return assertExhaustive(action, "ActionSpec");
  }
}
