import {
  assetFile,
  autoTrack,
  barSeries,
  box,
  builtDocument,
  callout,
  categoryBand,
  chart,
  document,
  exhibit,
  flex,
  footballField,
  footballFieldRange,
  fr,
  grid,
  hRule,
  image,
  layer,
  layerItem,
  lineSeries,
  linearGradient,
  link,
  multiScenarioLines,
  page,
  pageNumber,
  pageRef,
  pageSize,
  pointMarker,
  pt,
  referenceLine,
  row,
  span,
  spring,
  stack,
  stackedHorizontalBars,
  strong,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  totalPages,
  valueBand,
} from "f10-engine";
import type { BuiltDocument, NodeSpec } from "f10-engine";

import {
  AR_COMPOSITION,
  ARMAMENTS,
  ARMOR_PIECES,
  ATTRIBUTES,
  BOSS_MATCHUPS,
  CHARACTER,
  DEFENSES,
  FOE_CHRONICLE,
  INCANTATIONS,
  NEGATION_RANGES,
  QUICK_BELT,
  RESISTANCES,
  SCALING_CURVE,
  TALISMANS,
} from "./data.ts";
import type { AttributeEntry } from "./data.ts";
import { obsidianAsh, vellumMarginalia } from "./themes.ts";

const A4 = pageSize("A4", "portrait");

// ── Reusable Dark-Fantasy Chrome & Micro-Components ──────────────────────────

function pageFrame(content: NodeSpec): NodeSpec {
  return layer({ label: "page-frame" }, [
    // Subtle top ember wash over obsidian stone
    layerItem(
      { align: "stretch", valign: "start" },
      box({
        height: 150,
        fill: linearGradient({
          start: { x: 0.5, y: 0 },
          end: { x: 0.5, y: 1 },
          stops: [
            { offset: 0, color: "#211910" },
            { offset: 0.55, color: "#120F0C" },
            { offset: 1, color: "#0C0B0A00" },
          ],
        }),
      }),
    ),
    // Outer & inner hairline gilded page border
    layerItem(
      { align: "stretch", valign: "stretch", inset: 13 },
      box({ stroke: { weight: 0.9, color: "frameOuter" } }),
    ),
    layerItem(
      { align: "stretch", valign: "stretch", inset: 16.5 },
      box({ stroke: { weight: 0.5, color: "frameInner" } }),
    ),
    // Engraved gilded corner brackets
    layerItem(
      { align: "start", valign: "start", inset: 11 },
      image("cornerTl", { width: 22, height: 22 }),
    ),
    layerItem(
      { align: "end", valign: "start", inset: 11 },
      image("cornerTr", { width: 22, height: 22 }),
    ),
    layerItem(
      { align: "start", valign: "end", inset: 11 },
      image("cornerBl", { width: 22, height: 22 }),
    ),
    layerItem(
      { align: "end", valign: "end", inset: 11 },
      image("cornerBr", { width: 22, height: 22 }),
    ),
    // Main folio interior
    layerItem({ align: "stretch", valign: "stretch", inset: [25, 27, 23, 27] }, content),
  ]);
}

function sectionHeader(iconKey: string, title: string, rightNote?: string): NodeSpec {
  return stack({ gap: 3.5, align: "stretch" }, [
    row({ gap: 5, valign: "center" }, [
      image(iconKey, { width: 11.5, height: 11.5 }),
      text("sectionHeading", title),
      spring(1),
      rightNote ? text("sectionSub", rightNote, { align: "end" }) : null,
    ]),
    hRule({ weight: 0.65, color: "ruleStrong" }),
  ]);
}

function darkCard(
  children: readonly (NodeSpec | null | false | undefined)[],
  options?: { padding?: number | readonly [number, number]; gap?: number; label?: string },
): NodeSpec {
  return box(
    {
      fill: "card",
      stroke: { weight: 0.7, color: "rule" },
      padding: options?.padding ?? [8, 9],
      align: "stretch",
      label: options?.label,
    },
    stack({ gap: options?.gap ?? 6, align: "stretch" }, children),
  );
}

function vitalBar(
  label: string,
  valueText: string,
  barStart: string,
  barMid: string,
  barEnd: string,
  trackFill: string,
): NodeSpec {
  return row({ gap: 6, valign: "center" }, [
    box({ width: 22 }, text("statAbbr", label)),
    flex(
      1,
      box(
        {
          height: 8.5,
          fill: trackFill,
          stroke: { weight: 0.55, color: "ruleStrong" },
          align: "stretch",
          valign: "stretch",
        },
        layer([
          layerItem(
            { align: "stretch", valign: "stretch" },
            box({
              fill: linearGradient({
                start: { x: 0, y: 0.5 },
                end: { x: 1, y: 0.5 },
                stops: [
                  { offset: 0, color: barStart },
                  { offset: 0.7, color: barMid },
                  { offset: 1, color: barEnd },
                ],
              }),
            }),
          ),
          // Crisp top specular glass highlight inside the bar
          layerItem(
            { align: "stretch", valign: "start", inset: [0.6, 0.6, 0, 0.6] },
            box({ height: 1.5, fill: "#FFFFFF", opacity: 0.16 }),
          ),
        ]),
      ),
    ),
    box({ width: 64, align: "end" }, text("vitalValue", valueText, { align: "end" })),
  ]);
}

function metricTile(label: string, value: string, sub: string): NodeSpec {
  return box(
    {
      fill: "well",
      stroke: { weight: 0.6, color: "rule" },
      padding: [4.5, 6],
      align: "stretch",
    },
    stack({ gap: 1.2, align: "stretch" }, [
      text("label", label),
      text("metricNum", value),
      text("metricSub", sub),
    ]),
  );
}

const ATTRIBUTE_ACCENT_COLORS: Readonly<Record<AttributeEntry["accent"], string>> = {
  crimson: "#B83D3D",
  cerulean: "#3F7DA8",
  viridian: "#478A60",
  gold: "#CFA95D",
  ember: "#D4793B",
  muted: "#665E52",
};

function attributeAccentColor(accent: AttributeEntry["accent"]): string {
  return ATTRIBUTE_ACCENT_COLORS[accent];
}

