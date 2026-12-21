import { beat, scene, storyboard, target } from "f10-engine/video";

export default storyboard({
  voice: {
    provider: "gemini",
    model: "gemini-3.8-flash-tts",
    voiceId: "Kore",
  },
  pronunciations: {
    FY26: "fiscal year twenty-six",
    FY27: "fiscal year twenty-seven",
    ARR: "annual recurring revenue",
    YoY: "year over year",
    NRR: "net revenue retention",
    GPU: "G P U",
    RDMA: "R D M A",
    SLA: "service level agreement",
    "R&D": "research and development",
  },
  targetDurationSec: 60,
  scenes: [
    scene({
      pageId: "revenue-mix",
      transition: { type: "fade", durationSec: 0.35 },
      beats: [
        beat({
          id: "rev-open",
          caption: "FY26 ARR reached $420M, up 40% YoY.",
          actions: [
            { effect: "reveal", target: target.node("rev-headline"), from: "up" },
            { effect: "draw", target: target.node("rev-rule") },
            { effect: "revealChart", target: target.node("arr-area") },
            { effect: "reveal", target: target.node("kpi-arr"), from: "right" },
            { effect: "reveal", target: target.node("kpi-inference"), from: "right" },
          ],
        }),
        beat({
          id: "rev-inference",
          caption: "AI Inference doubled YoY to $168M ARR.",
          actions: [
            {
              effect: "highlight",
              target: target.series("arr-area", "AI Inference"),
              until: "nextBeat",
            },
            {
              effect: "emphasisBox",
              target: target.node("kpi-inference"),
              until: "nextBeat",
            },
          ],
        }),
        beat({
          id: "rev-core",
          caption: "Core Compute grew steadily with 126% NRR.",
          actions: [
            {
              effect: "highlight",
              target: target.series("arr-area", "Core Compute"),
              delaySec: 0,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
    scene({
      pageId: "ebitda-bridge",
      transition: { type: "slide", direction: "left", durationSec: 0.35 },
      beats: [
        beat({
          id: "ebitda-walk",
          caption: "FY26 adjusted EBITDA climbed to $112M.",
          actions: [
            { effect: "reveal", target: target.node("ebitda-headline"), from: "up" },
            { effect: "revealChart", target: target.node("ebitda-bridge-chart") },
          ],
        }),
        beat({
          id: "ebitda-efficiency",
          caption: "GPU efficiency added $22M, funding R&D growth.",
          actions: [
            {
              effect: "highlight",
              target: target.bridgeStep("ebitda-bridge-chart", "GPU Efficiency"),
              until: "nextBeat",
            },
            {
              effect: "draw",
              target: target.mark("ebitda-bridge-chart", { kind: "growthArrow", index: 0 }),
            },
          ],
        }),
        beat({
          id: "ebitda-summary",
          caption: "FY26 EBITDA rose +65% YoY to 26.7% margin.",
          say: "Full-year EBITDA rose sixty-five percent to twenty-six point seven percent margin.",
          actions: [
            {
              effect: "highlight",
              target: target.bridgeStep("ebitda-bridge-chart", "FY26 EBITDA"),
              delaySec: 0,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
    scene({
      pageId: "platform-architecture",
      transition: { type: "slide", direction: "left", durationSec: 0.35 },
      beats: [
        beat({
          id: "arch-overview",
          caption: "Our GPU fabric maintains a 99.99% SLA.",
          actions: [
            { effect: "reveal", target: target.node("arch-headline"), from: "up" },
            { effect: "draw", target: target.node("fabric-diagram") },
            { effect: "revealRows", target: target.node("unit-table"), includeHeader: true },
            { effect: "revealRows", target: target.node("sla-list") },
          ],
        }),
        beat({
          id: "arch-zoom-fabric",
          caption: "Zero-copy RDMA links schedulers to European pods.",
          actions: [
            {
              effect: "zoom",
              target: target.node("panel-diagram"),
              paddingPt: 14,
              maxZoom: 2.2,
              durationSec: 0.55,
              until: "nextBeat",
            },
            {
              effect: "highlight",
              target: target.node("panel-diagram"),
              padding: 6,
              radius: 8,
              delaySec: 0,
              until: "nextBeat",
            },
            {
              effect: "highlight",
              target: target.diagramBusBranch(
                "fabric-diagram",
                { fromAnchor: "scheduler" },
                "pod-eu",
              ),
              delaySec: 0.15,
              until: "nextBeat",
            },
          ],
        }),
        beat({
          id: "arch-zoom-metrics",
          caption: "Utilization reached 84%, supporting 126% NRR.",
          actions: [
            {
              effect: "zoom",
              target: target.node("metrics-card"),
              paddingPt: 14,
              maxZoom: 2.2,
              delaySec: 0,
              durationSec: 0.6,
              until: "sceneEnd",
            },
            {
              effect: "highlight",
              target: target.node("metrics-card"),
              padding: 6,
              radius: 8,
              delaySec: 0,
              until: "sceneEnd",
            },
            {
              effect: "highlight",
              target: target.tableBodyRow("unit-table", "Net Retention (NRR)"),
              delaySec: 0.15,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
    scene({
      pageId: "capital-outlook",
      transition: { type: "cut" },
      beats: [
        beat({
          id: "outlook-capex",
          caption: "Nearly half of FY27 CapEx funds AI clusters.",
          actions: [
            { effect: "reveal", target: target.node("outlook-headline"), from: "up" },
            { effect: "revealChart", target: target.node("capex-donut") },
            {
              effect: "zoom",
              target: target.node("donut-card"),
              paddingPt: 14,
              maxZoom: 1.8,
              delaySec: 0.6,
              durationSec: 0.55,
              until: "nextBeat",
            },
            {
              effect: "highlight",
              target: target.node("donut-card"),
              padding: 6,
              radius: 8,
              delaySec: 0.6,
              until: "nextBeat",
            },
            {
              effect: "highlight",
              target: target.slice("capex-donut", "AI Clusters"),
              delaySec: 0.7,
              until: "nextBeat",
            },
          ],
        }),
        beat({
          id: "outlook-close",
          caption: "FY27 targets $570M ARR and 29% EBITDA margin.",
          actions: [
            {
              effect: "reveal",
              target: target.node("outlook-guidance"),
              from: "right",
              delaySec: 0.15,
            },
            {
              effect: "emphasisBox",
              rect: { x: 40, y: 458, width: 880, height: 54 },
              strokeColor: "#1D4ED8",
              strokeWidth: 2,
              padding: 3,
              radius: 6,
              delaySec: 0.3,
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
  ],
});
