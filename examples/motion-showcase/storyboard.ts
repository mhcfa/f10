import { beat, scene, storyboard, target } from "f10-engine/video";

/**
 * Silent 9-scene (~67s, 1920x1080 @ 30fps) motion choreography catalog for `slides.ts`.
 *
 * Uses explicit `beat.durationSec` so `f10 video check` and `f10 video render` run keyless
 * and offline with zero external audio files.
 *
 * Showcases every `"f10-engine/video"` drawing and animation styling:
 * - Sankey: `target.sankeyPath` hop-by-hop `revealChart`, concurrent `targets[]` fan-out with
 *   DAG-frontier anchor skipping, unit `reveal` on `sankeyPath`, union-deduplicated `highlight`,
 *   multi-`sankeyPath` union `zoom` with zero-bounce pan, `emphasisBox` on `sankeyNode`, whole-chart
 *   stage wave, and granular `sankeyStage`/`sankeyNode`/`sankeyLink`.
 * - Diagram: staged `diagramAnchor` + `diagramConnector` + progressive trunk/crossbar-arm
 *   `diagramBusBranch` `targets[]` build, explicit connector-label `reveal`, dotted/dashed/corridor
 *   zero-drift stroke reveal, whole-diagram horizontal `bus` junction-split fan-out, and peer dimming.
 * - Camera: pre-framed `zoom({ durationSec: 0 })` across incoming transitions, mid-scene hard cuts,
 *   multi-`sankeyPath` & mixed `[treemapGroup, span]` union framing, and optical dolly release.
 * - SVG: all 4 `draw` combinations (`traceThenFill`/`fade` × `sequential`/`parallel`) + layered
 *   `target.svgElement` `targets[]` draw and spotlighting.
 * - Charts & entrances: `stackedTimelineBars` `order: "category"` vs `"series"`, mixed-preset
 *   `revealChart(targets[])`, stroke-mark `draw(targets[])`, all 5 `reveal` directions, arrowed
 *   `hRule` `draw(targets[])`, `revealRows(targets[table, list])`, and all 3 `emphasisBox` styles
 *   (`box`, `underline`, `wash`) under light (`Multiply`) and dark (`Screen`) auto-blending.
 * - Cross-page morph: 1:1 `NodeSpec.id` vector morph across light (`paperLight`) -> dark (`obsidian`)
 *   slides (`box(clip: true)` card, whole-SVG `image`, `text` headline ink flip, and arrowed `hRule`)
 *   with chrome cross-fade, attention-only landing focus, and automatic `UNREFERENCED_TARGET` accounting.
 */
