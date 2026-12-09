import {
  assetFile,
  box,
  builtDocument,
  document,
  flex,
  fr,
  grid,
  hRule,
  image,
  layer,
  layerItem,
  page,
  pageNumber,
  pageSize,
  pt,
  row,
  solidBorder,
  span,
  spring,
  stack,
  strong,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
  totalPages,
  vRule,
} from "f10-engine";
import type { BuiltDocument, FlexChildInput, InlineSpec, NodeSpec } from "f10-engine";

// ── Form Theme (pure raw `f10`, bundled Latin fonts only) ─────────────────────
const formTheme = theme({
  colors: {
    paper: "#FFFFFF",
    ink: "#111827",
    body: "#27303F",
    muted: "#5B6576",
    subtle: "#9AA3B2",
    navy: "#142B47",
    navySoft: "#EEF3F8",
    accent: "#2A8C82",
    required: "#B83232",
    fieldBg: "#FAFBFD",
    officeBg: "#F3F5F8",
    borderField: "#8E99A8",
    borderLight: "#CFD6DF",
    borderHair: "#DFE5EC",
    white: "#FFFFFF",
  },
  fonts: {
    sans: ["Instrument Sans"],
    mono: ["JetBrains Mono"],
  },
  textStyles: {
    formTitle: {
      fontRole: "sans",
      size: 13.5,
      weight: 700,
      leading: 16,
      color: "navy",
      letterSpacing: 0.35,
    },
    formSubtitle: {
      fontRole: "sans",
      size: 8.2,
      weight: 500,
      leading: 11,
      color: "muted",
    },
    contTitle: {
      fontRole: "sans",
      size: 9.8,
      weight: 700,
      leading: 12,
      color: "navy",
      letterSpacing: 0.35,
    },
    firmMeta: {
      fontRole: "sans",
      size: 6.8,
      weight: 400,
      leading: 9.2,
      color: "muted",
    },
    sectionNum: {
      fontRole: "mono",
      size: 7.4,
      weight: 700,
      leading: 9,
      color: "white",
      tnum: true,
    },
    sectionTitle: {
      fontRole: "sans",
      size: 8.4,
      weight: 700,
      leading: 10.5,
      color: "navy",
      letterSpacing: 0.55,
    },
    sectionNote: {
      fontRole: "sans",
      size: 6.9,
      weight: 400,
      leading: 9.2,
      color: "muted",
    },
    panelTitle: {
      fontRole: "sans",
      size: 7.6,
      weight: 700,
      leading: 9.8,
      color: "navy",
      letterSpacing: 0.2,
    },
    fieldLabel: {
      fontRole: "sans",
      size: 7.1,
      weight: 600,
      leading: 9,
      color: "ink",
    },
    fieldHint: {
      fontRole: "sans",
      size: 6.4,
      weight: 400,
      leading: 8.4,
      color: "muted",
    },
    optionLabel: {
      fontRole: "sans",
      size: 7.2,
      weight: 400,
      leading: 9.5,
      color: "body",
    },
    instructions: {
      fontRole: "sans",
      size: 7.1,
      weight: 400,
      leading: 9.8,
      color: "body",
      strongWeight: 600,
      strongColor: "ink",
    },
    legalClause: {
      fontRole: "sans",
      size: 6.9,
      weight: 400,
      leading: 9.6,
      color: "body",
      strongWeight: 600,
      strongColor: "ink",
    },
    combGuide: {
      fontRole: "mono",
      size: 6.2,
      weight: 400,
      leading: 7.5,
      color: "subtle",
      tnum: true,
    },
    combSep: {
      fontRole: "mono",
      size: 8.2,
      weight: 500,
      leading: 10,
      color: "muted",
    },
    monoBadge: {
      fontRole: "mono",
      size: 6.8,
      weight: 700,
      leading: 8.8,
      color: "navy",
      letterSpacing: 0.45,
      tnum: true,
    },
    monoMeta: {
      fontRole: "mono",
      size: 6.5,
      weight: 500,
      leading: 8.5,
      color: "muted",
      tnum: true,
    },
    stampTitle: {
      fontRole: "mono",
      size: 6.8,
      weight: 600,
      leading: 9.2,
      color: "muted",
      letterSpacing: 0.4,
    },
    sigMark: {
      fontRole: "mono",
      size: 9.5,
      weight: 600,
      leading: 11,
      color: "subtle",
    },
    tableHeader: {
      fontRole: "sans",
      size: 6.9,
      weight: 700,
      leading: 8.8,
      color: "navy",
    },
    tableCell: {
      fontRole: "mono",
      size: 7.2,
      weight: 500,
      leading: 9.5,
      color: "muted",
      tnum: true,
    },
    footer: {
      fontRole: "sans",
      size: 6.6,
      weight: 400,
      leading: 8.5,
      color: "muted",
      tnum: true,
    },
    footerPage: {
      fontRole: "mono",
      size: 6.8,
      weight: 600,
      leading: 8.5,
      color: "navy",
      tnum: true,
    },
  },
  tableStyles: {
    formGrid: {
      cellPadding: [5.5, 5.5],
      headerPadding: [4, 5.5],
      valign: "center",
      headerValign: "center",
      textStyle: "tableCell",
      headerTextStyle: "tableHeader",
      baseFill: "paper",
      headerFill: "navySoft",
      topRule: solidBorder(0.8, "navy"),
      headerBottom: solidBorder(0.75, "navy"),
      rowRule: solidBorder(0.5, "borderField"),
      bottomRule: solidBorder(0.8, "navy"),
      colRule: solidBorder(0.45, "borderLight"),
    },
  },
});

