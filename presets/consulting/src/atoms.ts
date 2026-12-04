import {
  F10Error,
  box,
  dashMarker,
  discMarker,
  exhibit,
  list,
  normalizeFiniteNumber,
  numberMarker,
  span,
  squareMarker,
  stack,
  strong,
  text,
  textRun,
} from "f10";
import type {
  BoxStrokeInput,
  EdgesInput,
  ExhibitOptions,
  FillInput,
  InlineInput,
  InlineSpec,
  InlinesInput,
  ListItemObjectInput,
  ListItemSpec,
  ListMarkerSpec,
  Maybe,
  NodeSpec,
  SlotSizeSpec,
  TextAlign,
} from "f10";

import {
  applyFinancialTextRules,
  assertNever,
  assertNonEmptyInlines,
  assertNonEmptyString,
  assertPlainRecord,
  assertTextAlign,
  compactMaybe,
  formatUnknown,
  getOwnOption,
  getOwnProp,
  inlineHasContent,
  isPlainRecord,
  isReadonlyArray,
  normalizeFinancialInlines,
  replaceInlineSpacesWithNbsp,
  upper,
  withCycleGuard,
} from "./text.js";
import { getKpiDeltaStyle } from "./themes.js";
import type {
  BulletMarkerKind,
  ConsultingFormatProfile,
  KpiDeltaLayout,
  SemanticTone,
  TakeawayTone,
} from "./tokens.js";

export interface ExhibitFrameOptions {
  readonly tag?: string;
  readonly title?: InlinesInput;
  readonly subtitle?: InlinesInput;
  readonly body: NodeSpec;
  readonly bodySize?: SlotSizeSpec;
  readonly source?: InlinesInput;
  readonly fill?: FillInput;
  readonly stroke?: BoxStrokeInput;
  readonly padding?: EdgesInput;
  readonly radius?: number;
  readonly theme?: string;
  readonly label?: string;
}

export interface ParagraphOptions {
  readonly align?: TextAlign;
  readonly color?: string;
  readonly label?: string;
}

export interface BulletLeadItemInput {
  readonly lead: InlinesInput;
  readonly body: InlinesInput;
  readonly children?: readonly Maybe<BulletItemInput>[];
}

export interface BulletRunsItemInput {
  readonly runs: InlinesInput;
  readonly children?: readonly Maybe<BulletItemInput>[];
}

export type BulletItemInput =
  | string
  | InlineSpec
  | readonly Maybe<InlineInput>[]
  | ListItemObjectInput
  | BulletRunsItemInput
  | BulletLeadItemInput;

export interface BulletsOptions {
  readonly marker?: BulletMarkerKind;
  readonly start?: number;
  readonly suffix?: string;
  readonly indent?: number;
  readonly subIndent?: number;
  readonly itemGap?: number;
  readonly markerColor?: string;
  readonly color?: string;
  readonly label?: string;
}

export interface KpiOptions {
  readonly label: InlinesInput;
  readonly value: InlinesInput;
  readonly delta?: InlinesInput;
  readonly deltaTone?: SemanticTone;
  readonly deltaLayout?: KpiDeltaLayout;
  readonly note?: InlinesInput;
  readonly align?: TextAlign;
  readonly nodeLabel?: string;
}

export interface TakeawayOptions {
  readonly tone?: TakeawayTone;
  readonly label?: string;
}

function assertKpiDeltaLayout(value: unknown, astPath: string): KpiDeltaLayout {
  if (value === "inline" || value === "below") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid kpi deltaLayout \`${formatUnknown(value)}\` at \`${astPath}\`: expected "inline" | "below"`,
    { astPath },
  );
}

function assertSemanticTone(value: unknown, astPath: string): SemanticTone {
  if (
    value === "primary" ||
    value === "accent" ||
    value === "positive" ||
    value === "negative" ||
    value === "warning" ||
    value === "muted"
  ) {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid semantic tone \`${formatUnknown(value)}\` at \`${astPath}\`: expected "primary" | "accent" | "positive" | "negative" | "warning" | "muted"`,
    { astPath },
  );
}

function assertTakeawayTone(value: unknown, astPath: string): TakeawayTone {
  if (
    value === "primary" ||
    value === "accent" ||
    value === "positive" ||
    value === "negative" ||
    value === "warning"
  ) {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid takeaway tone \`${formatUnknown(value)}\` at \`${astPath}\`: expected "primary" | "accent" | "positive" | "negative" | "warning"`,
    { astPath },
  );
}

