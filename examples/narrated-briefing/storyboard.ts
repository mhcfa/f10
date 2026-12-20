import {
  barTarget,
  beat,
  markTarget,
  nodeTarget,
  scene,
  storyboard,
  tableBodyRowTarget,
} from "f10-engine/video";
import type { StoryboardSpec } from "f10-engine/video";

const briefingStoryboard: StoryboardSpec = storyboard({
  voice: {
    provider: "gemini",
    model: "gemini-3.8-flash-tts",
    voiceId: "Kore",
    speed: 1.0,
    style: "Clear, measured executive briefing tone with crisp emphasis on key figures.",
    languageCode: "en-US",
  },
  pronunciations: {
    ARR: "annual recurring revenue",
    YoY: "year over year",
    CAGR: "compound annual growth rate",
    bps: "basis points",
    FY26E: "fiscal year twenty-six estimate",
    NRR: "net revenue retention",
  },
  captions: {
    mode: "slot",
    target: "caption-slot",
    fit: "fixed",
    maxLines: 2,
  },
  defaults: {
    beatPauseSec: 0.35,
    sceneEndPauseSec: 0.6,
    transitionDurationSec: 0.35,
    dimOpacity: 0.25,
    releaseDurationSec: 0.25,
    emphasisColor: "#0F766E",
  },
  targetDurationSec: 60,
  scenes: [
    // ── Scene 1: Title & KPI hero ───────────────────────────────────────────
    scene({
      id: "hero",
      pageId: "hero-overview",
      transition: "fade",
      beats: [
        beat({
          id: "hero-intro",
          caption: "Helios Cloud reaches $420M FY26E ARR.",
          actions: [
            {
              effect: "drawLine",
              target: nodeTarget("hero-accent-rule"),
              durationSec: 0.45,
            },
            {
              effect: "typewriter",
              target: nodeTarget("hero-takeaway"),
              unit: "word",
              delaySec: 0,
            },
          ],
        }),
        beat({
          id: "hero-kpis",
          caption: "ARR grows 28% YoY with 124% NRR.",
          actions: [
            {
              effect: "popIn",
              target: nodeTarget("kpi-arr"),
              delaySec: 0,
              durationSec: 0.38,
            },
            {
              effect: "popIn",
              target: nodeTarget("kpi-nrr"),
              delaySec: 0.14,
              durationSec: 0.38,
            },
            {
              effect: "popIn",
              target: nodeTarget("kpi-margin"),
              delaySec: 0.28,
              durationSec: 0.38,
            },
          ],
        }),
        beat({
          id: "hero-margin-focus",
          caption: "Operating margin rises 420 bps YoY to 26.4%.",
          actions: [
            {
              effect: "pulse",
              target: nodeTarget("kpi-margin"),
              scale: 1.04,
              delaySec: 0.1,
              durationSec: 0.45,
            },
          ],
        }),
      ],
    }),

    // ── Scene 2: Revenue trajectory ─────────────────────────────────────────
    scene({
      id: "revenue",
      pageId: "revenue-trajectory",
      transition: { type: "slide", direction: "left" },
      beats: [
        beat({
          id: "rev-bars",
          caption: "Recurring revenue grows from $138M to $420M by FY26E.",
          actions: [
            {
              effect: "growBars",
              target: nodeTarget("rev-chart"),
              staggerSec: 0.08,
              durationSec: 0.4,
            },
          ],
        }),
        beat({
          id: "rev-cagr",
          caption: "Four-year revenue compounds at a 32% CAGR.",
          actions: [
            {
              effect: "drawLine",
              target: markTarget("rev-chart", { kind: "growthArrow", index: 0 }),
              durationSec: 0.65,
            },
          ],
        }),
        beat({
          id: "rev-fy26-focus",
          caption: "FY26E adds $92M ARR (+28% YoY) on enterprise deals.",
          say: "Fiscal year twenty-six adds ninety-two million dollars in annual recurring revenue from enterprise deals.",
          actions: [
            {
              effect: "highlight",
              target: barTarget("rev-chart", "FY26E"),
              until: "sceneEnd",
            },
            {
              effect: "reveal",
              target: nodeTarget("rev-callout"),
              from: "right",
              durationSec: 0.45,
            },
          ],
        }),
      ],
    }),

    // ── Scene 3: Segment unit economics ─────────────────────────────────────
    scene({
      id: "economics",
      pageId: "unit-economics",
      transition: "fade",
      beats: [
        beat({
          id: "econ-rows",
          caption: "Three product lines power balanced FY26E growth.",
          actions: [
            {
              effect: "revealRows",
              target: nodeTarget("segment-table"),
              includeHeader: false,
              staggerSec: 0.08,
              durationSec: 0.35,
            },
          ],
        }),
        beat({
          id: "econ-ai-plane",
          caption: "AI Data Plane leads at 136% NRR and 81.2% margin.",
          actions: [
            {
              effect: "focusRow",
              target: tableBodyRowTarget("segment-table", "AI Data Plane"),
              until: "nextBeat",
            },
          ],
        }),
        beat({
          id: "econ-total",
          caption: "Platform gross margin reaches 77.5% on $420M ARR.",
          actions: [
            {
              effect: "focusRow",
              target: tableBodyRowTarget("segment-table", "Total Platform"),
              delaySec: 0,
              until: "sceneEnd",
            },
            {
              effect: "reveal",
              target: nodeTarget("table-takeaway"),
              from: "up",
              durationSec: 0.45,
            },
          ],
        }),
      ],
    }),

    // ── Scene 4: Platform execution flow ────────────────────────────────────
    scene({
      id: "platform",
      pageId: "platform-flow",
      transition: "cut",
      beats: [
        beat({
          id: "plat-stages",
          caption: "Four stages link ingest, compilation, execution, and billing.",
          actions: [
            {
              effect: "popIn",
              target: nodeTarget("stage-ingest"),
              delaySec: 0,
              durationSec: 0.35,
            },
            {
              effect: "popIn",
              target: nodeTarget("stage-compiler"),
              delaySec: 0.1,
              durationSec: 0.35,
            },
            {
              effect: "popIn",
              target: nodeTarget("stage-runtime"),
              delaySec: 0.2,
              durationSec: 0.35,
            },
            {
              effect: "popIn",
              target: nodeTarget("stage-billing"),
              delaySec: 0.3,
              durationSec: 0.35,
            },
          ],
        }),
        beat({
          id: "plat-flow",
          caption: "Typed events compile into plans and feed usage ledgers.",
          actions: [
            {
              effect: "drawConnector",
              target: nodeTarget("arch-diagram"),
              staggerSec: 0.15,
              durationSec: 0.5,
            },
          ],
        }),
        beat({
          id: "plat-compiler-focus",
          caption: "Deterministic policy routing drives compute efficiency and margin.",
          actions: [
            {
              effect: "emphasisBox",
              target: nodeTarget("stage-compiler"),
              strokeColor: "#0F766E",
              padding: 6,
              radius: 8,
              pulse: true,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
  ],
});

export default briefingStoryboard;
