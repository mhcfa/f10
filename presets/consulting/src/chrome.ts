import {
  F10Error,
  box,
  document,
  flex,
  page,
  pageNumber,
  row,
  spring,
  stack,
  strong,
  text,
  textRun,
  totalPages,
  vSpacer,
} from "f10-engine";
import type {
  DocumentMetadata,
  DocumentSpec,
  FillInput,
  FlexChildInput,
  InlineSpec,
  InlinesInput,
  Maybe,
  NodeSpec,
  PageEntrySpec,
  PageSizeSpec,
  PageSpec,
  ThemeSpec,
} from "f10-engine";

import {
  applyFinancialTextRules,
  assertNever,
  assertNonEmptyInlines,
  assertNonEmptyString,
  assertPlainRecord,
  assertTitleBand,
  defineDataProperty,
  formatUnknown,
  getOwnOption,
  getOwnProp,
  isNodeSpecCandidate,
  isPlainRecord,
  normalizeMaybe,
  upper,
  uppercaseFinancialInlines,
} from "./text.js";
import { consultingThemes } from "./themes.js";
import type { ConsultingFormatProfile, PageNumberDisplay, TitleBandMode } from "./tokens.js";

export interface ConsultingDocumentOptions {
  readonly metadata?: DocumentMetadata;
  /** Extra or override themes merged on top of `consultingThemes(format)` (`{ light, dark }`). */
  readonly themes?: Readonly<Record<string, ThemeSpec>>;
  readonly defaultTheme?: string;
  readonly pages: readonly Maybe<PageEntrySpec>[];
}

export interface BrandingOptions {
  readonly title?: string;
  readonly subtitle?: string;
}

export interface BrandingChrome {
  readonly type: "branding";
  readonly title?: string;
  readonly subtitle?: string;
}

export interface TrackerChrome {
  readonly type: "tracker";
  readonly text: string;
}

export interface StickerChrome {
  readonly type: "sticker";
  readonly runs: readonly InlineSpec[];
}

export type TopLeftChrome = BrandingChrome | TrackerChrome | NodeSpec;

export type TopRightChrome = StickerChrome | NodeSpec;

export interface TopChromeOptions {
  readonly left?: TopLeftChrome;
  readonly right?: TopRightChrome;
}

export interface SourceOptions {
  readonly note?: InlinesInput;
  readonly cite: InlinesInput;
  readonly noteLabel?: string;
  readonly sourceLabel?: string;
}

export interface SourceSpec {
  readonly type: "source";
  readonly note?: readonly InlineSpec[];
  readonly cite: readonly InlineSpec[];
  readonly noteLabel?: string;
  readonly sourceLabel?: string;
}

export interface FooterOptions {
  readonly source?: SourceSpec;
  readonly pageNumber?: PageNumberDisplay;
}

export interface FooterChrome {
  readonly type: "footer";
  readonly source?: SourceSpec;
  readonly pageNumber?: PageNumberDisplay;
}

export interface DisclaimerChrome {
  readonly type: "disclaimer";
  readonly runs: readonly InlineSpec[];
}

export type BottomChrome = FooterChrome | DisclaimerChrome;

export interface ConsultingPageOptions {
  readonly id?: string;
  readonly size?: PageSizeSpec;
  readonly fill?: FillInput;
  readonly pageNumber?: string;
  readonly bookmark?: string;
  readonly theme?: string;
  readonly top?: TopChromeOptions;
  readonly bottom?: BottomChrome;
  readonly eyebrow?: string;
  readonly title?: InlinesInput;
  readonly lead?: InlinesInput;
  readonly titleBand?: TitleBandMode;
  readonly label?: string;
}

function isPageNumberDisplay(value: unknown): value is PageNumberDisplay {
  return value === "page" || value === "pageOfTotal";
}

function validateBranding(raw: unknown, astPath: string): BrandingChrome {
  const obj = assertPlainRecord(raw, astPath);
  const rawTitle = getOwnProp(obj, "title");
  const rawSubtitle = getOwnProp(obj, "subtitle");
  const title =
    rawTitle !== undefined ? assertNonEmptyString(rawTitle, `${astPath}.title`) : undefined;
  const subtitle =
    rawSubtitle !== undefined
      ? assertNonEmptyString(rawSubtitle, `${astPath}.subtitle`)
      : undefined;
  if (title === undefined && subtitle === undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      `branding at \`${astPath}\` must specify at least \`title\` or \`subtitle\``,
      { astPath },
    );
  }
  return Object.freeze({
    type: "branding" as const,
    ...(title !== undefined ? { title } : {}),
    ...(subtitle !== undefined ? { subtitle } : {}),
  });
}