// ── Reusable Static Form Primitives ───────────────────────────────────────────

function sectionHeader(num: string, title: string, note?: string): NodeSpec {
  return stack({ gap: 4, align: "stretch", label: `sec-${num}` }, [
    row({ justify: "space-between", valign: "center", gap: 8 }, [
      row({ gap: 6, valign: "center" }, [
        box(
          {
            fill: "navy",
            radius: 1.5,
            padding: [2, 4.5],
          },
          text("sectionNum", num),
        ),
        text("sectionTitle", title),
      ]),
      note !== undefined ? text("sectionNote", note) : null,
    ]),
    hRule({ weight: 0.85, color: "navy" }),
  ]);
}

function fieldLabelRow(label: string, required = false, hint?: string): NodeSpec {
  const runs: InlineSpec[] = [{ type: "text", text: label }];
  if (required) {
    runs.push(span({ color: "required" }, " *"));
  }
  return row({ justify: "space-between", valign: "end", gap: 6 }, [
    text("fieldLabel", runs),
    hint !== undefined ? text("fieldHint", hint) : null,
  ]);
}

function textField(
  label: string,
  options?: {
    readonly required?: boolean;
    readonly hint?: string;
    readonly height?: number;
  },
): NodeSpec {
  const fieldHeight = options?.height ?? 21;
  return stack({ gap: 2.5, align: "stretch" }, [
    fieldLabelRow(label, options?.required ?? false, options?.hint),
    box({
      height: fieldHeight,
      fill: "fieldBg",
      stroke: { weight: 0.65, color: "borderField" },
      radius: 2,
    }),
  ]);
}

function combCells(
  groups: readonly number[],
  options?: {
    readonly cellWidth?: number;
    readonly cellHeight?: number;
    readonly gap?: number;
    readonly separator?: string;
    readonly guides?: readonly string[];
  },
): NodeSpec {
  const cellWidth = options?.cellWidth ?? 15.5;
  const cellHeight = options?.cellHeight ?? 21;
  const gap = options?.gap ?? 2;
  const guides = options?.guides ?? [];
  const children: FlexChildInput[] = [];
  let cellIdx = 0;

  for (let g = 0; g < groups.length; g += 1) {
    const count = groups[g] ?? 0;
    if (g > 0 && options?.separator !== undefined) {
      children.push(
        box(
          { width: 6, height: cellHeight, align: "center", valign: "center" },
          text("combSep", options.separator),
        ),
      );
    }
    for (let i = 0; i < count; i += 1) {
      const guide = guides[cellIdx];
      cellIdx += 1;
      children.push(
        box(
          {
            width: cellWidth,
            height: cellHeight,
            fill: "fieldBg",
            stroke: { weight: 0.65, color: "borderField" },
            radius: 1.5,
            padding: [1.5, 2, 0, 0],
            align: "end",
            valign: "start",
          },
          guide !== undefined ? text("combGuide", guide) : undefined,
        ),
      );
    }
  }

  return row({ gap, valign: "center" }, children);
}

