import { F10Error, box, flex, link, pageRef, row, stack, text } from "f10";
import type { InlineSpec, InlinesInput, Maybe, NodeSpec } from "f10";

import { buildPageHeader } from "./chrome.js";
import {
  applyFinancialTextRules,
  assertNoNestedLinks,
  assertNonEmptyInlines,
  assertNonEmptyString,
  assertPlainRecord,
  assertTitleBand,
  assertValidPageIdTarget,
  compactMaybe,
  getOwnProp,
  isReadonlyArray,
  upper,
} from "./text.js";
import type { ConsultingFormat, TitleBandMode } from "./tokens.js";
import { resolveFormatProfile } from "./tokens.js";

export interface TocColumnsOptions {
  readonly number?: string;
  readonly section?: string;
  readonly page?: string;
}

export interface TocOptions {
  readonly format?: ConsultingFormat;
  readonly title?: InlinesInput;
  readonly lead?: InlinesInput;
  readonly titleBand?: TitleBandMode;
  readonly columns?: TocColumnsOptions;
  readonly label?: string;
}

export interface TocEntryInput {
  readonly number?: string;
  readonly title: InlinesInput;
  readonly target: string;
}

interface ResolvedTocEntry {
  readonly number: string;
  readonly title: readonly InlineSpec[];
  readonly target: string;
}

function isEntriesArray(
  value: TocOptions | readonly Maybe<TocEntryInput>[],
): value is readonly Maybe<TocEntryInput>[] {
  return Array.isArray(value);
}

/**
 * Builds a clickable consulting table-of-contents body targeting `Page.id` anchors via internal
 * `#target` links and static `pageRef(target)` printed page numbers.
 */
export function toc(entries: readonly Maybe<TocEntryInput>[]): NodeSpec;
export function toc(options: TocOptions, entries: readonly Maybe<TocEntryInput>[]): NodeSpec;
export function toc(
  optionsOrEntries: TocOptions | readonly Maybe<TocEntryInput>[],
  maybeEntries?: readonly Maybe<TocEntryInput>[],
): NodeSpec {
  const entriesOnly = isEntriesArray(optionsOrEntries);
  const options: TocOptions = entriesOnly ? {} : optionsOrEntries;
  if (!entriesOnly) {
    assertPlainRecord(options, "toc");
  }

  const rawEntries = entriesOnly ? optionsOrEntries : maybeEntries;
  if (!isReadonlyArray(rawEntries)) {
    throw new F10Error("INVALID_VALUE", "invalid toc entries at `entries`: expected array", {
      astPath: "entries",
    });
  }

  const compacted = compactMaybe(rawEntries);
  if (compacted.length === 0) {
    throw new F10Error("INVALID_VALUE", "toc entries must not be empty", {
      astPath: "entries",
    });
  }

  const profile = resolveFormatProfile(options.format);
  const titleBand =
    options.titleBand !== undefined ? assertTitleBand(options.titleBand, "titleBand") : "fixed";

  if (options.lead !== undefined && options.title === undefined) {
    throw new F10Error("INVALID_VALUE", "toc `lead` requires `title`", {
      astPath: "lead",
    });
  }

  const title =
    options.title !== undefined ? assertNonEmptyInlines(options.title, "title") : undefined;
  const lead = options.lead !== undefined ? assertNonEmptyInlines(options.lead, "lead") : undefined;

  let colNumber = "NO.";
  let colSection = "SECTION";
  let colPage = "PAGE";
  if (options.columns !== undefined) {
    const colObj = assertPlainRecord(options.columns, "columns");
    const rawNum = getOwnProp(colObj, "number");
    const rawSec = getOwnProp(colObj, "section");
    const rawPage = getOwnProp(colObj, "page");
    if (rawNum !== undefined) {
      colNumber = assertNonEmptyString(rawNum, "columns.number");
    }
    if (rawSec !== undefined) {
      colSection = assertNonEmptyString(rawSec, "columns.section");
    }
    if (rawPage !== undefined) {
      colPage = assertNonEmptyString(rawPage, "columns.page");
    }
  }

  const resolved: ResolvedTocEntry[] = [];
  for (let idx = 0; idx < compacted.length; idx += 1) {
    const entry = compacted[idx];
    const entryPath = `entries[${String(idx)}]`;
    const entryObj = assertPlainRecord(entry, entryPath);
    const rawNumber = getOwnProp(entryObj, "number");
    const number =
      rawNumber !== undefined
        ? assertNonEmptyString(rawNumber, `${entryPath}.number`)
        : String(idx + 1).padStart(2, "0");

    if (
      entry === undefined ||
      !Object.hasOwn(entryObj, "title") ||
      getOwnProp(entryObj, "title") === undefined
    ) {
      throw new F10Error("INVALID_VALUE", `missing toc entry title at \`${entryPath}.title\``, {
        astPath: `${entryPath}.title`,
      });
    }
    const entryTitle = assertNonEmptyInlines(entry.title, `${entryPath}.title`);
    assertNoNestedLinks(entryTitle, `${entryPath}.title`);

    const target = assertValidPageIdTarget(getOwnProp(entryObj, "target"), `${entryPath}.target`);
    resolved.push({ number, title: entryTitle, target });
  }

  const headerRow = box(
    {
      padding: {
        top: 0,
        right: profile.insets.tocRowX,
        bottom: profile.insets.tocHeaderBottom,
        left: profile.insets.tocRowX,
      },
      stroke: { bottom: { weight: 1.5, color: "primary" } },
      align: "stretch",
    },
    row({ gap: profile.gaps.tocCol, valign: "end" }, [
      box(
        { width: profile.maxWidths.tocColNum },
        text("tocHeader", applyFinancialTextRules(upper(colNumber))),
      ),
      flex(1, text("tocHeader", applyFinancialTextRules(upper(colSection)))),
      text("tocHeader", applyFinancialTextRules(upper(colPage)), { align: "end" }),
    ]),
  );

  const rowNodes: NodeSpec[] = resolved.map((entry, idx) => {
    const isLast = idx === resolved.length - 1;
    const href = `#${entry.target}`;
    return box(
      {
        padding: {
          top: profile.insets.tocRowY,
          right: profile.insets.tocRowX,
          bottom: profile.insets.tocRowY,
          left: profile.insets.tocRowX,
        },
        stroke: {
          bottom: isLast
            ? { weight: 1.2, color: "primary" }
            : { weight: 0.5, color: "borderLight" },
        },
        align: "stretch",
      },
      row({ gap: profile.gaps.tocCol, valign: "center" }, [
        box({ width: profile.maxWidths.tocColNum }, text("tocNum", entry.number)),
        flex(1, text("tocBody", [link(href, entry.title)])),
        text("tocPage", [link(href, [pageRef(entry.target)])], { align: "end" }),
      ]),
    );
  });

  const tocContent = stack({ align: "stretch" }, [headerRow, ...rowNodes]);

  if (title !== undefined) {
    const headerNodes = buildPageHeader(profile, title, lead, titleBand);
    const tocBody = box(
      {
        padding: { top: profile.insets.tocTop, right: 0, bottom: 0, left: 0 },
        align: "stretch",
        valign: "start",
      },
      tocContent,
    );
    return stack(
      {
        align: "stretch",
        ...(options.label !== undefined ? { label: options.label } : {}),
      },
      [...headerNodes, flex(1, tocBody)],
    );
  }

  return box(
    {
      padding: { top: profile.insets.titleTop, right: 0, bottom: 0, left: 0 },
      align: "stretch",
      valign: "start",
      ...(options.label !== undefined ? { label: options.label } : {}),
    },
    tocContent,
  );
}
