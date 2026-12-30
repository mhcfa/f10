import { beat, scene, storyboard, target } from "f10-engine/video";
import type { StoryboardSpec } from "f10-engine/video";

/**
 * 10-slide continuous-morph editorial storyboard for Solstice Energy (1920x1080 @ 30fps).
 *
 * Uses explicit `beat.durationSec` so the entire showcase audits and renders offline without API
 * keys while emitting timed `.srt`/`.vtt` narrative captions. Every non-final scene transitions
 * via `type: "morph"`, pairing matched layout surfaces, whole-SVG marks, same-family & cross-family
 * closed-contour charts, optical dolly camera moves, and native diagram topologies seamlessly.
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

    // ── 02 · 2024 Baseline Bars -> 2030E Rank Race Morph ─────────────────────
    scene({
      id: "ranking-2024",
      pageId: "ranking-2024",
      transition: { type: "morph", durationSec: 1.0 },
      beats: [
        beat({
          id: "rank-2024-read",
          durationSec: 3.1,
          pauseAfter: 1.05,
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
          durationSec: 3.4,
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
          durationSec: 3.3,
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

    // ── 05 · Cost vs. Growth Bubble -> Dark Act II Layout Morph ──────────────
    scene({
      id: "cost-growth-bubble",
      pageId: "cost-growth-bubble",
      transition: { type: "morph", durationSec: 0.95 },
      beats: [
        beat({
          id: "bubble-economics",
          durationSec: 3.3,
          pauseAfter: 1.0,
          caption: "Sub-fifty-dollar parity drives rapid solar and wind growth.",
        }),
      ],
    }),

    // ── 06 · Regional Capex Grouped -> Stacked Bars Morph ────────────────────
    scene({
      id: "capex-grouped",
      pageId: "capex-grouped",
      transition: { type: "morph", durationSec: 0.95 },
      beats: [
        beat({
          id: "capex-grouped-read",
          durationSec: 3.2,
          pauseAfter: 1.0,
          caption: "Clean capital reaches 1.19 trillion dollars across three regions.",
        }),
      ],
    }),

    // ── 07 · Regional Capex Stacked -> Optical Dolly + Marimekko Morph ───────
    scene({
      id: "capex-stacked",
      pageId: "capex-stacked",
      transition: { type: "morph", durationSec: 1.05 },
      beats: [
        beat({
          id: "capex-stacked-apac",
          durationSec: 3.5,
          pauseAfter: 1.1,
          caption: "Stacking by region shows APAC deploying 540 billion annually.",
          actions: [
            {
              effect: "highlight",
              target: target.stackCategory("capex-chart", "APAC"),
              dimOpacity: 0.28,
              at: 0.4,
              until: "sceneEnd",
            },
            {
              effect: "zoom",
              target: target.stackCategory("capex-chart", "APAC"),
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

    // ── 08 · Marimekko Capex Pool -> Act III Diagram Stage Morph ─────────────
    scene({
      id: "capex-treemap",
      pageId: "capex-treemap",
      transition: { type: "morph", durationSec: 0.9 },
      beats: [
        beat({
          id: "capex-pool-read",
          durationSec: 3.3,
          pauseAfter: 0.95,
          caption: "Solar leads APAC spend while wind leads Europe.",
        }),
      ],
    }),

    // ── 09 · 2024 Legacy Grid -> 2030 Bidirectional Grid Diagram Morph ───────
    scene({
      id: "grid-legacy",
      pageId: "grid-legacy",
      transition: { type: "morph", durationSec: 1.1 },
      beats: [
        beat({
          id: "grid-legacy-read",
          durationSec: 3.2,
          pauseAfter: 1.15,
          caption: "Legacy grids relied on one-way centralized thermal dispatch.",
        }),
      ],
    }),

    // ── 10 · 2030 Bidirectional Grid Finale ──────────────────────────────────
    scene({
      id: "grid-distributed",
      pageId: "grid-distributed",
      transition: { type: "cut" },
      beats: [
        beat({
          id: "grid-2030-settle",
          durationSec: 3.0,
          pauseAfter: 0.2,
          caption: "By 2030, clean supply pairs with bidirectional storage.",
        }),
        beat({
          id: "grid-2030-focus",
          durationSec: 3.2,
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