export default storyboard({
  defaults: {
    beatPauseSec: 0.35,
    sceneEndPauseSec: 0.7,
    transitionDurationSec: 0.4,
    dimOpacity: 0.24,
    releaseDurationSec: 0.28,
    emphasisColor: "#2DD4BF",
    emphasisWashColor: "#F59E0B4D",
  },
  scenes: [
    scene({
      id: "sankey-paths",
      pageId: "sankey-paths",
      transition: { type: "slide", direction: "left", durationSec: 0.4 },
      beats: [
        beat({
          id: "s1-spine",
          durationSec: 2.6,
          actions: [
            { effect: "reveal", target: target.node("s1-header"), from: "up", durationSec: 0.35 },
            {
              effect: "reveal",
              target: target.node("s1-chip-1"),
              from: "up",
              delaySec: 0.1,
              durationSec: 0.35,
            },
            {
              effect: "revealChart",
              target: target.sankeyPath("chart-sankey-paths", ["rev", "ent", "rnd", "fcf"]),
              delaySec: 0.25,
              durationSec: 0.3,
            },
          ],
        }),
        beat({
          id: "s1-fanout",
          durationSec: 2.2,
          actions: [
            { effect: "reveal", target: target.node("s1-chip-2"), from: "up", durationSec: 0.35 },
            {
              effect: "revealChart",
              targets: [
                target.sankeyPath("chart-sankey-paths", ["ent", "gtm", "reinv"]),
                target.sankeyPath("chart-sankey-paths", ["ent", "infra", "opex"]),
              ],
              delaySec: 0.15,
              staggerSec: 0,
              durationSec: 0.36,
            },
          ],
        }),
        beat({
          id: "s1-unit-and-cross",
          durationSec: 2.2,
          actions: [
            { effect: "reveal", target: target.node("s1-chip-3"), from: "up", durationSec: 0.35 },
            {
              effect: "reveal",
              targets: [
                target.sankeyPath("chart-sankey-paths", ["rev", "plg", "ga", "opex"]),
                target.sankeyPath("chart-sankey-paths", ["rev", "part", "opex"]),
              ],
              from: "left",
              delaySec: 0.15,
              staggerSec: 0.32,
              durationSec: 0.55,
            },
            {
              effect: "revealChart",
              targets: [
                target.sankeyLink("chart-sankey-paths", { sourceId: "rnd", targetId: "reinv" }),
                target.sankeyLink("chart-sankey-paths", { sourceId: "gtm", targetId: "opex" }),
                target.sankeyLink("chart-sankey-paths", { sourceId: "infra", targetId: "fcf" }),
                target.sankeyLink("chart-sankey-paths", { sourceId: "plg", targetId: "rnd" }),
                target.sankeyLink("chart-sankey-paths", { sourceId: "plg", targetId: "infra" }),
                target.sankeyLink("chart-sankey-paths", { sourceId: "part", targetId: "gtm" }),
              ],
              delaySec: 1.0,
              staggerSec: 0.09,
              durationSec: 0.36,
            },
          ],
        }),
        beat({
          id: "s1-highlight",
          durationSec: 3.4,
          actions: [
            { effect: "reveal", target: target.node("s1-chip-4"), from: "up", durationSec: 0.32 },
            {
              effect: "highlight",
              targets: [
                target.sankeyPath("chart-sankey-paths", ["rev", "ent", "rnd", "fcf"]),
                target.sankeyPath("chart-sankey-paths", ["rev", "ent", "infra", "fcf"]),
              ],
              dimOpacity: 0.22,
              at: 0.04,
              untilAt: 0.5,
            },
            {
              effect: "zoom",
              targets: [
                target.sankeyPath("chart-sankey-paths", ["ent", "rnd", "fcf"]),
                target.sankeyPath("chart-sankey-paths", ["ent", "infra", "fcf"]),
              ],
              paddingPt: 24,
              maxZoom: 2.0,
              durationSec: 0.45,
              at: 0.04,
              untilAt: 0.5,
            },
            {
              effect: "emphasisBox",
              target: target.sankeyNode("chart-sankey-paths", "fcf"),
              style: "box",
              strokeColor: "#0F766E",
              strokeWidth: 2.0,
              padding: 3,
              radius: 5,
              at: 0.12,
              untilAt: 0.5,
            },
            {
              effect: "highlight",
              targets: [
                target.sankeyPath("chart-sankey-paths", ["rev", "plg", "rnd", "reinv"]),
                target.sankeyPath("chart-sankey-paths", ["rev", "ent", "gtm", "reinv"]),
              ],
              dimOpacity: 0.22,
              at: 0.5,
              until: "sceneEnd",
            },
            {
              effect: "zoom",
              target: target.sankeyPath("chart-sankey-paths", ["gtm", "reinv"]),
              paddingPt: 28,
              maxZoom: 2.2,
              durationSec: 0.45,
              at: 0.5,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.sankeyNode("chart-sankey-paths", "reinv"),
              style: "box",
              strokeColor: "#0284C7",
              strokeWidth: 2.0,
              padding: 3,
              radius: 5,
              at: 0.56,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
    scene({
      id: "sankey-variants",
      pageId: "sankey-variants",
      transition: { type: "slide", direction: "left", durationSec: 0.4 },
      beats: [
        beat({
          id: "s2-whole-wave",
          durationSec: 2.3,
          actions: [
            { effect: "reveal", target: target.node("s2-header"), from: "up", durationSec: 0.35 },
            {
              effect: "revealChart",
              target: target.node("chart-sankey-whole"),
              delaySec: 0.2,
              durationSec: 0.34,
              staggerSec: 0.32,
            },
          ],
        }),
        beat({
          id: "s2-manual-nodes",
          durationSec: 1.9,
          actions: [
            {
              effect: "revealChart",
              targets: [
                target.sankeyStage("chart-sankey-manual", 0),
                target.sankeyStage("chart-sankey-manual", 2),
              ],
              delaySec: 0.05,
              staggerSec: 0.28,
              durationSec: 0.38,
            },
            {
              effect: "reveal",
              targets: [
                target.sankeyNode("chart-sankey-manual", "dc"),
                target.sankeyNode("chart-sankey-manual", "ac"),
              ],
              from: "up",
              delaySec: 0.75,
              staggerSec: 0.22,
              durationSec: 0.4,
            },
          ],
        }),
        beat({
          id: "s2-manual-links",
          durationSec: 2.6,
          actions: [
            {
              effect: "revealChart",
              targets: [
                target.sankeyLink("chart-sankey-manual", { sourceId: "solar", targetId: "dc" }),
                target.sankeyLink("chart-sankey-manual", { sourceId: "wind", targetId: "dc" }),
                target.sankeyLink("chart-sankey-manual", { sourceId: "dc", targetId: "compute" }),
                target.sankeyLink("chart-sankey-manual", { sourceId: "solar", targetId: "ac" }),
                target.sankeyLink("chart-sankey-manual", { sourceId: "wind", targetId: "ac" }),
                target.sankeyLink("chart-sankey-manual", { sourceId: "ac", targetId: "compute" }),
                target.sankeyLink("chart-sankey-manual", { sourceId: "solar", targetId: "loss" }),
                target.sankeyLink("chart-sankey-manual", { sourceId: "dc", targetId: "loss" }),
                target.sankeyLink("chart-sankey-manual", { sourceId: "ac", targetId: "loss" }),
              ],
              delaySec: 0.05,
              staggerSec: 0.14,
              durationSec: 0.36,
            },
            {
              effect: "highlight",
              target: target.sankeyPath("chart-sankey-manual", ["solar", "dc", "compute"]),
              dimOpacity: 0.24,
              at: 0.65,
              until: "sceneEnd",
            },
            {
              effect: "highlight",
              target: target.sankeyLink("chart-sankey-whole", {
                sourceId: "solar",
                targetId: "loss",
              }),
              dimOpacity: 0.24,
              at: 0.65,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
    scene({
      id: "diagram-staged",
      pageId: "diagram-staged",
      transition: { type: "slide", direction: "left", durationSec: 0.4 },
      beats: [
        beat({
          id: "s3-ingress",
          durationSec: 2.6,
          actions: [
            { effect: "reveal", target: target.node("s3-header"), from: "up", durationSec: 0.35 },
            {
              effect: "reveal",
              targets: [
                target.diagramAnchor("diag-staged", "src-web"),
                target.diagramAnchor("diag-staged", "src-api"),
                target.diagramAnchor("diag-staged", "src-iot"),
              ],
              from: "down",
              delaySec: 0.1,
              staggerSec: 0.12,
              durationSec: 0.36,
            },
            {
              effect: "reveal",
              targets: [
                target.diagramAnchor("diag-staged", "router"),
                target.diagramAnchor("diag-staged", "cache"),
              ],
              from: "none",
              delaySec: 0.45,
              staggerSec: 0.15,
              durationSec: 0.4,
            },
            {
              effect: "draw",
              targets: [
                target.diagramConnector("diag-staged", {
                  fromAnchor: "src-web",
                  toAnchor: "router",
                }),
                target.diagramConnector("diag-staged", {
                  fromAnchor: "src-api",
                  toAnchor: "router",
                }),
                target.diagramConnector("diag-staged", {
                  fromAnchor: "src-iot",
                  toAnchor: "cache",
                }),
                target.diagramConnector("diag-staged", {
                  fromAnchor: "cache",
                  toAnchor: "router",
                }),
              ],
              delaySec: 0.85,
              staggerSec: 0.18,
              durationSec: 0.48,
            },
            {
              effect: "reveal",
              target: target.node("lbl-ingress"),
              from: "up",
              delaySec: 1.55,
              durationSec: 0.38,
            },
          ],
        }),
        beat({
          id: "s3-bus-branches",
          durationSec: 2.8,
          actions: [
            {
              effect: "reveal",
              targets: [
                target.diagramAnchor("diag-staged", "wk-train"),
                target.diagramAnchor("diag-staged", "wk-infer"),
                target.diagramAnchor("diag-staged", "wk-batch"),
              ],
              from: "up",
              delaySec: 0,
              staggerSec: 0.38,
              durationSec: 0.36,
            },
            {
              effect: "draw",
              targets: [
                target.diagramBusBranch("diag-staged", { fromAnchor: "router" }, "wk-train"),
                target.diagramBusBranch("diag-staged", { fromAnchor: "router" }, "wk-infer"),
                target.diagramBusBranch("diag-staged", { fromAnchor: "router" }, "wk-batch"),
              ],
              delaySec: 0.12,
              staggerSec: 0.38,
              durationSec: 0.52,
            },
            {
              effect: "draw",
              target: target.diagramConnector("diag-staged", {
                fromAnchor: "wk-train",
                toAnchor: "router",
              }),
              delaySec: 1.5,
              durationSec: 0.72,
            },
          ],
        }),
        beat({
          id: "s3-focus",
          durationSec: 3.0,
          actions: [
            {
              effect: "highlight",
              targets: [
                target.diagramAnchor("diag-staged", "router"),
                target.diagramAnchor("diag-staged", "wk-infer"),
              ],
              dimOpacity: 0.25,
              at: 0,
              untilAt: 0.48,
            },
            {
              effect: "highlight",
              target: target.diagramBusBranch("diag-staged", { fromAnchor: "router" }, "wk-infer"),
              dimOpacity: 0.22,
              at: 0,
              untilAt: 0.48,
            },
            {
              effect: "emphasisBox",
              target: target.diagramAnchor("diag-staged", "wk-infer"),
              style: "box",
              strokeColor: "#38BDF8",
              strokeWidth: 2.0,
              padding: 3,
              radius: 9,
              at: 0.06,
              untilAt: 0.48,
            },
            {
              effect: "highlight",
              targets: [
                target.diagramAnchor("diag-staged", "router"),
                target.diagramAnchor("diag-staged", "wk-train"),
              ],
              dimOpacity: 0.25,
              at: 0.48,
              until: "sceneEnd",
            },
            {
              effect: "highlight",
              target: target.diagramConnector("diag-staged", {
                fromAnchor: "wk-train",
                toAnchor: "router",
              }),
              dimOpacity: 0.22,
              at: 0.48,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.diagramAnchor("diag-staged", "wk-train"),
              style: "box",
              strokeColor: "#F59E0B",
              strokeWidth: 2.0,
              padding: 3,
              radius: 9,
              at: 0.54,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
    scene({
      id: "diagram-bus-camera",
      pageId: "diagram-bus-camera",
      transition: { type: "fade", durationSec: 0.4 },
      beats: [
        beat({
          id: "s4-preframe-bus",
          durationSec: 3.4,
          actions: [
            {
              effect: "zoom",
              target: target.diagramAnchor("diag-bus-flow", "ingest"),
              paddingPt: 58,
              maxZoom: 2.0,
              durationSec: 0,
              at: 0,
              untilAt: 0.28,
            },
            {
              effect: "draw",
              target: target.node("diag-bus-flow"),
              delaySec: 0.35,
              durationSec: 0.72,
              staggerSec: 0.26,
            },
          ],
        }),
        beat({
          id: "s4-hard-cuts",
          durationSec: 3.2,
          actions: [
            {
              effect: "zoom",
              targets: [
                target.diagramAnchor("diag-bus-flow", "eng-parse"),
                target.diagramAnchor("diag-bus-flow", "eng-enrich"),
              ],
              paddingPt: 34,
              maxZoom: 1.9,
              durationSec: 0,
              at: 0,
              untilAt: 0.36,
            },
            {
              effect: "highlight",
              targets: [
                target.diagramBusBranch("diag-bus-flow", { fromAnchor: "ingest" }, "eng-parse"),
                target.diagramBusBranch("diag-bus-flow", { fromAnchor: "ingest" }, "eng-enrich"),
              ],
              dimOpacity: 0.24,
              at: 0,
              untilAt: 0.36,
            },
            {
              effect: "zoom",
              target: target.diagramAnchor("diag-bus-flow", "ledger"),
              paddingPt: 46,
              maxZoom: 2.0,
              durationSec: 0,
              at: 0.36,
              untilAt: 0.72,
            },
            {
              effect: "emphasisBox",
              target: target.diagramAnchor("diag-bus-flow", "ledger"),
              style: "box",
              strokeColor: "#D97706",
              strokeWidth: 2.2,
              padding: 4,
              radius: 9,
              at: 0.42,
              untilAt: 0.72,
            },
          ],
        }),
      ],
    }),
    scene({
      id: "svg-draw-matrix",
      pageId: "svg-draw-matrix",
      transition: { type: "slide", direction: "left", durationSec: 0.4 },
      beats: [
        beat({
          id: "s5-four-modes",
          durationSec: 3.1,
          actions: [
            { effect: "reveal", target: target.node("s5-header"), from: "up", durationSec: 0.32 },
            {
              effect: "reveal",
              targets: [
                target.node("s5-card-ts"),
                target.node("s5-card-tp"),
                target.node("s5-card-fs"),
                target.node("s5-card-fp"),
              ],
              from: "up",
              delaySec: 0.08,
              staggerSec: 0.08,
              durationSec: 0.35,
            },
            {
              effect: "draw",
              target: target.node("svg-ts"),
              fillMode: "traceThenFill",
              order: "sequential",
              delaySec: 0.55,
              durationSec: 2.0,
            },
            {
              effect: "draw",
              target: target.node("svg-tp"),
              fillMode: "traceThenFill",
              order: "parallel",
              delaySec: 0.55,
              durationSec: 2.0,
            },
            {
              effect: "draw",
              target: target.node("svg-fs"),
              fillMode: "fade",
              order: "sequential",
              delaySec: 0.55,
              durationSec: 2.0,
            },
            {
              effect: "draw",
              target: target.node("svg-fp"),
              fillMode: "fade",
              order: "parallel",
              delaySec: 0.55,
              durationSec: 2.0,
            },
          ],
        }),
        beat({
          id: "s5-layered-elements",
          durationSec: 3.1,
          actions: [
            {
              effect: "reveal",
              target: target.node("s5-layered-card"),
              from: "right",
              durationSec: 0.38,
            },
            {
              effect: "draw",
              targets: [
                target.svgElement("svg-layered", "outer-frame"),
                target.svgElement("svg-layered", "dash-track"),
                target.svgElement("svg-layered", "signal-rays"),
                target.svgElement("svg-layered", "core-hex"),
              ],
              fillMode: "traceThenFill",
              order: "parallel",
              delaySec: 0.35,
              staggerSec: 0.34,
              durationSec: 0.62,
            },
            {
              effect: "highlight",
              targets: [
                target.svgElement("svg-layered", "core-hex"),
                target.svgElement("svg-layered", "node-nw"),
                target.svgElement("svg-layered", "node-ne"),
                target.svgElement("svg-layered", "node-se"),
                target.svgElement("svg-layered", "node-sw"),
              ],
              dimOpacity: 0.22,
              padding: 4,
              radius: 14,
              at: 0.7,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.svgElement("svg-layered", "core-hex"),
              style: "box",
              strokeColor: "#2DD4BF",
              strokeWidth: 2.0,
              padding: 5,
              radius: 26,
              at: 0.72,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
    scene({
      id: "chart-choreography",
      pageId: "chart-choreography",
      transition: { type: "slide", direction: "up", durationSec: 0.4 },
      beats: [
        beat({
          id: "s6-stacked-order",
          durationSec: 2.3,
          actions: [
            { effect: "reveal", target: target.node("s6-header"), from: "up", durationSec: 0.35 },
            {
              effect: "revealChart",
              target: target.node("chart-stack-cat"),
              order: "category",
              delaySec: 0.2,
              durationSec: 0.45,
              staggerSec: 0.16,
            },
            {
              effect: "revealChart",
              target: target.node("chart-stack-ser"),
              order: "series",
              delaySec: 0.2,
              durationSec: 0.45,
              staggerSec: 0.24,
            },
          ],
        }),
        beat({
          id: "s6-mixed-and-marks",
          durationSec: 3.1,
          actions: [
            {
              effect: "revealChart",
              targets: [target.node("chart-area"), target.node("chart-treemap")],
              delaySec: 0.05,
              staggerSec: 0.12,
              durationSec: 0.45,
            },
            {
              effect: "draw",
              targets: [
                target.mark("chart-area", { kind: "referenceLine", index: 0 }),
                target.mark("chart-area", { kind: "callout", index: 0 }),
              ],
              delaySec: 0.65,
              staggerSec: 0.32,
              durationSec: 0.5,
            },
            {
              effect: "reveal",
              target: target.node("s6-note"),
              from: "up",
              delaySec: 1.5,
              durationSec: 0.38,
            },
            {
              effect: "highlight",
              target: target.treemapGroup("chart-treemap", "Compute"),
              dimOpacity: 0.28,
              at: 0.66,
              until: "sceneEnd",
            },
            {
              effect: "zoom",
              targets: [
                target.treemapGroup("chart-treemap", "Compute"),
                target.span("s6-wash-span"),
              ],
              paddingPt: 22,
              maxZoom: 2.2,
              durationSec: 0.5,
              at: 0.66,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.span("s6-wash-span"),
              style: "wash",
              fillColor: "#F5C54266",
              fillBlend: "auto",
              at: 0.68,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
    scene({
      id: "entrances-and-emphasis",
      pageId: "entrances-and-emphasis",
      transition: { type: "slide", direction: "left", durationSec: 0.4 },
      beats: [
        beat({
          id: "s7-directions-and-rules",
          durationSec: 2.5,
          actions: [
            { effect: "reveal", target: target.node("s7-header"), from: "up", durationSec: 0.32 },
            {
              effect: "reveal",
              target: target.node("rev-up"),
              from: "up",
              delaySec: 0.2,
              durationSec: 0.52,
            },
            {
              effect: "reveal",
              target: target.node("rev-down"),
              from: "down",
              delaySec: 0.2,
              durationSec: 0.52,
            },
            {
              effect: "reveal",
              target: target.node("rev-left"),
              from: "left",
              delaySec: 0.2,
              durationSec: 0.52,
            },
            {
              effect: "reveal",
              target: target.node("rev-right"),
              from: "right",
              delaySec: 0.2,
              durationSec: 0.52,
            },
            {
              effect: "reveal",
              target: target.node("rev-none"),
              from: "none",
              delaySec: 0.2,
              durationSec: 0.52,
            },
            {
              effect: "draw",
              targets: [
                target.node("rule-solid"),
                target.node("rule-dashed"),
                target.node("rule-dotted"),
              ],
              delaySec: 0.85,
              staggerSec: 0.24,
              durationSec: 0.58,
            },
          ],
        }),
        beat({
          id: "s7-rows",
          durationSec: 2.5,
          actions: [
            {
              effect: "revealRows",
              targets: [target.node("s7-table"), target.node("s7-list")],
              includeHeader: true,
              delaySec: 0.05,
              staggerSec: 0.14,
              durationSec: 0.36,
            },
            {
              effect: "highlight",
              targets: [
                target.tableCell("s7-table", { row: "draw", column: 0 }),
                target.tableCell("s7-table", { row: "draw", column: 1 }),
                target.tableCell("s7-table", { row: "draw", column: 2 }),
              ],
              dimOpacity: 0.26,
              at: 0.55,
              until: "nextBeat",
            },
          ],
        }),
        beat({
          id: "s7-emphasis",
          durationSec: 3.3,
          actions: [
            {
              effect: "highlight",
              targets: [
                target.node("s7-emph-box"),
                target.span("s7-emph-underline"),
                target.span("s7-emph-wash"),
              ],
              dimOpacity: 0.22,
              padding: 3,
              radius: 7,
              at: 0.04,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.node("s7-emph-box"),
              style: "box",
              strokeColor: "#2DD4BF",
              strokeWidth: 2.0,
              padding: 3,
              radius: 8,
              at: 0.08,
              durationSec: 0.48,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.span("s7-emph-underline"),
              style: "underline",
              strokeColor: "#38BDF8",
              strokeWidth: 2.0,
              at: 0.32,
              durationSec: 0.55,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.span("s7-emph-wash"),
              style: "wash",
              fillColor: "#F59E0B55",
              fillBlend: "auto",
              at: 0.58,
              durationSec: 0.55,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
    scene({
      id: "morph-overview",
      pageId: "morph-overview",
      transition: { type: "morph", durationSec: 0.7 },
      beats: [
        beat({
          id: "s8-morph-overview",
          durationSec: 1.8,
          actions: [
            {
              effect: "reveal",
              target: target.node("s8-overview-note"),
              from: "up",
              delaySec: 0.15,
              durationSec: 0.4,
            },
          ],
        }),
      ],
    }),
    scene({
      id: "morph-detail",
      pageId: "morph-detail",
      transition: { type: "cut" },
      beats: [
        beat({
          id: "s9-morph-detail",
          durationSec: 2.4,
          actions: [
            {
              effect: "highlight",
              target: target.node("morph-card"),
              dimOpacity: 0.35,
              padding: 4,
              radius: 14,
              at: 0.15,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.node("morph-card"),
              style: "box",
              strokeColor: "#38BDF8",
              strokeWidth: 2.0,
              padding: 4,
              radius: 14,
              at: 0.2,
              durationSec: 0.45,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
  ],
});
