import {
  box,
  bus,
  busBranch,
  connectorLabel,
  corridorRoute,
  diagram,
  edge,
  elbowRoute,
  extendTheme,
  flex,
  fr,
  grid,
  hRule,
  hSpacer,
  offsetBend,
  port,
  ratioBend,
  row,
  spring,
  stack,
  text,
  vSpacer,
} from "f10-engine";
import type { BoxStrokeSpec, FlexChildInput, NodeSpec, StrokeStyle, ThemeSpec } from "f10-engine";
import {
  ANNUAL,
  COMPANY,
  FY26E_TAX_AND_WC_M,
  REGIONAL_MIX_FY26E,
  SCHEDULE_LINES,
  SEGMENTS,
} from "./data.ts";

// ── Single-source derived figures from data.ts ────────────────────────────────
const idxFy25 = 3;
const idxFy26 = 4;
const idxFy28 = 6;

const revFy25 = ANNUAL.revenue[idxFy25];
const revFy26 = ANNUAL.revenue[idxFy26];
const revYoyPct = ((revFy26 - revFy25) / revFy25) * 100;
const hwFy26 = ANNUAL.hardwareSubtotal[idxFy26];
const recFy26 = ANNUAL.recurringSubtotal[idxFy26];
const recFy28 = ANNUAL.recurringSubtotal[idxFy28];
const hwSharePct = (hwFy26 / revFy26) * 100;
const recSharePct = (recFy26 / revFy26) * 100;
const recShare28Pct = (recFy28 / ANNUAL.revenue[idxFy28]) * 100;

const gpFy26 = ANNUAL.grossProfit[idxFy26];
const gmFy26Pct = (gpFy26 / revFy26) * 100;
const ebitdaFy25 = ANNUAL.ebitda[idxFy25];
const ebitdaFy26 = ANNUAL.ebitda[idxFy26];
const ebitdaMgnFy25Pct = (ebitdaFy25 / revFy25) * 100;
const ebitdaMgnFy26Pct = (ebitdaFy26 / revFy26) * 100;
const ebitdaLiftBps = Math.round((ebitdaMgnFy26Pct - ebitdaMgnFy25Pct) * 100);
const fcfFy26 = ANNUAL.fcf[idxFy26];
const fcfMgnPct = (fcfFy26 / revFy26) * 100;
const fcfConvPct = (fcfFy26 / ebitdaFy26) * 100;
const capexFy26 = Math.abs(SCHEDULE_LINES[8].fy26e);
const opexFy26 = Math.abs(SCHEDULE_LINES[4].fy26e) + Math.abs(SCHEDULE_LINES[5].fy26e);
const opexRevPct = (opexFy26 / revFy26) * 100;
const taxWcFy26 = Math.abs(FY26E_TAX_AND_WC_M);

const segLfp = SEGMENTS[0];
const segSic = SEGMENTS[1];
const segGridOs = SEGMENTS[2];
const segOm = SEGMENTS[3];
const hwGmPct =
  (segLfp.fy26e * segLfp.grossMarginFy26e + segSic.fy26e * segSic.grossMarginFy26e) / hwFy26;
const recGpM = Math.round(
  (segGridOs.fy26e * segGridOs.grossMarginFy26e + segOm.fy26e * segOm.grossMarginFy26e) / 100,
);
const recGpSharePct = (recGpM / gpFy26) * 100;
const gridOsScaleX = segGridOs.fy28e / segGridOs.fy24;
const gridOsGpMultipleX = segGridOs.grossMarginFy26e / gmFy26Pct;
const backlogCoverX = (COMPANY.backlogB * 1000) / revFy26;

const regNa = REGIONAL_MIX_FY26E[0];
const regEu = REGIONAL_MIX_FY26E[1];
const regApac = REGIONAL_MIX_FY26E[2];

const fmtM = (n: number): string => `$${Math.round(n).toLocaleString("en-US")}M`;
const fmtPct = (n: number, d = 1): string => `${n.toFixed(d)}%`;

// ── Shared native box-stroke helpers ─────────────────────────────────────────
function cardStroke(
  topColor: string,
  sideColor = topColor,
  sideWeight = 1.0,
  topWeight = 3.2,
): BoxStrokeSpec {
  return {
    top: { weight: topWeight, color: topColor },
    right: { weight: sideWeight, color: sideColor },
    bottom: { weight: sideWeight, color: sideColor },
    left: { weight: sideWeight, color: sideColor },
  };
}

function leftBarStroke(barColor: string, borderColor: string): BoxStrokeSpec {
  return {
    top: { weight: 0.75, color: borderColor },
    right: { weight: 0.75, color: borderColor },
    bottom: { weight: 0.75, color: borderColor },
    left: { weight: 3.2, color: barColor },
  };
}