function attributeRow(entry: AttributeEntry): NodeSpec {
  const effective = entry.base + entry.bonus;
  const maxBar = 80;
  const baseWeight = Math.min(entry.base, maxBar);
  const bonusWeight = Math.max(0, Math.min(effective, maxBar) - baseWeight);
  const restWeight = Math.max(0, maxBar - baseWeight - bonusWeight);
  const barColor = attributeAccentColor(entry.accent);

  return row({ gap: 4.5, valign: "center" }, [
    box({ width: 20 }, text("statAbbr", entry.abbr)),
    box({ width: 52 }, text("statName", entry.name)),
    flex(
      1,
      box(
        {
          height: 5.5,
          fill: "well",
          stroke: { weight: 0.45, color: "rule" },
          align: "stretch",
          valign: "stretch",
        },
        row({ valign: "stretch" }, [
          baseWeight > 0 ? flex(baseWeight, box({ fill: barColor })) : null,
          bonusWeight > 0 ? flex(bonusWeight, box({ fill: "goldBright" })) : null,
          restWeight > 0 ? flex(restWeight, box({})) : null,
        ]),
      ),
    ),
    box({ width: 18, align: "end" }, text("statNum", String(effective), { align: "end" })),
    box({ width: 16, align: "end" }, text("statBonus", `+${entry.bonus}`, { align: "end" })),
    box(
      {
        width: 38,
        fill: "well",
        stroke: { weight: 0.45, color: "rule" },
        padding: [1, 2.5],
        align: "center",
      },
      text("badgeMono", entry.capNote, {
        color: entry.accent === "muted" ? "subtle" : "gold",
        align: "center",
      }),
    ),
  ]);
}

function scalingGradeColor(grade: string): string {
  switch (grade) {
    case "S":
      return "gradeS";
    case "A":
      return "gradeA";
    case "B":
      return "gradeB";
    case "C":
      return "gradeC";
    default:
      return "gradeLow";
  }
}

function scalingInline(scaling: readonly [string, string, string]) {
  const [strG, dexG, fthG] = scaling;
  return [
    span({ color: scalingGradeColor(strG), weight: 700 }, strG),
    span({ color: "subtle" }, " / "),
    span({ color: scalingGradeColor(dexG), weight: 700 }, dexG),
    span({ color: "subtle" }, " / "),
    span({ color: scalingGradeColor(fthG), weight: 700 }, fthG),
  ];
}

function folioFooter(
  folioLabel: string,
  navHref: string,
  navPrefix: string,
  navTargetId: string,
): NodeSpec {
  return stack({ gap: 4, align: "stretch" }, [
    hRule({ weight: 0.55, color: "rule" }),
    row({ valign: "center" }, [
      text("footerText", folioLabel),
      spring(1),
      text("footerText", [link(navHref, [navPrefix, " (p. ", pageRef(navTargetId), ")"])]),
      spring(1),
      text("footerMono", ["FOLIO ", pageNumber(), " / ", totalPages()], {
        align: "end",
      }),
    ]),
  ]);
}

// ── Page 1: Character Status, Vitals & Arsenal ───────────────────────────────