function combField(
  label: string,
  groups: readonly number[],
  options?: {
    readonly required?: boolean;
    readonly hint?: string;
    readonly cellWidth?: number;
    readonly cellHeight?: number;
    readonly gap?: number;
    readonly separator?: string;
    readonly guides?: readonly string[];
  },
): NodeSpec {
  return stack({ gap: 2.5, align: "stretch" }, [
    fieldLabelRow(label, options?.required ?? false, options?.hint),
    combCells(groups, options),
  ]);
}

function checkOption(
  label: string,
  options?: {
    readonly kind?: "square" | "radio";
    readonly otherLine?: boolean;
  },
): NodeSpec {
  const isRadio = options?.kind === "radio";
  const marker = box({
    width: 9,
    height: 9,
    fill: "paper",
    stroke: { weight: 0.75, color: "borderField" },
    radius: isRadio ? 4.5 : 1.5,
  });

  if (options?.otherLine === true) {
    return row({ gap: 5, valign: "center" }, [
      marker,
      text("optionLabel", label),
      flex(
        1,
        box({
          height: 9,
          stroke: { bottom: { weight: 0.65, color: "borderField", style: "dotted" } },
        }),
      ),
    ]);
  }

  return row({ gap: 5, valign: "center" }, [marker, text("optionLabel", label)]);
}

function ruledTextArea(
  label: string,
  lineCount: number,
  options?: {
    readonly required?: boolean;
    readonly hint?: string;
    readonly lineHeight?: number;
  },
): NodeSpec {
  const lineHeight = options?.lineHeight ?? 19;
  const rows: FlexChildInput[] = [];
  for (let i = 0; i < lineCount; i += 1) {
    rows.push(box({ height: lineHeight }));
    if (i < lineCount - 1) {
      rows.push(hRule({ weight: 0.6, color: "borderLight", style: "dotted" }));
    }
  }
  return stack({ gap: 2.5, align: "stretch" }, [
    fieldLabelRow(label, options?.required ?? false, options?.hint),
    box(
      {
        fill: "fieldBg",
        stroke: { weight: 0.65, color: "borderField" },
        radius: 2,
        padding: [1, 8, 2, 8],
        align: "stretch",
      },
      stack({ gap: 0, align: "stretch" }, rows),
    ),
  ]);
}

function writeInLine(width?: number): NodeSpec {
  const lineBox = box({
    height: 11,
    ...(width !== undefined ? { width } : {}),
    stroke: { bottom: { weight: 0.65, color: "borderField", style: "dotted" } },
  });
  return lineBox;
}

function pageFooter(leftText: string): NodeSpec {
  return stack({ gap: 5, align: "stretch", label: "page-footer" }, [
    hRule({ weight: 0.5, color: "borderLight" }),
    row({ justify: "space-between", valign: "center" }, [
      text("footer", leftText),
      text("footerPage", ["Page ", pageNumber(), " of ", totalPages()]),
    ]),
  ]);
}

// ── Page 1: Corporate Header, Entity Profile, Address & Business Scale ───────