function assertBulletMarkerKind(value: unknown): BulletMarkerKind {
  if (value === "square" || value === "disc" || value === "dash" || value === "number") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid bullet marker \`${formatUnknown(value)}\` at \`marker\`: expected "square" | "disc" | "dash" | "number"`,
    { astPath: "marker" },
  );
}

function buildBulletMarker(
  kind: BulletMarkerKind,
  profile: ConsultingFormatProfile,
  start: number | undefined,
  suffix: string | undefined,
): { readonly marker: ListMarkerSpec; readonly defaultIndent: number } {
  switch (kind) {
    case "square":
      return {
        marker: squareMarker(profile.listMarker.squareSize),
        defaultIndent: profile.listMarker.squareIndent,
      };
    case "disc":
      return {
        marker: discMarker(profile.listMarker.discSize),
        defaultIndent: profile.listMarker.discIndent,
      };
    case "dash":
      return {
        marker: dashMarker(profile.listMarker.dashWidth, profile.listMarker.dashThickness),
        defaultIndent: profile.listMarker.dashIndent,
      };
    case "number":
      return {
        marker: numberMarker({
          ...(start !== undefined ? { start } : {}),
          ...(suffix !== undefined ? { suffix } : {}),
        }),
        defaultIndent: profile.listMarker.numberIndent,
      };
    default:
      return assertNever(kind, "bullet marker", "marker");
  }
}

function isBulletLeadItem(item: object): item is BulletLeadItemInput {
  return Object.hasOwn(item, "lead") || Object.hasOwn(item, "body");
}

function isBulletRunsItem(item: object): item is BulletRunsItemInput {
  return Object.hasOwn(item, "runs");
}

function normalizeBulletItem(item: unknown, astPath: string, seen: Set<object>): ListItemSpec {
  if (typeof item === "string") {
    return { runs: normalizeFinancialInlines(item, `${astPath}.runs`) };
  }
  if (Array.isArray(item)) {
    return { runs: normalizeFinancialInlines(item, `${astPath}.runs`) };
  }
  if (!isPlainRecord(item)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid bullet item at \`${astPath}\`: expected string, inline, array, { runs }, or { lead, body }`,
      { astPath },
    );
  }
  if (Object.hasOwn(item, "type")) {
    return { runs: normalizeFinancialInlines(item, `${astPath}.runs`) };
  }

  return withCycleGuard(
    item,
    astPath,
    seen,
    () => {
      const hasLeadShape = isBulletLeadItem(item);
      const hasRunsShape = isBulletRunsItem(item);
      if (hasLeadShape && hasRunsShape) {
        throw new F10Error(
          "INVALID_VALUE",
          `invalid bullet item at \`${astPath}\`: cannot mix \`runs\` with \`lead\`/\`body\``,
          { astPath },
        );
      }

      if (hasLeadShape) {
        const rawLead = getOwnProp(item, "lead");
        const rawBody = getOwnProp(item, "body");
        if (rawLead === undefined || rawBody === undefined) {
          throw new F10Error(
            "INVALID_VALUE",
            `invalid bullet item at \`${astPath}\`: bold lead-in items require both \`lead\` and \`body\``,
            { astPath },
          );
        }
        const leadRuns = assertNonEmptyInlines(rawLead, `${astPath}.lead`);
        const bodyRuns = normalizeFinancialInlines(rawBody, `${astPath}.body`);
        const combinedRuns: readonly InlineSpec[] = bodyRuns.some(inlineHasContent)
          ? [strong(leadRuns), textRun(" "), ...bodyRuns]
          : [strong(leadRuns)];
        const children = normalizeBulletChildren(
          getOwnProp(item, "children"),
          `${astPath}.children`,
          seen,
        );
        return children.length > 0 ? { runs: combinedRuns, children } : { runs: combinedRuns };
      }

      if (hasRunsShape) {
        const runs = normalizeFinancialInlines(getOwnProp(item, "runs"), `${astPath}.runs`);
        const children = normalizeBulletChildren(
          getOwnProp(item, "children"),
          `${astPath}.children`,
          seen,
        );
        return children.length > 0 ? { runs, children } : { runs };
      }

      throw new F10Error(
        "INVALID_VALUE",
        `invalid bullet item at \`${astPath}\`: expected string, inline, array, { runs }, or { lead, body }`,
        { astPath },
      );
    },
    "bullet",
  );
}