function buildPage1Status(): NodeSpec {
  const portraitCard = box(
    {
      width: 118,
      height: 156,
      fill: "well",
      stroke: { weight: 1.0, color: "goldDim" },
      clip: true,
      align: "stretch",
      valign: "stretch",
      label: "portrait-card",
    },
    layer([
      layerItem({ align: "stretch", valign: "stretch" }, image("portrait", { fit: "cover" })),
      layerItem(
        { align: "stretch", valign: "end" },
        box({
          height: 36,
          fill: linearGradient({
            start: { x: 0.5, y: 0 },
            end: { x: 0.5, y: 1 },
            stops: [
              { offset: 0, color: "#0C0B0A00" },
              { offset: 0.72, color: "#0C0B0ADD" },
              { offset: 1, color: "#0C0B0AF5" },
            ],
          }),
        }),
      ),
      layerItem(
        { align: "start", valign: "start", inset: 3 },
        image("cornerTl", { width: 13, height: 13 }),
      ),
      layerItem(
        { align: "end", valign: "start", inset: 3 },
        image("cornerTr", { width: 13, height: 13 }),
      ),
      layerItem(
        { align: "stretch", valign: "end", inset: [0, 6, 5.5, 6] },
        row({ valign: "center" }, [
          box(
            {
              fill: "goldWash",
              stroke: { weight: 0.6, color: "goldDim" },
              padding: [1.5, 4.5],
            },
            text("badgeMono", `RL ${CHARACTER.level}`),
          ),
          spring(1),
          text("badgeMono", "STR / FTH", { color: "gold" }),
        ]),
      ),
    ]),
  );

  const heroIdentity = stack({ gap: 5.5, align: "stretch" }, [
    row({ valign: "center" }, [
      text("eyebrow", "CHARACTER STATUS LEDGER"),
      spring(1),
      text("badgeMono", `${CHARACTER.cycle}  |  ${CHARACTER.origin.toUpperCase()}`, {
        color: "muted",
      }),
    ]),
    text("heroName", CHARACTER.name),
    text("heroSub", CHARACTER.epithet),
    box(
      { height: 8.5, align: "stretch", valign: "center" },
      image("dividerOrnament", { fit: "contain" }),
    ),
    stack({ gap: 4.0, align: "stretch" }, [
      vitalBar(
        "HP",
        `${CHARACTER.vitals.hp.current.toLocaleString("en-US")} / ${CHARACTER.vitals.hp.max.toLocaleString("en-US")}`,
        "#6E1B1B",
        "#B93535",
        "#DF5656",
        "crimsonSoft",
      ),
      vitalBar(
        "FP",
        `${CHARACTER.vitals.fp.current} / ${CHARACTER.vitals.fp.max}`,
        "#1A3C58",
        "#36719C",
        "#5BA1D1",
        "ceruleanSoft",
      ),
      vitalBar(
        "STM",
        `${CHARACTER.vitals.stamina.current} / ${CHARACTER.vitals.stamina.max}`,
        "#1E452E",
        "#3F7E58",
        "#68AD81",
        "well",
      ),
    ]),
    grid({ cols: 4, colGap: 5, align: "stretch", valign: "stretch" }, [
      metricTile("POISE", String(CHARACTER.combat.poise), CHARACTER.combat.poiseNote),
      metricTile(
        "EQUIP LOAD",
        CHARACTER.combat.equipPct,
        `${CHARACTER.combat.equipLoad} / ${CHARACTER.combat.maxEquipLoad}`,
      ),
      metricTile("DISCOVERY", CHARACTER.combat.discovery, CHARACTER.combat.rollTier),
      metricTile("CINDERS", CHARACTER.heldCinders, `Next ${CHARACTER.nextLevelCinders}`),
    ]),
  ]);

  const greatSigilCard = box(
    {
      width: 98,
      height: 156,
      fill: "card",
      stroke: { weight: 0.75, color: "ruleStrong" },
      padding: [7, 6.5],
      align: "stretch",
      valign: "center",
      label: "great-sigil-card",
    },
    stack({ gap: 3.5, align: "center" }, [
      text("label", "GREAT SIGIL", { color: "gold", align: "center" }),
      image("greatSigil", { width: 72, height: 72 }),
      text("serifSmall", CHARACTER.covenant, {
        color: "goldBright",
        align: "center",
      }),
      text("metricSub", "+5 All Attributes\n+12% Solar Incant.", {
        color: "muted",
        align: "center",
      }),
    ]),
  );

  const heroRow = row({ gap: 10, valign: "stretch", label: "hero-banner" }, [
    portraitCard,
    flex(1, heroIdentity),
    greatSigilCard,
  ]);

  // ── Middle Left: Attributes & Sacred Flasks ────────────────────────────────
  const attributesCard = darkCard(
    [
      sectionHeader("iconCrown", "ATTRIBUTES & BREAKPOINTS", "BASE + SIGIL (+5)"),
      stack(
        { gap: 3.4, align: "stretch" },
        ATTRIBUTES.map((entry) => attributeRow(entry)),
      ),
      hRule({ weight: 0.45, color: "rule" }),
      row({ valign: "center" }, [
        text("bodyMuted", "Two-handed STR multiplier (x1.5):"),
        spring(1),
        text("badgeMono", "59 -> 88 EFF. STR (80 CAP CLEARED)", {
          color: "goldBright",
        }),
      ]),
    ],
    { padding: [7.5, 8.5], gap: 5, label: "attributes-card" },
  );

  const flaskCard = darkCard(
    [
      sectionHeader("iconFlame", "SACRED FLASKS & PHYSICK", "14 CHARGES"),
      grid({ cols: 3, colGap: 5.5, align: "stretch", valign: "stretch" }, [
        box(
          {
            fill: "well",
            stroke: { weight: 0.55, color: "crimsonDark" },
            padding: [7.5, 5],
            align: "stretch",
          },
          row({ gap: 5, valign: "center" }, [
            image("flaskCrimson", { width: 17, height: 21 }),
            flex(
              1,
              stack({ gap: 1.4, align: "stretch" }, [
                text("label", "CRIMSON", { color: "crimson" }),
                text(
                  "statNum",
                  `x${CHARACTER.flasks.crimson.charges} ${CHARACTER.flasks.crimson.upgrade}`,
                ),
                text("metricSub", CHARACTER.flasks.crimson.restore),
              ]),
            ),
          ]),
        ),
        box(
          {
            fill: "well",
            stroke: { weight: 0.55, color: "ceruleanDark" },
            padding: [7.5, 5],
            align: "stretch",
          },
          row({ gap: 5, valign: "center" }, [
            image("flaskCerulean", { width: 17, height: 21 }),
            flex(
              1,
              stack({ gap: 1.4, align: "stretch" }, [
                text("label", "CERULEAN", { color: "cerulean" }),
                text(
                  "statNum",
                  `x${CHARACTER.flasks.cerulean.charges} ${CHARACTER.flasks.cerulean.upgrade}`,
                ),
                text("metricSub", CHARACTER.flasks.cerulean.restore),
              ]),
            ),
          ]),
        ),
        box(
          {
            fill: "well",
            stroke: { weight: 0.55, color: "ruleStrong" },
            padding: [7.5, 5],
            align: "stretch",
          },
          row({ gap: 4.5, valign: "center" }, [
            image("flaskPhysick", { width: 17, height: 21 }),
            flex(
              1,
              stack({ gap: 1.4, align: "stretch" }, [
                text("label", "PHYSICK", { color: "gold" }),
                text("badgeMono", "Opaline"),
                text("metricSub", "+Flame-Shroud"),
              ]),
            ),
          ]),
        ),
      ]),
      hRule({ weight: 0.45, color: "rule" }),
      row({ valign: "center" }, [
        text("bodyMuted", "Crimson +12 restores 42.6% max HP"),
        spring(1),
        text("badgeMono", "PHYSICK 180s", { color: "gold" }),
      ]),
    ],
    { padding: [9.5, 8.5], gap: 7.5, label: "flasks-card" },
  );

  // ── Middle Right: Defenses Table & Status Resistances ──────────────────────
  const defenseTable = table({
    tableStyle: "compact",
    label: "defense-table",
    columns: [
      tableColumn(fr(1.3)),
      tableColumn(pt(36), { align: "end", textStyle: "tableMono" }),
      tableColumn(pt(54), { align: "end", textStyle: "tableMono" }),
      tableColumn(pt(56), { align: "end", textStyle: "tableMonoBold" }),
    ],
    headers: [
      tableHeaderRow([
        "DAMAGE TYPE",
        tableCell("DEF", { align: "end" }),
        tableCell("BASE NEG.", { align: "end" }),
        tableCell("PEAK BUFF", { align: "end" }),
      ]),
    ],
    rows: DEFENSES.map((d) =>
      tableRow([
        d.group === "physical" ? strong(d.label) : d.label,
        String(d.flatDef),
        `${d.baseNeg.toFixed(1)}%`,
        tableCell(`${d.peakNeg.toFixed(1)}%`, {
          color: d.peakNeg >= 60 ? "goldBright" : d.peakNeg < 50 ? "cerulean" : "ink",
        }),
      ]),
    ),
  });

  const defenseCard = darkCard(
    [sectionHeader("iconShield", "DEFENSE & DAMAGE NEGATION", "BASE / FULL BUFF"), defenseTable],
    { padding: [7.5, 8.5], gap: 5, label: "defense-card" },
  );

  const resistanceCard = darkCard(
    [
      sectionHeader("iconTalisman", "STATUS RESISTANCES", "SCALE 0-500"),
      stack(
        { gap: 4.2, align: "stretch" },
        RESISTANCES.map((r) => {
          const filled = Math.min(r.value, r.maxScale);
          const rest = Math.max(0, r.maxScale - filled);
          return stack({ gap: 1.8, align: "stretch" }, [
            row({ valign: "center" }, [
              text("statName", [
                strong(r.name),
                span({ color: "subtle", size: 6.2 }, `  (${r.protects})`),
              ]),
              spring(1),
              text("statNum", String(r.value), { align: "end" }),
            ]),
            box(
              {
                height: 4.2,
                fill: "well",
                stroke: { weight: 0.45, color: "rule" },
                align: "stretch",
                valign: "stretch",
              },
              row({ valign: "stretch" }, [
                flex(filled, box({ fill: r.color })),
                rest > 0 ? flex(rest, box({})) : null,
              ]),
            ),
          ]);
        }),
      ),
    ],
    { padding: [7, 8.5], gap: 4.5, label: "resistance-card" },
  );

  const middleBand = grid(
    {
      columns: [pt(264), fr(1)],
      colGap: 11,
      align: "stretch",
      valign: "stretch",
      label: "middle-band",
    },
    [
      stack({ gap: 8, align: "stretch" }, [attributesCard, flaskCard]),
      stack({ gap: 8, align: "stretch" }, [defenseCard, resistanceCard]),
    ],
  );

  // ── Full-Width Equipped Armaments ──────────────────────────────────────────
  const armamentsTable = table({
    tableStyle: "obsidian",
    label: "armaments-table",
    columns: [
      tableColumn(pt(35), { align: "center", textStyle: "statAbbr" }),
      tableColumn(fr(1.55)),
      tableColumn(fr(1.0), { textStyle: "tableMuted" }),
      tableColumn(pt(70), { align: "center", textStyle: "tableMono" }),
      tableColumn(pt(92), { align: "end", textStyle: "tableMonoBold" }),
      tableColumn(pt(36), { align: "end", textStyle: "tableMono" }),
    ],
    headers: [
      tableHeaderRow([
        tableCell("SLOT", { align: "center" }),
        "ARMAMENT & AFFINITY",
        "ASH OF WAR / SKILL",
        tableCell("STR/DEX/FTH", { align: "center" }),
        tableCell("AR / RATING", { align: "end" }),
        tableCell("WT.", { align: "end" }),
      ]),
    ],
    rows: ARMAMENTS.map((w) =>
      tableRow([
        w.slot,
        [strong(w.name), span({ color: "muted", size: 6.5 }, `  [${w.affinity}]`)],
        w.skill,
        tableCell(scalingInline(w.scaling), { align: "center" }),
        tableCell(
          [strong(w.attackRating), span({ color: "muted", size: 6.2 }, `  (${w.detail})`)],
          { align: "end" },
        ),
        w.weight.toFixed(1),
      ]),
    ),
  });

  const armamentsCard = darkCard(
    [
      sectionHeader(
        "iconSword",
        "EQUIPPED ARMAMENTS",
        "WEIGHT SUBTOTAL: 23.5  |  TWO-HAND PRIMARY",
      ),
      armamentsTable,
    ],
    { padding: [7.5, 8.5], gap: 5, label: "armaments-card" },
  );

  // ── Bottom Split: Armor Set + Equipped Talismans ───────────────────────────
  const armorTable = table({
    tableStyle: "compact",
    label: "armor-table",
    columns: [
      tableColumn(pt(36), { textStyle: "badgeMono" }),
      tableColumn(fr(1.5)),
      tableColumn(pt(38), { align: "end", textStyle: "tableMono" }),
      tableColumn(pt(34), { align: "end", textStyle: "tableMonoBold" }),
      tableColumn(pt(32), { align: "end", textStyle: "tableMono" }),
    ],
    headers: [
      tableHeaderRow([
        "SLOT",
        "BASILICA PLATE PIECE",
        tableCell("PHYS", { align: "end" }),
        tableCell("POISE", { align: "end" }),
        tableCell("WT.", { align: "end" }),
      ]),
    ],
    rows: [
      ...ARMOR_PIECES.map((a) =>
        tableRow([
          tableCell(a.slot, { color: "gold" }),
          a.name,
          a.physNeg,
          String(a.poise),
          a.weight.toFixed(1),
        ]),
      ),
      tableRow(
        [
          tableCell("TOTAL", { color: "goldBright" }),
          tableCell(strong("Cinder-Sworn Basilica Set")),
          tableCell("38.4%", { align: "end", color: "gold" }),
          tableCell("58", { align: "end", color: "goldBright" }),
          tableCell("32.5", { align: "end", color: "gold" }),
        ],
        { kind: "total", fill: "well" },
      ),
    ],
  });

  const armorCard = darkCard(
    [sectionHeader("iconShield", "ATTIRES & POISE", "58 POISE  |  32.5 WT"), armorTable],
    { padding: [7.5, 8.5], gap: 5, label: "armor-card" },
  );

  const talismansCard = darkCard(
    [
      sectionHeader("iconTalisman", "EQUIPPED TALISMANS", "4 SLOTS  |  3.8 WT"),
      grid(
        { cols: 2, gap: 5.5, align: "stretch", valign: "stretch" },
        TALISMANS.map((t) =>
          box(
            {
              fill: "well",
              stroke: {
                top: { weight: 1.1, color: "goldDim" },
                right: { weight: 0.5, color: "rule" },
                bottom: { weight: 0.5, color: "rule" },
                left: { weight: 0.5, color: "rule" },
              },
              padding: [5, 6],
              align: "stretch",
            },
            stack({ gap: 1.8, align: "stretch" }, [
              row({ valign: "center" }, [
                text("badgeMono", t.tag, { color: "gold" }),
                spring(1),
                text("metricSub", `${t.weight.toFixed(1)} wt`),
              ]),
              text("body", strong(t.name)),
              text("bodyMuted", t.effect),
            ]),
          ),
        ),
      ),
    ],
    { padding: [7.5, 8.5], gap: 5, label: "talismans-card" },
  );

  const bottomBand = grid(
    {
      columns: [pt(266), fr(1)],
      colGap: 11,
      align: "stretch",
      valign: "stretch",
      label: "armor-talismans-band",
    },
    [armorCard, talismansCard],
  );

  return pageFrame(
    stack({ gap: 10.5, align: "stretch" }, [
      heroRow,
      middleBand,
      armamentsCard,
      bottomBand,
      spring(1),
      folioFooter(
        "Ashen Sun-Oath Build Ledger  |  Zero-overflow deterministic PDF",
        "#grimoire",
        "Jump to Scaling Curves & Grimoire",
        "grimoire",
      ),
    ]),
  );
}

