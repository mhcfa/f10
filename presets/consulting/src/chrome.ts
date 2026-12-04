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
} from "f10";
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
} from "f10";

import {
  applyFinancialTextRules,
  assertNever,
  assertNonEmptyInlines,
  assertNonEmptyString,
  assertPlainRecord,
  defineDataProperty,
  formatUnknown,
  getOwnProp,
  isInlineSpecCandidate,
  isPlainRecord,
  normalizeMaybe,
  upper,
} from "./text.js";
import { consultingThemes } from "./themes.js";
import type {
  ConsultingFormat,
  ConsultingFormatProfile,
  PageNumberDisplay,
  TitleBandMode,
} from "./tokens.js";
import { resolveFormatProfile } from "./tokens.js";

export interface ConsultingDocumentOptions {
  readonly format?: ConsultingFormat;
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
  readonly text: string;
}

export type TopLeftChrome = BrandingChrome | TrackerChrome;

export interface TopChromeOptions {
  readonly left?: TopLeftChrome;
  readonly right?: StickerChrome;
}

export interface SourceOptions {
  readonly note?: InlinesInput;
  readonly cite: InlinesInput;
}

export interface SourceSpec {
  readonly type: "source";
  readonly note?: readonly InlineSpec[];
  readonly cite: readonly InlineSpec[];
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
  readonly format?: ConsultingFormat;
  readonly size?: PageSizeSpec;
  readonly fill?: FillInput;
  readonly pageNumber?: string;
  readonly bookmark?: string;
  readonly theme?: string;
  readonly top?: TopChromeOptions;
  readonly bottom?: BottomChrome;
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

export function sticker(label: string): StickerChrome {
  return Object.freeze({
    type: "sticker" as const,
    text: assertNonEmptyString(label, "sticker.text"),
  });
}

function isSourceOptionsObject(value: SourceOptions | InlinesInput): value is SourceOptions {
  return isPlainRecord(value) && !isInlineSpecCandidate(value);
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
    } else {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid top.left chrome type \`${formatUnknown(leftType)}\`: expected "branding" or "tracker"`,
        { astPath: "top.left.type" },
      );
    }
  }
  let right: StickerChrome | undefined;
  if (rawRight !== undefined) {
    const rightObj = assertPlainRecord(rawRight, "top.right");
    const rightType = getOwnProp(rightObj, "type");
    if (rightType !== "sticker") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid top.right chrome type \`${formatUnknown(rightType)}\`: expected "sticker"`,
        { astPath: "top.right.type" },
      );
    }
    right = Object.freeze({
      type: "sticker" as const,
      text: assertNonEmptyString(getOwnProp(rightObj, "text"), "top.right.text"),
    });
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
    const rawRuns = getOwnProp(obj, "runs");
    if (!Array.isArray(rawRuns)) {
      throw new F10Error(
        "INVALID_VALUE",
        "invalid bottom disclaimer runs at `bottom.runs`: expected inline runs array",
        { astPath: "bottom.runs" },
      );
    }
    return {
      type: "disclaimer",
      runs: assertNonEmptyInlines(rawRuns, "bottom.runs"),
    };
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
    default:
      return assertNever(left, "top.left chrome", "top.left");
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
    items.push(
      text("tracker", applyFinancialTextRules(upper(top.right.text)), {
        align: "end",
      }),
    );
  }
  return box(
    {
      height: profile.topBand,
      padding: { top: 0, right: 0, bottom: profile.insets.chromeTopBottom, left: 0 },
      stroke: { bottom: { weight: profile.chromeRuleWeight, color: "borderStrong" } },
      align: "stretch",
      valign: "end",
    },
    row({ gap: profile.gaps.footerCol, valign: "end" }, items),
  );
}