function resolveSourceLabels(
  obj: object,
  hasNote: boolean,
  astPath: string,
): { readonly noteLabel?: string; readonly sourceLabel?: string } {
  const rawNoteLabel = getOwnProp(obj, "noteLabel");
  let noteLabel: string | undefined;
  if (rawNoteLabel !== undefined) {
    if (!hasNote) {
      throw new F10Error("INVALID_VALUE", "source `noteLabel` requires `note`", {
        astPath: `${astPath}.noteLabel`,
      });
    }
    noteLabel = assertNonEmptyString(rawNoteLabel, `${astPath}.noteLabel`);
  }
  const rawSourceLabel = getOwnProp(obj, "sourceLabel");
  const sourceLabel =
    rawSourceLabel !== undefined
      ? assertNonEmptyString(rawSourceLabel, `${astPath}.sourceLabel`)
      : undefined;
  return {
    ...(noteLabel !== undefined ? { noteLabel } : {}),
    ...(sourceLabel !== undefined ? { sourceLabel } : {}),
  };
}

function validateSourceSpec(raw: unknown, astPath: string): SourceSpec {
  const obj = assertPlainRecord(raw, astPath);
  if (getOwnProp(obj, "type") !== "source") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid source chrome at \`${astPath}\`: expected object created by \`source()\``,
      { astPath },
    );
  }
  const rawCite = getOwnProp(obj, "cite");
  const rawNote = getOwnProp(obj, "note");
  if (!Array.isArray(rawCite)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid source cite at \`${astPath}.cite\`: expected inline runs array`,
      { astPath: `${astPath}.cite` },
    );
  }
  const cite = assertNonEmptyInlines(rawCite, `${astPath}.cite`);
  let note: readonly InlineSpec[] | undefined;
  if (rawNote !== undefined) {
    if (!Array.isArray(rawNote)) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid source note at \`${astPath}.note\`: expected inline runs array`,
        { astPath: `${astPath}.note` },
      );
    }
    note = assertNonEmptyInlines(rawNote, `${astPath}.note`);
  }
  return Object.freeze({
    type: "source" as const,
    ...(note !== undefined ? { note } : {}),
    cite,
    ...resolveSourceLabels(obj, note !== undefined, astPath),
  });
}

export function branding(title: string, subtitle?: string): BrandingChrome;
export function branding(options: BrandingOptions): BrandingChrome;
export function branding(
  titleOrOptions: string | BrandingOptions,
  subtitle?: string,
): BrandingChrome {
  if (typeof titleOrOptions === "string") {
    const validTitle = assertNonEmptyString(titleOrOptions, "branding.title");
    const validSubtitle =
      subtitle !== undefined ? assertNonEmptyString(subtitle, "branding.subtitle") : undefined;
    return Object.freeze({
      type: "branding" as const,
      title: validTitle,
      ...(validSubtitle !== undefined ? { subtitle: validSubtitle } : {}),
    });
  }
  return validateBranding(titleOrOptions, "branding");
}

export function tracker(label: string): TrackerChrome {
  return Object.freeze({
    type: "tracker" as const,
    text: assertNonEmptyString(label, "tracker.text"),
  });
}

export function sticker(runs: InlinesInput): StickerChrome {
  return Object.freeze({
    type: "sticker" as const,
    runs: assertNonEmptyInlines(runs, "sticker.runs"),
  });
}

function isSourceOptionsObject(value: SourceOptions | InlinesInput): value is SourceOptions {
  return isPlainRecord(value) && !Object.hasOwn(value, "type");
}

export function source(cite: InlinesInput): SourceSpec;
export function source(options: SourceOptions): SourceSpec;
export function source(citeOrOptions: InlinesInput | SourceOptions): SourceSpec {
  if (isSourceOptionsObject(citeOrOptions)) {
    const rawCite = getOwnProp(citeOrOptions, "cite");
    if (rawCite === undefined) {
      throw new F10Error("INVALID_VALUE", "source options require `cite`", {
        astPath: "source.cite",
      });
    }
    const cite = assertNonEmptyInlines(rawCite, "source.cite");
    const rawNote = getOwnProp(citeOrOptions, "note");
    const note = rawNote !== undefined ? assertNonEmptyInlines(rawNote, "source.note") : undefined;
    return Object.freeze({
      type: "source" as const,
      ...(note !== undefined ? { note } : {}),
      cite,
      ...resolveSourceLabels(citeOrOptions, note !== undefined, "source"),
    });
  }
  return Object.freeze({
    type: "source" as const,
    cite: assertNonEmptyInlines(citeOrOptions, "source.cite"),
  });
}