// ── Page 2: Scaling Curves, Defensive Profile, Grimoire & Chronicle ──────────

function buildPage2Grimoire(): NodeSpec {
  const headerBar = stack({ gap: 5, align: "stretch" }, [
    row({ valign: "center" }, [
      stack({ gap: 1.5, align: "start" }, [
        text("eyebrow", "FOLIO II  |  SCALING ANALYTICS, GRIMOIRE & CHRONICLE"),
        text("pageTwoTitle", `${CHARACTER.name}  -  GRIMOIRE`),
      ]),
      spring(1),
      box(
        {
          fill: "goldWash",
          stroke: { weight: 0.65, color: "goldDim" },
          padding: [4, 7.5],
        },
        text("footerText", [link("#status", ["<- Character Status (p. ", pageRef("status"), ")"])]),
      ),
    ]),
    box(
      { height: 9, align: "stretch", valign: "center" },
      image("dividerOrnament", { fit: "contain" }),
    ),
  ]);

  // ── Chart 1: Weapon AR & Incantation Scaling Curve ─────────────────────────
  const scalingChart = exhibit({
    fill: "card",
    stroke: { weight: 0.7, color: "rule" },
    padding: [8, 9],
    gap: 4.5,
    headerGap: 1.5,
    label: "scaling-curve-exhibit",
    title: text("chartTitle", "Attack Rating & Sacred Seal Scaling (Levels 20-99)"),
    subtitle: text(
      "chartSub",
      "Sun-Split Halberd +25 (2H Heavy vs. Flame Art) & Seal; 54* STR locks 841 AR",
    ),
    body: chart(
      multiScenarioLines({
        categories: SCALING_CURVE.categories,
        series: [
          lineSeries("Heavy 2H AR", SCALING_CURVE.heavyHalberd2h, {
            color: "goldBright",
            marker: "circle",
          }),
          lineSeries("Flame Art AR", SCALING_CURVE.flameArtHalberd, {
            color: "ember",
            marker: "diamond",
          }),
          lineSeries("Seal Incant", SCALING_CURVE.sacredSealIncant, {
            color: "cerulean",
            lineStyle: "dashed",
            marker: "triangleUp",
          }),
        ],
        axisLabel: "Rating",
        valueFmt: "{:,.0f}",
        yLim: [120, 1040],
        endLabels: "none",
        legendLoc: "top",
        marks: [
          categoryBand(5, 7, {
            label: "Soft-Cap 60-80",
            labelPlacement: "inline",
            color: "gold",
            opacity: 0.14,
            edgeStyle: "dashed",
          }),
          pointMarker({
            categoryIndex: SCALING_CURVE.buildIndex,
            value: 841,
            shape: "diamond",
            color: "goldBright",
          }),
          callout({
            categoryIndex: SCALING_CURVE.buildIndex,
            value: 841,
            text: "Build Lock: 841 AR",
            color: "goldBright",
          }),
        ],
      }),
    ),
    source: text(
      "sectionSub",
      "54 base STR yields 81 eff. STR two-handed (88 ignited), clearing the 80 soft-cap.",
    ),
  });

  // ── Chart 2: Football Field Damage Negation Range ──────────────────────────
  const negationChart = exhibit({
    fill: "card",
    stroke: { weight: 0.7, color: "rule" },
    padding: [8, 9],
    gap: 4.5,
    headerGap: 1.5,
    label: "negation-range-exhibit",
    title: text("chartTitle", "Damage Negation: Base to Peak Buff"),
    subtitle: text("chartSub", "Unbuffed armor -> Oath (diamond) -> Full fog-gate stack"),
    body: chart(
      footballField({
        ranges: NEGATION_RANGES.map((r) =>
          footballFieldRange(r.label, r.low, r.high, {
            midpoint: r.mid,
            color: r.color,
          }),
        ),
        valueFmt: "{:.1f}%",
        xLim: [14, 80],
        rangeLabel: "Base -> Peak",
        midpointLabel: "Oath Only",
        legendLoc: "top",
        marks: [
          referenceLine(50, {
            label: "50% Endgame Target",
            labelPlacement: "legend",
            color: "ember",
            lineStyle: "dashed",
          }),
        ],
      }),
    ),
    source: text("sectionSub", "Stack: Basilica Plate, Ironclad Sigil +2, Opaline Tear & Oath."),
  });

  const chartsRow = grid(
    {
      columns: [fr(1.26), fr(1)],
      rows: [pt(234)],
      colGap: 11,
      align: "stretch",
      valign: "stretch",
      label: "charts-row",
    },
    [scalingChart, negationChart],
  );

  // ── Memorized Incantations Grimoire Table ──────────────────────────────────
  const grimoireTable = table({
    tableStyle: "obsidian",
    label: "grimoire-table",
    columns: [
      tableColumn(fr(1.22)),
      tableColumn(pt(72), { textStyle: "tableMuted" }),
      tableColumn(pt(36), { align: "center", textStyle: "tableMonoBold" }),
      tableColumn(pt(30), { align: "end", textStyle: "tableMono" }),
      tableColumn(pt(36), { align: "end", textStyle: "tableMono" }),
      tableColumn(fr(1.92), { textStyle: "tableMuted" }),
    ],
    headers: [
      tableHeaderRow([
        "INCANTATION",
        "SCHOOL",
        tableCell("SLOTS", { align: "center" }),
        tableCell("FP", { align: "end" }),
        tableCell("FTH", { align: "end" }),
        "TACTICAL ROLE & STACKING RULE",
      ]),
    ],
    rows: INCANTATIONS.map((inc) =>
      tableRow([
        strong(inc.name),
        inc.school,
        tableCell(inc.slots === 2 ? "II" : "I", {
          align: "center",
          color: inc.slots === 2 ? "ember" : "gold",
        }),
        tableCell(String(inc.fp), { align: "end", color: "cerulean" }),
        String(inc.reqFth),
        inc.role,
      ]),
    ),
  });

  const grimoireCard = darkCard(
    [
      sectionHeader(
        "iconFlame",
        "MEMORIZED INCANTATIONS GRIMOIRE",
        `${CHARACTER.combat.memoryUsed} / ${CHARACTER.combat.memoryTotal} MEMORY SLOTS  |  CLAW-CINDER SEAL (318 INCANT)`,
      ),
      grimoireTable,
    ],
    { padding: [8, 9], gap: 5.5, label: "grimoire-card" },
  );

  // ── Bottom Left: Great Foes Expedition Chronicle ───────────────────────────
  const chronicleTable = table({
    tableStyle: "compact",
    label: "chronicle-table",
    columns: [
      tableColumn(fr(1.8)),
      tableColumn(autoTrack(), { align: "end", textStyle: "tableMono" }),
      tableColumn(pt(54), { align: "center", textStyle: "badgeMono" }),
    ],
    headers: [
      tableHeaderRow([
        "GREAT FOE & SANCTUM",
        tableCell("TRY", { align: "end" }),
        tableCell("STATUS", { align: "center" }),
      ]),
    ],
    rows: FOE_CHRONICLE.map((f) =>
      tableRow([
        [strong(f.foe), "\n", span({ color: "muted", size: 6.2 }, `${f.domain}  |  ${f.reward}`)],
        f.attempts,
        tableCell(f.status, {
          align: "center",
          color: f.status === "FELLED" ? "felled" : "awaiting",
        }),
      ]),
    ),
  });

  const chronicleCard = darkCard(
    [
      sectionHeader("iconCrown", "EXPEDITION CHRONICLE", "3 / 4 REMEMBRANCES"),
      chronicleTable,
      box(
        {
          fill: "well",
          stroke: { weight: 0.5, color: "rule" },
          padding: [5, 6.5],
          align: "stretch",
        },
        text("bodyMuted", [
          strong("Active Objective: "),
          "Ascend the Crown of Cinders and kindle the Seventh Bell against Sol-Ignis. Swap ",
          strong("Cinder Within"),
          " to ",
          strong("Ash-Veil Fortification"),
          " for Phase II solar bursts.",
        ]),
      ),
    ],
    { padding: [8, 9], gap: 5.5, label: "chronicle-card" },
  );

  // ── Bottom Right: Scoped Antique-Vellum Field Marginalia Card ──────────────
  // Demonstrates bidirectional box({ theme: "vellumMarginalia" }) theme switching!
  const rotationSteps = [
    ["01", "Wondrous Physick", "Opaline + Flame-Shroud (180s window)"],
    ["02", "Oath of the Sun-Crowned", "Aura: +15% DMG, +10% Neg. (80s)"],
    ["03", "Cinder Within", "Body: +20% Phys/Fire DMG (30s burst)"],
    ["04", "Two-Hand Sun-Split Halberd", "Cinder Tempest -> Misericorde crit"],
  ] as const;

  const vellumCard = box(
    {
      theme: "vellumMarginalia",
      fill: linearGradient({
        start: { x: 0, y: 0 },
        end: { x: 1, y: 1 },
        stops: [
          { offset: 0, color: "paper" },
          { offset: 1, color: "paperDeep" },
        ],
      }),
      stroke: { weight: 1.1, color: "border" },
      padding: [8.5, 10],
      align: "stretch",
      label: "vellum-marginalia-card",
    },
    stack({ gap: 5, align: "stretch" }, [
      row({ valign: "center" }, [
        text("eyebrow", "BASILICA FIELD MARGINALIA"),
        spring(1),
        text("seedMono", "FOLIO NOTE VII"),
      ]),
      text("title", "The Seventh Bell-Bearer's Vow"),
      text(
        "epigraph",
        '"Strike thrice before the ember cools; let the oath hold when steel falters, and bear no iron heavy enough to stay thy step."',
      ),
      hRule({ weight: 0.65, color: "rule" }),
      text("eyebrow", "FOG-GATE BUFF ROTATION"),
      stack(
        { gap: 3.6, align: "stretch" },
        rotationSteps.map(([num, name, note]) =>
          row({ gap: 5, valign: "start" }, [
            box({ width: 14 }, text("stepNum", num)),
            flex(
              1,
              text("body", [strong(name), span({ color: "inkMuted", size: 6.5 }, ` - ${note}`)]),
            ),
          ]),
        ),
      ),
      hRule({ weight: 0.5, color: "rule" }),
      text("eyebrow", "MATCHUP SWAP-INS"),
      text("body", [
        strong("Magic: "),
        "Ironclad -> Spelldrake +2. ",
        strong("Holy: "),
        "Cinder Within -> Ash-Veil (+60% neg.).",
      ]),
      hRule({ weight: 0.5, color: "rule" }),
      row({ valign: "center" }, [
        text("seedMono", "RL150  55/22/28/54/14/9/40/7"),
        spring(1),
        text("seedMono", "MED. 64.2%"),
      ]),
    ]),
  );

  const bottomBand = grid(
    {
      columns: [fr(1.16), fr(1)],
      colGap: 11,
      align: "stretch",
      valign: "stretch",
      label: "chronicle-marginalia-band",
    },
    [chronicleCard, vellumCard],
  );

  const quickBeltCard = darkCard(
    [
      sectionHeader(
        "iconTalisman",
        "QUICK-ITEM BELT & SPIRIT ASH SUMMON",
        "BOSS LOADOUT  |  ACTIVE POUCH",
      ),
      grid(
        { cols: 5, colGap: 6, align: "stretch", valign: "stretch" },
        QUICK_BELT.map((slot) =>
          box(
            {
              fill: "well",
              stroke: {
                top: { weight: 1.1, color: slot.accent },
                right: { weight: 0.5, color: "rule" },
                bottom: { weight: 0.5, color: "rule" },
                left: { weight: 0.5, color: "rule" },
              },
              padding: [4.5, 5.5],
              align: "stretch",
            },
            stack({ gap: 1.5, align: "stretch" }, [
              text("badgeMono", slot.slot, { color: slot.accent }),
              text("body", strong(slot.item)),
              text("metricSub", slot.detail),
            ]),
          ),
        ),
      ),
    ],
    { padding: [6, 8.5], gap: 4.5, label: "quick-belt-card" },
  );

  return pageFrame(
    stack({ gap: 8.5, align: "stretch" }, [
      headerBar,
      chartsRow,
      grimoireCard,
      bottomBand,
      quickBeltCard,
      spring(1),
      folioFooter(
        "Ashen Sun-Oath Build Ledger  |  Scoped vellum marginalia + native vector charts",
        "#arsenal",
        "Jump to Arsenal & Boss Matchups",
        "arsenal",
      ),
    ]),
  );
}

