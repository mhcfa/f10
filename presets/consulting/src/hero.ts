import { F10Error, box, row, spring, stack, strong, text, textRun, vSpacer } from "f10-engine";
import type {
  Align,
  FlexChildInput,
  InlineSpec,
  InlinesInput,
  NodeSpec,
  TextAlign,
} from "f10-engine";

import {
  applyFinancialTextRules,
  assertNever,
  assertNonEmptyInlines,
  assertNonEmptyString,
  assertPlainRecord,
  formatUnknown,
  getOwnOption,
  getOwnProp,
  isReadonlyArray,
  upper,
} from "./text.js";
import type {
  ConsultingFormatProfile,
  HeroAlign,
  HeroRule,
  HeroTitleScale,
  HeroValign,
} from "./tokens.js";

export interface HeroBylineInput {
  readonly author?: string | readonly string[];
  readonly date?: string;
}

export interface HeroMetaItemInput {
  readonly label: string;
  readonly value: InlinesInput;
}

export interface HeroOptions {
  readonly align?: HeroAlign;
  readonly valign?: HeroValign;
  readonly eyebrow?: string;
  readonly numeral?: string;
  readonly title?: InlinesInput;
  readonly titleScale?: HeroTitleScale;
  readonly rule?: HeroRule;
  readonly subtitle?: InlinesInput;
  readonly byline?: HeroBylineInput;
  readonly meta?: readonly HeroMetaItemInput[];
  readonly note?: InlinesInput;
  readonly label?: string;
}

interface HeroBlockEntry {
  readonly node: NodeSpec;
  readonly belowGap: number;
}

function parseHeroAlign(value: unknown): HeroAlign {
  if (value === "start" || value === "center") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid hero align \`${formatUnknown(value)}\`: expected "start" | "center"`,
    { astPath: "align" },
  );
}

function parseHeroValign(value: unknown): HeroValign {
  if (value === "top" || value === "optical" || value === "center") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid hero valign \`${formatUnknown(value)}\`: expected "top" | "optical" | "center"`,
    { astPath: "valign" },
  );
}

function parseHeroTitleScale(value: unknown): HeroTitleScale {
  if (value === "display" || value === "section") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid hero titleScale \`${formatUnknown(value)}\`: expected "display" | "section"`,
    { astPath: "titleScale" },
  );
}

function parseHeroRule(value: unknown): HeroRule {
  if (value === "accent" || value === "none") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid hero rule \`${formatUnknown(value)}\`: expected "accent" | "none"`,
    { astPath: "rule" },
  );
}

function normalizeByline(raw: HeroBylineInput): {
  readonly authors: readonly string[];
  readonly date?: string;
} {
  const obj = assertPlainRecord(raw, "byline");
  const rawAuthor = getOwnProp(obj, "author");
  const rawDate = getOwnProp(obj, "date");

  const authors: string[] = [];
  if (rawAuthor !== undefined) {
    if (typeof rawAuthor === "string") {
      authors.push(assertNonEmptyString(rawAuthor, "byline.author"));
    } else if (Array.isArray(rawAuthor)) {
      if (rawAuthor.length === 0) {
        throw new F10Error(
          "INVALID_VALUE",
          "hero byline `author` array at `byline.author` must not be empty",
          { astPath: "byline.author" },
        );
      }
      for (let idx = 0; idx < rawAuthor.length; idx += 1) {
        authors.push(assertNonEmptyString(rawAuthor[idx], `byline.author[${String(idx)}]`));
      }
    } else {
      throw new F10Error(
        "INVALID_VALUE",
        "invalid hero byline author at `byline.author`: expected string or string array",
        { astPath: "byline.author" },
      );
    }
  }

  const date = rawDate !== undefined ? assertNonEmptyString(rawDate, "byline.date") : undefined;

  if (authors.length === 0 && date === undefined) {
    throw new F10Error("INVALID_VALUE", "hero byline must specify at least `author` or `date`", {
      astPath: "byline",
    });
  }

  return date !== undefined ? { authors, date } : { authors };
}