function normalizeBulletChildren(
  rawChildren: unknown,
  astPath: string,
  seen: Set<object>,
): readonly ListItemSpec[] {
  if (rawChildren === undefined) {
    return [];
  }
  if (!isReadonlyArray(rawChildren)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid bullet children at \`${astPath}\`: expected array`,
      {
        astPath,
      },
    );
  }
  return withCycleGuard(
    rawChildren,
    astPath,
    seen,
    () => {
      const out: ListItemSpec[] = [];
      for (const child of rawChildren) {
        if (child === null || child === undefined || child === false) {
          continue;
        }
        out.push(normalizeBulletItem(child, `${astPath}[${String(out.length)}]`, seen));
      }
      return out;
    },
    "bullet",
  );
}

/**
 * Consulting exhibit frame delegating directly to `f10`'s `exhibit()` with calibrated header/body
 * spacing and default `flex(1)` body sizing so bounded charts render with zero `UNBOUNDED_SIZE`.
 */
export function exhibitFrame(
  profile: ConsultingFormatProfile,
  options: ExhibitFrameOptions,
): NodeSpec {
  assertPlainRecord(options, "exhibitFrame");
  const body = getOwnOption(options, "body");
  if (!isPlainRecord(body) || typeof getOwnProp(body, "type") !== "string") {
    throw new F10Error("INVALID_VALUE", "exhibitFrame requires a valid `body` NodeSpec", {
      astPath: "body",
    });
  }

  const rawTag = getOwnOption(options, "tag");
  const rawTitle = getOwnOption(options, "title");
  const rawSubtitle = getOwnOption(options, "subtitle");
  const rawSource = getOwnOption(options, "source");
  const bodySize = getOwnOption(options, "bodySize");
  const fill = getOwnOption(options, "fill");
  const stroke = getOwnOption(options, "stroke");
  const padding = getOwnOption(options, "padding");
  const radius = getOwnOption(options, "radius");
  const theme = getOwnOption(options, "theme");
  const label = getOwnOption(options, "label");

  const tag = rawTag !== undefined ? assertNonEmptyString(rawTag, "tag") : undefined;
  const titleRuns = rawTitle !== undefined ? assertNonEmptyInlines(rawTitle, "title") : undefined;
  const subtitleRuns =
    rawSubtitle !== undefined ? assertNonEmptyInlines(rawSubtitle, "subtitle") : undefined;
  const sourceRuns =
    rawSource !== undefined ? assertNonEmptyInlines(rawSource, "source") : undefined;

  let titleNode: NodeSpec | undefined;
  if (tag !== undefined && titleRuns !== undefined) {
    titleNode = stack({ gap: profile.gaps.exhibitHeader, align: "stretch" }, [
      text("tracker", applyFinancialTextRules(upper(tag))),
      text("moduleTitle", titleRuns),
    ]);
  } else if (tag !== undefined) {
    titleNode = text("tracker", applyFinancialTextRules(upper(tag)));
  } else if (titleRuns !== undefined) {
    titleNode = text("moduleTitle", titleRuns);
  }

  const subtitleNode = subtitleRuns !== undefined ? text("subtitle", subtitleRuns) : undefined;
  const sourceNode = sourceRuns !== undefined ? text("source", sourceRuns) : undefined;

  const hasBoxWrapper =
    fill !== undefined ||
    stroke !== undefined ||
    padding !== undefined ||
    radius !== undefined ||
    theme !== undefined;

  const exhibitOpts: ExhibitOptions = {
    body,
    gap: profile.gaps.exhibitBody,
    headerGap: profile.gaps.exhibitHeader,
    ...(titleNode !== undefined ? { title: titleNode } : {}),
    ...(subtitleNode !== undefined ? { subtitle: subtitleNode } : {}),
    ...(sourceNode !== undefined ? { source: sourceNode } : {}),
    ...(bodySize !== undefined ? { bodySize } : {}),
    ...(fill !== undefined ? { fill } : {}),
    ...(stroke !== undefined ? { stroke } : {}),
    ...(padding !== undefined ? { padding } : {}),
    ...(radius !== undefined ? { radius } : {}),
    ...(theme !== undefined ? { theme } : {}),
    ...(hasBoxWrapper ? { align: "stretch", valign: "stretch" } : {}),
    ...(label !== undefined ? { label } : {}),
  };

  return exhibit(exhibitOpts);
}

