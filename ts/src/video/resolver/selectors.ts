import type {
  ChartMarkKind,
  ChartTarget,
  ChartTargets,
  DiagramConnectorLabelTargetInfo,
  DiagramConnectorTargetInfo,
  DiagramTargets,
  NodeTargetInfo,
  Rect,
  SpanTargetInfo,
} from "../../audit.js";
import { normalizeZero } from "../easing.js";
import type { FrameTarget } from "../runtime.js";
import type {
  ChartPart,
  ChartTargetSelector,
  DiagramConnectorSelector,
  IndexOrName,
  SankeyNodeSelector,
  TableSection,
  TargetSelector,
} from "../spec.js";
import {
  GROUPED_BAR_PRESETS,
  POLAR_PRESETS,
  SERIES_CAPABLE_PRESETS,
  SINGLE_BAR_PRESETS,
  STACKED_BAR_PRESETS,
  XY_PRESETS,
  assertExhaustive,
  chartTargetKey,
  computeRectsUnion,
} from "./types.js";
import type {
  ResolvedSingleTargetResult,
  TargetResolution,
  TargetResolutionFailure,
} from "./types.js";

// ---------------------------------------------------------------------------
// Core selector resolution against PageTargets
// ---------------------------------------------------------------------------

type UniqueMatchResult<T> = { readonly ok: true; readonly match: T } | TargetResolutionFailure;

function resolveUniqueMatch<T>(
  matches: readonly T[],
  unknownMessage: string,
  ambiguousMessage: (matches: readonly T[]) => string,
): UniqueMatchResult<T> {
  const first = matches[0];
  if (matches.length === 0 || first === undefined) {
    return { ok: false, code: "UNKNOWN_TARGET", message: unknownMessage };
  }
  if (matches.length > 1) {
    return { ok: false, code: "AMBIGUOUS_TARGET", message: ambiguousMessage(matches) };
  }
  return { ok: true, match: first };
}

type IndexResolution = { readonly ok: true; readonly index: number } | TargetResolutionFailure;

function resolveIndexOrName(
  values: readonly (string | undefined)[],
  query: IndexOrName,
  noun: string,
  ownerId: string,
): IndexResolution {
  if (typeof query === "number") {
    if (!Number.isSafeInteger(query) || query < 0 || query >= values.length) {
      return {
        ok: false,
        code: "UNKNOWN_TARGET",
        message: `${noun} index ${query} out of bounds on "${ownerId}" (${values.length} available)`,
      };
    }
    return { ok: true, index: normalizeZero(query) };
  }
  const matches: number[] = [];
  for (let i = 0; i < values.length; i += 1) {
    if (values[i] === query) {
      matches.push(i);
    }
  }
  const unique = resolveUniqueMatch(
    matches,
    `unknown ${noun} ${JSON.stringify(query)} on "${ownerId}"`,
    (m) =>
      `ambiguous ${noun} ${JSON.stringify(query)} on "${ownerId}" matches indices [${m.join(", ")}]`,
  );
  return unique.ok ? { ok: true, index: unique.match } : unique;
}

type SankeyNodeIdResolution =
  | { readonly ok: true; readonly nodeId: string }
  | TargetResolutionFailure;

function resolveSankeyNodeId(
  ownerId: string,
  nodes: readonly { readonly nodeId: string; readonly label?: string }[],
  nodeSel: SankeyNodeSelector,
): SankeyNodeIdResolution {
  if ("nodeId" in nodeSel) {
    const found = nodes.find((n) => n.nodeId === nodeSel.nodeId);
    if (found === undefined) {
      return {
        ok: false,
        code: "UNKNOWN_TARGET",
        message: `unknown sankeyNode id ${JSON.stringify(nodeSel.nodeId)} on "${ownerId}"`,
      };
    }
    return { ok: true, nodeId: found.nodeId };
  }
  const unique = resolveUniqueMatch(
    nodes.filter((n) => n.label === nodeSel.label),
    `unknown sankeyNode label ${JSON.stringify(nodeSel.label)} on "${ownerId}"`,
    (m) =>
      `ambiguous sankeyNode label ${JSON.stringify(nodeSel.label)} on "${ownerId}" matches nodeIds [${m.map((n) => JSON.stringify(n.nodeId)).join(", ")}]`,
  );
  return unique.ok ? { ok: true, nodeId: unique.match.nodeId } : unique;
}

