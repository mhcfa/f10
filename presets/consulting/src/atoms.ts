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
  getOwnProp,
  inlineHasContent,
  isInlineSpecCandidate,
  isPlainRecord,
  isReadonlyArray,
  normalizeFinancialInlines,
  upper,
  withCycleGuard,
} from "./text.js";
import type {
  BulletMarkerKind,
  ConsultingFormat,
  ConsultingFormatProfile,
  SemanticTone,
  TakeawayTone,
} from "./tokens.js";
import { resolveFormatProfile } from "./tokens.js";

export interface ExhibitFrameOptions {
  readonly tag?: string;
  readonly title?: InlinesInput;
  readonly subtitle?: InlinesInput;
  readonly body: NodeSpec;
  readonly bodySize?: SlotSizeSpec;
  readonly source?: InlinesInput;
  readonly format?: ConsultingFormat;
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
  readonly format?: ConsultingFormat;
  readonly label?: string;
}

export interface KpiOptions {
  readonly label: InlinesInput;
  readonly value: InlinesInput;
  readonly delta?: InlinesInput;
  readonly deltaTone?: SemanticTone;
  readonly note?: InlinesInput;
  readonly align?: TextAlign;
  readonly format?: ConsultingFormat;
  readonly nodeLabel?: string;
}