function validateFooter(raw: unknown, astPath: string): FooterChrome {
  const obj = assertPlainRecord(raw, astPath);
  const rawSource = getOwnProp(obj, "source");
  const rawPageNumber = getOwnProp(obj, "pageNumber");
  if (rawSource === undefined && rawPageNumber === undefined) {
    throw new F10Error("INVALID_VALUE", "footer must specify at least `source` or `pageNumber`", {
      astPath,
    });
  }
  const validatedSource =
    rawSource !== undefined ? validateSourceSpec(rawSource, `${astPath}.source`) : undefined;
  let validatedPageNumber: PageNumberDisplay | undefined;
  if (rawPageNumber !== undefined) {
    if (!isPageNumberDisplay(rawPageNumber)) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid ${astPath}.pageNumber \`${formatUnknown(rawPageNumber)}\`: expected "page" | "pageOfTotal"`,
        { astPath: `${astPath}.pageNumber` },
      );
    }
    validatedPageNumber = rawPageNumber;
  }
  return Object.freeze({
    type: "footer" as const,
    ...(validatedSource !== undefined ? { source: validatedSource } : {}),
    ...(validatedPageNumber !== undefined ? { pageNumber: validatedPageNumber } : {}),
  });
}

export function footer(options: FooterOptions): FooterChrome {
  return validateFooter(options, "footer");
}

export function disclaimer(runs: InlinesInput): DisclaimerChrome {
  return Object.freeze({
    type: "disclaimer" as const,
    runs: assertNonEmptyInlines(runs, "disclaimer.runs"),
  });
}

function validateInlineChromeRuns(
  obj: object,
  astPath: string,
  label: string,
): readonly InlineSpec[] {
  const rawRuns = getOwnProp(obj, "runs");
  if (!Array.isArray(rawRuns)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid ${label} at \`${astPath}\`: expected inline runs array`,
      { astPath },
    );
  }
  return assertNonEmptyInlines(rawRuns, astPath);
}

function validateTopChrome(raw: unknown): TopChromeOptions {
  const obj = assertPlainRecord(raw, "top");
  const rawLeft = getOwnProp(obj, "left");
  const rawRight = getOwnProp(obj, "right");
  if (rawLeft === undefined && rawRight === undefined) {
    throw new F10Error("INVALID_VALUE", "top chrome must specify at least `left` or `right`", {
      astPath: "top",
    });
  }
  let left: TopLeftChrome | undefined;
  if (rawLeft !== undefined) {
    const leftObj = assertPlainRecord(rawLeft, "top.left");
    const leftType = getOwnProp(leftObj, "type");
    if (leftType === "branding") {
      left = validateBranding(leftObj, "top.left");
    } else if (leftType === "tracker") {
      left = Object.freeze({
        type: "tracker" as const,
        text: assertNonEmptyString(getOwnProp(leftObj, "text"), "top.left.text"),
      });
    } else if (isNodeSpecCandidate(leftObj)) {
      left = leftObj;
    } else {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid top.left chrome type \`${formatUnknown(leftType)}\`: expected "branding", "tracker", or core NodeSpec`,
        { astPath: "top.left.type" },
      );
    }
  }
  let right: TopRightChrome | undefined;
  if (rawRight !== undefined) {
    const rightObj = assertPlainRecord(rawRight, "top.right");
    const rightType = getOwnProp(rightObj, "type");
    if (rightType === "sticker") {
      right = Object.freeze({
        type: "sticker" as const,
        runs: validateInlineChromeRuns(rightObj, "top.right.runs", "top.right sticker runs"),
      });
    } else if (isNodeSpecCandidate(rightObj)) {
      right = rightObj;
    } else {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid top.right chrome type \`${formatUnknown(rightType)}\`: expected "sticker" or core NodeSpec`,
        { astPath: "top.right.type" },
      );
    }
  }
  return {
    ...(left !== undefined ? { left } : {}),
    ...(right !== undefined ? { right } : {}),
  };
}

