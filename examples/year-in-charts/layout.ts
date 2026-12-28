import {
  box,
  flex,
  hSpacer,
  image,
  page,
  pageNumber,
  row,
  spring,
  stack,
  text,
  vSpacer,
} from "f10-engine";
import type { InlinesInput, NodeSpec, PageSpec } from "f10-engine";

export const PUBLICATION_TITLE = "Cairn Global Institute: 2026 in charts";
export const INSTITUTE_NAME = "Cairn Global Institute";

const SIDEBAR_WIDTH_PT = 252;

function runningFooter(): NodeSpec {
  return row({ valign: "center" }, [
    spring(),
    text("footerTitle", PUBLICATION_TITLE),
    hSpacer(20),
    text("footerPage", [pageNumber()]),
  ]);
}

export interface CoverPageOptions {
  readonly id: string;
  readonly bookmark: string;
  readonly coverImageKey: string;
  readonly dateLabel: string;
  readonly subtitle: string;
}

export function coverPage(options: CoverPageOptions): PageSpec {
  return page(
    { id: options.id, bookmark: options.bookmark, theme: "light", fill: "canvas" },
    row({ valign: "stretch" }, [
      box(
        { width: 356, padding: [36, 36, 30, 38], fill: "canvas" },
        stack({ align: "stretch" }, [
          stack({ gap: 0, align: "start" }, [
            text("coverMarkTop", "Cairn"),
            box({ padding: [0, 0, 0, 28] }, text("coverMarkTop", "Global Institute")),
          ]),
          vSpacer(68),
          text("coverTitle", "Cairn Global\nInstitute: 2026\nin charts"),
          vSpacer(18),
          text("coverSubtitle", options.subtitle),
          spring(),
          text("coverDate", options.dateLabel),
        ]),
      ),
      flex(1, image(options.coverImageKey, { fit: "cover", label: "cover-hero-photo" })),
    ]),
  );
}

export interface IntroPageOptions {
  readonly id: string;
  readonly bookmark: string;
  readonly paragraphs: readonly InlinesInput[];
}

export function introPage(options: IntroPageOptions): PageSpec {
  return page(
    { id: options.id, bookmark: options.bookmark, theme: "dark", fill: "canvas" },
    box(
      { padding: [46, 36, 22, 42] },
      stack({ align: "stretch" }, [
        box(
          { maxWidth: 492 },
          stack(
            { gap: 18, align: "stretch" },
            options.paragraphs.map((runs) => text("introBody", runs)),
          ),
        ),
        spring(),
        runningFooter(),
      ]),
    ),
  );
}

export interface SectionDividerOptions {
  readonly id: string;
  readonly bookmark: string;
  readonly title: string;
  readonly subtitle: string;
}

export function sectionDividerPage(options: SectionDividerOptions): PageSpec {
  return page(
    { id: options.id, bookmark: options.bookmark, theme: "cobalt", fill: "canvas" },
    box(
      { padding: [42, 36, 22, 38] },
      stack({ align: "stretch" }, [
        box(
          { maxWidth: 580 },
          stack({ gap: 14, align: "stretch" }, [
            text("sectionTitle", options.title),
            text("sectionSubtitle", options.subtitle),
          ]),
        ),
        spring(),
        runningFooter(),
      ]),
    ),
  );
}

export interface ChartSpreadOptions {
  readonly id: string;
  readonly bookmark: string;
  readonly sidebar: readonly InlinesInput[];
  readonly headline: string;
  readonly subtitle: InlinesInput;
  readonly body: NodeSpec;
  readonly source: string;
  readonly note?: string;
}

export function chartSpreadPage(options: ChartSpreadOptions): PageSpec {
  return page(
    { id: options.id, bookmark: options.bookmark, theme: "light", fill: "canvas" },
    row({ valign: "stretch" }, [
      box(
        { width: SIDEBAR_WIDTH_PT, fill: "sidebar", padding: [36, 24, 34, 34] },
        stack(
          { gap: 11, align: "stretch" },
          options.sidebar.map((runs) => text("sidebarBody", runs)),
        ),
      ),
      flex(
        1,
        box(
          { fill: "canvas", padding: [34, 36, 20, 38] },
          stack({ align: "stretch" }, [
            text("exhibitTitle", options.headline),
            vSpacer(10),
            text("exhibitSubtitle", options.subtitle),
            vSpacer(14),
            flex(1, options.body),
            vSpacer(10),
            stack({ gap: 4, align: "stretch" }, [
              ...(options.note !== undefined ? [text("source", options.note)] : []),
              text("source", options.source),
            ]),
            vSpacer(8),
            text("attribution", INSTITUTE_NAME),
            vSpacer(10),
            runningFooter(),
          ]),
        ),
      ),
    ]),
  );
}

export interface BackCoverOptions {
  readonly id: string;
  readonly bookmark: string;
  readonly lines: readonly {
    readonly style: "colophonHeading" | "colophonBody";
    readonly runs: InlinesInput;
    readonly gapBefore?: number;
  }[];
}

export function backCoverPage(options: BackCoverOptions): PageSpec {
  const children: NodeSpec[] = [];
  for (const item of options.lines) {
    if (item.gapBefore !== undefined && item.gapBefore > 0) {
      children.push(vSpacer(item.gapBefore));
    }
    children.push(text(item.style, item.runs));
  }

  return page(
    { id: options.id, bookmark: options.bookmark, theme: "dark", fill: "canvas" },
    box(
      { padding: [46, 36, 30, 42] },
      stack({ align: "stretch" }, [
        box({ maxWidth: 420 }, stack({ gap: 2, align: "stretch" }, children)),
        spring(),
      ]),
    ),
  );
}