const page1Header = stack({ gap: 8, align: "stretch", label: "p1-header" }, [
  row({ justify: "space-between", valign: "start", gap: 14 }, [
    // Left: Fake corporate SVG logo + letterhead details
    stack({ gap: 4, align: "start" }, [
      image("northbridgeLogo", { width: 162, height: 33.1, fit: "contain" }),
      text(
        "firmMeta",
        "Northbridge Corporate Advisory Ltd.  ·  Reg. No. 09482104  ·  42 Bishopsgate, London EC2N 4AH",
      ),
    ]),
    // Right: Institutional form code & Office-Use reference stamp box
    box(
      {
        width: 174,
        fill: "officeBg",
        stroke: { weight: 0.65, color: "borderField" },
        radius: 2.5,
        padding: [5, 7],
      },
      stack({ gap: 4, align: "stretch" }, [
        row({ justify: "space-between", valign: "center" }, [
          text("monoBadge", "FORM NB-CIF-01"),
          text("monoMeta", "REV. 2026-04"),
        ]),
        hRule({ weight: 0.45, color: "borderLight" }),
        row({ justify: "space-between", valign: "center", gap: 4 }, [
          text("monoMeta", "CLIENT REF:"),
          combCells([6], { cellWidth: 13.5, cellHeight: 13, gap: 1.5 }),
        ]),
        row({ justify: "space-between", valign: "center", gap: 4 }, [
          text("monoMeta", "REC'D DATE:"),
          flex(1, writeInLine()),
        ]),
      ]),
    ),
  ]),

  // Form Title Banner (left navy accent stripe, sharp corners so per-side stroke is valid)
  box(
    {
      fill: "navySoft",
      stroke: {
        left: { weight: 3.2, color: "navy" },
        top: { weight: 0.45, color: "borderLight" },
        right: { weight: 0.45, color: "borderLight" },
        bottom: { weight: 0.45, color: "borderLight" },
      },
      padding: [7, 10],
      label: "title-banner",
    },
    row({ justify: "space-between", valign: "center", gap: 12 }, [
      stack({ gap: 1.5, align: "start" }, [
        text("formTitle", "CLIENT COMPANY INFORMATION FORM"),
        text(
          "formSubtitle",
          "Corporate Onboarding & Know-Your-Customer (KYC) Registration Profile",
        ),
      ]),
      box(
        {
          fill: "paper",
          stroke: { weight: 0.6, color: "navy" },
          radius: 1.5,
          padding: [2.5, 6],
        },
        text("monoBadge", "CONFIDENTIAL"),
      ),
    ]),
  ),

  // Concise print-form instructions
  text("instructions", [
    strong("Instructions: "),
    "Complete in ",
    strong("BLOCK CAPITALS"),
    " using black or dark blue ink and mark applicable boxes with ",
    strong("[X]"),
    ". Mandatory fields are marked ",
    span({ color: "required", weight: 700 }, "*"),
    ". Attach the supporting documents listed in Section 7 before returning.",
  ]),
]);

const section1Entity = stack({ gap: 8, align: "stretch", label: "sec-1-entity" }, [
  sectionHeader("01", "LEGAL ENTITY IDENTIFICATION", "Match statutory incorporation records"),
  textField("Full Legal Registered Name", {
    required: true,
    hint: "Exact name on Certificate of Incorporation",
  }),
  grid({ columns: [fr(1.25), fr(1)], colGap: 10, align: "stretch" }, [
    textField("Trading / DBA Name", { hint: "If different from legal name" }),
    textField("Company Registration / Incorporation No.", { required: true }),
  ]),
  grid({ columns: [pt(184), pt(142), fr(1)], colGap: 10, align: "stretch" }, [
    combField("Tax ID / VAT / EIN", [10], {
      required: true,
      cellWidth: 16.5,
      cellHeight: 21,
      gap: 2,
    }),
    combField("Date of Incorporation", [2, 2, 4], {
      required: true,
      cellWidth: 14,
      cellHeight: 21,
      gap: 1.5,
      separator: "/",
      guides: ["D", "D", "M", "M", "Y", "Y", "Y", "Y"],
    }),
    textField("Country of Incorporation", { required: true }),
  ]),
  stack({ gap: 4.5, align: "stretch" }, [
    fieldLabelRow("Legal Entity Type", true, "Select one"),
    grid({ cols: 3, colGap: 10, rowGap: 5, align: "stretch" }, [
      checkOption("Private Limited (Ltd / LLC)"),
      checkOption("Public Corporation (Inc / PLC)"),
      checkOption("Partnership (LP / LLP)"),
      checkOption("Sole Proprietorship"),
      checkOption("Non-Profit / Foundation"),
      checkOption("Other:", { otherLine: true }),
    ]),
  ]),
]);