function normalizeMeta(
  raw: readonly HeroMetaItemInput[],
): readonly { readonly label: string; readonly value: readonly InlineSpec[] }[] {
  if (!isReadonlyArray(raw)) {
    throw new F10Error("INVALID_VALUE", "invalid hero meta at `meta`: expected array", {
      astPath: "meta",
    });
  }
  if (raw.length < 1) {
    throw new F10Error("INVALID_VALUE", "hero meta must not be empty", {
      astPath: "meta",
    });
  }
  const out: { readonly label: string; readonly value: readonly InlineSpec[] }[] = [];
  for (let idx = 0; idx < raw.length; idx += 1) {
    const item = raw[idx];
    const itemPath = `meta[${String(idx)}]`;
    const obj = assertPlainRecord(item, itemPath);
    const label = assertNonEmptyString(getOwnProp(obj, "label"), `${itemPath}.label`);
    const rawValue = getOwnProp(obj, "value");
    if (rawValue === undefined) {
      throw new F10Error("INVALID_VALUE", `missing hero meta value at \`${itemPath}.value\``, {
        astPath: `${itemPath}.value`,
      });
    }
    const value = assertNonEmptyInlines(rawValue, `${itemPath}.value`);
    out.push({ label, value });
  }
  return out;
}

/**
 * Lowers a consulting hero body (cover, section divider, or closing slide) directly to `f10` IR.
 * Uses `0.85`/`1.15` vertical flex springs under default `valign: "optical"` and switches `meta`
 * between horizontal row (`16:9`) and vertical stack (`4:5`).
 */