/**
 * Styled consulting body paragraph with automatic non-breaking financial text rules.
 */
export function p(runs: InlinesInput, options?: ParagraphOptions): NodeSpec {
  if (options !== undefined) {
    assertPlainRecord(options, "p");
  }
  const rawAlign = getOwnOption(options, "align");
  const rawColor = getOwnOption(options, "color");
  const label = getOwnOption(options, "label");
  const align = rawAlign !== undefined ? assertTextAlign(rawAlign, "align") : undefined;
  const color = rawColor !== undefined ? assertNonEmptyString(rawColor, "color") : undefined;
  return text("body", normalizeFinancialInlines(runs, "runs"), {
    ...(align !== undefined ? { align } : {}),
    ...(color !== undefined ? { color } : {}),
    ...(label !== undefined ? { label } : {}),
  });
}

/**
 * Consulting bullet/numbered list supporting `square`, `disc`, `dash`, and `number` markers,
 * bold lead-in `{ lead, body }` items, nested children, and format-calibrated safe marker indents.
 * Empty `items: []` lowers cleanly to an empty `f10` `list`.
 */
export function bullets(
  profile: ConsultingFormatProfile,
  items: readonly Maybe<BulletItemInput>[],
  options?: BulletsOptions,
): NodeSpec {
  if (!isReadonlyArray(items)) {
    throw new F10Error("INVALID_VALUE", "invalid bullets items at `items`: expected array", {
      astPath: "items",
    });
  }
  if (options !== undefined) {
    assertPlainRecord(options, "bullets");
  }
  const rawMarker = getOwnOption(options, "marker");
  const start = getOwnOption(options, "start");
  const suffix = getOwnOption(options, "suffix");
  const rawIndent = getOwnOption(options, "indent");
  const rawSubIndent = getOwnOption(options, "subIndent");
  const rawItemGap = getOwnOption(options, "itemGap");
  const rawMarkerColor = getOwnOption(options, "markerColor");
  const rawColor = getOwnOption(options, "color");
  const label = getOwnOption(options, "label");

  const markerKind = rawMarker !== undefined ? assertBulletMarkerKind(rawMarker) : "square";

  if (markerKind !== "number" && start !== undefined) {
    throw new F10Error("INVALID_VALUE", '`start` is only valid when `marker` is "number"', {
      astPath: "start",
    });
  }
  if (markerKind !== "number" && suffix !== undefined) {
    throw new F10Error("INVALID_VALUE", '`suffix` is only valid when `marker` is "number"', {
      astPath: "suffix",
    });
  }

  const { marker, defaultIndent } = buildBulletMarker(markerKind, profile, start, suffix);

  const indent =
    rawIndent !== undefined ? normalizeFiniteNumber(rawIndent, "indent") : defaultIndent;
  const subIndent =
    rawSubIndent !== undefined
      ? normalizeFiniteNumber(rawSubIndent, "subIndent")
      : profile.listMarker.subIndent;
  const itemGap =
    rawItemGap !== undefined ? normalizeFiniteNumber(rawItemGap, "itemGap") : profile.gaps.listItem;
  const markerColor =
    rawMarkerColor !== undefined ? assertNonEmptyString(rawMarkerColor, "markerColor") : "muted";
  const color = rawColor !== undefined ? assertNonEmptyString(rawColor, "color") : undefined;

  const seen = new Set<object>();
  const normalizedItems = withCycleGuard(
    items,
    "items",
    seen,
    () =>
      compactMaybe(items).map((item, idx) =>
        normalizeBulletItem(item, `items[${String(idx)}]`, seen),
      ),
    "bullet",
  );

  return list(
    {
      textStyle: "body",
      marker,
      markerColor,
      indent,
      subIndent,
      itemGap,
      ...(color !== undefined ? { color } : {}),
      ...(label !== undefined ? { label } : {}),
    },
    normalizedItems,
  );
}

