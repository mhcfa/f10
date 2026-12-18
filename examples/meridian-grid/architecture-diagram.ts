import {
  ANNUAL,
  COMPANY,
  FY26E_TAX_AND_WC_M,
  REGIONAL_MIX_FY26E,
  SCHEDULE_LINES,
  SEGMENTS,
} from "./data.ts";

const FONT = "Instrument Sans";

interface DiagramPalette {
  readonly canvas: string;
  readonly surface: string;
  readonly surfaceBlue: string;
  readonly surfaceTeal: string;
  readonly surfaceRed: string;
  readonly surfaceAmber: string;
  readonly ink: string;
  readonly body: string;
  readonly muted: string;
  readonly navy: string;
  readonly slate: string;
  readonly teal: string;
  readonly crimson: string;
  readonly amber: string;
  readonly ruleMid: string;
  readonly ruleLight: string;
}

const DECK_PALETTE: DiagramPalette = {
  canvas: "#FFFFFF",
  surface: "#F5F7FA",
  surfaceBlue: "#EEF4FA",
  surfaceTeal: "#ECF6F5",
  surfaceRed: "#FDF2F1",
  surfaceAmber: "#FDF6EE",
  ink: "#171717",
  body: "#262626",
  muted: "#646B73",
  navy: "#00356B",
  slate: "#0F4D92",
  teal: "#17786C",
  crimson: "#C0392B",
  amber: "#C46A1B",
  ruleMid: "#C5CBD3",
  ruleLight: "#E2E6EC",
};

const TEARSHEET_PALETTE: DiagramPalette = {
  canvas: "#FCFBF8",
  surface: "#F4F0E8",
  surfaceBlue: "#EDF3F8",
  surfaceTeal: "#ECF5F4",
  surfaceRed: "#FAF1F0",
  surfaceAmber: "#FAF4E8",
  ink: "#1A1917",
  body: "#2B2926",
  muted: "#6B655D",
  navy: "#0E2A47",
  slate: "#2A5B84",
  teal: "#1B6B63",
  crimson: "#8F2D2A",
  amber: "#9C641C",
  ruleMid: "#B8B0A2",
  ruleLight: "#DED8CC",
};

function esc(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&apos;");
}

function svgText(
  x: number,
  y: number,
  content: string,
  opts: {
    readonly size: number;
    readonly weight?: 400 | 500 | 600 | 700;
    readonly fill: string;
    readonly anchor?: "start" | "middle" | "end";
    readonly letterSpacing?: number;
  },
): string {
  const w = opts.weight ?? 400;
  const anchor = opts.anchor ?? "start";
  const ls = opts.letterSpacing !== undefined ? ` letter-spacing="${opts.letterSpacing}"` : "";
  return `<text x="${x}" y="${y}" font-family="${FONT}" font-size="${opts.size}" font-weight="${w}" fill="${opts.fill}" text-anchor="${anchor}"${ls}>${esc(content)}</text>`;
}

function arrowHead(
  tipX: number,
  tipY: number,
  dir: "up" | "down" | "left" | "right",
  fill: string,
  size = 6,
): string {
  const half = size * 0.6;
  let pts: string;
  if (dir === "down") {
    pts = `${tipX},${tipY} ${tipX - half},${tipY - size} ${tipX + half},${tipY - size}`;
  } else if (dir === "up") {
    pts = `${tipX},${tipY} ${tipX - half},${tipY + size} ${tipX + half},${tipY + size}`;
  } else if (dir === "right") {
    pts = `${tipX},${tipY} ${tipX - size},${tipY - half} ${tipX - size},${tipY + half}`;
  } else {
    pts = `${tipX},${tipY} ${tipX + size},${tipY - half} ${tipX + size},${tipY + half}`;
  }
  return `<polygon points="${pts}" fill="${fill}" />`;
}

function nodeBox(
  x: number,
  y: number,
  w: number,
  h: number,
  opts: {
    readonly fill: string;
    readonly stroke: string;
    readonly strokeWidth?: number;
    readonly topBarColor?: string;
    readonly leftBarColor?: string;
    readonly dash?: string;
  },
): string {
  const sw = opts.strokeWidth ?? 1.25;
  const dashAttr = opts.dash !== undefined ? ` stroke-dasharray="${opts.dash}"` : "";
  const parts = [
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${opts.fill}" stroke="${opts.stroke}" stroke-width="${sw}"${dashAttr} />`,
  ];
  if (opts.topBarColor !== undefined) {
    parts.push(`<rect x="${x}" y="${y}" width="${w}" height="4" fill="${opts.topBarColor}" />`);
  }
  if (opts.leftBarColor !== undefined) {
    parts.push(`<rect x="${x}" y="${y}" width="3.5" height="${h}" fill="${opts.leftBarColor}" />`);
  }
  return parts.join("");
}

function tagBox(
  cx: number,
  cy: number,
  w: number,
  h: number,
  label: string,
  opts: {
    readonly fill: string;
    readonly stroke: string;
    readonly textColor: string;
    readonly fontSize?: number;
  },
): string {
  const x = cx - w / 2;
  const y = cy - h / 2;
  const fs = opts.fontSize ?? 8.8;
  return [
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${opts.fill}" stroke="${opts.stroke}" stroke-width="0.9" />`,
    svgText(cx, cy + fs * 0.35, label, {
      size: fs,
      weight: 600,
      fill: opts.textColor,
      anchor: "middle",
    }),
  ].join("");
}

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
const backlogCoverX = (COMPANY.backlogB * 1000) / revFy26;

const regNa = REGIONAL_MIX_FY26E[0];
const regEu = REGIONAL_MIX_FY26E[1];
const regApac = REGIONAL_MIX_FY26E[2];

const fmtM = (n: number): string => `$${Math.round(n).toLocaleString("en-US")}M`;
const fmtPct = (n: number, d = 1): string => `${n.toFixed(d)}%`;

/**
 * Generates a 16:9 landscape programmatic SVG schematic (`960x340`) for Deck Page 19,
 * mapping Meridian's upstream supply/manufacturing, integrated hardware-edge core,
 * GridOS/O&M closed loop, global utility fleet, and 5-stage FY26E cash-conversion ladder.
 */