export function hero(profile: ConsultingFormatProfile, options: HeroOptions): NodeSpec {
  assertPlainRecord(options, "hero");
  const rawAlign = getOwnOption(options, "align");
  const rawValign = getOwnOption(options, "valign");
  const rawTitleScale = getOwnOption(options, "titleScale");
  const rawRule = getOwnOption(options, "rule");
  const rawEyebrow = getOwnOption(options, "eyebrow");
  const rawNumeral = getOwnOption(options, "numeral");
  const rawTitle = getOwnOption(options, "title");
  const rawSubtitle = getOwnOption(options, "subtitle");
  const rawByline = getOwnOption(options, "byline");
  const rawMeta = getOwnOption(options, "meta");
  const rawNote = getOwnOption(options, "note");
  const label = getOwnOption(options, "label");

  const align = rawAlign !== undefined ? parseHeroAlign(rawAlign) : "start";
  const valign = rawValign !== undefined ? parseHeroValign(rawValign) : "optical";
  const titleScale = rawTitleScale !== undefined ? parseHeroTitleScale(rawTitleScale) : "display";
  const rule = rawRule !== undefined ? parseHeroRule(rawRule) : "none";

  const eyebrow =
    rawEyebrow !== undefined ? assertNonEmptyString(rawEyebrow, "eyebrow") : undefined;
  const numeral =
    rawNumeral !== undefined ? assertNonEmptyString(rawNumeral, "numeral") : undefined;
  const title = rawTitle !== undefined ? assertNonEmptyInlines(rawTitle, "title") : undefined;
  const subtitle =
    rawSubtitle !== undefined ? assertNonEmptyInlines(rawSubtitle, "subtitle") : undefined;
  const byline = rawByline !== undefined ? normalizeByline(rawByline) : undefined;
  const meta = rawMeta !== undefined ? normalizeMeta(rawMeta) : undefined;
  const note = rawNote !== undefined ? assertNonEmptyInlines(rawNote, "note") : undefined;

  const hasContent =
    eyebrow !== undefined ||
    numeral !== undefined ||
    title !== undefined ||
    subtitle !== undefined ||
    byline !== undefined ||
    meta !== undefined ||
    note !== undefined;

  if (!hasContent) {
    throw new F10Error(
      "INVALID_VALUE",
      "hero must specify at least one content field (eyebrow, numeral, title, subtitle, byline, meta, or note)",
      { astPath: "hero" },
    );
  }

  const boxAlign: Align = align === "center" ? "center" : "start";
  const textAlign: TextAlign = align === "center" ? "center" : "start";

  const blocks: HeroBlockEntry[] = [];

  if (eyebrow !== undefined) {
    blocks.push({
      node: box(
        { maxWidth: profile.maxWidths.hero, align: boxAlign },
        text("heroEyebrow", applyFinancialTextRules(upper(eyebrow)), { align: textAlign }),
      ),
      belowGap: profile.gaps.heroEyebrowBelow,
    });
  }

  if (numeral !== undefined) {
    blocks.push({
      node: box(
        { maxWidth: profile.maxWidths.hero, align: boxAlign },
        text("heroNumeral", numeral, { align: textAlign }),
      ),
      belowGap: profile.gaps.heroNumeralBelow,
    });
  }

  if (title !== undefined) {
    const isSection = titleScale === "section";
    blocks.push({
      node: box(
        {
          maxWidth: isSection ? profile.maxWidths.heroSectionTitle : profile.maxWidths.hero,
          align: boxAlign,
        },
        text(isSection ? "heroTitleSection" : "heroTitleDisplay", title, { align: textAlign }),
      ),
      belowGap: isSection ? profile.gaps.heroTitleSectionBelow : profile.gaps.heroTitleDisplayBelow,
    });
  }

  if (rule === "accent") {
    blocks.push({
      node: box({
        width: profile.maxWidths.heroRule,
        height: 2.5,
        fill: "secondary",
      }),
      belowGap: profile.gaps.heroRuleBelow,
    });
  }

  if (subtitle !== undefined) {
    blocks.push({
      node: box(
        { maxWidth: profile.maxWidths.heroSubtitle, align: boxAlign },
        text("heroSubtitle", subtitle, { align: textAlign }),
      ),
      belowGap: profile.gaps.heroSubtitleBelow,
    });
  }

  if (byline !== undefined) {
    const runs: InlineSpec[] = [];
    if (byline.authors.length > 0) {
      runs.push(strong(applyFinancialTextRules(byline.authors.join(", "))));
    }
    if (byline.authors.length > 0 && byline.date !== undefined) {
      runs.push(textRun("  ·  "));
    }
    if (byline.date !== undefined) {
      runs.push(textRun(applyFinancialTextRules(byline.date)));
    }
    blocks.push({
      node: box(
        { maxWidth: profile.maxWidths.hero, align: boxAlign },
        text("heroByline", runs, { align: textAlign }),
      ),
      belowGap: profile.gaps.heroBylineBelow,
    });
  }

  if (meta !== undefined) {
    const metaItems: NodeSpec[] = meta.map((entry) =>
      stack({ gap: profile.gaps.heroMetaStack, align: boxAlign }, [
        text("heroMetaLabel", applyFinancialTextRules(upper(entry.label)), { align: textAlign }),
        text("heroMetaValue", entry.value, { align: textAlign }),
      ]),
    );
    const metaContainer =
      profile.heroMetaLayout === "row"
        ? row({ gap: profile.gaps.heroMetaCol, valign: "start" }, metaItems)
        : stack({ gap: profile.gaps.heroMetaRow, align: boxAlign }, metaItems);
    blocks.push({
      node: box({ maxWidth: profile.maxWidths.hero, align: boxAlign }, metaContainer),
      belowGap: profile.gaps.heroMetaBelow,
    });
  }

  if (note !== undefined) {
    blocks.push({
      node: box(
        {
          maxWidth: profile.maxWidths.heroNote,
          padding: { top: profile.insets.heroNoteTop, right: 0, bottom: 0, left: 0 },
          stroke: { top: { weight: 0.5, color: "borderStrong" } },
          align: boxAlign,
        },
        text("heroNote", note, { align: textAlign }),
      ),
      belowGap: 0,
    });
  }

  const stackChildren: FlexChildInput[] = [];
  for (let idx = 0; idx < blocks.length; idx += 1) {
    const entry = blocks[idx];
    if (entry === undefined) {
      continue;
    }
    stackChildren.push(entry.node);
    if (idx < blocks.length - 1 && entry.belowGap > 0) {
      stackChildren.push(vSpacer(entry.belowGap));
    }
  }

  const heroContent = stack({ align: boxAlign }, stackChildren);
  const labelOpt = label !== undefined ? { label } : {};

  switch (valign) {
    case "top":
      return box(
        {
          padding: { top: profile.insets.heroTop, right: 0, bottom: 0, left: 0 },
          align: "stretch",
          valign: "start",
          ...labelOpt,
        },
        heroContent,
      );
    case "center":
      return stack({ align: "stretch", ...labelOpt }, [spring(1), heroContent, spring(1)]);
    case "optical":
      return stack({ align: "stretch", ...labelOpt }, [spring(0.85), heroContent, spring(1.15)]);
    default:
      return assertNever(valign, "hero valign", "valign");
  }
}