export interface TakeawayOptions {
  readonly tone?: TakeawayTone;
  readonly format?: ConsultingFormat;
  readonly label?: string;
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
  if (isInlineSpecCandidate(item)) {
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
export function exhibitFrame(options: ExhibitFrameOptions): NodeSpec {
  assertPlainRecord(options, "exhibitFrame");
  if (!isPlainRecord(options.body) || typeof getOwnProp(options.body, "type") !== "string") {
    throw new F10Error("INVALID_VALUE", "exhibitFrame requires a valid `body` NodeSpec", {
      astPath: "body",
    });
  }
  const profile = resolveFormatProfile(options.format);

  const tag = options.tag !== undefined ? assertNonEmptyString(options.tag, "tag") : undefined;
  const titleRuns =
    options.title !== undefined ? assertNonEmptyInlines(options.title, "title") : undefined;
  const subtitleRuns =
    options.subtitle !== undefined
      ? assertNonEmptyInlines(options.subtitle, "subtitle")
      : undefined;
  const sourceRuns =
    options.source !== undefined ? assertNonEmptyInlines(options.source, "source") : undefined;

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
    options.fill !== undefined ||
    options.stroke !== undefined ||
    options.padding !== undefined ||
    options.radius !== undefined ||
    options.theme !== undefined;

  const exhibitOpts: ExhibitOptions = {
    body: options.body,
    gap: profile.gaps.exhibitBody,
    headerGap: profile.gaps.exhibitHeader,
    ...(titleNode !== undefined ? { title: titleNode } : {}),
    ...(subtitleNode !== undefined ? { subtitle: subtitleNode } : {}),
    ...(sourceNode !== undefined ? { source: sourceNode } : {}),
    ...(options.bodySize !== undefined ? { bodySize: options.bodySize } : {}),
    ...(options.fill !== undefined ? { fill: options.fill } : {}),
    ...(options.stroke !== undefined ? { stroke: options.stroke } : {}),
    ...(options.padding !== undefined ? { padding: options.padding } : {}),
    ...(options.radius !== undefined ? { radius: options.radius } : {}),
    ...(options.theme !== undefined ? { theme: options.theme } : {}),
    ...(hasBoxWrapper ? { align: "stretch", valign: "stretch" } : {}),
    ...(options.label !== undefined ? { label: options.label } : {}),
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
  const align = options?.align !== undefined ? assertTextAlign(options.align, "align") : undefined;
  const color =
    options?.color !== undefined ? assertNonEmptyString(options.color, "color") : undefined;
  return text("body", normalizeFinancialInlines(runs, "runs"), {
    ...(align !== undefined ? { align } : {}),
    ...(color !== undefined ? { color } : {}),
    ...(options?.label !== undefined ? { label: options.label } : {}),
  });
}

/**
 * Consulting bullet/numbered list supporting `square`, `disc`, `dash`, and `number` markers,
 * bold lead-in `{ lead, body }` items, nested children, and format-calibrated safe marker indents.
 * Empty `items: []` lowers cleanly to an empty `f10` `list`.
 */
export function bullets(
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
  const profile = resolveFormatProfile(options?.format);
  const markerKind =
    options?.marker !== undefined ? assertBulletMarkerKind(options.marker) : "square";

  if (markerKind !== "number" && options?.start !== undefined) {
    throw new F10Error("INVALID_VALUE", '`start` is only valid when `marker` is "number"', {
      astPath: "start",
    });
  }
  if (markerKind !== "number" && options?.suffix !== undefined) {
    throw new F10Error("INVALID_VALUE", '`suffix` is only valid when `marker` is "number"', {
      astPath: "suffix",
    });
  }

  const { marker, defaultIndent } = buildBulletMarker(
    markerKind,
    profile,
    options?.start,
    options?.suffix,
  );

  const indent =
    options?.indent !== undefined ? normalizeFiniteNumber(options.indent, "indent") : defaultIndent;
  const subIndent =
    options?.subIndent !== undefined
      ? normalizeFiniteNumber(options.subIndent, "subIndent")
      : profile.listMarker.subIndent;
  const itemGap =
    options?.itemGap !== undefined
      ? normalizeFiniteNumber(options.itemGap, "itemGap")
      : profile.gaps.listItem;
  const markerColor =
    options?.markerColor !== undefined
      ? assertNonEmptyString(options.markerColor, "markerColor")
      : "muted";
  const color =
    options?.color !== undefined ? assertNonEmptyString(options.color, "color") : undefined;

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
      ...(options?.label !== undefined ? { label: options.label } : {}),
    },
    normalizedItems,
  );
}

/**
 * Plain editorial KPI block with metric `label`, tabular `value`, optional semantic `delta` tag,
 * and optional `note`. Pass `nodeLabel` to set the diagnostic `Node.label`.
 */
export function kpi(options: KpiOptions): NodeSpec {
  assertPlainRecord(options, "kpi");
  const profile = resolveFormatProfile(options.format);
  const labelRuns = assertNonEmptyInlines(options.label, "label");
  const valueRuns = assertNonEmptyInlines(options.value, "value");
  const deltaRuns =
    options.delta !== undefined ? assertNonEmptyInlines(options.delta, "delta") : undefined;
  const deltaTone =
    options.deltaTone !== undefined ? assertSemanticTone(options.deltaTone, "deltaTone") : "muted";
  const noteRuns =
    options.note !== undefined ? assertNonEmptyInlines(options.note, "note") : undefined;
  const align = options.align !== undefined ? assertTextAlign(options.align, "align") : undefined;
  const alignOpt = align !== undefined ? { align } : undefined;

  const valueNode =
    deltaRuns !== undefined
      ? text(
          "kpiValue",
          [
            ...valueRuns,
            textRun(" "),
            span(
              {
                size: profile.kpiDeltaSize,
                weight: 600,
                color: deltaTone,
                tnum: true,
              },
              deltaRuns,
            ),
          ],
          alignOpt,
        )
      : text("kpiValue", valueRuns, alignOpt);

  return stack(
    {
      gap: profile.gaps.kpiStack,
      align: "stretch",
      ...(options.nodeLabel !== undefined ? { label: options.nodeLabel } : {}),
    },
    [
      text("kpiLabel", labelRuns, alignOpt),
      valueNode,
      noteRuns !== undefined ? text("kpiNote", noteRuns, alignOpt) : undefined,
    ],
  );
}

/**
 * Surface-tinted takeaway callout box with a `2.5pt` left accent rule driven by semantic `tone`.
 */
export function takeaway(runs: InlinesInput, options?: TakeawayOptions): NodeSpec {
  if (options !== undefined) {
    assertPlainRecord(options, "takeaway");
  }
  const profile = resolveFormatProfile(options?.format);
  const tone = options?.tone !== undefined ? assertTakeawayTone(options.tone, "tone") : "primary";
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
      ...(options?.label !== undefined ? { label: options.label } : {}),
    },
    text("takeaway", contentRuns),
  );
}
