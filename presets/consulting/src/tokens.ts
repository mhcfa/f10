import { F10Error } from "f10";
import type { FillInput } from "f10";

export type ConsultingFormat = "16:9" | "4:5";

export type ConsultingThemeKey = "light" | "dark";

export type TitleBandMode = "fixed" | "auto";

export type GridFlow = "row" | "col";

export type GridDividers = "both" | "vertical" | "horizontal" | "none";

export type GridSpanInput =
  | `${number}x${number}`
  | { readonly colSpan: number; readonly rowSpan: number };

export type PageNumberDisplay = "page" | "pageOfTotal";

export type HeroAlign = "start" | "center";

export type HeroValign = "top" | "optical" | "center";

export type HeroTitleScale = "display" | "section";

export type HeroRule = "accent" | "none";

export type HeroMetaLayout = "row" | "stack";

export type BulletMarkerKind = "square" | "disc" | "dash" | "number";

export type SemanticTone = "primary" | "accent" | "positive" | "negative" | "warning" | "muted";

export type TakeawayTone = Exclude<SemanticTone, "muted">;

export type KpiDeltaLayout = "inline" | "below";

export const CONSULTING_COLOR_TOKENS = Object.freeze([
  "canvas",
  "surface",
  "cardFill",
  "ink",
  "body",
  "lead",
  "muted",
  "primary",
  "secondary",
  "accent",
  "positive",
  "negative",
  "warning",
  "benchmark",
  "actual",
  "forecast",
  "series1",
  "series2",
  "series3",
  "series4",
  "series5",
  "brandRule",
  "borderStrong",
  "borderLight",
  "forecastZone",
  "legendFill",
] as const);

export type ConsultingColorToken = (typeof CONSULTING_COLOR_TOKENS)[number];

export const CONSULTING_TEXT_STYLES = Object.freeze([
  "brandTitle",
  "tracker",
  "slideTitle",
  "lead",
  "moduleTitle",
  "subtitle",
  "body",
  "mono",
  "source",
  "pageNumber",
  "cardFooter",
  "kpiLabel",
  "kpiValue",
  "kpiDelta",
  "kpiNote",
  "takeaway",
  "tocHeader",
  "tocNum",
  "tocBody",
  "tocPage",
  "heroEyebrow",
  "heroNumeral",
  "heroTitleDisplay",
  "heroTitleSection",
  "heroSubtitle",
  "heroByline",
  "heroMetaLabel",
  "heroMetaValue",
  "heroNote",
  "disclaimer",
  "tableRegular",
  "tableRegularHeader",
  "tableRegularSection",
  "tableRegularSubtotal",
  "tableRegularTotal",
  "tableSchedule",
  "tableScheduleHeader",
  "tableScheduleSection",
  "tableScheduleSubtotal",
  "tableScheduleTotal",
] as const);

export type ConsultingTextStyle = (typeof CONSULTING_TEXT_STYLES)[number];

export const CONSULTING_TABLE_STYLES = Object.freeze(["regular", "schedule"] as const);

export type ConsultingTableStyle = (typeof CONSULTING_TABLE_STYLES)[number];

export interface ConsultingInsetsProfile {
  readonly chromeTopBottom: number;
  readonly chromeBotTop: number;
  readonly heroTop: number;
  readonly heroNoteTop: number;
  readonly disclaimerTop: number;
  readonly titleTop: number;
  readonly tocTop: number;
  readonly tocHeaderBottom: number;
  readonly tocRowX: number;
  readonly tocRowY: number;
  readonly cardFooterTop: number;
  readonly takeawayX: number;
  readonly takeawayY: number;
}

export interface ConsultingGapsProfile {
  readonly eyebrowToTitle: number;
  readonly titleToLead: number;
  readonly titleBelow: number;
  readonly moduleTitleToSubtitle: number;
  readonly moduleTitleToBody: number;
  readonly subtitleToBody: number;
  readonly moduleBody: number;
  readonly listItem: number;
  readonly kpiStack: number;
  readonly heroEyebrowBelow: number;
  readonly heroNumeralBelow: number;
  readonly heroTitleDisplayBelow: number;
  readonly heroTitleSectionBelow: number;
  readonly heroRuleBelow: number;
  readonly heroSubtitleBelow: number;
  readonly heroBylineBelow: number;
  readonly heroMetaBelow: number;
  readonly heroMetaStack: number;
  readonly heroMetaRow: number;
  readonly heroMetaCol: number;
  readonly brandRule: number;
  readonly footerCol: number;
  readonly tocCol: number;
  readonly tocColumns: number;
  readonly exhibitHeader: number;
  readonly exhibitBody: number;
}