function validateBottomChrome(raw: unknown): BottomChrome {
  const obj = assertPlainRecord(raw, "bottom");
  const tag = getOwnProp(obj, "type");
  if (tag === "footer") {
    return validateFooter(obj, "bottom");
  }
  if (tag === "disclaimer") {
    return Object.freeze({
      type: "disclaimer" as const,
      runs: validateInlineChromeRuns(obj, "bottom.runs", "bottom disclaimer runs"),
    });
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid bottom chrome type \`${formatUnknown(tag)}\`: expected "footer" or "disclaimer"`,
    { astPath: "bottom.type" },
  );
}

function renderTopLeft(left: TopLeftChrome, profile: ConsultingFormatProfile): NodeSpec {
  switch (left.type) {
    case "branding": {
      const parts: FlexChildInput[] = [];
      if (left.title !== undefined) {
        parts.push(text("brandTitle", applyFinancialTextRules(left.title)));
      }
      if (left.title !== undefined && left.subtitle !== undefined) {
        parts.push(
          box({
            width: 0.8,
            height: profile.maxWidths.brandRuleLen,
            fill: "brandRule",
          }),
        );
      }
      if (left.subtitle !== undefined) {
        parts.push(text("tracker", applyFinancialTextRules(upper(left.subtitle))));
      }
      return row({ gap: profile.gaps.brandRule, valign: "center" }, parts);
    }
    case "tracker":
      return text("tracker", applyFinancialTextRules(upper(left.text)));
    case "box":
    case "stack":
    case "row":
    case "grid":
    case "layer":
    case "text":
    case "list":
    case "table":
    case "image":
    case "chart":
    case "rule":
      return box({ align: "start", valign: "end" }, left);
    default:
      return assertNever(left, "top.left chrome", "top.left");
  }
}

function renderTopRight(right: TopRightChrome): NodeSpec {
  switch (right.type) {
    case "sticker":
      return text("tracker", uppercaseFinancialInlines(right.runs), {
        align: "end",
      });
    case "box":
    case "stack":
    case "row":
    case "grid":
    case "layer":
    case "text":
    case "list":
    case "table":
    case "image":
    case "chart":
    case "rule":
      return right;
    default:
      return assertNever(right, "top.right chrome", "top.right");
  }
}

function renderTopChromeBand(
  top: TopChromeOptions | undefined,
  profile: ConsultingFormatProfile,
): NodeSpec {
  if (top === undefined) {
    return box({ height: profile.topBand });
  }
  const items: FlexChildInput[] = [];
  if (top.left !== undefined) {
    items.push(flex(1, renderTopLeft(top.left, profile)));
  } else {
    items.push(spring(1));
  }
  if (top.right !== undefined) {
    items.push(renderTopRight(top.right));
  }
  return box(
    {
      height: profile.topBand,
      padding: { top: 0, right: 0, bottom: profile.insets.chromeTopBottom, left: 0 },
      stroke: { bottom: { weight: profile.chromeRuleWeight, color: "borderStrong" } },
      align: "stretch",
      valign: "end",
      label: "chrome-top",
    },
    row({ gap: profile.gaps.footerCol, valign: "end" }, items),
  );
}

function renderSourceNode(spec: SourceSpec): NodeSpec {
  const noteLabel = spec.noteLabel ?? "Note:";
  const sourceLabel = spec.sourceLabel ?? "Source:";
  const runs: InlineSpec[] =
    spec.note !== undefined
      ? [
          strong(applyFinancialTextRules(noteLabel)),
          textRun(" "),
          ...spec.note,
          textRun("\n"),
          strong(applyFinancialTextRules(sourceLabel)),
          textRun(" "),
          ...spec.cite,
        ]
      : [strong(applyFinancialTextRules(sourceLabel)), textRun(" "), ...spec.cite];
  return text("source", runs);
}

function renderPageNumberNode(display: PageNumberDisplay): NodeSpec {
  switch (display) {
    case "page":
      return text("pageNumber", [pageNumber()], { align: "end" });
    case "pageOfTotal":
      return text("pageNumber", [pageNumber(), textRun(" / "), totalPages()], { align: "end" });
    default:
      return assertNever(display, "pageNumber display", "bottom.pageNumber");
  }
}