const section2Address = stack({ gap: 8, align: "stretch", label: "sec-2-address" }, [
  sectionHeader("02", "REGISTERED & PRINCIPAL OPERATING ADDRESS"),
  textField("Registered Office Street Address", {
    required: true,
    hint: "Building, street number, suite / floor",
  }),
  grid({ columns: [fr(1.15), fr(0.95), pt(141.5)], colGap: 10, align: "stretch" }, [
    textField("City / Town", { required: true }),
    textField("State / Province / Region"),
    combField("Postal / ZIP Code", [7], {
      required: true,
      cellWidth: 18.5,
      cellHeight: 21,
      gap: 2,
    }),
  ]),
  grid({ columns: [fr(1), fr(1.3)], colGap: 10, align: "stretch" }, [
    textField("Country", { required: true }),
    textField("Corporate Website / Domain", { hint: "https://" }),
  ]),
  stack({ gap: 3.5, align: "stretch" }, [
    row({ justify: "space-between", valign: "center", gap: 8 }, [
      text("fieldLabel", "Principal Operating Address (if different from Registered Office)"),
      checkOption("Same as registered address above"),
    ]),
    grid({ columns: [fr(1.5), fr(1)], colGap: 10, align: "stretch" }, [
      stack({ gap: 2, align: "stretch" }, [
        box({
          height: 20,
          fill: "fieldBg",
          stroke: { weight: 0.65, color: "borderField" },
          radius: 2,
        }),
        text("fieldHint", "Street Address / Building / Suite"),
      ]),
      stack({ gap: 2, align: "stretch" }, [
        box({
          height: 20,
          fill: "fieldBg",
          stroke: { weight: 0.65, color: "borderField" },
          radius: 2,
        }),
        text("fieldHint", "City, Postal Code & Country"),
      ]),
    ]),
  ]),
]);

const section3Business = stack({ gap: 8, align: "stretch", label: "sec-3-business" }, [
  sectionHeader("03", "BUSINESS ACTIVITY & SCALE"),
  stack({ gap: 4.5, align: "stretch" }, [
    fieldLabelRow("Primary Industry / Sector", true, "Select primary sector"),
    grid({ cols: 4, colGap: 8, rowGap: 5, align: "stretch" }, [
      checkOption("Technology / SaaS"),
      checkOption("Financial Services"),
      checkOption("Manufacturing"),
      checkOption("Healthcare"),
      checkOption("Professional Services"),
      checkOption("Energy / Utilities"),
      checkOption("Retail / Commerce"),
      checkOption("Other:", { otherLine: true }),
    ]),
  ]),
  ruledTextArea("Brief Description of Principal Business Activities, Products & Services", 3, {
    required: true,
    hint: "Include primary geographic markets served",
    lineHeight: 18.5,
  }),
  grid({ columns: [fr(1.15), fr(1)], colGap: 14, align: "stretch" }, [
    stack({ gap: 4.5, align: "stretch" }, [
      fieldLabelRow("Annual Turnover / Revenue (USD Eq.)", true),
      grid({ cols: 2, colGap: 8, rowGap: 4.5, align: "stretch" }, [
        checkOption("Under $1M", { kind: "radio" }),
        checkOption("$1M – $10M", { kind: "radio" }),
        checkOption("$10M – $50M", { kind: "radio" }),
        checkOption("Over $50M", { kind: "radio" }),
      ]),
    ]),
    stack({ gap: 4.5, align: "stretch" }, [
      fieldLabelRow("Total Employee Headcount", true),
      grid({ cols: 2, colGap: 8, rowGap: 4.5, align: "stretch" }, [
        checkOption("1 – 10", { kind: "radio" }),
        checkOption("11 – 50", { kind: "radio" }),
        checkOption("51 – 250", { kind: "radio" }),
        checkOption("250+", { kind: "radio" }),
      ]),
    ]),
  ]),
]);