/**
 * Plain editorial KPI block with metric `label`, tabular `value`, optional semantic `delta` tag
 * (`"inline"` non-breaking default or `"below"` theme `kpiDelta` line), and optional `note`.
 * Pass `nodeLabel` to set the diagnostic `Node.label`.
 */
export function kpi(profile: ConsultingFormatProfile, options: KpiOptions): NodeSpec {
  assertPlainRecord(options, "kpi");
  const labelRuns = assertNonEmptyInlines(getOwnOption(options, "label"), "label");
  const valueRuns = assertNonEmptyInlines(getOwnOption(options, "value"), "value");
  const rawDelta = getOwnOption(options, "delta");
  const deltaRuns = rawDelta !== undefined ? assertNonEmptyInlines(rawDelta, "delta") : undefined;
  const rawDeltaTone = getOwnOption(options, "deltaTone");
  const deltaTone =
    rawDeltaTone !== undefined ? assertSemanticTone(rawDeltaTone, "deltaTone") : undefined;
  const rawDeltaLayout = getOwnOption(options, "deltaLayout");
  const deltaLayout: KpiDeltaLayout =
    rawDeltaLayout !== undefined ? assertKpiDeltaLayout(rawDeltaLayout, "deltaLayout") : "inline";
  const rawNote = getOwnOption(options, "note");
  const noteRuns = rawNote !== undefined ? assertNonEmptyInlines(rawNote, "note") : undefined;
  const rawAlign = getOwnOption(options, "align");
  const align = rawAlign !== undefined ? assertTextAlign(rawAlign, "align") : undefined;
  const nodeLabel = getOwnOption(options, "nodeLabel");
  const alignOpt = align !== undefined ? { align } : undefined;

  const children: Maybe<NodeSpec>[] = [text("kpiLabel", labelRuns, alignOpt)];
  if (deltaRuns !== undefined) {
    switch (deltaLayout) {
      case "inline": {
        const kpiDeltaStyle = getKpiDeltaStyle(profile.format);
        children.push(
          text(
            "kpiValue",
            [
              ...valueRuns,
              textRun("\u00A0"),
              span(
                {
                  size: kpiDeltaStyle.size,
                  weight: kpiDeltaStyle.weight,
                  color: deltaTone ?? "muted",
                  ...(kpiDeltaStyle.tnum !== undefined ? { tnum: kpiDeltaStyle.tnum } : {}),
                },
                replaceInlineSpacesWithNbsp(deltaRuns),
              ),
            ],
            alignOpt,
          ),
        );
        break;
      }
      case "below":
        children.push(
          text("kpiValue", valueRuns, alignOpt),
          text(
            "kpiDelta",
            deltaRuns,
            deltaTone !== undefined ? { color: deltaTone, ...alignOpt } : alignOpt,
          ),
        );
        break;
      default:
        assertNever(deltaLayout, "kpi deltaLayout", "deltaLayout");
    }
  } else {
    children.push(text("kpiValue", valueRuns, alignOpt));
  }
  if (noteRuns !== undefined) {
    children.push(text("kpiNote", noteRuns, alignOpt));
  }

  return stack(
    {
      gap: profile.gaps.kpiStack,
      align: "stretch",
      ...(nodeLabel !== undefined ? { label: nodeLabel } : {}),
    },
    children,
  );
}

/**
 * Surface-tinted takeaway callout box with a `2.5pt` left accent rule driven by semantic `tone`.
 */
export function takeaway(
  profile: ConsultingFormatProfile,
  runs: InlinesInput,
  options?: TakeawayOptions,
): NodeSpec {
  if (options !== undefined) {
    assertPlainRecord(options, "takeaway");
  }
  const rawTone = getOwnOption(options, "tone");
  const label = getOwnOption(options, "label");
  const tone = rawTone !== undefined ? assertTakeawayTone(rawTone, "tone") : "primary";
  const contentRuns = assertNonEmptyInlines(runs, "runs");

  return box(
    {
      fill: "surface",
      stroke: { left: { weight: 2.5, color: tone } },
      padding: {
        top: profile.insets.takeawayY,
        right: profile.insets.takeawayX,
        bottom: profile.insets.takeawayY,
        left: profile.insets.takeawayX,
      },
      align: "stretch",
      ...(label !== undefined ? { label } : {}),
    },
    text("takeaway", contentRuns),
  );
}