function renderBottomChromeBand(
  bottom: BottomChrome | undefined,
  profile: ConsultingFormatProfile,
): NodeSpec {
  if (bottom === undefined) {
    return box({ height: profile.botBand });
  }
  switch (bottom.type) {
    case "footer": {
      let child: NodeSpec;
      if (bottom.source !== undefined && bottom.pageNumber !== undefined) {
        child = row({ gap: profile.gaps.footerCol, valign: "start" }, [
          flex(1, renderSourceNode(bottom.source)),
          renderPageNumberNode(bottom.pageNumber),
        ]);
      } else if (bottom.source !== undefined) {
        child = renderSourceNode(bottom.source);
      } else if (bottom.pageNumber !== undefined) {
        child = row({ valign: "start" }, [spring(1), renderPageNumberNode(bottom.pageNumber)]);
      } else {
        throw new F10Error(
          "INVALID_VALUE",
          "footer must specify at least `source` or `pageNumber`",
          { astPath: "bottom" },
        );
      }
      return box(
        {
          height: profile.botBand,
          padding: { top: profile.insets.chromeBotTop, right: 0, bottom: 0, left: 0 },
          stroke: { top: { weight: profile.chromeRuleWeight, color: "borderStrong" } },
          align: "stretch",
          valign: "start",
          label: "chrome-footer",
        },
        child,
      );
    }
    case "disclaimer":
      return box(
        {
          height: profile.botBand,
          padding: { top: profile.insets.disclaimerTop, right: 0, bottom: 0, left: 0 },
          align: "center",
          valign: "start",
          label: "chrome-disclaimer",
        },
        box(
          { maxWidth: profile.maxWidths.disclaimer, align: "center" },
          text("disclaimer", bottom.runs, { align: "center" }),
        ),
      );
    default:
      return assertNever(bottom, "bottom chrome", "bottom");
  }
}

function buildPageHeader(
  profile: ConsultingFormatProfile,
  eyebrow: string | undefined,
  title: readonly InlineSpec[],
  lead: readonly InlineSpec[] | undefined,
  titleBand: TitleBandMode,
): readonly FlexChildInput[] {
  let headerContent: NodeSpec;
  if (eyebrow !== undefined) {
    const headerChildren: FlexChildInput[] = [
      text("tracker", applyFinancialTextRules(upper(eyebrow)), { color: "secondary" }),
      vSpacer(profile.gaps.eyebrowToTitle),
      text("slideTitle", title),
    ];
    if (lead !== undefined) {
      headerChildren.push(vSpacer(profile.gaps.titleToLead), text("lead", lead));
    }
    headerContent = stack({ align: "stretch" }, headerChildren);
  } else if (lead !== undefined) {
    headerContent = stack({ gap: profile.gaps.titleToLead, align: "stretch" }, [
      text("slideTitle", title),
      text("lead", lead),
    ]);
  } else {
    headerContent = text("slideTitle", title);
  }

  const headerPadding = { top: profile.insets.titleTop, right: 0, bottom: 0, left: 0 };

  switch (titleBand) {
    case "fixed":
      return [
        box(
          {
            height: profile.titleBand,
            padding: headerPadding,
            align: "stretch",
            valign: "start",
            label: "chrome-header",
          },
          headerContent,
        ),
      ];
    case "auto":
      return [
        box(
          {
            padding: headerPadding,
            align: "stretch",
            valign: "start",
            label: "chrome-header",
          },
          headerContent,
        ),
        vSpacer(profile.gaps.titleBelow),
      ];
    default:
      return assertNever(titleBand, "titleBand", "titleBand");
  }
}

/**
 * Creates a consulting `PageSpec` framed by fixed `topBand`/`botBand` chrome slots, optional
 * page-owned header band (`eyebrow`/`title`/`lead`/`titleBand`), and `padX` side insets,
 * defaulting `fill` to `"canvas"` so `theme: "dark"` paints `#171717` automatically.
 */