export interface ConsultingListMarkerProfile {
  readonly squareSize: number;
  readonly discSize: number;
  readonly dashWidth: number;
  readonly dashThickness: number;
  readonly squareIndent: number;
  readonly discIndent: number;
  readonly dashIndent: number;
  readonly numberIndent: number;
  readonly subIndent: number;
}

export interface ConsultingMaxWidthsProfile {
  readonly brandRuleLen: number;
  readonly hero: number;
  readonly heroSectionTitle: number;
  readonly heroSubtitle: number;
  readonly heroRule: number;
  readonly heroNote: number;
  readonly disclaimer: number;
  readonly tocColNum: number;
}

export interface ConsultingFormatProfile {
  readonly format: ConsultingFormat;
  readonly pageWidth: number;
  readonly pageHeight: number;
  readonly padX: number;
  readonly topBand: number;
  readonly botBand: number;
  readonly containerHeight: number;
  readonly titleBand: number;
  readonly bodyWidth: number;
  readonly gridCols: number;
  readonly gridRows: number;
  readonly hairlineWeight: number;
  readonly chromeRuleWeight: number;
  readonly heroMetaLayout: HeroMetaLayout;
  readonly edgeTop: number;
  readonly edgeLeft: number;
  readonly edgeRight: number;
  readonly edgeBottom: number;
  readonly floorInset: number;
  readonly dividedInsetX: number;
  readonly dividedInsetY: number;
  readonly tintedCardPadding: number;
  readonly cardFooterMinGap: number;
  readonly insets: ConsultingInsetsProfile;
  readonly gaps: ConsultingGapsProfile;
  readonly listMarker: ConsultingListMarkerProfile;
  readonly maxWidths: ConsultingMaxWidthsProfile;
}

const PROFILE_16X9: ConsultingFormatProfile = Object.freeze({
  format: "16:9",
  pageWidth: 960,
  pageHeight: 540,
  padX: 30,
  topBand: 25.5,
  botBand: 42,
  containerHeight: 472.5,
  titleBand: 85.5,
  bodyWidth: 900,
  gridCols: 12,
  gridRows: 6,
  hairlineWeight: 0.5,
  chromeRuleWeight: 0.75,
  heroMetaLayout: "row",
  edgeTop: 3,
  edgeLeft: 0,
  edgeRight: 0,
  edgeBottom: 0,
  floorInset: 4.5,
  dividedInsetX: 16.5,
  dividedInsetY: 15,
  tintedCardPadding: 12,
  cardFooterMinGap: 9,
  insets: Object.freeze({
    chromeTopBottom: 6.75,
    chromeBotTop: 4.5,
    heroTop: 36,
    heroNoteTop: 10,
    disclaimerTop: 6,
    titleTop: 10.5,
    tocTop: 3,
    tocHeaderBottom: 4.5,
    tocRowX: 4.5,
    tocRowY: 9,
    cardFooterTop: 5.25,
    takeawayX: 10.5,
    takeawayY: 7.5,
  }),
  // Inter-block gaps calibrated by subtracting Instrument Sans line-box half-leadings
  // from f12 Typst block/item spacings so vertical rhythm matches without spurious overflow.
  gaps: Object.freeze({
    eyebrowToTitle: 3,
    titleToLead: 7.5,
    titleBelow: 7.5,
    moduleTitleToSubtitle: 1.5,
    moduleTitleToBody: 12.5,
    subtitleToBody: 7.5,
    moduleBody: 7.5,
    listItem: 7.5,
    kpiStack: 1,
    heroEyebrowBelow: 6,
    heroNumeralBelow: 19,
    heroTitleDisplayBelow: 12,
    heroTitleSectionBelow: 7,
    heroRuleBelow: 13.25,
    heroSubtitleBelow: 20.5,
    heroBylineBelow: 19.25,
    heroMetaBelow: 21.25,
    heroMetaStack: 1,
    heroMetaRow: 9.25,
    heroMetaCol: 36,
    brandRule: 7.5,
    footerCol: 12,
    tocCol: 10.5,
    tocColumns: 18,
    exhibitHeader: 2,
    exhibitBody: 7.5,
  }),
  listMarker: Object.freeze({
    squareSize: 2.75,
    discSize: 2.75,
    dashWidth: 5,
    dashThickness: 0.9,
    squareIndent: 9,
    discIndent: 9,
    dashIndent: 11,
    numberIndent: 18,
    subIndent: 12,
  }),
  maxWidths: Object.freeze({
    brandRuleLen: 8.25,
    hero: 720,
    heroSectionTitle: 645,
    heroSubtitle: 615,
    heroRule: 48,
    heroNote: 500,
    disclaimer: 680,
    tocColNum: 36,
  }),
});