const page1 = page(
  {
    id: "p1",
    fill: "paper",
    bookmark: "Page 1 — Company Profile & Business Activity",
  },
  box(
    {
      padding: [30, 34, 24, 34],
      align: "stretch",
      valign: "stretch",
      label: "p1-canvas",
    },
    stack({ gap: 12, align: "stretch" }, [
      page1Header,
      section1Entity,
      section2Address,
      section3Business,
      spring(1, "p1-footer-spring"),
      pageFooter(
        "Northbridge Corporate Advisory Ltd.  ·  Form NB-CIF-01 (Rev. 2026-04)  ·  Confidential",
      ),
    ]),
  ),
);

// ── Page 2: Contacts, Directors/UBO Table, Banking, Checklist & Execution ────

const page2Header = stack({ gap: 5, align: "stretch", label: "p2-header" }, [
  row({ justify: "space-between", valign: "center", gap: 10 }, [
    row({ gap: 7, valign: "center" }, [
      image("northbridgeLogo", { width: 98, height: 20, fit: "contain" }),
      box({ height: 18 }, vRule({ weight: 0.7, color: "borderLight" })),
      stack({ gap: 1, align: "start" }, [
        text("contTitle", "CLIENT COMPANY INFORMATION FORM"),
        text("monoMeta", "FORM NB-CIF-01  ·  CONTINUED"),
      ]),
    ]),
    flex(
      1,
      row({ gap: 5, valign: "end" }, [text("fieldHint", "Legal Name:"), flex(1, writeInLine())]),
    ),
  ]),
  hRule({ weight: 1, color: "navy" }),
]);

const section4Contacts = stack({ gap: 6, align: "stretch", label: "sec-4-contacts" }, [
  sectionHeader("04", "PRIMARY & BILLING CONTACTS"),
  grid({ cols: 2, colGap: 10, align: "stretch", valign: "stretch" }, [
    // Primary Contact Card
    box(
      {
        fill: "paper",
        stroke: { weight: 0.6, color: "borderLight" },
        radius: 2.5,
        padding: [6, 8.5],
      },
      stack({ gap: 5, align: "stretch" }, [
        text("panelTitle", ["Primary Relationship Contact", span({ color: "required" }, " *")]),
        textField("Full Name", { required: true, height: 18 }),
        textField("Job Title / Position", { required: true, height: 18 }),
        grid({ columns: [fr(1.2), fr(1)], colGap: 7, align: "stretch" }, [
          textField("Work Email", { required: true, height: 18 }),
          textField("Direct Telephone", { required: true, height: 18 }),
        ]),
      ]),
    ),
    // Billing Contact Card
    box(
      {
        fill: "paper",
        stroke: { weight: 0.6, color: "borderLight" },
        radius: 2.5,
        padding: [6, 8.5],
      },
      stack({ gap: 5, align: "stretch" }, [
        row({ justify: "space-between", valign: "center", gap: 4 }, [
          text("panelTitle", "Accounts Payable / Billing"),
          checkOption("Same as primary"),
        ]),
        textField("Billing Contact Full Name", { height: 18 }),
        textField("Accounts Payable / Invoice Email", { height: 18 }),
        grid({ columns: [fr(1.1), fr(1)], colGap: 7, align: "stretch" }, [
          textField("Direct Telephone", { height: 18 }),
          stack({ gap: 2.5, align: "stretch" }, [
            text("fieldLabel", "PO Required?"),
            box(
              { height: 18, valign: "center" },
              row({ gap: 10, valign: "center" }, [
                checkOption("Yes", { kind: "radio" }),
                checkOption("No", { kind: "radio" }),
              ]),
            ),
          ]),
        ]),
      ]),
    ),
  ]),
]);

const section5Principals = stack({ gap: 5.5, align: "stretch", label: "sec-5-principals" }, [
  sectionHeader(
    "05",
    "DIRECTORS & ULTIMATE BENEFICIAL OWNERS (25%+)",
    "Attach extra sheet if more than 4",
  ),
  text(
    "sectionNote",
    "List executive directors and any natural person directly or indirectly owning or controlling 25% or more of shares or voting rights.",
  ),
  table({
    tableStyle: "formGrid",
    label: "ubo-table",
    columns: [
      tableColumn(pt(22), { align: "center" }),
      tableColumn(fr(1.55)),
      tableColumn(fr(0.95)),
      tableColumn(fr(0.85)),
      tableColumn(pt(50), { align: "center" }),
      tableColumn(fr(1.1)),
    ],
    headers: [
      tableHeaderRow([
        tableCell("#", { align: "center" }),
        "Full Legal Name",
        "Role (Director / UBO)",
        "Nationality",
        tableCell("Equity %", { align: "center" }),
        "Gov. ID / Passport No.",
      ]),
    ],
    rows: [
      tableRow(["1", "", "", "", "", ""]),
      tableRow(["2", "", "", "", "", ""]),
      tableRow(["3", "", "", "", "", ""]),
      tableRow(["4", "", "", "", "", ""]),
    ],
  }),
]);