export function consultingPage(
  profile: ConsultingFormatProfile,
  options?: ConsultingPageOptions,
  body?: Maybe<NodeSpec>,
): PageSpec {
  if (options !== undefined) {
    assertPlainRecord(options, "page");
  }
  const rawTop = options !== undefined ? getOwnProp(options, "top") : undefined;
  const rawBottom = options !== undefined ? getOwnProp(options, "bottom") : undefined;
  const top = rawTop !== undefined ? validateTopChrome(rawTop) : undefined;
  const bottom = rawBottom !== undefined ? validateBottomChrome(rawBottom) : undefined;

  const rawEyebrow = options !== undefined ? getOwnProp(options, "eyebrow") : undefined;
  const rawTitle = options !== undefined ? getOwnProp(options, "title") : undefined;
  const rawLead = options !== undefined ? getOwnProp(options, "lead") : undefined;
  const rawTitleBand = options !== undefined ? getOwnProp(options, "titleBand") : undefined;

  let headerNodes: readonly FlexChildInput[] = [];
  if (rawTitle === undefined) {
    if (rawEyebrow !== undefined) {
      throw new F10Error("INVALID_VALUE", "page `eyebrow` requires `title`", {
        astPath: "eyebrow",
      });
    }
    if (rawLead !== undefined) {
      throw new F10Error("INVALID_VALUE", "page `lead` requires `title`", {
        astPath: "lead",
      });
    }
    if (rawTitleBand !== undefined) {
      throw new F10Error("INVALID_VALUE", "page `titleBand` requires `title`", {
        astPath: "titleBand",
      });
    }
  } else {
    const title = assertNonEmptyInlines(rawTitle, "title");
    const eyebrow =
      rawEyebrow !== undefined ? assertNonEmptyString(rawEyebrow, "eyebrow") : undefined;
    const lead = rawLead !== undefined ? assertNonEmptyInlines(rawLead, "lead") : undefined;
    const titleBand =
      rawTitleBand !== undefined ? assertTitleBand(rawTitleBand, "titleBand") : "fixed";
    headerNodes = buildPageHeader(profile, eyebrow, title, lead, titleBand);
  }

  const resolvedBody = normalizeMaybe(body);
  const label = getOwnOption(options, "label");
  const id = getOwnOption(options, "id");
  const size = getOwnOption(options, "size");
  const fill = getOwnOption(options, "fill");
  const pageNum = getOwnOption(options, "pageNumber");
  const bookmark = getOwnOption(options, "bookmark");
  const theme = getOwnOption(options, "theme");

  const root = box(
    {
      padding: { top: 0, right: profile.padX, bottom: 0, left: profile.padX },
      align: "stretch",
      valign: "stretch",
      ...(label !== undefined ? { label } : {}),
    },
    stack({ align: "stretch" }, [
      renderTopChromeBand(top, profile),
      ...headerNodes,
      flex(1, resolvedBody ?? box()),
      renderBottomChromeBand(bottom, profile),
    ]),
  );

  return page(
    {
      ...(id !== undefined ? { id } : {}),
      ...(size !== undefined ? { size } : {}),
      fill: fill !== undefined ? fill : "canvas",
      ...(pageNum !== undefined ? { pageNumber: pageNum } : {}),
      ...(bookmark !== undefined ? { bookmark } : {}),
      ...(theme !== undefined ? { theme } : {}),
    },
    root,
  );
}

/**
 * Creates a canonical `DocumentSpec` pre-populated with consulting `light` and `dark` themes and
 * the default page size for `profile.format` (`"16:9"` or `"4:5"`).
 */
export function consultingDocument(
  profile: ConsultingFormatProfile,
  options: ConsultingDocumentOptions,
): DocumentSpec {
  assertPlainRecord(options, "document");
  const pages = getOwnOption(options, "pages");
  if (!Array.isArray(pages)) {
    throw new F10Error("INVALID_VALUE", "invalid value at `pages`: expected array", {
      astPath: "pages",
    });
  }
  const baseThemes = consultingThemes(profile.format);
  const mergedThemes: Record<string, ThemeSpec> = {
    light: baseThemes.light,
    dark: baseThemes.dark,
  };
  const customThemes = getOwnOption(options, "themes");
  if (customThemes !== undefined) {
    assertPlainRecord(customThemes, "themes");
    for (const [key, entry] of Object.entries(customThemes)) {
      if (entry === undefined) {
        continue;
      }
      defineDataProperty(mergedThemes, key, entry);
    }
  }

  const metadata = getOwnOption(options, "metadata");
  if (metadata !== undefined) {
    assertPlainRecord(metadata, "metadata");
  }
  const defaultTheme = getOwnOption(options, "defaultTheme");

  return document({
    ...(metadata !== undefined ? { metadata } : {}),
    defaultPageSize: { width: profile.pageWidth, height: profile.pageHeight },
    themes: mergedThemes,
    defaultTheme: defaultTheme ?? "light",
    pages,
  });
}