const PROFILE_4X5: ConsultingFormatProfile = Object.freeze({
  format: "4:5",
  pageWidth: 540,
  pageHeight: 675,
  padX: 36,
  topBand: 36,
  botBand: 48,
  containerHeight: 591,
  titleBand: 150,
  bodyWidth: 468,
  gridCols: 12,
  gridRows: 6,
  hairlineWeight: 0.5,
  chromeRuleWeight: 0.75,
  heroMetaLayout: "stack",
  edgeTop: 3,
  edgeLeft: 0,
  edgeRight: 0,
  edgeBottom: 0,
  floorInset: 4.5,
  dividedInsetX: 16.5,
  dividedInsetY: 15,
  tintedCardPadding: 12,
  cardFooterMinGap: 9,
  insets: Object.freeze({
    chromeTopBottom: 6.75,
    chromeBotTop: 6,
    heroTop: 48,
    heroNoteTop: 12,
    disclaimerTop: 6,
    titleTop: 15,
    tocTop: 4.5,
    tocHeaderBottom: 6,
    tocRowX: 4.5,
    tocRowY: 10.5,
    cardFooterTop: 6,
    takeawayX: 13.5,
    takeawayY: 10.5,
  }),
  gaps: Object.freeze({
    eyebrowToTitle: 4,
    titleToLead: 5,
    titleBelow: 10,
    moduleTitleToSubtitle: 1.5,
    moduleTitleToBody: 6.5,
    subtitleToBody: 3.5,
    moduleBody: 9.5,
    listItem: 6.5,
    kpiStack: 1,
    heroEyebrowBelow: 7,
    heroNumeralBelow: 18,
    heroTitleDisplayBelow: 13.5,
    heroTitleSectionBelow: 8,
    heroRuleBelow: 14.75,
    heroSubtitleBelow: 23.25,
    heroBylineBelow: 22,
    heroMetaBelow: 24.5,
    heroMetaStack: 1,
    heroMetaRow: 10,
    heroMetaCol: 36,
    brandRule: 7.5,
    footerCol: 12,
    tocCol: 10.5,
    tocColumns: 18,
    exhibitHeader: 2.5,
    exhibitBody: 9,
  }),
  listMarker: Object.freeze({
    squareSize: 4,
    discSize: 4,
    dashWidth: 7,
    dashThickness: 1.2,
    squareIndent: 14,
    discIndent: 14,
    dashIndent: 16,
    numberIndent: 28,
    subIndent: 18,
  }),
  maxWidths: Object.freeze({
    brandRuleLen: 9,
    hero: 468,
    heroSectionTitle: 468,
    heroSubtitle: 468,
    heroRule: 48,
    heroNote: 468,
    disclaimer: 468,
    tocColNum: 36,
  }),
});

export const CONSULTING_FORMATS: Readonly<Record<ConsultingFormat, ConsultingFormatProfile>> =
  Object.freeze({
    "16:9": PROFILE_16X9,
    "4:5": PROFILE_4X5,
  });

/**
 * Safely formats an untrusted runtime value for diagnostics without triggering
 * `TypeError` on null-prototype objects (`Object.create(null)`).
 */
export function formatUnknown(value: unknown): string {
  if (
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean" ||
    typeof value === "bigint" ||
    typeof value === "symbol" ||
    value === null ||
    value === undefined
  ) {
    return String(value);
  }
  return Array.isArray(value) ? "[array]" : "[object]";
}

/**
 * Resolves the calibrated geometry and spacing profile for `format` (defaults to `"16:9"`).
 */
export function resolveFormatProfile(format: ConsultingFormat = "16:9"): ConsultingFormatProfile {
  if (format === "16:9") {
    return CONSULTING_FORMATS["16:9"];
  }
  if (format === "4:5") {
    return CONSULTING_FORMATS["4:5"];
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid consulting format \`${formatUnknown(format)}\`: expected "16:9" or "4:5"`,
    { astPath: "format" },
  );
}

/**
 * Defaults `fill` to `"canvas"` when `theme` is scoped without an explicit `fill`
 * (strict `!== undefined` preserves runtime `fill: null` for fail-fast core validation).
 */
export function resolveScopedSurfaceFill(
  fill: FillInput | undefined,
  theme: string | undefined,
): FillInput | undefined {
  return fill !== undefined ? fill : theme !== undefined ? "canvas" : undefined;
}