/** Extends a 16:9 deck theme with diagram surface tints and tabular sans text styles. */
export function withDeckDiagramTheme(base: ThemeSpec): ThemeSpec {
  return extendTheme(base, {
    colors: {
      diagSurface: "#F5F7FA",
      diagBlue: "#EEF4FA",
      diagTeal: "#ECF6F5",
      diagRed: "#FDF2F1",
      diagAmber: "#FDF6EE",
      diagRuleMid: "#C5CBD3",
      diagRuleLight: "#E2E6EC",
    },
    textStyles: {
      diagLegend: {
        fontRole: "sans",
        size: 8.6,
        weight: 600,
        leading: 11.0,
        color: "primary",
        tnum: true,
      },
      diagCardTitle: {
        fontRole: "sans",
        size: 9.6,
        weight: 700,
        leading: 12.2,
        color: "primary",
        tnum: true,
      },
      diagCoreTitle: {
        fontRole: "sans",
        size: 10.2,
        weight: 700,
        leading: 13.0,
        color: "primary",
        tnum: true,
      },
      diagLead: {
        fontRole: "sans",
        size: 8.4,
        weight: 600,
        leading: 11.2,
        color: "ink",
        tnum: true,
      },
      diagBody: {
        fontRole: "sans",
        size: 8.1,
        weight: 400,
        leading: 10.8,
        color: "body",
        tnum: true,
      },
      diagSubTitle: {
        fontRole: "sans",
        size: 8.5,
        weight: 700,
        leading: 11.0,
        color: "ink",
        tnum: true,
      },
      diagSubBody: {
        fontRole: "sans",
        size: 7.8,
        weight: 400,
        leading: 10.4,
        color: "body",
        tnum: true,
      },
      diagNote: {
        fontRole: "sans",
        size: 7.9,
        weight: 600,
        leading: 10.5,
        color: "muted",
        tnum: true,
      },
      diagMuted: {
        fontRole: "sans",
        size: 7.6,
        weight: 400,
        leading: 10.2,
        color: "muted",
        tnum: true,
      },
      diagPill: {
        fontRole: "sans",
        size: 7.6,
        weight: 600,
        leading: 9.6,
        color: "primary",
        tnum: true,
      },
      diagEdge: {
        fontRole: "sans",
        size: 7.3,
        weight: 700,
        leading: 9.0,
        color: "primary",
        tnum: true,
      },
      diagEdgeSub: {
        fontRole: "sans",
        size: 7.0,
        weight: 400,
        leading: 8.6,
        color: "muted",
        tnum: true,
      },
      diagStageKicker: {
        fontRole: "sans",
        size: 7.3,
        weight: 700,
        leading: 9.2,
        letterSpacing: 0.35,
        color: "primary",
        tnum: true,
      },
      diagStageMetric: {
        fontRole: "sans",
        size: 9.8,
        weight: 700,
        leading: 12.6,
        color: "ink",
        tnum: true,
      },
      diagStageDetail: {
        fontRole: "sans",
        size: 7.6,
        weight: 400,
        leading: 10.0,
        color: "muted",
        tnum: true,
      },
    },
  });
}

/** Extends a Letter tearsheet editorial theme with diagram surface tints and tabular sans text styles. */
export function withTearsheetDiagramTheme(base: ThemeSpec): ThemeSpec {
  return extendTheme(base, {
    colors: {
      diagSurface: "#F4F0E8",
      diagBlue: "#EDF3F8",
      diagTeal: "#ECF5F4",
      diagRed: "#FAF1F0",
      diagAmber: "#FAF4E8",
      diagRuleMid: "#B8B0A2",
      diagRuleLight: "#DED8CC",
    },
    textStyles: {
      diagLegend: {
        fontRole: "sans",
        size: 6.9,
        weight: 700,
        leading: 9.0,
        color: "navy",
        tnum: true,
      },
      diagCardTitle: {
        fontRole: "sans",
        size: 7.5,
        weight: 700,
        leading: 9.6,
        color: "navy",
        tnum: true,
      },
      diagCoreTitle: {
        fontRole: "sans",
        size: 8.1,
        weight: 700,
        leading: 10.4,
        color: "navy",
        tnum: true,
      },
      diagSideTitle: {
        fontRole: "sans",
        size: 7.1,
        weight: 700,
        leading: 9.2,
        color: "teal",
        tnum: true,
      },
      diagLead: {
        fontRole: "sans",
        size: 6.7,
        weight: 600,
        leading: 8.9,
        color: "ink",
        tnum: true,
      },
      diagBody: {
        fontRole: "sans",
        size: 6.5,
        weight: 400,
        leading: 8.6,
        color: "body",
        tnum: true,
      },
      diagMuted: {
        fontRole: "sans",
        size: 6.2,
        weight: 400,
        leading: 8.2,
        color: "muted",
        tnum: true,
      },
      diagPill: {
        fontRole: "sans",
        size: 6.0,
        weight: 600,
        leading: 7.8,
        color: "navy",
        tnum: true,
      },
      diagEdge: {
        fontRole: "sans",
        size: 6.1,
        weight: 700,
        leading: 7.8,
        color: "oxblood",
        tnum: true,
      },
      diagSection: {
        fontRole: "sans",
        size: 7.0,
        weight: 700,
        leading: 9.0,
        color: "navy",
        tnum: true,
      },
      diagStageBadge: {
        fontRole: "sans",
        size: 6.1,
        weight: 700,
        leading: 8.0,
        color: "navy",
        tnum: true,
      },
      diagStageTitle: {
        fontRole: "sans",
        size: 7.1,
        weight: 700,
        leading: 9.2,
        color: "ink",
        tnum: true,
      },
      diagStageLine: {
        fontRole: "sans",
        size: 6.6,
        weight: 600,
        leading: 8.6,
        color: "body",
        tnum: true,
      },
      diagStageFooter: {
        fontRole: "sans",
        size: 5.9,
        weight: 400,
        leading: 7.7,
        color: "muted",
        tnum: true,
      },
    },
  });
}