// ── Page 3: Arsenal Damage Composition & Great Foe Matchups ──────────────────

function buildPage3Arsenal(): NodeSpec {
  const headerBar = stack({ gap: 5, align: "stretch" }, [
    row({ valign: "center" }, [
      stack({ gap: 1.5, align: "start" }, [
        text("eyebrow", "FOLIO III  |  ARSENAL COMPOSITION & BOSS MATCHUP TELEMETRY"),
        text("pageTwoTitle", `${CHARACTER.name}  -  COMBAT ANALYTICS`),
      ]),
      spring(1),
      row({ gap: 6, valign: "center" }, [
        box(
          {
            fill: "goldWash",
            stroke: { weight: 0.65, color: "goldDim" },
            padding: [4, 7.5],
          },
          text("footerText", [link("#grimoire", ["<- Grimoire (p. ", pageRef("grimoire"), ")"])]),
        ),
        box(
          {
            fill: "well",
            stroke: { weight: 0.65, color: "ruleStrong" },
            padding: [4, 7.5],
          },
          text("footerText", [link("#status", ["Status (p. ", pageRef("status"), ")"])]),
        ),
      ]),
    ]),
    box(
      { height: 9, align: "stretch", valign: "center" },
      image("dividerOrnament", { fit: "contain" }),
    ),
  ]);

  // ── Chart 1: Positive Stacked Horizontal AR Breakdown ──────────────────────
  const arChart = exhibit({
    fill: "card",
    stroke: { weight: 0.7, color: "rule" },
    padding: [8, 9],
    gap: 4.5,
    headerGap: 1.5,
    height: 228,
    label: "ar-composition-exhibit",
    title: text("chartTitle", "Attack Rating Composition by Loadout & Buff Tier (AR)"),
    subtitle: text(
      "chartSub",
      "Base weapon AR + STR/FTH stat scaling + fog-gate Aura/Body buffs; inside-segment values auto-fit with contrast gating",
    ),
    body: chart(
      stackedHorizontalBars({
        categories: AR_COMPOSITION.map((r) => r.label),
        axisLabel: "Attack Rating (AR)",
        valueFmt: "{:,.0f}",
        showTotals: true,
        segmentLabels: "fit",
        legendLoc: "top",
        series: [
          barSeries(
            "Base Weapon",
            AR_COMPOSITION.map((r) => r.baseAr),
            { color: "goldDim" },
          ),
          barSeries(
            "STR/FTH Scaling",
            AR_COMPOSITION.map((r) => r.scalingAr),
            { color: "gold" },
          ),
          barSeries(
            "Oath / Fire Buff",
            AR_COMPOSITION.map((r) => r.buffAr),
            { color: "ember" },
          ),
        ],
        marks: [
          referenceLine(800, {
            label: "800 AR Endgame Benchmark",
            labelPlacement: "legend",
            color: "viridian",
            lineStyle: "dashed",
          }),
          callout({
            categoryIndex: 0,
            value: 1160,
            text: "Peak Burst: 1,160 AR (+38%)",
            color: "ember",
          }),
        ],
      }),
      { label: "chart-ar-composition" },
    ),
    source: text(
      "sectionSub",
      "Unbuffed Heavy 2H Halberd (841 AR) already clears the 800 AR threshold; Oath (+15%) + Cinder Within (+20%) stack multiplicatively (+38%).",
    ),
  });

  // ── Chart 2: Diverging Stacked Horizontal Boss Matchups ────────────────────
  const matchupChart = exhibit({
    fill: "card",
    stroke: { weight: 0.7, color: "rule" },
    padding: [8, 9],
    gap: 4.5,
    headerGap: 1.5,
    height: 230,
    label: "boss-matchup-exhibit",
    title: text("chartTitle", "Great Foe Encounter Matchups: Build Edge (+) vs. Boss Resist (-)"),
    subtitle: text(
      "chartSub",
      "Positive offense/affinity edge stacks right of 0%; boss armor & elemental resistances stack left; bold totals print net damage modifier",
    ),
    body: chart(
      stackedHorizontalBars({
        categories: BOSS_MATCHUPS.map((r) => r.label),
        axisLabel: "Effective Damage Modifier (%)",
        valueFmt: "{:+.0f}%",
        xLim: [-50, 55],
        showTotals: true,
        segmentLabels: "fit",
        legendLoc: "top",
        series: [
          barSeries(
            "Build / Buff Edge (+)",
            BOSS_MATCHUPS.map((r) => r.offenseEdgePct),
            { color: "viridian" },
          ),
          barSeries(
            "Boss Armor Mitig. (-)",
            BOSS_MATCHUPS.map((r) => r.armorMitPct),
            { color: "cerulean" },
          ),
          barSeries(
            "Elem. / Holy Resist (-)",
            BOSS_MATCHUPS.map((r) => r.elemResistPct),
            { color: "crimson" },
          ),
        ],
        marks: [
          valueBand(-50, 0, {
            label: "Mitigation Drag",
            labelPlacement: "legend",
            color: "crimson",
            opacity: 0.1,
            edgeStyle: "dotted",
          }),
          callout({
            categoryIndex: 4,
            value: -44,
            text: "Ph. II: Swap Ash-Veil",
            color: "crimson",
          }),
        ],
      }),
      { label: "chart-boss-matchups" },
    ),
    source: text(
      "sectionSub",
      "Sol-Ignis Phase II solar resistance (-24%) pushes net damage modifier to -24%, motivating Folio II's Ash-Veil Fortification swap.",
    ),
  });

  // ── Tactical Matchup Swap Table ────────────────────────────────────────────
  const matchupTable = table({
    tableStyle: "obsidian",
    label: "matchup-swap-table",
    columns: [
      tableColumn(fr(1.25)),
      tableColumn(pt(72), { textStyle: "tableMonoBold" }),
      tableColumn(pt(78), { textStyle: "tableMuted" }),
      tableColumn(pt(42), { align: "end", textStyle: "tableMonoBold" }),
      tableColumn(fr(1.75), { textStyle: "tableMuted" }),
    ],
    headers: [
      tableHeaderRow([
        "GREAT FOE",
        "VULNERABLE",
        "KEY RESIST",
        tableCell("NET", { align: "end" }),
        "TACTICAL LOADOUT & SWAP PLAN",
      ]),
    ],
    rows: BOSS_MATCHUPS.map((m) => {
      const net = m.offenseEdgePct + m.armorMitPct + m.elemResistPct;
      return tableRow([
        strong(m.foe),
        tableCell(m.weakTo, { color: "gold" }),
        m.keyResist,
        tableCell(`${net >= 0 ? "+" : ""}${net}%`, {
          align: "end",
          color: net >= 0 ? "felled" : "crimson",
        }),
        m.swapNote,
      ]);
    }),
  });

  const matchupTableCard = darkCard(
    [
      sectionHeader(
        "iconSword",
        "GREAT FOE TACTICAL SWAP MATRIX",
        "RECONCILED TO FOLIO II EXPEDITION CHRONICLE",
      ),
      matchupTable,
    ],
    { padding: [8, 9], gap: 5.5, label: "matchup-swap-card" },
  );

  // ── Equip Load Budget Summary Strip (derived from data.ts) ─────────────────
  const armamentWt = ARMAMENTS.reduce((acc, a) => acc + a.weight, 0);
  const armorWt = ARMOR_PIECES.reduce((acc, a) => acc + a.weight, 0);
  const talismanWt = TALISMANS.reduce((acc, t) => acc + t.weight, 0);
  const totalWt = armamentWt + armorWt + talismanWt;
  const medRollCapWt = CHARACTER.combat.maxEquipLoad * 0.7;
  const medMarginWt = medRollCapWt - totalWt;

  const weightCard = darkCard(
    [
      sectionHeader(
        "iconShield",
        "EQUIP LOAD & ROLL BUDGET RECONCILIATION",
        `${totalWt.toFixed(1)} / ${CHARACTER.combat.maxEquipLoad.toFixed(1)} WT (${CHARACTER.combat.equipPct} MED. LOAD)`,
      ),
      grid({ cols: 4, colGap: 7, align: "stretch", valign: "stretch" }, [
        metricTile(
          "ARMAMENTS (4 SLOTS)",
          `${armamentWt.toFixed(1)} wt`,
          `${((armamentWt / totalWt) * 100).toFixed(1)}% of equipped mass`,
        ),
        metricTile(
          "ARMOR PLATE (58 POISE)",
          `${armorWt.toFixed(1)} wt`,
          `${((armorWt / totalWt) * 100).toFixed(1)}% of equipped mass`,
        ),
        metricTile(
          "TALISMANS (4 CHARMS)",
          `${talismanWt.toFixed(1)} wt`,
          `${((talismanWt / totalWt) * 100).toFixed(1)}% of equipped mass`,
        ),
        metricTile(
          "MED. ROLL HEADROOM",
          `+${medMarginWt.toFixed(1)} wt`,
          `Below ${medRollCapWt.toFixed(1)} wt (70% cap)`,
        ),
      ]),
    ],
    { padding: [7, 9], gap: 5, label: "equip-budget-card" },
  );

  return pageFrame(
    stack({ gap: 8.5, align: "stretch" }, [
      headerBar,
      arChart,
      matchupChart,
      matchupTableCard,
      weightCard,
      spring(1),
      folioFooter(
        "Ashen Sun-Oath Build Ledger  |  Stacked horizontal AR & diverging boss matchup telemetry",
        "#status",
        "Return to Character Status",
        "status",
      ),
    ]),
  );
}