const section6Banking = stack({ gap: 6, align: "stretch", label: "sec-6-banking" }, [
  sectionHeader("06", "BANKING & SETTLEMENT REFERENCE", "Optional — for client billing / refunds"),
  grid({ columns: [fr(1), fr(1.1)], colGap: 10, align: "stretch" }, [
    textField("Bank / Financial Institution Name", { height: 18.5 }),
    textField("Account Holder Legal Name", { height: 18.5 }),
  ]),
  grid({ columns: [fr(1), pt(199)], colGap: 10, align: "stretch" }, [
    textField("IBAN / Bank Account Number", { height: 18.5 }),
    combField("SWIFT / BIC Code", [8, 3], {
      hint: "8 or 11 chars",
      cellWidth: 16,
      cellHeight: 18.5,
      gap: 1.5,
      separator: "-",
    }),
  ]),
  row({ gap: 10, valign: "center" }, [
    text("fieldLabel", "Primary Settlement Currency:"),
    checkOption("USD", { kind: "radio" }),
    checkOption("EUR", { kind: "radio" }),
    checkOption("GBP", { kind: "radio" }),
    checkOption("SGD", { kind: "radio" }),
    flex(1, checkOption("Other:", { kind: "radio", otherLine: true })),
  ]),
]);

const section7Checklist = stack({ gap: 5.5, align: "stretch", label: "sec-7-checklist" }, [
  sectionHeader("07", "SUPPORTING DOCUMENTS ENCLOSED", "Tick all attached copies"),
  box(
    {
      fill: "fieldBg",
      stroke: { weight: 0.55, color: "borderLight" },
      radius: 2.5,
      padding: [6, 9],
    },
    grid({ cols: 2, colGap: 14, rowGap: 4.5, align: "stretch" }, [
      checkOption("Certificate of Incorporation / Trade Register Extract"),
      checkOption("Tax Residency / W-8BEN-E / W-9 / VAT Certificate"),
      checkOption("Register of Directors & Shareholders (< 90 days)"),
      checkOption("Government Photo ID Copy of Authorized Signatory"),
      checkOption("Bank Account Confirmation Letter / Voided Check"),
      checkOption("Board Resolution / Power of Attorney (if applicable)"),
    ]),
  ),
]);

const signatureWell = box(
  {
    height: 42,
    fill: "fieldBg",
    stroke: { weight: 0.65, color: "borderField" },
    radius: 2,
    label: "signature-well",
  },
  layer([
    layerItem(
      { align: "start", valign: "start", inset: [3, 6, 0, 6] },
      text("fieldHint", "Sign inside box"),
    ),
    layerItem(
      { align: "stretch", valign: "end", inset: [0, 8, 7, 8] },
      row({ gap: 5, valign: "end" }, [
        text("sigMark", "X"),
        flex(
          1,
          box({
            height: 8,
            stroke: { bottom: { weight: 0.6, color: "borderField", style: "dotted" } },
          }),
        ),
      ]),
    ),
  ]),
);

const companyStampBox = box(
  {
    fill: "fieldBg",
    stroke: { weight: 0.75, color: "borderField", style: "dashed" },
    radius: 3,
    padding: 8,
    align: "center",
    valign: "center",
    label: "company-stamp-box",
  },
  stack({ gap: 3, align: "center" }, [
    text("stampTitle", "COMPANY STAMP /", { align: "center" }),
    text("stampTitle", "CORPORATE SEAL", { align: "center" }),
    text("fieldHint", "(if applicable)", { align: "center" }),
  ]),
);