function landscapeLegendItem(label: string, color: string, style: StrokeStyle): NodeSpec {
  return row({ gap: 6, valign: "center" }, [
    box(
      { width: 24, valign: "center" },
      hRule({ weight: 1.7, color, style, endArrow: "triangle" }),
    ),
    text("diagLegend", label, { color }),
  ]);
}

function landscapePill(
  label: string,
  fill: string,
  strokeColor: string,
  textColor: string,
): NodeSpec {
  return box(
    { fill, stroke: { weight: 0.85, color: strokeColor }, padding: [2, 7.5] },
    text("diagPill", label, { color: textColor }),
  );
}

/** Builds the 16:9 landscape native composable architecture & cash-conversion diagram (Deck P19). */
export function buildMeridianLandscapeDiagram(): NodeSpec {
  const legendBar = box(
    {
      fill: "diagSurface",
      stroke: { weight: 0.8, color: "diagRuleLight" },
      padding: [4.5, 12],
      align: "stretch",
    },
    row({ justify: "space-between", valign: "center", gap: 8 }, [
      landscapeLegendItem("1. Power & Grid Control Flow", "primary", "solid"),
      landscapeLegendItem("2. GridOS Software & Telemetry Loop", "positive", "dashed"),
      landscapeLegendItem("3. Recurring Attach & Cash Conversion", "secondary", "solid"),
      landscapeLegendItem("4. Supply, Queue & Policy Risks", "negative", "dotted"),
    ]),
  );

  // Column 1: Upstream supply, manufacturing & policy
  const col1 = stack({ gap: 8, align: "stretch" }, [
    flex(
      1,
      box(
        {
          anchor: "supply",
          fill: "diagRed",
          stroke: cardStroke("negative", "negative", 1.1, 3.4),
          padding: [6, 9],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.8, align: "stretch" }, [
          text("diagCardTitle", "LFP Cell & SiC Supply Chain", { color: "negative" }),
          text("diagLead", "Top-2 LFP cells: 64% of FY26E vol."),
          text("diagBody", "Pass-through clauses protect $/kWh"),
          text("diagBody", "3rd domestic qual. targeted Q2 2027"),
          text("diagNote", "Constraint: supplier concentration", { color: "negative" }),
        ]),
      ),
    ),
    flex(
      1,
      box(
        {
          anchor: "mfg",
          fill: "diagSurface",
          stroke: cardStroke("primary", "primary", 1.1, 3.4),
          padding: [6, 9],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.8, align: "stretch" }, [
          text("diagCardTitle", "Manufacturing & Policy Base", { color: "primary" }),
          text("diagLead", "Houston & Rotterdam: 84% Q3 util."),
          text("diagBody", "Peak capex behind (-$84M/-$42M)"),
          text("diagBody", "Domestic credits modeled thru FY29"),
          text("diagNote", "Early repeal sensitivity: ~$18/sh", { color: "negative" }),
        ]),
      ),
    ),
  ]);

  // Column 2: Central vertically integrated hardware & edge core
  const col2 = box(
    {
      anchor: "core",
      fill: "canvas",
      stroke: cardStroke("primary", "primary", 1.6, 3.6),
      padding: [7, 10],
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 5, align: "stretch" }, [
      stack({ gap: 2, align: "stretch" }, [
        text("diagCoreTitle", "Vertically Integrated Edge Core"),
        text(
          "diagNote",
          `Hardware: ${fmtM(hwFy26)} (${fmtPct(hwSharePct)} rev · ${fmtPct(hwGmPct)} GM)`,
        ),
      ]),
      hRule({ weight: 0.75, color: "diagRuleLight" }),
      flex(
        1,
        box(
          {
            fill: "diagBlue",
            stroke: leftBarStroke("primary", "diagRuleLight"),
            padding: [4.5, 8],
            align: "stretch",
            valign: "center",
          },
          stack({ gap: 2, align: "stretch" }, [
            text("diagSubTitle", `Storage Systems (LFP) · ${fmtM(segLfp.fy26e)}`),
            text(
              "diagSubBody",
              `${fmtPct(segLfp.grossMarginFy26e)} GM · 5.0 MWh liquid-cooled blocks`,
            ),
          ]),
        ),
      ),
      flex(
        1,
        box(
          {
            fill: "diagBlue",
            stroke: leftBarStroke("secondary", "diagRuleLight"),
            padding: [4.5, 8],
            align: "stretch",
            valign: "center",
          },
          stack({ gap: 2, align: "stretch" }, [
            text("diagSubTitle", `Power Electronics (SiC) · ${fmtM(segSic.fy26e)}`),
            text(
              "diagSubBody",
              `${fmtPct(segSic.grossMarginFy26e)} GM · 98.7% peak · 4.2 MVA inverters`,
            ),
          ]),
        ),
      ),
      flex(
        1,
        box(
          {
            fill: "diagTeal",
            stroke: leftBarStroke("positive", "positive"),
            padding: [4.5, 8],
            align: "stretch",
            valign: "center",
          },
          stack({ gap: 2, align: "stretch" }, [
            text("diagSubTitle", "Edge Site Controller · < 8 ms Inertia", { color: "positive" }),
            text("diagSubBody", "Autonomous droop for ERCOT & ENTSO-E"),
          ]),
        ),
      ),
    ]),
  );

  // Column 3: Recurring software & lifecycle O&M layer
  const col3 = stack({ gap: 8, align: "stretch" }, [
    flex(
      1.1,
      box(
        {
          anchor: "gridos",
          fill: "diagTeal",
          stroke: cardStroke("positive", "positive", 1.3, 3.4),
          padding: [6, 9],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 3.0, align: "stretch" }, [
          text("diagCardTitle", "GridOS Software & Telemetry", { color: "positive" }),
          text(
            "diagLead",
            `${fmtM(COMPANY.gridOsArrM)} ARR · ${fmtPct(segGridOs.grossMarginFy26e)} GM`,
          ),
          text("diagBody", `${COMPANY.gridOsNdrPct}% NDR · 92% new-unit attach`),
          text("diagBody", "5-min LMP bidding & fleet telemetry"),
          text("diagNote", `Recurring: ${fmtM(recFy26)} (${fmtPct(recSharePct)} rev)`, {
            color: "positive",
          }),
        ]),
      ),
    ),
    flex(
      0.9,
      box(
        {
          anchor: "om",
          fill: "diagSurface",
          stroke: cardStroke("secondary", "secondary", 1.1, 3.4),
          padding: [6, 9],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.8, align: "stretch" }, [
          text("diagCardTitle", "Lifecycle O&M & Digital Twin", { color: "secondary" }),
          text("diagLead", `${fmtM(segOm.fy26e)} FY26E · ${fmtPct(segOm.grossMarginFy26e)} GM`),
          text("diagBody", "7.4-yr avg recurring service duration"),
          text("diagMuted", `Scales recurring to ${fmtPct(recShare28Pct)} by FY28E`),
        ]),
      ),
    ),
  ]);

  // Column 4: Global utility fleet & ISO interconnect
  const col4 = box(
    {
      anchor: "fleet",
      fill: "canvas",
      stroke: cardStroke("positive", "primary", 1.4, 3.6),
      padding: [7, 9],
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 3.2, align: "stretch" }, [
      text("diagCardTitle", "Utility Interconnect & Fleet", { color: "primary" }),
      text(
        "diagLead",
        `${COMPANY.deployedSites} Sites · ${fmtPct(COMPANY.availabilityPct)} Uptime`,
        {
          color: "positive",
        },
      ),
      text(
        "diagLead",
        `$${COMPANY.backlogB.toFixed(1)}B Backlog (${COMPANY.backlogGwh.toFixed(1)} GWh, +${COMPANY.backlogYoyPct.toFixed(0)}%)`,
      ),
      hRule({ weight: 0.75, color: "diagRuleLight" }),
      stack({ gap: 1.0, align: "stretch" }, [
        text(
          "diagLead",
          `NA: ${fmtM(regNa.revM)} (${fmtPct(regNa.sharePct, 0)}) · ${regNa.backlogGwh.toFixed(1)} GWh`,
        ),
        text("diagMuted", "ERCOT · CAISO · PJM"),
      ]),
      stack({ gap: 1.0, align: "stretch" }, [
        text(
          "diagLead",
          `EU/UK: ${fmtM(regEu.revM)} (${fmtPct(regEu.sharePct, 0)}) · ${regEu.backlogGwh.toFixed(1)} GWh`,
        ),
        text("diagMuted", "ENTSO-E · National Grid"),
      ]),
      stack({ gap: 1.0, align: "stretch" }, [
        text(
          "diagLead",
          `APAC: ${fmtM(regApac.revM)} (${fmtPct(regApac.sharePct, 0)}) · ${regApac.backlogGwh.toFixed(1)} GWh`,
        ),
        text("diagMuted", "NEM (AU) · JEPX (JP)"),
      ]),
      spring(1),
      box(
        {
          fill: "diagRed",
          stroke: { weight: 0.8, color: "negative", style: "dashed" },
          padding: [3.5, 6],
          align: "center",
        },
        text("diagNote", "Queue Risk: 2–3Q deferral", { color: "negative", align: "center" }),
      ),
    ]),
  );

  // Bottom 5-stage cash-conversion ladder
  interface LadderStage {
    readonly kicker: string;
    readonly metric: string;
    readonly detail: string;
    readonly fill: string;
    readonly accent: string;
    readonly border?: string;
    readonly strongBorder?: boolean;
  }

  const stages: readonly LadderStage[] = [
    {
      kicker: "01 · CONTRACTED BACKLOG",
      metric: `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      detail: `${backlogCoverX.toFixed(1)}x FY26E revenue coverage`,
      fill: "diagBlue",
      accent: "primary",
    },
    {
      kicker: "02 · FY26E REVENUE",
      metric: `${fmtM(revFy26)} (+${fmtPct(revYoyPct)})`,
      detail: `HW ${fmtPct(hwSharePct)} · Recurring ${fmtPct(recSharePct)}`,
      fill: "diagBlue",
      accent: "secondary",
    },
    {
      kicker: "03 · GROSS PROFIT",
      metric: `${fmtM(gpFy26)} (${fmtPct(gmFy26Pct)} GM)`,
      detail: `Recurring drives ${fmtPct(recGpSharePct)} of GP`,
      fill: "diagTeal",
      accent: "positive",
    },
    {
      kicker: "04 · ADJ. EBITDA",
      metric: `${fmtM(ebitdaFy26)} (${fmtPct(ebitdaMgnFy26Pct)})`,
      detail: `+${ebitdaLiftBps} bps YoY · OpEx ${fmtM(opexFy26)}`,
      fill: "diagSurface",
      accent: "ink",
      border: "diagRuleMid",
    },
    {
      kicker: "05 · SELF-FUNDED FCF",
      metric: `${fmtM(fcfFy26)} (${fmtPct(fcfMgnPct)})`,
      detail: `${fmtPct(fcfConvPct)} conv. · Capex ${fmtM(capexFy26)}`,
      fill: "diagTeal",
      accent: "positive",
      strongBorder: true,
    },
  ];

  const ladderChildren: FlexChildInput[] = [];
  for (let i = 0; i < stages.length; i += 1) {
    const s = stages[i];
    if (s === undefined) continue;
    ladderChildren.push(
      flex(
        1,
        box(
          {
            fill: s.fill,
            stroke: cardStroke(
              s.accent,
              s.border ?? s.accent,
              s.strongBorder === true ? 1.5 : 1.0,
              3.2,
            ),
            padding: [5.5, 8],
            align: "stretch",
          },
          stack({ gap: 2.2, align: "stretch" }, [
            text("diagStageKicker", s.kicker, { color: s.accent }),
            text("diagStageMetric", s.metric),
            text("diagStageDetail", s.detail),
          ]),
        ),
      ),
    );
    if (i < stages.length - 1) {
      ladderChildren.push(
        box(
          { width: 14, valign: "center" },
          hRule({ weight: 1.6, color: "secondary", endArrow: "triangle" }),
        ),
      );
    }
  }

  return diagram(
    {
      label: "grid-architecture-diagram",
      connectors: [
        edge({
          from: port("gridos", "top"),
          to: port("core", "top"),
          route: corridorRoute(12),
          stroke: { weight: 1.6, color: "positive", style: "dashed" },
          endArrow: "triangle",
          labels: connectorLabel(
            { segment: 1, at: 0.5 },
            landscapePill(
              "TLS 250 ms sync · 5-min LMP dispatch",
              "diagTeal",
              "positive",
              "positive",
            ),
          ),
        }),
        edge({
          from: port("supply", "right"),
          to: port("core", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "negative", style: "dotted" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "Cells", { color: "negative" }),
          ),
        }),
        edge({
          from: port("mfg", "right"),
          to: port("core", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "primary" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "Lines", { color: "primary" }),
          ),
        }),
        edge({
          from: port("core", "right"),
          to: port("gridos", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "positive", style: "dashed" },
          endArrow: "triangle",
          labels: [
            connectorLabel(
              { at: 0.45, offset: { y: -7.5 } },
              text("diagEdge", "92%", { color: "positive" }),
            ),
            connectorLabel({ at: 0.45, offset: { y: 7.5 } }, text("diagEdgeSub", "attach")),
          ],
        }),
        edge({
          from: port("core", "right"),
          to: port("om", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "secondary" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "SoH", { color: "secondary" }),
          ),
        }),
        edge({
          from: port("om", "top"),
          to: port("gridos", "bottom"),
          route: "straight",
          stroke: { weight: 1.4, color: "positive", style: "dashed" },
        }),
        edge({
          from: port("gridos", "right"),
          to: port("fleet", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "positive", style: "dashed" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "Bids", { color: "positive" }),
          ),
        }),
        edge({
          from: port("om", "right"),
          to: port("fleet", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "secondary" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "SLAs", { color: "secondary" }),
          ),
        }),
        edge({
          from: port("core", "bottom"),
          to: port("fleet", "bottom"),
          route: corridorRoute(12),
          stroke: { weight: 1.8, color: "primary" },
          endArrow: "triangle",
          labels: connectorLabel(
            { segment: 1, at: 0.5 },
            landscapePill(
              "345 kV Step-Up Substation & Bidirectional AC/DC Bus",
              "canvas",
              "primary",
              "primary",
            ),
          ),
        }),
      ],
    },
    stack({ gap: 0, align: "stretch" }, [
      legendBar,
      flex(
        1,
        box(
          { padding: [22, 0, 22, 0], align: "stretch", valign: "stretch" },
          grid(
            {
              columns: [fr(1.0), fr(1.22), fr(1.02), fr(1.06)],
              rows: [fr(1)],
              colGap: 34,
              align: "stretch",
              valign: "stretch",
            },
            [col1, col2, col3, col4],
          ),
        ),
      ),
      row({ gap: 2, valign: "stretch" }, ladderChildren),
    ]),
  );
}

function portraitLegendItem(label: string, color: string, style: StrokeStyle): NodeSpec {
  return row({ gap: 4, valign: "center" }, [
    box(
      { width: 18, valign: "center" },
      hRule({ weight: 1.4, color, style, endArrow: "triangle" }),
    ),
    text("diagLegend", label, { color }),
  ]);
}

function portraitPill(
  label: string,
  fill: string,
  strokeColor: string,
  textColor: string,
): NodeSpec {
  return box(
    { fill, stroke: { weight: 0.75, color: strokeColor }, padding: [1.8, 5.5] },
    text("diagPill", label, { color: textColor }),
  );
}

/** Builds the US Letter portrait native composable architecture & value-chain diagram (Tearsheet P5). */
export function buildMeridianPortraitDiagram(): NodeSpec {
  const legendBar = box(
    {
      fill: "diagSurface",
      stroke: { weight: 0.75, color: "diagRuleLight" },
      padding: [4, 8],
      align: "stretch",
    },
    row({ justify: "space-between", valign: "center", gap: 6 }, [
      portraitLegendItem("1. Power & Grid Control", "navy", "solid"),
      portraitLegendItem("2. GridOS Telemetry Loop", "teal", "dashed"),
      portraitLegendItem("3. Recurring & Cash Flow", "slateBlue", "solid"),
      portraitLegendItem("4. Supply & Queue Risks", "oxblood", "dotted"),
    ]),
  );

  // Tier 1: Supply chain, manufacturing & policy
  const tier1 = row({ gap: 0, valign: "stretch" }, [
    flex(
      0.92,
      box(
        {
          anchor: "supply",
          fill: "diagRed",
          stroke: cardStroke("oxblood", "oxblood", 0.9, 2.8),
          padding: [5, 6.5],
          align: "stretch",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "LFP Cell & SiC Supply Chain", { color: "oxblood" }),
          text("diagLead", "Top-2 LFP suppliers = 64% of FY26E vol."),
          text("diagBody", "Pass-through clauses · 3rd qual. Q2 2027"),
        ]),
      ),
    ),
    hSpacer(24),
    flex(
      1.02,
      box(
        {
          anchor: "mfg",
          fill: "diagBlue",
          stroke: cardStroke("navy", "navy", 1.0, 2.8),
          padding: [5, 6.5],
          align: "stretch",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "Gigafactory Lines (US & EU)", { color: "navy" }),
          text("diagLead", "Houston & Rotterdam: 84% Q3 2026 util."),
          text("diagBody", "Peak capex completed · modular LFP/SiC"),
        ]),
      ),
    ),
    hSpacer(14),
    flex(
      1.0,
      box(
        {
          anchor: "policy",
          fill: "diagAmber",
          stroke: cardStroke("ochre", "ochre", 0.9, 2.8),
          padding: [5, 6.5],
          align: "stretch",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "Grid Standards & Policy Credits", { color: "ochre" }),
          text("diagLead", "ERCOT / ENTSO-E < 8 ms inertia rules"),
          text("diagBody", "Credits thru FY29 · repeal risk ~$18/sh", { color: "oxblood" }),
        ]),
      ),
    ),
  ]);

  // Tier 2: Central platform hub + closed-loop sync & underwriting guardrails
  const tier2 = row({ gap: 0, valign: "stretch" }, [
    box(
      {
        anchor: "sync",
        width: 112,
        fill: "diagTeal",
        stroke: { weight: 0.95, color: "teal", style: "dashed" },
        padding: [5.5, 6.5],
        align: "stretch",
        valign: "center",
      },
      stack({ gap: 2.2, align: "stretch" }, [
        text("diagSideTitle", "GridOS Closed-Loop Sync", { color: "teal" }),
        text("diagBody", "TLS 250 ms edge telemetry"),
        text("diagBody", "5-min LMP co-optimization"),
        text("diagLead", `92% attach · ${COMPANY.gridOsNdrPct}% NDR`, { color: "teal" }),
      ]),
    ),
    hSpacer(14),
    flex(
      1,
      box(
        {
          anchor: "core",
          fill: "paper",
          stroke: cardStroke("navy", "navy", 1.4, 3.0),
          padding: [6, 8],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.6, align: "stretch" }, [
          text("diagCoreTitle", "Meridian Vertically Integrated Hardware & Edge Core"),
          text(
            "diagLead",
            `Hardware Subtotal: ${fmtM(hwFy26)} (${fmtPct(hwSharePct)} rev · ${fmtPct(hwGmPct)} blended GM)`,
          ),
          text(
            "diagBody",
            `LFP Storage ${fmtM(segLfp.fy26e)} (${fmtPct(segLfp.grossMarginFy26e)} GM) · SiC Inverters ${fmtM(segSic.fy26e)} (${fmtPct(segSic.grossMarginFy26e)} GM)`,
          ),
          text(
            "diagLead",
            `Autonomous Edge Controller (< 8 ms droop) · Backlog $${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
            { color: "teal" },
          ),
        ]),
      ),
    ),
    hSpacer(26),
    box(
      {
        anchor: "guardrails",
        width: 118,
        fill: "diagRed",
        stroke: { weight: 0.95, color: "oxblood", style: "dotted" },
        padding: [5.5, 6.5],
        align: "stretch",
        valign: "center",
      },
      stack({ gap: 2.2, align: "stretch" }, [
        text("diagSideTitle", "Underwriting Guardrails", { color: "oxblood" }),
        text("diagLead", `Net cash cushion: ${fmtM(COMPANY.netCashM)}`),
        text("diagBody", "2–3Q queue deferral buffer"),
        text("diagMuted", `Capex ${fmtM(capexFy26)} · Tax/WC ${fmtM(taxWcFy26)}`),
      ]),
    ),
  ]);

  // Tier 3: Three commercial & operating silos
  const tier3 = grid(
    {
      columns: [fr(1.0), fr(1.1), fr(1.0)],
      rows: [fr(1)],
      colGap: 12,
      align: "stretch",
      valign: "stretch",
    },
    [
      box(
        {
          anchor: "gridos",
          fill: "diagTeal",
          stroke: cardStroke("teal", "teal", 1.1, 2.8),
          padding: [5.5, 7],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "GridOS Software & Telemetry", { color: "teal" }),
          text(
            "diagLead",
            `${fmtM(COMPANY.gridOsArrM)} ARR · ${fmtPct(segGridOs.grossMarginFy26e)} Gross Margin`,
          ),
          text("diagBody", `${COMPANY.gridOsNdrPct}% NDR · 92% FY26E attach rate`),
          text("diagBody", "5-min LMP co-optimization & bidding"),
          text(
            "diagBody",
            `Scales ${gridOsScaleX.toFixed(1)}x from ${fmtM(segGridOs.fy24)} (FY24) to ${fmtM(segGridOs.fy28e)}`,
          ),
          text("diagLead", `Generates ${gridOsGpMultipleX.toFixed(1)}x its rev weight in GP`, {
            color: "teal",
          }),
        ]),
      ),
      box(
        {
          anchor: "fleet",
          fill: "paper",
          stroke: cardStroke("navy", "navy", 1.1, 2.8),
          padding: [5.5, 7],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "Global Utility Fleet & ISO Markets", { color: "navy" }),
          text(
            "diagLead",
            `${COMPANY.deployedSites} Commissioned Sites · ${fmtPct(COMPANY.availabilityPct)} Uptime`,
            { color: "teal" },
          ),
          text(
            "diagBody",
            `North America: ${fmtM(regNa.revM)} (${fmtPct(regNa.sharePct, 0)}) · ${regNa.backlogGwh.toFixed(1)} GWh`,
          ),
          text(
            "diagBody",
            `Europe & UK: ${fmtM(regEu.revM)} (${fmtPct(regEu.sharePct, 0)}) · ${regEu.backlogGwh.toFixed(1)} GWh`,
          ),
          text(
            "diagBody",
            `APAC: ${fmtM(regApac.revM)} (${fmtPct(regApac.sharePct, 0)}) · ${regApac.backlogGwh.toFixed(1)} GWh`,
          ),
          text("diagMuted", "ERCOT · CAISO · PJM · ENTSO-E · NG · NEM · JEPX"),
        ]),
      ),
      box(
        {
          anchor: "om",
          fill: "diagSurface",
          stroke: cardStroke("slateBlue", "slateBlue", 1.0, 2.8),
          padding: [5.5, 7],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "Lifecycle O&M & Digital Twin", { color: "slateBlue" }),
          text(
            "diagLead",
            `${fmtM(segOm.fy26e)} FY26E · ${fmtPct(segOm.grossMarginFy26e)} Gross Margin`,
          ),
          text("diagBody", "7.4-yr avg multi-year SLA duration"),
          text("diagBody", "Cell SoH digital twin & warranty lock"),
          text("diagLead", `Combined recurring: ${fmtM(recFy26)} (${fmtPct(recSharePct)})`, {
            color: "slateBlue",
          }),
          text("diagMuted", `Expands to ${fmtM(recFy28)} (${fmtPct(recShare28Pct)}) by FY28E`),
        ]),
      ),
    ],
  );

  // Tier 4: 5-stage economic value & cash-conversion ladder
  interface TierCard {
    readonly anchor?: string;
    readonly badge: string;
    readonly title: string;
    readonly line1: string;
    readonly line2: string;
    readonly footer: string;
    readonly fill: string;
    readonly accent: string;
    readonly border?: string;
    readonly strongBorder?: boolean;
  }

  const tierCards: readonly TierCard[] = [
    {
      badge: "01 · BACKLOG",
      title: "Contracted Demand",
      line1: `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      line2: `${backlogCoverX.toFixed(1)}x FY26E Cover`,
      footer: `+${COMPANY.backlogYoyPct.toFixed(0)}% YoY across 7 ISOs`,
      fill: "diagBlue",
      accent: "navy",
    },
    {
      badge: "02 · REVENUE",
      title: "Top-Line Scale",
      line1: `${fmtM(revFy26)} (+${fmtPct(revYoyPct)})`,
      line2: `Recurring ${fmtPct(recSharePct)}`,
      footer: `HW ${fmtM(hwFy26)} · Rec. ${fmtM(recFy26)}`,
      fill: "diagBlue",
      accent: "slateBlue",
    },
    {
      badge: "03 · GROSS PROFIT",
      title: "Mix-Driven Lift",
      line1: `${fmtM(gpFy26)} (${fmtPct(gmFy26Pct)})`,
      line2: `Rec. GP ${fmtPct(recGpSharePct)}`,
      footer: `GridOS ${fmtPct(segGridOs.grossMarginFy26e, 0)} vs LFP ${fmtPct(segLfp.grossMarginFy26e)}`,
      fill: "diagTeal",
      accent: "teal",
    },
    {
      badge: "04 · ADJ. EBITDA",
      title: "Operating Leverage",
      line1: `${fmtM(ebitdaFy26)} (${fmtPct(ebitdaMgnFy26Pct)})`,
      line2: `+${ebitdaLiftBps} bps YoY`,
      footer: `OpEx ${fmtM(opexFy26)} (${fmtPct(opexRevPct)} rev)`,
      fill: "diagSurface",
      accent: "ink",
      border: "diagRuleMid",
    },
    {
      anchor: "stage5",
      badge: "05 · FREE CASH FLOW",
      title: "Self-Funded Engine",
      line1: `${fmtM(fcfFy26)} (${fmtPct(fcfMgnPct)} Mgn)`,
      line2: `${fmtPct(fcfConvPct)} EBITDA Conv.`,
      footer: `Capex ${fmtM(capexFy26)} · Tax/WC ${fmtM(taxWcFy26)}`,
      fill: "diagTeal",
      accent: "teal",
      strongBorder: true,
    },
  ];

  const ladderChildren: FlexChildInput[] = [];
  for (let i = 0; i < tierCards.length; i += 1) {
    const c = tierCards[i];
    if (c === undefined) continue;
    ladderChildren.push(
      flex(
        i === tierCards.length - 1 ? 1.08 : 1,
        box(
          {
            ...(c.anchor !== undefined ? { anchor: c.anchor } : {}),
            fill: c.fill,
            stroke: cardStroke(
              c.accent,
              c.border ?? c.accent,
              c.strongBorder === true ? 1.3 : 0.9,
              2.8,
            ),
            padding: [4.5, 5.5],
            align: "stretch",
          },
          stack({ gap: 2.0, align: "stretch" }, [
            text("diagStageBadge", c.badge, { color: c.accent }),
            text("diagStageTitle", c.title),
            hRule({ weight: 0.6, color: "diagRuleLight" }),
            text("diagStageLine", c.line1),
            text("diagStageLine", c.line2, { color: c.accent }),
            text("diagStageFooter", c.footer),
          ]),
        ),
      ),
    );
    if (i < tierCards.length - 1) {
      ladderChildren.push(
        box(
          { width: 9, valign: "center" },
          hRule({ weight: 1.3, color: "ochre", endArrow: "triangle" }),
        ),
      );
    }
  }

  return diagram(
    {
      label: "p5-arch-diagram",
      connectors: [
        edge({
          from: port("supply", "right"),
          to: port("mfg", "left"),
          route: "straight",
          stroke: { weight: 1.4, color: "oxblood", style: "dotted" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -6.5 } },
            text("diagEdge", "Cells", { color: "oxblood" }),
          ),
        }),
        edge({
          from: port("mfg", "bottom"),
          to: port("core", "top"),
          route: "straight",
          stroke: { weight: 1.6, color: "navy" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.42 },
            portraitPill("Vertically integrated delivery", "paper", "navy", "navy"),
          ),
        }),
        edge({
          from: port("policy", "bottom", 0.35),
          to: port("core", "top", 0.88),
          route: elbowRoute(ratioBend(0.46)),
          stroke: { weight: 1.4, color: "oxblood", style: "dotted" },
          endArrow: "triangle",
          labels: connectorLabel(
            { segment: 1, at: 0.0, offset: { x: 48 } },
            portraitPill("< 8 ms spec & credit terms", "diagAmber", "ochre", "ochre"),
          ),
        }),
        edge({
          from: port("gridos", "top"),
          to: port("sync", "bottom"),
          route: "straight",
          stroke: { weight: 1.5, color: "teal", style: "dashed" },
        }),
        edge({
          from: port("sync", "top"),
          to: port("core", "top", 0.12),
          route: corridorRoute(14),
          stroke: { weight: 1.5, color: "teal", style: "dashed" },
          endArrow: "triangle",
        }),
        bus({
          from: port("core", "bottom"),
          bend: offsetBend(15),
          stroke: { weight: 1.6, color: "navy" },
          endArrow: "triangle",
          branches: [
            busBranch(
              port("gridos", "top", 0.8),
              connectorLabel({ at: 0.0 }, portraitPill("92% attach", "paper", "teal", "teal")),
            ),
            busBranch(
              port("fleet", "top", 0.5),
              connectorLabel(
                { at: 0.0 },
                portraitPill("345 kV grid interconnect", "paper", "navy", "navy"),
              ),
            ),
            busBranch(
              port("om", "top", 0.62),
              connectorLabel(
                { at: 0.0 },
                portraitPill("7.4-yr SLA term", "paper", "slateBlue", "slateBlue"),
              ),
            ),
          ],
        }),
        edge({
          from: port("om", "top", 0.21),
          to: port("core", "right", 0.28),
          route: "elbow",
          stroke: { weight: 1.4, color: "teal", style: "dashed" },
          endArrow: "triangle",
        }),
        edge({
          from: port("guardrails", "left", 0.72),
          to: port("core", "right", 0.72),
          route: "straight",
          stroke: { weight: 1.3, color: "oxblood", style: "dotted" },
          endArrow: "triangle",
        }),
        edge({
          from: port("om", "bottom"),
          to: port("stage5", "top"),
          route: "straight",
          stroke: { weight: 1.5, color: "slateBlue" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.42 },
            portraitPill("Recurring cash conversion", "diagBlue", "slateBlue", "slateBlue"),
          ),
        }),
      ],
    },
    box(
      { padding: [6, 6], align: "stretch", valign: "stretch" },
      stack({ gap: 0, align: "stretch" }, [
        legendBar,
        vSpacer(9),
        tier1,
        vSpacer(29),
        tier2,
        vSpacer(34),
        flex(1, tier3),
        box(
          {
            height: 25,
            align: "start",
            valign: "end",
            padding: { top: 0, right: 0, bottom: 4, left: 2 },
          },
          text("diagSection", "FY 2026E Economic Value Chain & Cash Conversion Ladder"),
        ),
        row({ gap: 1, valign: "stretch" }, ladderChildren),
      ]),
    ),
  );
}