function collectSankeyNodes(
  chart: ChartTargets,
): readonly { readonly nodeId: string; readonly label?: string }[] {
  const nodes: { readonly nodeId: string; readonly label?: string }[] = [];
  for (const entry of chart.targets) {
    if (entry.target.kind === "sankeyNode") {
      nodes.push({
        nodeId: entry.target.nodeId,
        ...(entry.label !== undefined ? { label: entry.label } : {}),
      });
    }
  }
  return nodes;
}

function findChartTargetRect(chart: ChartTargets, target: ChartTarget): Rect | undefined {
  const wantKey = chartTargetKey(target);
  return chart.targets.find((entry) => chartTargetKey(entry.target) === wantKey)?.rect;
}

function resolveChartSelector(
  ownerNode: NodeTargetInfo,
  chart: ChartTargets,
  sel: ChartTargetSelector,
  part: ChartPart | undefined,
): TargetResolution {
  const id = ownerNode.id;
  const makeOk = (
    target: ChartTarget,
    chartMarkKind?: ChartMarkKind,
  ): ResolvedSingleTargetResult => {
    const rect = part === undefined ? findChartTargetRect(chart, target) : undefined;
    return {
      ok: true,
      frameTarget:
        part !== undefined ? { type: "chart", id, target, part } : { type: "chart", id, target },
      ownerNode,
      selectorType: "chart",
      ...(chartMarkKind !== undefined ? { chartMarkKind } : {}),
      ...(rect !== undefined ? { rect } : {}),
    };
  };

  switch (sel.kind) {
    case "bar": {
      if (!SINGLE_BAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `bar target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const cat = resolveIndexOrName(chart.categories, sel.category, "category", id);
      if (!cat.ok) {
        return cat;
      }
      return makeOk({ kind: "bar", categoryIndex: cat.index });
    }
    case "groupedBar": {
      if (!GROUPED_BAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `groupedBar target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const cat = resolveIndexOrName(chart.categories, sel.category, "category", id);
      if (!cat.ok) {
        return cat;
      }
      const ser = resolveIndexOrName(chart.series, sel.series, "series", id);
      if (!ser.ok) {
        return ser;
      }
      return makeOk({ kind: "groupedBar", categoryIndex: cat.index, seriesIndex: ser.index });
    }
    case "stackedSegment": {
      if (!STACKED_BAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `stackedSegment target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const cat = resolveIndexOrName(chart.categories, sel.category, "category", id);
      if (!cat.ok) {
        return cat;
      }
      const ser = resolveIndexOrName(chart.series, sel.series, "series", id);
      if (!ser.ok) {
        return ser;
      }
      return makeOk({ kind: "stackedSegment", categoryIndex: cat.index, seriesIndex: ser.index });
    }
    case "stackCategory": {
      if (!STACKED_BAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `stackCategory target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const cat = resolveIndexOrName(chart.categories, sel.category, "category", id);
      if (!cat.ok) {
        return cat;
      }
      return makeOk({ kind: "stackCategory", categoryIndex: cat.index });
    }
    case "bridgeStep": {
      if (chart.preset !== "varianceBridge") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `bridgeStep target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const step = resolveIndexOrName(chart.categories, sel.step, "bridgeStep", id);
      if (!step.ok) {
        return step;
      }
      return makeOk({ kind: "bridgeStep", stepIndex: step.index });
    }
    case "series": {
      if (!SERIES_CAPABLE_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `series target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const ser = resolveIndexOrName(chart.series, sel.series, "series", id);
      if (!ser.ok) {
        return ser;
      }
      return makeOk({ kind: "series", seriesIndex: ser.index });
    }
    case "range": {
      if (chart.preset !== "footballField") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `range target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const rng = resolveIndexOrName(chart.categories, sel.range, "range", id);
      if (!rng.ok) {
        return rng;
      }
      return makeOk({ kind: "range", rangeIndex: rng.index });
    }
    case "xyPoint": {
      if (!XY_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `xyPoint target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const ser = resolveIndexOrName(chart.series, sel.series, "series", id);
      if (!ser.ok) {
        return ser;
      }
      const points: { readonly pointIndex: number; readonly label?: string }[] = [];
      for (const entry of chart.targets) {
        if (entry.target.kind === "xyPoint" && entry.target.seriesIndex === ser.index) {
          points.push({
            pointIndex: entry.target.pointIndex,
            ...(entry.label !== undefined ? { label: entry.label } : {}),
          });
        }
      }
      if (typeof sel.point === "number") {
        const found = points.find((p) => p.pointIndex === sel.point);
        if (found === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `xyPoint index ${sel.point} out of bounds in series ${ser.index} of chart "${id}"`,
          };
        }
        return makeOk({ kind: "xyPoint", seriesIndex: ser.index, pointIndex: found.pointIndex });
      }
      const unique = resolveUniqueMatch(
        points.filter((p) => p.label === sel.point),
        `unknown xyPoint ${JSON.stringify(sel.point)} in series ${ser.index} of chart "${id}"`,
        (m) =>
          `ambiguous xyPoint ${JSON.stringify(sel.point)} in series ${ser.index} of chart "${id}" matches point indices [${m.map((p) => p.pointIndex).join(", ")}]`,
      );
      if (!unique.ok) {
        return unique;
      }
      return makeOk({
        kind: "xyPoint",
        seriesIndex: ser.index,
        pointIndex: unique.match.pointIndex,
      });
    }
    case "slice": {
      if (!POLAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `slice target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const slice = resolveIndexOrName(chart.categories, sel.slice, "slice", id);
      if (!slice.ok) {
        return slice;
      }
      return makeOk({ kind: "slice", sliceIndex: slice.index });
    }
    case "donutCenter": {
      if (chart.preset !== "donut") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `donutCenter target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const hasCenter = chart.targets.some((e) => e.target.kind === "donutCenter");
      if (!hasCenter) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `donut chart "${id}" has no centerValue or centerLabel`,
        };
      }
      return makeOk({ kind: "donutCenter" });
    }
    case "tile": {
      if (chart.preset === "treemap") {
        if (sel.group !== undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `tile target on ungrouped treemap "${id}" must not specify group`,
          };
        }
        const item = resolveIndexOrName(chart.categories, sel.item, "tile", id);
        if (!item.ok) {
          return item;
        }
        return makeOk({ kind: "tile", itemIndex: item.index });
      }
      if (chart.preset === "groupedTreemap") {
        if (sel.group !== undefined) {
          const grp = resolveIndexOrName(chart.series, sel.group, "treemapGroup", id);
          if (!grp.ok) {
            return grp;
          }
          const groupTiles: { readonly itemIndex: number; readonly label?: string }[] = [];
          for (const entry of chart.targets) {
            if (entry.target.kind === "tile" && entry.target.groupIndex === grp.index) {
              groupTiles.push({
                itemIndex: entry.target.itemIndex,
                ...(entry.label !== undefined ? { label: entry.label } : {}),
              });
            }
          }
          if (typeof sel.item === "number") {
            const found = groupTiles.find((t) => t.itemIndex === sel.item);
            if (found === undefined) {
              return {
                ok: false,
                code: "UNKNOWN_TARGET",
                message: `tile index ${sel.item} out of bounds in group ${grp.index} of groupedTreemap "${id}"`,
              };
            }
            return makeOk({ kind: "tile", groupIndex: grp.index, itemIndex: found.itemIndex });
          }
          const unique = resolveUniqueMatch(
            groupTiles.filter((t) => t.label === sel.item),
            `unknown tile ${JSON.stringify(sel.item)} in group ${grp.index} of groupedTreemap "${id}"`,
            (m) =>
              `ambiguous tile ${JSON.stringify(sel.item)} in group ${grp.index} of groupedTreemap "${id}" matches indices [${m.map((t) => t.itemIndex).join(", ")}]`,
          );
          if (!unique.ok) {
            return unique;
          }
          return makeOk({
            kind: "tile",
            groupIndex: grp.index,
            itemIndex: unique.match.itemIndex,
          });
        }

        // group omitted on groupedTreemap: numeric item is rejected, unique string item allowed
        if (typeof sel.item === "number") {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `numeric tile index ${sel.item} on groupedTreemap "${id}" requires explicit group`,
          };
        }
        const matched: { readonly groupIndex: number; readonly itemIndex: number }[] = [];
        for (const entry of chart.targets) {
          if (
            entry.target.kind === "tile" &&
            entry.target.groupIndex !== undefined &&
            entry.label === sel.item
          ) {
            matched.push({
              groupIndex: entry.target.groupIndex,
              itemIndex: entry.target.itemIndex,
            });
          }
        }
        const unique = resolveUniqueMatch(
          matched,
          `unknown tile ${JSON.stringify(sel.item)} on groupedTreemap "${id}"`,
          (m) =>
            `ambiguous tile ${JSON.stringify(sel.item)} on groupedTreemap "${id}" matches [${m.map((x) => `group=${x.groupIndex},item=${x.itemIndex}`).join("; ")}]`,
        );
        if (!unique.ok) {
          return unique;
        }
        return makeOk({
          kind: "tile",
          groupIndex: unique.match.groupIndex,
          itemIndex: unique.match.itemIndex,
        });
      }
      return {
        ok: false,
        code: "UNKNOWN_TARGET",
        message: `tile target is not valid for chart "${id}" (preset "${chart.preset}")`,
      };
    }
    case "treemapGroup": {
      if (chart.preset !== "groupedTreemap") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `treemapGroup target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const grp = resolveIndexOrName(chart.series, sel.group, "treemapGroup", id);
      if (!grp.ok) {
        return grp;
      }
      return makeOk({ kind: "treemapGroup", groupIndex: grp.index });
    }
    case "sankeyStage": {
      if (chart.preset !== "sankey") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyStage target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const stages = chart.sankeyStages ?? [];
      if (typeof sel.stage === "number") {
        const found = stages.find((s) => s.stageIndex === sel.stage);
        if (found === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `sankeyStage index ${sel.stage} out of bounds on "${id}" (${stages.length} stages)`,
          };
        }
        return makeOk({ kind: "sankeyStage", stageIndex: found.stageIndex });
      }
      const unique = resolveUniqueMatch(
        stages.filter((s) => s.label === sel.stage),
        `unknown sankeyStage ${JSON.stringify(sel.stage)} on "${id}"`,
        (m) =>
          `ambiguous sankeyStage ${JSON.stringify(sel.stage)} on "${id}" matches stages [${m.map((s) => s.stageIndex).join(", ")}]`,
      );
      if (!unique.ok) {
        return unique;
      }
      return makeOk({ kind: "sankeyStage", stageIndex: unique.match.stageIndex });
    }
    case "sankeyNode": {
      if (chart.preset !== "sankey") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyNode target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const res = resolveSankeyNodeId(id, collectSankeyNodes(chart), sel.node);
      if (!res.ok) {
        return res;
      }
      return makeOk({ kind: "sankeyNode", nodeId: res.nodeId });
    }
    case "sankeyLink": {
      if (chart.preset !== "sankey") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyLink target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const unique = resolveUniqueMatch(
        chart.targets.filter(
          (entry) =>
            entry.target.kind === "sankeyLink" &&
            entry.target.sourceId === sel.sourceId &&
            entry.target.targetId === sel.targetId,
        ),
        `unknown sankeyLink ${JSON.stringify(sel.sourceId)} -> ${JSON.stringify(sel.targetId)} on "${id}"`,
        () =>
          `ambiguous sankeyLink ${JSON.stringify(sel.sourceId)} -> ${JSON.stringify(sel.targetId)} on "${id}"`,
      );
      if (!unique.ok) {
        return unique;
      }
      return makeOk({ kind: "sankeyLink", sourceId: sel.sourceId, targetId: sel.targetId });
    }
    case "mark": {
      const mSel = sel.mark;
      if (typeof mSel === "number") {
        const found = chart.marks.find((m) => m.markIndex === mSel);
        if (found === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `markIndex ${mSel} out of bounds on chart "${id}" (${chart.marks.length} marks)`,
          };
        }
        return makeOk({ kind: "mark", markIndex: found.markIndex }, found.kind);
      }
      if ("label" in mSel) {
        const unique = resolveUniqueMatch(
          chart.marks.filter(
            (m) => m.label === mSel.label && (mSel.kind === undefined || m.kind === mSel.kind),
          ),
          `unknown mark label ${JSON.stringify(mSel.label)} on chart "${id}"`,
          (m) =>
            `ambiguous mark label ${JSON.stringify(mSel.label)} on chart "${id}" matches [${m.map((x) => `${x.kind}#${x.markIndex}`).join(", ")}]`,
        );
        if (!unique.ok) {
          return unique;
        }
        return makeOk({ kind: "mark", markIndex: unique.match.markIndex }, unique.match.kind);
      }
      const byKind = chart.marks.filter((m) => m.kind === mSel.kind);
      if (mSel.index !== undefined) {
        const found = byKind[mSel.index];
        if (found === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `mark (${mSel.kind}[${mSel.index}]) out of bounds on chart "${id}" (${byKind.length} of kind "${mSel.kind}")`,
          };
        }
        return makeOk({ kind: "mark", markIndex: found.markIndex }, found.kind);
      }
      const unique = resolveUniqueMatch(
        byKind,
        `no mark of kind "${mSel.kind}" found on chart "${id}"`,
        (m) =>
          `ambiguous mark kind "${mSel.kind}" on chart "${id}" matches markIndices [${m.map((x) => x.markIndex).join(", ")}]`,
      );
      if (!unique.ok) {
        return unique;
      }
      return makeOk({ kind: "mark", markIndex: unique.match.markIndex }, unique.match.kind);
    }
    default:
      return assertExhaustive(sel, "ChartTargetSelector");
  }
}

type ConnectorResolution =
  | { readonly ok: true; readonly connector: DiagramConnectorTargetInfo }
  | TargetResolutionFailure;

function resolveDiagramConnector(
  diagram: DiagramTargets,
  selector: DiagramConnectorSelector,
  ownerId: string,
): ConnectorResolution {
  if (typeof selector === "number") {
    const found = diagram.connectors.find((c) => c.index === selector);
    if (found === undefined) {
      return {
        ok: false,
        code: "UNKNOWN_TARGET",
        message: `diagram connector index ${selector} out of bounds on "${ownerId}" (${diagram.connectors.length} connectors)`,
      };
    }
    return { ok: true, connector: found };
  }
  if ("toAnchor" in selector) {
    const unique = resolveUniqueMatch(
      diagram.connectors.filter(
        (c) =>
          c.kind === "edge" &&
          c.fromAnchor === selector.fromAnchor &&
          c.toAnchor === selector.toAnchor,
      ),
      `unknown edge connector (${selector.fromAnchor} -> ${selector.toAnchor}) on diagram "${ownerId}"`,
      (m) =>
        `ambiguous edge connector (${selector.fromAnchor} -> ${selector.toAnchor}) on diagram "${ownerId}" matches indices [${m.map((c) => c.index).join(", ")}]`,
    );
    return unique.ok ? { ok: true, connector: unique.match } : unique;
  }
  const unique = resolveUniqueMatch(
    diagram.connectors.filter((c) => c.kind === "bus" && c.fromAnchor === selector.fromAnchor),
    `unknown bus connector (${selector.fromAnchor}) on diagram "${ownerId}"`,
    (m) =>
      `ambiguous bus connector (${selector.fromAnchor}) on diagram "${ownerId}" matches indices [${m.map((c) => c.index).join(", ")}]`,
  );
  return unique.ok ? { ok: true, connector: unique.match } : unique;
}

export function resolveTargetSelector(
  selector: TargetSelector,
  nodeById: ReadonlyMap<string, NodeTargetInfo>,
  spanById: ReadonlyMap<string, SpanTargetInfo> = new Map(),
): TargetResolution {
  if (selector.type === "span") {
    const spanInfo = spanById.get(selector.id);
    if (spanInfo === undefined) {
      return {
        ok: false,
        code: "UNKNOWN_TARGET",
        message: `unknown target span id ${JSON.stringify(selector.id)}`,
      };
    }
    const ownerNode =
      spanInfo.ownerNodeId !== undefined ? nodeById.get(spanInfo.ownerNodeId) : undefined;
    const rect = computeRectsUnion(spanInfo.rects);
    return {
      ok: true,
      frameTarget: { type: "span", id: spanInfo.id },
      ...(ownerNode !== undefined ? { ownerNode } : {}),
      spanInfo,
      selectorType: "span",
      ...(rect !== undefined ? { rect } : {}),
    };
  }

  const ownerNode = nodeById.get(selector.id);
  if (ownerNode === undefined) {
    return {
      ok: false,
      code: "UNKNOWN_TARGET",
      message: `unknown target node id ${JSON.stringify(selector.id)}`,
    };
  }

  switch (selector.type) {
    case "node":
      return {
        ok: true,
        frameTarget: { type: "node", id: ownerNode.id },
        ownerNode,
        selectorType: "node",
        rect: ownerNode.rect,
      };
    case "chartRole": {
      if (ownerNode.kind !== "chart" || ownerNode.detail?.type !== "chart") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `chartRole target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "chart"`,
        };
      }
      return {
        ok: true,
        frameTarget: { type: "chartRole", id: ownerNode.id, role: selector.role },
        ownerNode,
        selectorType: "chartRole",
      };
    }
    case "chart": {
      if (ownerNode.kind !== "chart" || ownerNode.detail?.type !== "chart") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `chart target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "chart"`,
        };
      }
      return resolveChartSelector(ownerNode, ownerNode.detail, selector.target, selector.part);
    }
    case "tableHeaderRow": {
      if (ownerNode.kind !== "table" || ownerNode.detail?.type !== "table") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableHeaderRow target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "table"`,
        };
      }
      const row = resolveIndexOrName(
        ownerNode.detail.headerRows.map((r) => r.firstCellText),
        selector.row,
        "tableHeaderRow",
        ownerNode.id,
      );
      if (!row.ok) {
        return row;
      }
      const rowObj = ownerNode.detail.headerRows[row.index];
      return {
        ok: true,
        frameTarget: { type: "tableHeaderRow", id: ownerNode.id, index: row.index },
        ownerNode,
        selectorType: "tableHeaderRow",
        ...(rowObj !== undefined ? { rect: rowObj.rect } : {}),
      };
    }
    case "tableBodyRow": {
      if (ownerNode.kind !== "table" || ownerNode.detail?.type !== "table") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableBodyRow target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "table"`,
        };
      }
      const row = resolveIndexOrName(
        ownerNode.detail.bodyRows.map((r) => r.firstCellText),
        selector.row,
        "tableBodyRow",
        ownerNode.id,
      );
      if (!row.ok) {
        return row;
      }
      const rowObj = ownerNode.detail.bodyRows[row.index];
      return {
        ok: true,
        frameTarget: { type: "tableBodyRow", id: ownerNode.id, index: row.index },
        ownerNode,
        selectorType: "tableBodyRow",
        ...(rowObj !== undefined ? { rect: rowObj.rect } : {}),
      };
    }
    case "tableColumn": {
      if (ownerNode.kind !== "table" || ownerNode.detail?.type !== "table") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableColumn target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "table"`,
        };
      }
      const col = resolveIndexOrName(
        ownerNode.detail.columns.map((c) => c.headerText),
        selector.column,
        "tableColumn",
        ownerNode.id,
      );
      if (!col.ok) {
        return col;
      }
      const colObj = ownerNode.detail.columns[col.index];
      return {
        ok: true,
        frameTarget: { type: "tableColumn", id: ownerNode.id, index: col.index },
        ownerNode,
        selectorType: "tableColumn",
        ...(colObj !== undefined ? { rect: colObj.rect } : {}),
      };
    }
    case "tableCell": {
      if (ownerNode.kind !== "table" || ownerNode.detail?.type !== "table") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableCell target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "table"`,
        };
      }
      const section: TableSection = selector.section ?? "body";
      const rows = section === "header" ? ownerNode.detail.headerRows : ownerNode.detail.bodyRows;
      const row = resolveIndexOrName(
        rows.map((r) => r.firstCellText),
        selector.row,
        section === "header" ? "tableHeaderRow" : "tableBodyRow",
        ownerNode.id,
      );
      if (!row.ok) {
        return row;
      }
      const col = resolveIndexOrName(
        ownerNode.detail.columns.map((c) => c.headerText),
        selector.column,
        "tableColumn",
        ownerNode.id,
      );
      if (!col.ok) {
        return col;
      }
      const rowObj = rows[row.index];
      const cell = rowObj?.cells.find(
        (c) => c.colStart <= col.index && col.index < c.colStart + c.colSpan,
      );
      if (cell === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableCell (${section}, row ${row.index}, col ${col.index}) has no owning physical cell on "${ownerNode.id}"`,
        };
      }
      return {
        ok: true,
        frameTarget: {
          type: "tableCell",
          id: ownerNode.id,
          section,
          rowIndex: row.index,
          colIndex: cell.colStart,
        },
        ownerNode,
        selectorType: "tableCell",
        rect: cell.rect,
      };
    }
    case "listItem": {
      if (ownerNode.kind !== "list" || ownerNode.detail?.type !== "list") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `listItem target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "list"`,
        };
      }
      const item = resolveIndexOrName(
        ownerNode.detail.items.map((it) => it.text),
        selector.item,
        "listItem",
        ownerNode.id,
      );
      if (!item.ok) {
        return item;
      }
      const itemObj = ownerNode.detail.items[item.index];
      return {
        ok: true,
        frameTarget: { type: "listItem", id: ownerNode.id, index: item.index },
        ownerNode,
        selectorType: "listItem",
        ...(itemObj !== undefined ? { rect: itemObj.rect } : {}),
      };
    }
    case "diagramAnchor": {
      if (ownerNode.kind !== "diagram" || ownerNode.detail?.type !== "diagram") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramAnchor target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "diagram"`,
        };
      }
      const anchorInfo = ownerNode.detail.anchors.find((a) => a.name === selector.anchor);
      if (anchorInfo === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown diagramAnchor ${JSON.stringify(selector.anchor)} on diagram "${ownerNode.id}"`,
        };
      }
      if (anchorInfo.elementId !== undefined) {
        const aliasNode = nodeById.get(anchorInfo.elementId);
        return {
          ok: true,
          frameTarget: { type: "node", id: anchorInfo.elementId },
          ownerNode,
          ...(aliasNode !== undefined ? { aliasNode } : {}),
          selectorType: "diagramAnchor",
          diagramAnchorName: anchorInfo.name,
          rect: anchorInfo.rect,
        };
      }
      return {
        ok: true,
        frameTarget: { type: "diagramAnchor", id: ownerNode.id, anchor: anchorInfo.name },
        ownerNode,
        selectorType: "diagramAnchor",
        diagramAnchorName: anchorInfo.name,
        rect: anchorInfo.rect,
      };
    }
    case "diagramConnector": {
      if (ownerNode.kind !== "diagram" || ownerNode.detail?.type !== "diagram") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramConnector target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "diagram"`,
        };
      }
      const conn = resolveDiagramConnector(ownerNode.detail, selector.connector, ownerNode.id);
      if (!conn.ok) {
        return conn;
      }
      return {
        ok: true,
        frameTarget: { type: "diagramConnector", id: ownerNode.id, index: conn.connector.index },
        ownerNode,
        selectorType: "diagramConnector",
        diagramConnector: conn.connector,
      };
    }
    case "diagramBusBranch": {
      if (ownerNode.kind !== "diagram" || ownerNode.detail?.type !== "diagram") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramBusBranch target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "diagram"`,
        };
      }
      const conn = resolveDiagramConnector(ownerNode.detail, selector.connector, ownerNode.id);
      if (!conn.ok) {
        return conn;
      }
      if (conn.connector.kind !== "bus") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramBusBranch connector ${conn.connector.index} on "${ownerNode.id}" is an "edge", expected "bus"`,
        };
      }
      const branch = resolveIndexOrName(
        conn.connector.branches.map((b) => b.toAnchor),
        selector.branch,
        "bus branch",
        ownerNode.id,
      );
      if (!branch.ok) {
        return branch;
      }
      return {
        ok: true,
        frameTarget: {
          type: "diagramBusBranch",
          id: ownerNode.id,
          connectorIndex: conn.connector.index,
          branchIndex: branch.index,
        },
        ownerNode,
        selectorType: "diagramBusBranch",
        diagramConnector: conn.connector,
        diagramBranchIndex: branch.index,
      };
    }
    case "diagramConnectorLabel": {
      if (ownerNode.kind !== "diagram" || ownerNode.detail?.type !== "diagram") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramConnectorLabel target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "diagram"`,
        };
      }
      const conn = resolveDiagramConnector(ownerNode.detail, selector.connector, ownerNode.id);
      if (!conn.ok) {
        return conn;
      }
      let labels: readonly DiagramConnectorLabelTargetInfo[];
      let branchIndex: number | undefined;
      if (selector.branch !== undefined) {
        if (conn.connector.kind !== "bus") {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `diagramConnectorLabel branch is invalid on edge connector ${conn.connector.index} of diagram "${ownerNode.id}"`,
          };
        }
        const branchRes = resolveIndexOrName(
          conn.connector.branches.map((b) => b.toAnchor),
          selector.branch,
          "bus branch",
          ownerNode.id,
        );
        if (!branchRes.ok) {
          return branchRes;
        }
        const branchObj = conn.connector.branches[branchRes.index];
        if (branchObj === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `bus branch ${branchRes.index} missing on diagram "${ownerNode.id}"`,
          };
        }
        branchIndex = branchObj.index;
        labels = branchObj.labels;
      } else {
        labels = conn.connector.labels;
      }

      let labelInfo: DiagramConnectorLabelTargetInfo | undefined;
      const labelSel = selector.label;
      if (typeof labelSel === "number") {
        labelInfo = labels.find((l) => l.index === labelSel);
        if (labelInfo === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `diagram connector label index ${labelSel} out of bounds on "${ownerNode.id}"`,
          };
        }
      } else {
        const matched = labels.filter((l) => l.elementId === labelSel.elementId);
        if (matched.length === 0) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `unknown diagram connector label elementId ${JSON.stringify(labelSel.elementId)} on "${ownerNode.id}"`,
          };
        }
        labelInfo = matched[0];
      }

      if (labelInfo === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown diagram connector label on "${ownerNode.id}"`,
        };
      }

      // Canonical alias normalization: when elementId is present, normalize to `{ type: "node", id }`.
      if (labelInfo.elementId !== undefined) {
        const aliasNode = nodeById.get(labelInfo.elementId);
        return {
          ok: true,
          frameTarget: { type: "node", id: labelInfo.elementId },
          ownerNode,
          ...(aliasNode !== undefined ? { aliasNode } : {}),
          selectorType: "diagramConnectorLabel",
          diagramConnector: conn.connector,
          ...(branchIndex !== undefined ? { diagramBranchIndex: branchIndex } : {}),
          rect: labelInfo.rect,
        };
      }

      return {
        ok: true,
        frameTarget:
          branchIndex !== undefined
            ? {
                type: "diagramConnectorLabel",
                id: ownerNode.id,
                connectorIndex: conn.connector.index,
                branchIndex,
                labelIndex: labelInfo.index,
              }
            : {
                type: "diagramConnectorLabel",
                id: ownerNode.id,
                connectorIndex: conn.connector.index,
                labelIndex: labelInfo.index,
              },
        ownerNode,
        selectorType: "diagramConnectorLabel",
        diagramConnector: conn.connector,
        ...(branchIndex !== undefined ? { diagramBranchIndex: branchIndex } : {}),
        rect: labelInfo.rect,
      };
    }
    case "svgElement": {
      if (ownerNode.kind !== "image" || ownerNode.detail?.type !== "image") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `svgElement target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected an SVG "image"`,
        };
      }
      if (ownerNode.detail.format !== "svg") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `svgElement target "${ownerNode.id}" references a "${ownerNode.detail.format}" raster image, expected an SVG image`,
        };
      }
      if (ownerNode.detail.duplicateSvgIds?.includes(selector.elementId) === true) {
        return {
          ok: false,
          code: "AMBIGUOUS_TARGET",
          message: `ambiguous SVG element id ${JSON.stringify(selector.elementId)} in SVG image "${ownerNode.id}" (duplicate id)`,
        };
      }
      const elem = ownerNode.detail.svgElements?.find((el) => el.id === selector.elementId);
      if (elem === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown SVG element id ${JSON.stringify(selector.elementId)} in SVG image "${ownerNode.id}"`,
        };
      }
      return {
        ok: true,
        frameTarget: { type: "svgElement", id: ownerNode.id, elementId: elem.id },
        ownerNode,
        selectorType: "svgElement",
        rect: elem.rect,
      };
    }
    case "sankeyPath": {
      if (ownerNode.kind !== "chart" || ownerNode.detail?.type !== "chart") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyPath target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected a sankey "chart"`,
        };
      }
      const chart = ownerNode.detail;
      if (chart.preset !== "sankey") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyPath target is not valid for chart "${ownerNode.id}" (preset "${chart.preset}")`,
        };
      }
      if (selector.nodes.length < 2) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyPath on "${ownerNode.id}" requires at least 2 nodes`,
        };
      }
      const sankeyNodes = collectSankeyNodes(chart);
      const nodeIds: string[] = [];
      for (const nodeSel of selector.nodes) {
        const res = resolveSankeyNodeId(ownerNode.id, sankeyNodes, nodeSel);
        if (!res.ok) {
          return res;
        }
        nodeIds.push(res.nodeId);
      }
      const pathTargets: Extract<FrameTarget, { readonly type: "chart" }>[] = [];
      const memberRects: Rect[] = [];
      for (let i = 0; i < nodeIds.length; i += 1) {
        const nid = nodeIds[i];
        if (nid === undefined) {
          continue;
        }
        const nodeTarget: ChartTarget = { kind: "sankeyNode", nodeId: nid };
        pathTargets.push({
          type: "chart",
          id: ownerNode.id,
          target: nodeTarget,
        });
        const nodeRect = findChartTargetRect(chart, nodeTarget);
        if (nodeRect !== undefined) {
          memberRects.push(nodeRect);
        }
        const nextId = nodeIds[i + 1];
        if (nextId !== undefined) {
          const linkEntry = chart.targets.find(
            (entry) =>
              entry.target.kind === "sankeyLink" &&
              entry.target.sourceId === nid &&
              entry.target.targetId === nextId,
          );
          if (linkEntry === undefined) {
            return {
              ok: false,
              code: "UNKNOWN_TARGET",
              message: `unknown sankeyLink ${JSON.stringify(nid)} -> ${JSON.stringify(nextId)} in sankeyPath on "${ownerNode.id}"`,
            };
          }
          pathTargets.push({
            type: "chart",
            id: ownerNode.id,
            target: { kind: "sankeyLink", sourceId: nid, targetId: nextId },
          });
          if (linkEntry.rect !== undefined) {
            memberRects.push(linkEntry.rect);
          }
        }
      }
      const rect = computeRectsUnion(memberRects);
      return {
        ok: true,
        selectorType: "sankeyPath",
        ownerNode,
        nodeIds,
        pathTargets,
        ...(rect !== undefined ? { rect } : {}),
      };
    }
    default:
      return assertExhaustive(selector, "TargetSelector");
  }
}