// ── Document Assembly ────────────────────────────────────────────────────────

const doc: BuiltDocument = builtDocument({
  spec: document({
    metadata: {
      title: "Seraiah of the Cinder Crown — Ashen Sun-Oath Character Ledger",
      author: "f10 Examples",
      subject: "Dark-fantasy Soulsborne RPG character status & build ledger",
      keywords: ["f10", "rpg", "character-sheet", "dark-fantasy", "soulsborne"],
    },
    defaultPageSize: A4,
    defaultTheme: "obsidianAsh",
    themes: {
      obsidianAsh,
      vellumMarginalia,
    },
    pages: [
      page(
        {
          id: "status",
          fill: "canvas",
          bookmark: "I. Character Status & Loadout",
        },
        buildPage1Status(),
      ),
      page(
        {
          id: "grimoire",
          fill: "canvas",
          bookmark: "II. Scaling Curves, Grimoire & Chronicle",
        },
        buildPage2Grimoire(),
      ),
      page(
        {
          id: "arsenal",
          fill: "canvas",
          bookmark: "III. Arsenal Composition & Boss Matchups",
        },
        buildPage3Arsenal(),
      ),
    ],
  }),
  assets: {
    portrait: assetFile("./assets/seraiah-portrait.svg"),
    greatSigil: assetFile("./assets/great-sigil-sun.svg"),
    cornerTl: assetFile("./assets/corner-tl.svg"),
    cornerTr: assetFile("./assets/corner-tr.svg"),
    cornerBl: assetFile("./assets/corner-bl.svg"),
    cornerBr: assetFile("./assets/corner-br.svg"),
    dividerOrnament: assetFile("./assets/divider-ornament.svg"),
    flaskCrimson: assetFile("./assets/flask-crimson.svg"),
    flaskCerulean: assetFile("./assets/flask-cerulean.svg"),
    flaskPhysick: assetFile("./assets/flask-physick.svg"),
    iconSword: assetFile("./assets/icon-sword.svg"),
    iconShield: assetFile("./assets/icon-shield.svg"),
    iconFlame: assetFile("./assets/icon-flame.svg"),
    iconTalisman: assetFile("./assets/icon-talisman.svg"),
    iconCrown: assetFile("./assets/icon-crown.svg"),
  },
});

export default doc;