function renderSourceNode(spec: SourceSpec): NodeSpec {
  const runs: InlineSpec[] =
    spec.note !== undefined
      ? [
          strong("Note:"),
          textRun(" "),
          ...spec.note,
          textRun("\n"),
          strong("Source:"),
          textRun(" "),
          ...spec.cite,
        ]
      : [strong("Source:"), textRun(" "), ...spec.cite];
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

/**
 * Shared header band builder used by `slideGrid` and `toc`.
 */
export function buildPageHeader(
  profile: ConsultingFormatProfile,
  title: readonly InlineSpec[],
  lead: readonly InlineSpec[] | undefined,
  titleBand: TitleBandMode,
): readonly FlexChildInput[] {
  const headerContent =
    lead !== undefined
      ? stack({ gap: profile.gaps.titleToLead, align: "stretch" }, [
          text("slideTitle", title),
          text("lead", lead),
        ])
      : text("slideTitle", title);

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
 * Creates a consulting `PageSpec` framed by fixed `topBand`/`botBand` chrome slots and `padX` side
 * insets, defaulting `fill` to `"canvas"` so `theme: "dark"` paints `#171717` automatically.
 */
export function consultingPage(options?: ConsultingPageOptions, body?: Maybe<NodeSpec>): PageSpec {
  if (options !== undefined) {
    assertPlainRecord(options, "page");
  }
  const profile = resolveFormatProfile(options?.format);
  const top = options?.top !== undefined ? validateTopChrome(options.top) : undefined;
  const bottom = options?.bottom !== undefined ? validateBottomChrome(options.bottom) : undefined;
  const resolvedBody = normalizeMaybe(body);

  const root = box(
    {
      padding: { top: 0, right: profile.padX, bottom: 0, left: profile.padX },
      align: "stretch",
      valign: "stretch",
      ...(options?.label !== undefined ? { label: options.label } : {}),
    },
    stack({ align: "stretch" }, [
      renderTopChromeBand(top, profile),
      flex(1, resolvedBody ?? box()),
      renderBottomChromeBand(bottom, profile),
    ]),
  );

  return page(
    {
      ...(options?.id !== undefined ? { id: options.id } : {}),
      ...(options?.size !== undefined ? { size: options.size } : {}),
      fill: options?.fill !== undefined ? options.fill : "canvas",
      ...(options?.pageNumber !== undefined ? { pageNumber: options.pageNumber } : {}),
      ...(options?.bookmark !== undefined ? { bookmark: options.bookmark } : {}),
      ...(options?.theme !== undefined ? { theme: options.theme } : {}),
    },
    root,
  );
}

/**
 * Creates a canonical `DocumentSpec` pre-populated with consulting `light` and `dark` themes and
 * the default page size for `options.format` (`"16:9"` or `"4:5"`).
 */
export function consultingDocument(options: ConsultingDocumentOptions): DocumentSpec {
  assertPlainRecord(options, "document");
  if (!Array.isArray(options.pages)) {
    throw new F10Error("INVALID_VALUE", "invalid value at `pages`: expected array", {
      astPath: "pages",
    });
  }
  const profile = resolveFormatProfile(options.format);
  const baseThemes = consultingThemes(profile.format);
  const mergedThemes: Record<string, ThemeSpec> = {
    light: baseThemes.light,
    dark: baseThemes.dark,
  };
  if (options.themes !== undefined) {
    assertPlainRecord(options.themes, "themes");
    for (const [key, entry] of Object.entries(options.themes)) {
      if (entry === undefined) {
        continue;
      }
      defineDataProperty(mergedThemes, key, entry);
    }
  }

  const hasMetadata = getOwnProp(options, "metadata") !== undefined;
  if (hasMetadata) {
    assertPlainRecord(options.metadata, "metadata");
  }

  return document({
    ...(hasMetadata && options.metadata !== undefined ? { metadata: options.metadata } : {}),
    defaultPageSize: { width: profile.pageWidth, height: profile.pageHeight },
    themes: mergedThemes,
    defaultTheme: options.defaultTheme ?? "light",
    pages: options.pages,
  });
}