const section8Declaration = stack({ gap: 6, align: "stretch", label: "sec-8-declaration" }, [
  sectionHeader("08", "AUTHORIZED DECLARATION & EXECUTION"),
  text(
    "legalClause",
    "I/We hereby declare that all information provided in this form and any accompanying documents is true, accurate, and complete. I/We authorize Northbridge Corporate Advisory Ltd. to verify these details for client onboarding and regulatory compliance, and undertake to notify any material change in ownership, directors, or company status within 14 business days.",
  ),
  grid({ columns: [fr(1), pt(138)], colGap: 12, align: "stretch", valign: "stretch" }, [
    stack({ gap: 5.5, align: "stretch" }, [
      grid({ cols: 2, colGap: 8, align: "stretch" }, [
        textField("Authorized Signatory Full Name", { required: true, height: 18 }),
        textField("Title / Capacity", { required: true, height: 18 }),
      ]),
      grid({ columns: [fr(1), pt(136)], colGap: 8, align: "stretch", valign: "end" }, [
        stack({ gap: 2.5, align: "stretch" }, [
          fieldLabelRow("Authorized Signature", true),
          signatureWell,
        ]),
        combField("Date Signed", [2, 2, 4], {
          required: true,
          cellWidth: 13.8,
          cellHeight: 19,
          gap: 1.5,
          separator: "/",
          guides: ["D", "D", "M", "M", "Y", "Y", "Y", "Y"],
        }),
      ]),
    ]),
    companyStampBox,
  ]),

  // Internal Compliance Sign-Off Strip
  box(
    {
      fill: "officeBg",
      stroke: { weight: 0.65, color: "borderField" },
      radius: 2,
      padding: [5, 8],
      label: "internal-office-strip",
    },
    row({ gap: 10, valign: "center" }, [
      text("monoBadge", "OFFICE USE ONLY"),
      box({ height: 12 }, vRule({ weight: 0.55, color: "borderLight" })),
      row({ gap: 6, valign: "center" }, [
        text("monoMeta", "KYC TIER:"),
        checkOption("Low", { kind: "radio" }),
        checkOption("Med", { kind: "radio" }),
        checkOption("High", { kind: "radio" }),
      ]),
      box({ height: 12 }, vRule({ weight: 0.55, color: "borderLight" })),
      flex(
        1,
        row({ gap: 4, valign: "end" }, [text("monoMeta", "VERIFIED BY:"), flex(1, writeInLine())]),
      ),
      box(
        { width: 82 },
        row({ gap: 4, valign: "end" }, [text("monoMeta", "DATE:"), flex(1, writeInLine())]),
      ),
    ]),
  ),
]);

const page2 = page(
  {
    id: "p2",
    fill: "paper",
    bookmark: "Page 2 — Contacts, Principals, Banking & Sign-Off",
  },
  box(
    {
      padding: [28, 34, 24, 34],
      align: "stretch",
      valign: "stretch",
      label: "p2-canvas",
    },
    stack({ gap: 9, align: "stretch" }, [
      page2Header,
      section4Contacts,
      section5Principals,
      section6Banking,
      section7Checklist,
      section8Declaration,
      spring(1, "p2-footer-spring"),
      pageFooter(
        "Return completed form & documents to onboarding@northbridge-advisory.example  ·  Form NB-CIF-01",
      ),
    ]),
  ),
);

const spec = document({
  metadata: {
    title: "Northbridge Corporate Advisory — Client Company Information Form (A4)",
    author: "Northbridge Corporate Advisory Ltd.",
    subject: "Static A4 Corporate Onboarding & KYC Form (NB-CIF-01)",
    keywords: ["f10", "Static Form", "A4", "Client Onboarding", "KYC"],
  },
  defaultPageSize: pageSize("A4"),
  themes: {
    form: formTheme,
  },
  defaultTheme: "form",
  pages: [page1, page2],
});

const doc: BuiltDocument = builtDocument({
  spec,
  assets: {
    northbridgeLogo: assetFile("assets/northbridge-mark.svg"),
  },
});

export default doc;
