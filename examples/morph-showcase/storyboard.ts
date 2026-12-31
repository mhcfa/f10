import { beat, scene, storyboard, target } from "f10-engine/video";
import type { StoryboardSpec } from "f10-engine/video";

/**
 * 12-slide continuous-morph editorial storyboard for Solstice Energy (1920x1080 @ 30fps).
 *
 * Uses explicit `beat.durationSec` so the entire showcase audits and renders offline without API
 * keys while emitting timed `.srt`/`.vtt` narrative captions. Every non-final scene transitions
 * via `type: "morph"`, showcasing layout/SVG/text/rule morphs, live numeric data-label ticking,
 * 1:1 and 1-to-N / N-to-1 rectangular and polar contour split/merge charts, explicit `exclude`
 * and `pairs` overrides, optical dolly camera moves, and native diagram topology morphs.
 */
export const morphShowcaseStoryboard: StoryboardSpec = storyboard({
  video: "1080p",
  defaults: {
    beatPauseSec: 0.25,
    sceneEndPauseSec: 1.05,
    transitionDurationSec: 0.95,
    dimOpacity: 0.25,
    releaseDurationSec: 0.25,
    emphasisColor: "#2DD4BF",
    emphasisWashColor: "#F5C54259",
  },
  scenes: [
    // ── 01 · Cover (Midnight Dark -> Daylight Morph) ─────────────────────────
    scene({
      id: "cover",
      pageId: "cover",
      transition: { type: "morph", durationSec: 0.95 },
      beats: [
        beat({
          id: "cover-open",
          durationSec: 3.0,
          pauseAfter: 1.0,
          caption: "Clean electricity crosses its inflection point by 2030.",
        }),
      ],
    }),

    // ── 02 · 2024 Baseline Bars -> 2030E Rank Race + Live Numeric Ticking ────
    scene({
      id: "ranking-2024",
      pageId: "ranking-2024",
      transition: { type: "morph", durationSec: 1.15 },
      beats: [
        beat({
          id: "rank-2024-read",
          durationSec: 3.0,
          pauseAfter: 1.2,
          caption: "In 2024, hydro and nuclear still lead clean output.",
        }),
      ],
    }),

    // ── 03 · 2030E Rank Surge -> Donut Contour Morph (w/ active highlight) ───
    scene({
      id: "ranking-2030",
      pageId: "ranking-2030",
      transition: { type: "morph", durationSec: 1.05 },
      beats: [
        beat({
          id: "rank-2030-surge",
          durationSec: 3.3,
          pauseAfter: 1.1,
          caption: "By 2030, solar triples to first as geothermal enters.",
          actions: [
            {
              effect: "highlight",
              target: target.bar("mix-chart", "Solar"),
              dimOpacity: 0.25,
              at: 0.45,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),

    // ── 04 · 2030E Clean Share Donut -> Bubble Contour Morph ─────────────────
    scene({
      id: "share-donut",
      pageId: "share-donut",
      transition: { type: "morph", durationSec: 1.05 },
      beats: [
        beat({
          id: "share-mix",
          durationSec: 3.2,
          pauseAfter: 1.1,
          caption: "Solar and wind cross 53 percent of clean power.",
          actions: [
            {
              effect: "emphasisBox",
              target: target.span("share-span"),
              style: "wash",
              fillColor: "#F5C54266",
              fillBlend: "auto",
              at: 0.22,
              durationSec: 0.48,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),

    // ── 05 · Cost vs. Growth Bubble -> Dark Act II Flip (exclude headline) ───
    scene({
      id: "cost-growth-bubble",
      pageId: "cost-growth-bubble",
      transition: {
        type: "morph",
        durationSec: 0.95,
        exclude: ["slide-headline"],
      },
      beats: [
        beat({
          id: "bubble-economics",
          durationSec: 3.2,
          pauseAfter: 1.0,
          caption: "Sub-fifty-dollar parity drives rapid solar and wind growth.",
        }),
      ],
    }),

    // ── 06 · 2024 Regional Totals -> 2030E Stacked (pairs + 1-to-N Rect Split + Live Total Ticking)
    scene({
      id: "capex-totals",
      pageId: "capex-totals",
      transition: {
        type: "morph",
        durationSec: 1.15,
        pairs: [{ from: "capex-totals-chart", to: "capex-stacked-chart" }],
      },
      beats: [
        beat({
          id: "capex-totals-read",
          durationSec: 3.0,
          pauseAfter: 1.2,
          caption: "In 2024, global clean capital starts at 720 billion.",
        }),
      ],
    }),

    // ── 07 · Regional Stacked -> Optical Dolly + N-to-1 Polar Contour Merge ──
    scene({
      id: "capex-stacked",
      pageId: "capex-stacked",
      transition: {
        type: "morph",
        durationSec: 1.15,
        pairs: [{ from: "capex-stacked-chart", to: "capex-donut-chart" }],
      },
      beats: [
        beat({
          id: "capex-stacked-apac",
          durationSec: 3.4,
          pauseAfter: 1.2,
          caption: "Regional stacks reach 1.19 trillion with APAC at 540 billion.",
          actions: [
            {
              effect: "highlight",
              target: target.stackCategory("capex-stacked-chart", "APAC"),
              dimOpacity: 0.28,
              at: 0.4,
              until: "sceneEnd",
            },
            {
              effect: "zoom",
              target: target.stackCategory("capex-stacked-chart", "APAC"),
              paddingPt: 34,
              maxZoom: 1.75,
              durationSec: 0.55,
              at: 0.4,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),

    // ── 08 · Regional Capex Donut -> 1-to-N Polar Contour Split into Grouped Bars
    scene({
      id: "capex-region-donut",
      pageId: "capex-region-donut",
      transition: {
        type: "morph",
        durationSec: 1.15,
        pairs: [{ from: "capex-donut-chart", to: "capex-grouped-chart" }],
      },
      beats: [
        beat({
          id: "capex-donut-read",
          durationSec: 3.0,
          pauseAfter: 1.2,
          caption: "APAC claims 45 percent of global clean power capital.",
        }),
      ],
    }),

    // ── 09 · Regional Capex Grouped -> Marimekko Treemap (explicit pairs) ────
    scene({
      id: "capex-grouped",
      pageId: "capex-grouped",
      transition: {
        type: "morph",
        durationSec: 1.05,
        pairs: [{ from: "capex-grouped-chart", to: "capex-treemap-chart" }],
      },
      beats: [
        beat({
          id: "capex-grouped-read",
          durationSec: 3.1,
          pauseAfter: 1.1,
          caption: "Solar leads APAC spend while wind leads Europe.",
        }),
      ],
    }),

    // ── 10 · Marimekko Capex Pool -> Act III Stage (exclude headline) ────────
    scene({
      id: "capex-treemap",
      pageId: "capex-treemap",
      transition: {
        type: "morph",
        durationSec: 0.95,
        exclude: ["slide-headline"],
      },
      beats: [
        beat({
          id: "capex-pool-read",
          durationSec: 3.1,
          pauseAfter: 1.0,
          caption: "Solar captures 47 percent of worldwide clean capex.",
        }),
      ],
    }),

    // ── 11 · 2024 Legacy Grid -> 2030 Bidirectional Grid Diagram Morph ───────
    scene({
      id: "grid-legacy",
      pageId: "grid-legacy",
      transition: { type: "morph", durationSec: 1.1 },
      beats: [
        beat({
          id: "grid-legacy-read",
          durationSec: 3.1,
          pauseAfter: 1.15,
          caption: "Legacy grids relied on one-way centralized thermal dispatch.",
        }),
      ],
    }),

    // ── 12 · 2030 Bidirectional Grid Finale ──────────────────────────────────
    scene({
      id: "grid-distributed",
      pageId: "grid-distributed",
      transition: { type: "cut" },
      beats: [
        beat({
          id: "grid-2030-settle",
          durationSec: 2.9,
          pauseAfter: 0.2,
          caption: "By 2030, clean supply pairs with bidirectional storage.",
        }),
        beat({
          id: "grid-2030-focus",
          durationSec: 3.1,
          pauseAfter: 0.6,
          caption: "Batteries and flexible AI loads balance the grid.",
          actions: [
            {
              effect: "highlight",
              targets: [
                target.diagramAnchor("grid-diagram", "storage"),
                target.diagramAnchor("grid-diagram", "ev-dc"),
              ],
              dimOpacity: 0.26,
              at: 0.08,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.diagramAnchor("grid-diagram", "storage"),
              style: "box",
              strokeColor: "#38BDF8",
              strokeWidth: 2.0,
              padding: 4,
              radius: 9,
              at: 0.14,
              durationSec: 0.42,
              until: "sceneEnd",
            },
            {
              effect: "emphasisBox",
              target: target.diagramAnchor("grid-diagram", "ev-dc"),
              style: "box",
              strokeColor: "#38BDF8",
              strokeWidth: 2.0,
              padding: 4,
              radius: 9,
              at: 0.26,
              durationSec: 0.42,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
  ],
});

export default morphShowcaseStoryboard;
