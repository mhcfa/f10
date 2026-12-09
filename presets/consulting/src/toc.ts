import { F10Error, box, flex, link, pageRef, row, stack, text } from "f10-engine";
import type { InlineSpec, InlinesInput, Maybe, NodeSpec } from "f10-engine";

import {
  applyFinancialTextRules,
  assertNoNestedLinks,
  assertNonEmptyInlines,
  assertNonEmptyString,
  assertPlainRecord,
  assertValidPageIdTarget,
  compactMaybe,
  getOwnOption,
  getOwnProp,
  isReadonlyArray,
  parseNonNegativeNumber,
  parsePositiveInt,
  upper,
} from "./text.js";
import type { ConsultingFormatProfile } from "./tokens.js";

export interface TocColumnsOptions {
  readonly number?: string;
  readonly section?: string;
  readonly page?: string;
}

export interface TocOptions {
  readonly columns?: TocColumnsOptions;
  readonly cols?: number;
  readonly colGap?: number;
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
export function toc(
  profile: ConsultingFormatProfile,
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

  let colNumber = "NO.";
  let colSection = "SECTION";
  let colPage = "PAGE";
  const rawColumns = getOwnOption(options, "columns");
  if (rawColumns !== undefined) {
    const colObj = assertPlainRecord(rawColumns, "columns");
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

  const rawCols = getOwnOption(options, "cols");
  const cols = rawCols !== undefined ? parsePositiveInt(rawCols, "cols", "toc `cols`") : 1;
  const rawColGap = getOwnOption(options, "colGap");
  const colGap =
    rawColGap !== undefined
      ? parseNonNegativeNumber(rawColGap, "colGap", "toc `colGap`")
      : profile.gaps.tocColumns;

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

    const rawTitle = getOwnProp(entryObj, "title");
    if (rawTitle === undefined) {
      throw new F10Error("INVALID_VALUE", `missing toc entry title at \`${entryPath}.title\``, {
        astPath: `${entryPath}.title`,
      });
    }
    const entryTitle = assertNonEmptyInlines(rawTitle, `${entryPath}.title`);
    assertNoNestedLinks(entryTitle, `${entryPath}.title`);

    const target = assertValidPageIdTarget(getOwnProp(entryObj, "target"), `${entryPath}.target`);
    resolved.push({ number, title: entryTitle, target });
  }

  const buildHeaderRow = (): NodeSpec =>
    box(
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

  const buildColumnStack = (colEntries: readonly ResolvedTocEntry[]): NodeSpec => {
    const rowNodes: NodeSpec[] = colEntries.map((entry, idx) => {
      const isLast = idx === colEntries.length - 1;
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
    return stack({ align: "stretch" }, [buildHeaderRow(), ...rowNodes]);
  };

  const effectiveCols = Math.min(cols, resolved.length);
  let tocContent: NodeSpec;
  if (effectiveCols === 1) {
    tocContent = buildColumnStack(resolved);
  } else {
    const baseLen = Math.floor(resolved.length / effectiveCols);
    const remainder = resolved.length % effectiveCols;
    const columnStacks = [];
    let offset = 0;
    for (let colIdx = 0; colIdx < effectiveCols; colIdx += 1) {
      const colLen = baseLen + (colIdx < remainder ? 1 : 0);
      columnStacks.push(flex(1, buildColumnStack(resolved.slice(offset, offset + colLen))));
      offset += colLen;
    }
    tocContent = row({ gap: colGap, valign: "start" }, columnStacks);
  }

  const label = getOwnOption(options, "label");

  return box(
    {
      padding: { top: profile.insets.tocTop, right: 0, bottom: 0, left: 0 },
      align: "stretch",
      valign: "start",
      ...(label !== undefined ? { label } : {}),
    },
    tocContent,
  );
}