export function buildMeridianLandscapeDiagramSvg(): string {
  const C = DECK_PALETTE;
  const W = 960;
  const H = 340;
  const parts: string[] = [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}">`,
    `<rect x="0" y="0" width="${W}" height="${H}" fill="${C.canvas}" />`,
  ];

  // ===========================================================================
  // 0. TOP LEGEND BAR (y = 4..28)
  // ===========================================================================
  parts.push(
    `<rect x="6" y="4" width="948" height="24" fill="${C.surface}" stroke="${C.ruleLight}" stroke-width="0.9" />`,
    // 1. Power & Grid Control
    `<line x1="20" y1="16" x2="44" y2="16" stroke="${C.navy}" stroke-width="2" />`,
    arrowHead(48, 16, "right", C.navy, 5),
    svgText(55, 19.5, "1. Power & Grid Control Flow", {
      size: 9.2,
      weight: 600,
      fill: C.navy,
    }),
    // 2. GridOS Data & Telemetry
    `<line x1="242" y1="16" x2="266" y2="16" stroke="${C.teal}" stroke-width="2" stroke-dasharray="5,3" />`,
    arrowHead(270, 16, "right", C.teal, 5),
    svgText(277, 19.5, "2. GridOS Software & Telemetry Loop", {
      size: 9.2,
      weight: 600,
      fill: C.teal,
    }),
    // 3. Commercial & Cash Flow
    `<line x1="510" y1="16" x2="534" y2="16" stroke="${C.slate}" stroke-width="2" />`,
    arrowHead(538, 16, "right", C.slate, 5),
    svgText(545, 19.5, "3. Recurring Attach & Cash Conversion", {
      size: 9.2,
      weight: 600,
      fill: C.slate,
    }),
    // 4. Supply & Policy Constraints
    `<line x1="758" y1="16" x2="782" y2="16" stroke="${C.crimson}" stroke-width="2" stroke-dasharray="3,2.5" />`,
    arrowHead(786, 16, "right", C.crimson, 5),
    svgText(793, 19.5, "4. Supply, Queue & Policy Risks", {
      size: 9.2,
      weight: 600,
      fill: C.crimson,
    }),
  );

  // ===========================================================================
  // 1. UPPER FEEDBACK CORRIDOR: GridOS Cloud -> Edge Controller (y = 42)
  // ===========================================================================
  parts.push(
    `<polyline points="614,56 614,42 358,42 358,52" fill="none" stroke="${C.teal}" stroke-width="1.8" stroke-dasharray="5,3" />`,
    arrowHead(358, 56, "down", C.teal, 5.5),
    tagBox(486, 42, 186, 15, "TLS 250 ms sync · 5-min LMP dispatch", {
      fill: C.surfaceTeal,
      stroke: C.teal,
      textColor: C.teal,
      fontSize: 8.2,
    }),
  );

  // ===========================================================================
  // 2. COLUMN 1: UPSTREAM SUPPLY, MANUFACTURING & POLICY (x = 6..204)
  // ===========================================================================
  // Node 1A: Cell & SiC Supply
  parts.push(
    nodeBox(6, 56, 198, 86, {
      fill: C.surfaceRed,
      stroke: C.crimson,
      strokeWidth: 1.2,
      topBarColor: C.crimson,
    }),
    svgText(16, 75, "LFP Cell & SiC Supply Chain", { size: 10.2, weight: 700, fill: C.crimson }),
    svgText(16, 92, "Top-2 LFP cells: 64% of FY26E vol.", { size: 8.8, weight: 600, fill: C.ink }),
    svgText(16, 106, "Pass-through clauses protect $/kWh", { size: 8.6, fill: C.body }),
    svgText(16, 120, "3rd domestic qual. targeted Q2 2027", { size: 8.6, fill: C.body }),
    svgText(16, 134, "Constraint: supplier concentration", {
      size: 8.2,
      weight: 600,
      fill: C.crimson,
    }),
  );

  // Node 1B: Manufacturing & Policy
  parts.push(
    nodeBox(6, 150, 198, 90, {
      fill: C.surface,
      stroke: C.navy,
      strokeWidth: 1.2,
      topBarColor: C.navy,
    }),
    svgText(16, 169, "Manufacturing & Policy Base", { size: 10.2, weight: 700, fill: C.navy }),
    svgText(16, 186, "Houston & Rotterdam: 84% Q3 util.", { size: 8.8, weight: 600, fill: C.ink }),
    svgText(16, 200, "Peak capex behind (-$84M/-$42M)", { size: 8.6, fill: C.body }),
    svgText(16, 214, "Domestic credits modeled thru FY29", { size: 8.6, fill: C.body }),
    svgText(16, 229, "Early repeal sensitivity: ~$18/sh", {
      size: 8.3,
      weight: 600,
      fill: C.crimson,
    }),
  );

  // Connectors Col 1 -> Col 2 (x = 204..240)
  parts.push(
    `<line x1="204" y1="99" x2="234" y2="99" stroke="${C.crimson}" stroke-width="1.8" stroke-dasharray="3,2.5" />`,
    arrowHead(240, 99, "right", C.crimson, 5.5),
    svgText(220, 92, "Cells", { size: 7.8, weight: 600, fill: C.crimson, anchor: "middle" }),
    `<line x1="204" y1="195" x2="234" y2="195" stroke="${C.navy}" stroke-width="1.8" />`,
    arrowHead(240, 195, "right", C.navy, 5.5),
    svgText(220, 188, "Lines", { size: 7.8, weight: 600, fill: C.navy, anchor: "middle" }),
  );

  // ===========================================================================
  // 3. COLUMN 2: CENTRAL HARDWARE & EDGE CORE (x = 240..476)
  // ===========================================================================
  parts.push(
    nodeBox(240, 56, 236, 184, {
      fill: C.canvas,
      stroke: C.navy,
      strokeWidth: 1.8,
      topBarColor: C.navy,
    }),
    svgText(252, 76, "Vertically Integrated Edge Core", { size: 11, weight: 700, fill: C.navy }),
    svgText(
      252,
      91,
      `Hardware: ${fmtM(hwFy26)} (${fmtPct(hwSharePct)} rev · ${fmtPct(hwGmPct)} GM)`,
      { size: 8.6, weight: 600, fill: C.muted },
    ),
    `<line x1="252" y1="98" x2="464" y2="98" stroke="${C.ruleLight}" stroke-width="0.9" />`,
    // Sub-block A: Storage Systems (LFP)
    nodeBox(252, 104, 212, 38, {
      fill: C.surfaceBlue,
      stroke: C.ruleLight,
      strokeWidth: 0.8,
      leftBarColor: C.navy,
    }),
    svgText(262, 119, `Storage Systems (LFP)  ·  ${fmtM(segLfp.fy26e)}`, {
      size: 9.0,
      weight: 700,
      fill: C.ink,
    }),
    svgText(262, 134, `${fmtPct(segLfp.grossMarginFy26e)} GM · 5.0 MWh liquid-cooled blocks`, {
      size: 8.2,
      fill: C.body,
    }),
    // Sub-block B: Power Electronics (SiC)
    nodeBox(252, 148, 212, 38, {
      fill: C.surfaceBlue,
      stroke: C.ruleLight,
      strokeWidth: 0.8,
      leftBarColor: C.slate,
    }),
    svgText(262, 163, `Power Electronics (SiC)  ·  ${fmtM(segSic.fy26e)}`, {
      size: 9.0,
      weight: 700,
      fill: C.ink,
    }),
    svgText(262, 178, `${fmtPct(segSic.grossMarginFy26e)} GM · 98.7% peak · 4.2 MVA inverters`, {
      size: 8.2,
      fill: C.body,
    }),
    // Sub-block C: Autonomous Edge Controller
    nodeBox(252, 192, 212, 38, {
      fill: C.surfaceTeal,
      stroke: C.teal,
      strokeWidth: 0.8,
      leftBarColor: C.teal,
    }),
    svgText(262, 207, "Edge Site Controller  ·  < 8 ms Inertia", {
      size: 9.0,
      weight: 700,
      fill: C.teal,
    }),
    svgText(262, 222, "Autonomous droop for ERCOT & ENTSO-E", { size: 8.2, fill: C.body }),
  );

  // Connectors Col 2 -> Col 3 (x = 476..516)
  parts.push(
    `<line x1="476" y1="104" x2="510" y2="104" stroke="${C.teal}" stroke-width="1.8" stroke-dasharray="5,3" />`,
    arrowHead(516, 104, "right", C.teal, 5.5),
    svgText(495, 97, "92%", { size: 8.0, weight: 700, fill: C.teal, anchor: "middle" }),
    svgText(495, 116, "attach", { size: 7.5, fill: C.muted, anchor: "middle" }),
    `<line x1="476" y1="196" x2="510" y2="196" stroke="${C.slate}" stroke-width="1.8" />`,
    arrowHead(516, 196, "right", C.slate, 5.5),
    svgText(495, 189, "SoH", { size: 7.8, weight: 600, fill: C.slate, anchor: "middle" }),
  );

  // ===========================================================================
  // 4. COLUMN 3: RECURRING SOFTWARE & O&M LAYER (x = 516..716)
  // ===========================================================================
  // Node 3A: GridOS Software & Telemetry
  parts.push(
    nodeBox(516, 56, 200, 94, {
      fill: C.surfaceTeal,
      stroke: C.teal,
      strokeWidth: 1.5,
      topBarColor: C.teal,
    }),
    svgText(526, 76, "GridOS Software & Telemetry", { size: 10.2, weight: 700, fill: C.teal }),
    svgText(
      526,
      93,
      `${fmtM(COMPANY.gridOsArrM)} ARR  ·  ${fmtPct(segGridOs.grossMarginFy26e)} GM`,
      {
        size: 9.2,
        weight: 700,
        fill: C.ink,
      },
    ),
    svgText(526, 109, `${COMPANY.gridOsNdrPct}% NDR · 92% new-unit attach`, {
      size: 8.6,
      fill: C.body,
    }),
    svgText(526, 123, "5-min LMP bidding & fleet telemetry", { size: 8.6, fill: C.body }),
    svgText(526, 138, `Recurring: ${fmtM(recFy26)} (${fmtPct(recSharePct)} rev)`, {
      size: 8.4,
      weight: 600,
      fill: C.teal,
    }),
  );

  // Vertical telemetry bridge 3B -> 3A
  parts.push(
    `<line x1="616" y1="158" x2="616" y2="152" stroke="${C.teal}" stroke-width="1.5" stroke-dasharray="3,2" />`,
  );

  // Node 3B: Lifecycle O&M & Digital Twin
  parts.push(
    nodeBox(516, 158, 200, 82, {
      fill: C.surface,
      stroke: C.slate,
      strokeWidth: 1.2,
      topBarColor: C.slate,
    }),
    svgText(526, 177, "Lifecycle O&M & Digital Twin", { size: 10.1, weight: 700, fill: C.slate }),
    svgText(526, 194, `${fmtM(segOm.fy26e)} FY26E  ·  ${fmtPct(segOm.grossMarginFy26e)} GM`, {
      size: 9.0,
      weight: 700,
      fill: C.ink,
    }),
    svgText(526, 209, "7.4-yr avg recurring service duration", { size: 8.6, fill: C.body }),
    svgText(526, 224, `Scales recurring to ${fmtPct(recShare28Pct)} by FY28E`, {
      size: 8.4,
      fill: C.muted,
    }),
  );

  // Connectors Col 3 -> Col 4 (x = 716..752)
  parts.push(
    `<line x1="716" y1="104" x2="746" y2="104" stroke="${C.teal}" stroke-width="1.8" stroke-dasharray="5,3" />`,
    arrowHead(752, 104, "right", C.teal, 5.5),
    svgText(733, 97, "Bids", { size: 7.8, weight: 600, fill: C.teal, anchor: "middle" }),
    `<line x1="716" y1="196" x2="746" y2="196" stroke="${C.slate}" stroke-width="1.8" />`,
    arrowHead(752, 196, "right", C.slate, 5.5),
    svgText(733, 189, "SLAs", { size: 7.8, weight: 600, fill: C.slate, anchor: "middle" }),
  );

  // ===========================================================================
  // 5. COLUMN 4: GLOBAL UTILITY FLEET & ISO INTERCONNECT (x = 752..954)
  // ===========================================================================
  parts.push(
    nodeBox(752, 56, 202, 184, {
      fill: C.canvas,
      stroke: C.navy,
      strokeWidth: 1.6,
      topBarColor: C.teal,
    }),
    svgText(762, 76, "Utility Interconnect & Fleet", { size: 10.4, weight: 700, fill: C.navy }),
    svgText(762, 92, `${COMPANY.deployedSites} Sites · ${fmtPct(COMPANY.availabilityPct)} Uptime`, {
      size: 9.0,
      weight: 700,
      fill: C.teal,
    }),
    svgText(
      762,
      107,
      `$${COMPANY.backlogB.toFixed(1)}B Backlog (${COMPANY.backlogGwh.toFixed(1)} GWh, +${COMPANY.backlogYoyPct.toFixed(0)}%)`,
      { size: 8.6, weight: 600, fill: C.ink },
    ),
    `<line x1="762" y1="115" x2="944" y2="115" stroke="${C.ruleLight}" stroke-width="0.9" />`,
    svgText(
      762,
      130,
      `NA: ${fmtM(regNa.revM)} (${fmtPct(regNa.sharePct, 0)}) · ${regNa.backlogGwh.toFixed(1)} GWh`,
      {
        size: 8.5,
        weight: 600,
        fill: C.ink,
      },
    ),
    svgText(762, 143, "ERCOT · CAISO · PJM", { size: 8.0, fill: C.muted }),
    svgText(
      762,
      159,
      `EU/UK: ${fmtM(regEu.revM)} (${fmtPct(regEu.sharePct, 0)}) · ${regEu.backlogGwh.toFixed(1)} GWh`,
      {
        size: 8.5,
        weight: 600,
        fill: C.ink,
      },
    ),
    svgText(762, 172, "ENTSO-E · National Grid", { size: 8.0, fill: C.muted }),
    svgText(
      762,
      188,
      `APAC: ${fmtM(regApac.revM)} (${fmtPct(regApac.sharePct, 0)}) · ${regApac.backlogGwh.toFixed(1)} GWh`,
      {
        size: 8.5,
        weight: 600,
        fill: C.ink,
      },
    ),
    svgText(762, 200, "NEM (AU) · JEPX (JP)", { size: 8.0, fill: C.muted }),
    nodeBox(762, 209, 182, 22, {
      fill: C.surfaceRed,
      stroke: C.crimson,
      strokeWidth: 0.8,
      dash: "3,2",
    }),
    svgText(853, 223, "Queue Risk: 2–3Q deferral", {
      size: 8.2,
      weight: 600,
      fill: C.crimson,
      anchor: "middle",
    }),
  );

  // ===========================================================================
  // 6. DEDICATED POWER INTERCONNECT BUS (y = 240..264): Core -> Utility Fleet
  // ===========================================================================
  parts.push(
    `<polyline points="358,240 358,255 853,255 853,245" fill="none" stroke="${C.navy}" stroke-width="2" />`,
    arrowHead(853, 240, "up", C.navy, 5.5),
    tagBox(616, 255, 246, 15, "345 kV Step-Up Substation & Bidirectional AC/DC Bus", {
      fill: C.canvas,
      stroke: C.navy,
      textColor: C.navy,
      fontSize: 8.2,
    }),
  );

  // ===========================================================================
  // 7. BOTTOM 5-STAGE VALUE & CASH CONVERSION LADDER (y = 272..334)
  // ===========================================================================
  interface LadderStage {
    readonly x: number;
    readonly w: number;
    readonly kicker: string;
    readonly metric: string;
    readonly detail: string;
    readonly fill: string;
    readonly border: string;
    readonly accent: string;
    readonly strongBorder?: boolean;
  }

  const stages: readonly LadderStage[] = [
    {
      x: 6,
      w: 175,
      kicker: "01 · CONTRACTED BACKLOG",
      metric: `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      detail: `${backlogCoverX.toFixed(1)}x FY26E revenue coverage`,
      fill: C.surfaceBlue,
      border: C.navy,
      accent: C.navy,
    },
    {
      x: 199,
      w: 175,
      kicker: "02 · FY26E REVENUE",
      metric: `${fmtM(revFy26)} (+${fmtPct(revYoyPct)})`,
      detail: `HW ${fmtPct(hwSharePct)} · Recurring ${fmtPct(recSharePct)}`,
      fill: C.surfaceBlue,
      border: C.slate,
      accent: C.slate,
    },
    {
      x: 392,
      w: 175,
      kicker: "03 · GROSS PROFIT",
      metric: `${fmtM(gpFy26)} (${fmtPct(gmFy26Pct)} GM)`,
      detail: `Recurring drives ${fmtPct(recGpSharePct)} of GP`,
      fill: C.surfaceTeal,
      border: C.teal,
      accent: C.teal,
    },
    {
      x: 585,
      w: 175,
      kicker: "04 · ADJ. EBITDA",
      metric: `${fmtM(ebitdaFy26)} (${fmtPct(ebitdaMgnFy26Pct)})`,
      detail: `+${ebitdaLiftBps} bps YoY · OpEx ${fmtM(opexFy26)}`,
      fill: C.surface,
      border: C.ruleMid,
      accent: C.ink,
    },
    {
      x: 778,
      w: 176,
      kicker: "05 · SELF-FUNDED FCF",
      metric: `${fmtM(fcfFy26)} (${fmtPct(fcfMgnPct)})`,
      detail: `${fmtPct(fcfConvPct)} conv. · Capex ${fmtM(capexFy26)}`,
      fill: C.surfaceTeal,
      border: C.teal,
      accent: C.teal,
      strongBorder: true,
    },
  ];

  for (let i = 0; i < stages.length; i += 1) {
    const s = stages[i];
    if (s === undefined) continue;
    parts.push(
      nodeBox(s.x, 272, s.w, 62, {
        fill: s.fill,
        stroke: s.border,
        strokeWidth: s.strongBorder === true ? 1.7 : 1.15,
        topBarColor: s.accent,
      }),
      svgText(s.x + 9, 290, s.kicker, {
        size: 7.8,
        weight: 700,
        fill: s.accent,
        letterSpacing: 0.4,
      }),
      svgText(s.x + 9, 308, s.metric, {
        size: 10.6,
        weight: 700,
        fill: C.ink,
      }),
      svgText(s.x + 9, 324, s.detail, {
        size: 8.2,
        fill: C.muted,
      }),
    );
    if (i < stages.length - 1) {
      const next = stages[i + 1];
      if (next !== undefined) {
        const ax1 = s.x + s.w + 2;
        const ax2 = next.x - 2;
        const midY = 303;
        parts.push(
          `<line x1="${ax1}" y1="${midY}" x2="${ax2 - 4}" y2="${midY}" stroke="${C.slate}" stroke-width="1.7" />`,
          arrowHead(ax2, midY, "right", C.slate, 5.5),
        );
      }
    }
  }

  parts.push("</svg>");
  return parts.join("");
}

/**
 * Generates a US Letter portrait programmatic SVG schematic (`880x612`) for Tearsheet Page 5,
 * modeled on multi-layer institutional credit/platform schematics with four orthogonal flow tracks,
 * crossing halos, three commercial silos, and a 5-stage economic value ladder.
 */
export function buildMeridianPortraitDiagramSvg(): string {
  const C = TEARSHEET_PALETTE;
  const W = 880;
  const H = 612;
  const parts: string[] = [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}">`,
    `<rect x="0" y="0" width="${W}" height="${H}" fill="${C.canvas}" />`,
  ];

  // ===========================================================================
  // 0. TOP LEGEND BAR (y = 6..36)
  // ===========================================================================
  parts.push(
    `<rect x="12" y="6" width="856" height="30" fill="${C.surface}" stroke="${C.ruleLight}" stroke-width="1" />`,
    // 1. Power & Control
    `<line x1="26" y1="21" x2="52" y2="21" stroke="${C.navy}" stroke-width="2.2" />`,
    arrowHead(56, 21, "right", C.navy, 5.5),
    svgText(63, 25, "1. Power & Grid Control", { size: 10.6, weight: 700, fill: C.navy }),
    // 2. GridOS Software Loop
    `<line x1="224" y1="21" x2="250" y2="21" stroke="${C.teal}" stroke-width="2.2" stroke-dasharray="5,3" />`,
    arrowHead(254, 21, "right", C.teal, 5.5),
    svgText(261, 25, "2. GridOS Telemetry Loop", { size: 10.6, weight: 700, fill: C.teal }),
    // 3. Commercial & Cash Flow
    `<line x1="436" y1="21" x2="462" y2="21" stroke="${C.slate}" stroke-width="2.2" />`,
    arrowHead(466, 21, "right", C.slate, 5.5),
    svgText(473, 25, "3. Recurring & Cash Flow", { size: 10.6, weight: 700, fill: C.slate }),
    // 4. Risk Constraints
    `<line x1="646" y1="21" x2="672" y2="21" stroke="${C.crimson}" stroke-width="2.2" stroke-dasharray="3,2.5" />`,
    arrowHead(676, 21, "right", C.crimson, 5.5),
    svgText(683, 25, "4. Supply & Queue Risks", { size: 10.6, weight: 700, fill: C.crimson }),
  );

  // ===========================================================================
  // 1. TIER 1: SUPPLY CHAIN, MANUFACTURING & POLICY (y = 50..128)
  // ===========================================================================
  // Box 1A: LFP Cell & SiC Supply
  parts.push(
    nodeBox(12, 50, 246, 78, {
      fill: C.surfaceRed,
      stroke: C.crimson,
      strokeWidth: 1.5,
      topBarColor: C.crimson,
    }),
    svgText(24, 71, "LFP Cell & SiC Supply Chain", { size: 11.8, weight: 700, fill: C.crimson }),
    svgText(24, 90, "Top-2 LFP suppliers = 64% of FY26E vol.", {
      size: 10.2,
      weight: 600,
      fill: C.ink,
    }),
    svgText(24, 108, "Pass-through clauses · 3rd qual. Q2 2027", { size: 10.0, fill: C.body }),
  );

  // Arrow 1A -> 1B
  parts.push(
    `<line x1="258" y1="89" x2="292" y2="89" stroke="${C.crimson}" stroke-width="2.0" stroke-dasharray="3,2.5" />`,
    arrowHead(298, 89, "right", C.crimson, 6),
    svgText(276, 80, "Cells", { size: 9.2, weight: 700, fill: C.crimson, anchor: "middle" }),
  );

  // Box 1B: Manufacturing Lines
  parts.push(
    nodeBox(298, 50, 272, 78, {
      fill: C.surfaceBlue,
      stroke: C.navy,
      strokeWidth: 1.7,
      topBarColor: C.navy,
    }),
    svgText(310, 71, "Gigafactory Lines (US & EU)", { size: 11.8, weight: 700, fill: C.navy }),
    svgText(310, 90, "Houston & Rotterdam: 84% Q3 2026 util.", {
      size: 10.2,
      weight: 600,
      fill: C.ink,
    }),
    svgText(310, 108, "Peak capex completed · modular LFP/SiC", { size: 10.0, fill: C.body }),
  );

  // Box 1C: Policy & Grid Standards
  parts.push(
    nodeBox(600, 50, 268, 78, {
      fill: C.surfaceAmber,
      stroke: C.amber,
      strokeWidth: 1.5,
      topBarColor: C.amber,
    }),
    svgText(612, 71, "Grid Standards & Policy Credits", { size: 11.8, weight: 700, fill: C.amber }),
    svgText(612, 90, "ERCOT / ENTSO-E < 8 ms inertia rules", {
      size: 10.2,
      weight: 600,
      fill: C.ink,
    }),
    svgText(612, 108, "Credits thru FY29 · repeal risk ~$18/sh", {
      size: 10.0,
      weight: 600,
      fill: C.crimson,
    }),
  );

  // ===========================================================================
  // 2. TIER 2: CENTRAL PLATFORM HUB + SIDE CALLOUTS (y = 172..276)
  // ===========================================================================
  // Arrow 1B -> 2A (Assembly)
  parts.push(
    `<line x1="426" y1="128" x2="426" y2="166" stroke="${C.navy}" stroke-width="2.2" />`,
    arrowHead(426, 172, "down", C.navy, 6.5),
    tagBox(426, 150, 188, 18, "Vertically integrated delivery", {
      fill: C.canvas,
      stroke: C.navy,
      textColor: C.navy,
      fontSize: 9.4,
    }),
  );

  // Arrow 1C -> 2A (Grid standards / policy)
  parts.push(
    `<polyline points="680,128 680,150 582,150 582,166" fill="none" stroke="${C.crimson}" stroke-width="1.9" stroke-dasharray="3,2.5" />`,
    arrowHead(582, 172, "down", C.crimson, 6),
    tagBox(718, 150, 166, 18, "< 8 ms spec & credit terms", {
      fill: C.surfaceAmber,
      stroke: C.amber,
      textColor: C.amber,
      fontSize: 9.2,
    }),
  );

  // Box 2A: Central Hardware & Edge Core (x = 216..636, y = 172..276)
  parts.push(
    nodeBox(216, 172, 420, 104, {
      fill: C.canvas,
      stroke: C.navy,
      strokeWidth: 2.2,
      topBarColor: C.navy,
    }),
    svgText(230, 196, "Meridian Vertically Integrated Hardware & Edge Core", {
      size: 12.6,
      weight: 700,
      fill: C.navy,
    }),
    svgText(
      230,
      216,
      `Hardware Subtotal: ${fmtM(hwFy26)} (${fmtPct(hwSharePct)} rev · ${fmtPct(hwGmPct)} blended GM)`,
      { size: 10.5, weight: 600, fill: C.ink },
    ),
    svgText(
      230,
      236,
      `LFP Storage ${fmtM(segLfp.fy26e)} (${fmtPct(segLfp.grossMarginFy26e)} GM) · SiC Inverters ${fmtM(segSic.fy26e)} (${fmtPct(segSic.grossMarginFy26e)} GM)`,
      { size: 10.3, fill: C.body },
    ),
    svgText(
      230,
      256,
      `Autonomous Edge Controller (< 8 ms droop) · Backlog $${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      { size: 10.2, weight: 600, fill: C.teal },
    ),
  );

  // Left Corridor + Callout 2L: GridOS Closed-Loop Feedback (x = 12..194, y = 176..272)
  parts.push(
    `<polyline points="84,334 84,150 248,150 248,166" fill="none" stroke="${C.teal}" stroke-width="2.1" stroke-dasharray="5,3" />`,
    arrowHead(248, 172, "down", C.teal, 6),
    nodeBox(12, 176, 182, 96, {
      fill: C.surfaceTeal,
      stroke: C.teal,
      strokeWidth: 1.4,
      dash: "5,3",
    }),
    svgText(23, 196, "GridOS Closed-Loop Sync", { size: 11.0, weight: 700, fill: C.teal }),
    svgText(23, 215, "TLS 250 ms edge telemetry", { size: 10.0, fill: C.ink }),
    svgText(23, 233, "5-min LMP co-optimization", { size: 10.0, fill: C.body }),
    svgText(23, 251, `92% attach · ${COMPANY.gridOsNdrPct}% NDR`, {
      size: 10.2,
      weight: 700,
      fill: C.teal,
    }),
  );

  // Right Callout 2R: Balance Sheet & Risk Buffer (x = 688..868, y = 176..272)
  parts.push(
    nodeBox(688, 176, 180, 96, {
      fill: C.surfaceRed,
      stroke: C.crimson,
      strokeWidth: 1.4,
      dash: "3,2.5",
    }),
    svgText(699, 196, "Underwriting Guardrails", { size: 11.0, weight: 700, fill: C.crimson }),
    svgText(699, 215, `Net cash cushion: ${fmtM(COMPANY.netCashM)}`, {
      size: 10.0,
      weight: 600,
      fill: C.ink,
    }),
    svgText(699, 233, "2–3Q queue deferral buffer", { size: 10.0, fill: C.body }),
    svgText(699, 251, `Capex ${fmtM(capexFy26)} · Tax/WC ${fmtM(taxWcFy26)}`, {
      size: 9.8,
      fill: C.muted,
    }),
  );

  // ===========================================================================
  // 3. DELIVERY BUS (Core -> 3 Commercial/Operating Silos) + TELEMETRY RETURN
  // ===========================================================================
  // Crossing halo + SoH return corridor from O&M to HoldCo at x = 662 (enters at y = 204)
  // Plus dotted crimson guardrail link from Right Callout 2R -> HoldCo at y = 248
  parts.push(
    `<line x1="426" y1="276" x2="426" y2="304" stroke="${C.navy}" stroke-width="2.1" />`,
    `<line x1="168" y1="304" x2="736" y2="304" stroke="${C.navy}" stroke-width="2.1" />`,
    // Branch left to GridOS (x = 168)
    `<line x1="168" y1="304" x2="168" y2="328" stroke="${C.navy}" stroke-width="2.1" />`,
    arrowHead(168, 334, "down", C.navy, 6.5),
    // Branch center to Utility Fleet (x = 440)
    `<line x1="440" y1="304" x2="440" y2="328" stroke="${C.navy}" stroke-width="2.1" />`,
    arrowHead(440, 334, "down", C.navy, 6.5),
    // Branch right to Lifecycle O&M (x = 736)
    `<line x1="736" y1="304" x2="736" y2="328" stroke="${C.navy}" stroke-width="2.1" />`,
    arrowHead(736, 334, "down", C.navy, 6.5),
    // Crossing halo + SoH return corridor from O&M to HoldCo at x = 662
    `<rect x="657" y="299" width="10" height="10" fill="${C.canvas}" />`,
    `<polyline points="662,334 662,204 642,204" fill="none" stroke="${C.teal}" stroke-width="1.9" stroke-dasharray="5,3" />`,
    arrowHead(636, 204, "left", C.teal, 6),
    // Dotted crimson guardrail link from 2R -> HoldCo at y = 248 (with crossing halo at x = 662)
    `<rect x="657" y="243" width="10" height="10" fill="${C.canvas}" />`,
    `<line x1="688" y1="248" x2="642" y2="248" stroke="${C.crimson}" stroke-width="1.7" stroke-dasharray="3,2.5" />`,
    arrowHead(636, 248, "left", C.crimson, 5.5),
    // Branch labels on bus
    tagBox(238, 304, 88, 17, "92% attach", {
      fill: C.canvas,
      stroke: C.teal,
      textColor: C.teal,
      fontSize: 9.2,
    }),
    tagBox(440, 304, 146, 17, "345 kV grid interconnect", {
      fill: C.canvas,
      stroke: C.navy,
      textColor: C.navy,
      fontSize: 9.2,
    }),
    tagBox(736, 304, 104, 17, "7.4-yr SLA term", {
      fill: C.canvas,
      stroke: C.slate,
      textColor: C.slate,
      fontSize: 9.2,
    }),
  );

  // ===========================================================================
  // 4. TIER 3: THREE COMMERCIAL & OPERATING SILOS (y = 334..462)
  // ===========================================================================
  // Silo 3A: GridOS Software & Telemetry (x = 12..276)
  parts.push(
    nodeBox(12, 334, 264, 128, {
      fill: C.surfaceTeal,
      stroke: C.teal,
      strokeWidth: 1.7,
      topBarColor: C.teal,
    }),
    svgText(24, 357, "GridOS Software & Telemetry", { size: 11.8, weight: 700, fill: C.teal }),
    svgText(
      24,
      376,
      `${fmtM(COMPANY.gridOsArrM)} ARR  ·  ${fmtPct(segGridOs.grossMarginFy26e)} Gross Margin`,
      {
        size: 10.4,
        weight: 700,
        fill: C.ink,
      },
    ),
    svgText(24, 394, `${COMPANY.gridOsNdrPct}% NDR · 92% FY26E attach rate`, {
      size: 10.2,
      fill: C.body,
    }),
    svgText(24, 412, "5-min LMP co-optimization & bidding", { size: 10.2, fill: C.body }),
    svgText(24, 430, "Scales 5.1x from $58M (FY24) to $294M", { size: 10.1, fill: C.body }),
    svgText(24, 449, "Generates 2.1x its rev weight in GP", {
      size: 9.8,
      weight: 700,
      fill: C.teal,
    }),
  );

  // Silo 3B: Global Utility Fleet & 7 ISO Markets (x = 294..586)
  parts.push(
    nodeBox(294, 334, 292, 128, {
      fill: C.canvas,
      stroke: C.navy,
      strokeWidth: 1.7,
      topBarColor: C.navy,
    }),
    svgText(306, 357, "Global Utility Fleet & ISO Markets", {
      size: 11.8,
      weight: 700,
      fill: C.navy,
    }),
    svgText(
      306,
      376,
      `${COMPANY.deployedSites} Commissioned Sites  ·  ${fmtPct(COMPANY.availabilityPct)} Uptime`,
      { size: 10.4, weight: 700, fill: C.teal },
    ),
    svgText(
      306,
      394,
      `North America: ${fmtM(regNa.revM)} (${fmtPct(regNa.sharePct, 0)}) · ${regNa.backlogGwh.toFixed(1)} GWh`,
      { size: 10.2, fill: C.ink },
    ),
    svgText(
      306,
      412,
      `Europe & UK: ${fmtM(regEu.revM)} (${fmtPct(regEu.sharePct, 0)}) · ${regEu.backlogGwh.toFixed(1)} GWh`,
      { size: 10.2, fill: C.body },
    ),
    svgText(
      306,
      430,
      `APAC: ${fmtM(regApac.revM)} (${fmtPct(regApac.sharePct, 0)}) · ${regApac.backlogGwh.toFixed(1)} GWh`,
      { size: 10.2, fill: C.body },
    ),
    svgText(306, 449, "ERCOT · CAISO · PJM · ENTSO-E · NG · NEM · JEPX", {
      size: 9.4,
      weight: 600,
      fill: C.muted,
    }),
  );

  // Silo 3C: Lifecycle O&M & Cell Digital Twin (x = 604..868)
  parts.push(
    nodeBox(604, 334, 264, 128, {
      fill: C.surface,
      stroke: C.slate,
      strokeWidth: 1.6,
      topBarColor: C.slate,
    }),
    svgText(616, 357, "Lifecycle O&M & Digital Twin", { size: 11.8, weight: 700, fill: C.slate }),
    svgText(
      616,
      376,
      `${fmtM(segOm.fy26e)} FY26E  ·  ${fmtPct(segOm.grossMarginFy26e)} Gross Margin`,
      {
        size: 10.4,
        weight: 700,
        fill: C.ink,
      },
    ),
    svgText(616, 394, "7.4-yr avg multi-year SLA duration", { size: 10.2, fill: C.body }),
    svgText(616, 412, "Cell SoH digital twin & warranty lock", { size: 10.2, fill: C.body }),
    svgText(616, 430, `Combined recurring: ${fmtM(recFy26)} (${fmtPct(recSharePct)})`, {
      size: 10.2,
      weight: 600,
      fill: C.slate,
    }),
    svgText(616, 449, `Expands to ${fmtM(recFy28)} (${fmtPct(recShare28Pct)}) by FY28E`, {
      size: 9.8,
      fill: C.muted,
    }),
  );

  // ===========================================================================
  // 5. TIER 4: 5-STAGE ECONOMIC VALUE & CASH CONVERSION LADDER (y = 498..602)
  // ===========================================================================
  parts.push(
    `<line x1="736" y1="462" x2="736" y2="492" stroke="${C.slate}" stroke-width="2.0" />`,
    arrowHead(736, 498, "down", C.slate, 6),
    tagBox(736, 480, 172, 17, "Recurring cash conversion", {
      fill: C.surfaceBlue,
      stroke: C.slate,
      textColor: C.slate,
      fontSize: 9.2,
    }),
    svgText(
      14,
      488,
      "FY 2026E Economic Value Chain & Cash Conversion Ladder (Reconciles 100% to Tables 1 & 3)",
      { size: 10.6, weight: 700, fill: C.navy },
    ),
  );

  interface TierCard {
    readonly x: number;
    readonly w: number;
    readonly badge: string;
    readonly title: string;
    readonly line1: string;
    readonly line2: string;
    readonly footer: string;
    readonly fill: string;
    readonly border: string;
    readonly accent: string;
  }

  const tierCards: readonly TierCard[] = [
    {
      x: 12,
      w: 158,
      badge: "01 · BACKLOG",
      title: "Contracted Demand",
      line1: `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      line2: `${backlogCoverX.toFixed(1)}x FY26E Cover`,
      footer: `+${COMPANY.backlogYoyPct.toFixed(0)}% YoY across 7 ISOs`,
      fill: C.surfaceBlue,
      border: C.navy,
      accent: C.navy,
    },
    {
      x: 184,
      w: 158,
      badge: "02 · REVENUE",
      title: "Top-Line Scale",
      line1: `${fmtM(revFy26)} (+${fmtPct(revYoyPct)})`,
      line2: `Recurring ${fmtPct(recSharePct)}`,
      footer: `HW ${fmtM(hwFy26)} · Rec. ${fmtM(recFy26)}`,
      fill: C.surfaceBlue,
      border: C.slate,
      accent: C.slate,
    },
    {
      x: 356,
      w: 158,
      badge: "03 · GROSS PROFIT",
      title: "Mix-Driven Lift",
      line1: `${fmtM(gpFy26)} (${fmtPct(gmFy26Pct)})`,
      line2: `Rec. GP ${fmtPct(recGpSharePct)}`,
      footer: "GridOS 82% vs LFP 27.5%",
      fill: C.surfaceTeal,
      border: C.teal,
      accent: C.teal,
    },
    {
      x: 528,
      w: 158,
      badge: "04 · ADJ. EBITDA",
      title: "Operating Leverage",
      line1: `${fmtM(ebitdaFy26)} (${fmtPct(ebitdaMgnFy26Pct)})`,
      line2: `+${ebitdaLiftBps} bps YoY`,
      footer: `OpEx ${fmtM(opexFy26)} (18.8% rev)`,
      fill: C.surface,
      border: C.ruleMid,
      accent: C.ink,
    },
    {
      x: 700,
      w: 168,
      badge: "05 · FREE CASH FLOW",
      title: "Self-Funded Engine",
      line1: `${fmtM(fcfFy26)} (${fmtPct(fcfMgnPct)} Mgn)`,
      line2: `${fmtPct(fcfConvPct)} EBITDA Conv.`,
      footer: `Capex ${fmtM(capexFy26)} · Tax/WC ${fmtM(taxWcFy26)}`,
      fill: C.surfaceTeal,
      border: C.teal,
      accent: C.teal,
    },
  ];

  for (let i = 0; i < tierCards.length; i += 1) {
    const c = tierCards[i];
    if (c === undefined) continue;
    parts.push(
      nodeBox(c.x, 498, c.w, 104, {
        fill: c.fill,
        stroke: c.border,
        strokeWidth: i === tierCards.length - 1 ? 1.8 : 1.4,
        topBarColor: c.accent,
      }),
      svgText(c.x + 9, 517, c.badge, { size: 9.4, weight: 700, fill: c.accent }),
      svgText(c.x + 9, 535, c.title, { size: 11.0, weight: 700, fill: C.ink }),
      `<line x1="${c.x + 9}" y1="543" x2="${c.x + c.w - 9}" y2="543" stroke="${C.ruleLight}" stroke-width="0.8" />`,
      svgText(c.x + 9, 560, c.line1, { size: 10.2, weight: 600, fill: C.body }),
      svgText(c.x + 9, 578, c.line2, { size: 10.4, weight: 700, fill: c.accent }),
      svgText(c.x + 9, 594, c.footer, { size: 9.0, fill: C.muted }),
    );
    if (i < tierCards.length - 1) {
      const next = tierCards[i + 1];
      if (next !== undefined) {
        const ax1 = c.x + c.w + 1;
        const ax2 = next.x - 1;
        const midY = 550;
        parts.push(
          `<line x1="${ax1}" y1="${midY}" x2="${ax2 - 4}" y2="${midY}" stroke="${C.amber}" stroke-width="1.8" />`,
          arrowHead(ax2, midY, "right", C.amber, 5.8),
        );
      }
    }
  }

  parts.push("</svg>");
  return parts.join("");
}

/** Pure ES2024 UTF-8 encoder (no DOM/Node global types required). */
export function encodeUtf8(value: string): Uint8Array {
  const bytes: number[] = [];
  for (let i = 0; i < value.length; i += 1) {
    const code = value.codePointAt(i);
    if (code === undefined) continue;
    if (code > 0xffff) i += 1;
    if (code <= 0x7f) {
      bytes.push(code);
    } else if (code <= 0x7ff) {
      bytes.push(0xc0 | (code >> 6), 0x80 | (code & 0x3f));
    } else if (code <= 0xffff) {
      bytes.push(0xe0 | (code >> 12), 0x80 | ((code >> 6) & 0x3f), 0x80 | (code & 0x3f));
    } else {
      bytes.push(
        0xf0 | (code >> 18),
        0x80 | ((code >> 12) & 0x3f),
        0x80 | ((code >> 6) & 0x3f),
        0x80 | (code & 0x3f),
      );
    }
  }
  return Uint8Array.from(bytes);
}
