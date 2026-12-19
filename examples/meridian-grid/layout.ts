import {
  box,
  dashMarker,
  exhibit,
  flex,
  fr,
  grid,
  gridItem,
  list,
  numberMarker,
  page,
  pageNumber,
  row,
  span,
  spring,
  squareMarker,
  stack,
  strong,
  text,
  textRun,
  totalPages,
  vSpacer,
} from "f10-engine";
import type {
  Align,
  BoxStrokeInput,
  BoxStrokeSpec,
  EdgesInput,
  FillInput,
  FlexChildInput,
  InlineInput,
  InlinesInput,
  ListItemInput,
  ListMarkerSpec,
  Maybe,
  NodeSpec,
  PageSizeSpec,
  PageSpec,
  TextAlign,
} from "f10-engine";

export type PageFormat = "16:9" | "4:5";

interface FormatMetrics {
  readonly pageSize: PageSizeSpec;
  readonly padX: number;
  readonly topBand: number;
  readonly botBand: number;
  readonly titleBand: number;
  readonly chromeTopBottom: number;
  readonly chromeBotTop: number;
  readonly brandRuleLen: number;
  readonly headerTop: number;
  readonly eyebrowGap: number;
  readonly leadGap: number;
  readonly headerBottomGap: number;
  readonly disclaimerTop: number;
  readonly disclaimerMaxWidth: number;
  readonly cardFooterTop: number;
  readonly takeawayPad: readonly [number, number];
  readonly exhibitHeaderGap: number;
  readonly exhibitBodyGap: number;
  readonly bulletSquareSize: number;
  readonly bulletSquareIndent: number;
  readonly bulletDashWidth: number;
  readonly bulletDashThickness: number;
  readonly bulletDashIndent: number;
  readonly bulletNumberIndent: number;
  readonly bulletSubIndent: number;
  readonly bulletItemGap: number;
  readonly heroTop: number;
  readonly heroNoteTop: number;
  readonly heroMaxWidth: number;
  readonly heroSectionMaxWidth: number;
  readonly heroSubtitleMaxWidth: number;
  readonly heroNoteMaxWidth: number;
  readonly heroMetaLayout: "row" | "stack";
  readonly heroGaps: {
    readonly eyebrow: number;
    readonly numeral: number;
    readonly titleDisplay: number;
    readonly titleSection: number;
    readonly rule: number;
    readonly subtitle: number;
    readonly byline: number;
    readonly meta: number;
  };
}

export const FORMAT_METRICS: Readonly<Record<PageFormat, FormatMetrics>> = {
  "16:9": {
    pageSize: { width: 960, height: 540 },
    padX: 30,
    topBand: 35,
    botBand: 42,
    titleBand: 74,
    chromeTopBottom: 7.5,
    chromeBotTop: 4.5,
    brandRuleLen: 8.25,
    headerTop: 10,
    eyebrowGap: 3,
    leadGap: 6.5,
    headerBottomGap: 7.5,
    disclaimerTop: 6,
    disclaimerMaxWidth: 680,
    cardFooterTop: 5.25,
    takeawayPad: [7.5, 10.5],
    exhibitHeaderGap: 2,
    exhibitBodyGap: 7.5,
    bulletSquareSize: 2.75,
    bulletSquareIndent: 9,
    bulletDashWidth: 5,
    bulletDashThickness: 0.9,
    bulletDashIndent: 11,
    bulletNumberIndent: 18,
    bulletSubIndent: 12,
    bulletItemGap: 7.5,
    heroTop: 36,
    heroNoteTop: 10,
    heroMaxWidth: 720,
    heroSectionMaxWidth: 645,
    heroSubtitleMaxWidth: 615,
    heroNoteMaxWidth: 500,
    heroMetaLayout: "row",
    heroGaps: {
      eyebrow: 6,
      numeral: 19,
      titleDisplay: 12,
      titleSection: 7,
      rule: 13.25,
      subtitle: 20.5,
      byline: 19.25,
      meta: 21.25,
    },
  },
  "4:5": {
    pageSize: { width: 540, height: 675 },
    padX: 36,
    topBand: 36,
    botBand: 48,
    titleBand: 150,
    chromeTopBottom: 6.75,
    chromeBotTop: 6,
    brandRuleLen: 9,
    headerTop: 15,
    eyebrowGap: 4,
    leadGap: 5,
    headerBottomGap: 10,
    disclaimerTop: 6,
    disclaimerMaxWidth: 468,
    cardFooterTop: 6,
    takeawayPad: [10.5, 13.5],
    exhibitHeaderGap: 2.5,
    exhibitBodyGap: 9,
    bulletSquareSize: 4,
    bulletSquareIndent: 14,
    bulletDashWidth: 7,
    bulletDashThickness: 1.2,
    bulletDashIndent: 16,
    bulletNumberIndent: 28,
    bulletSubIndent: 18,
    bulletItemGap: 6.5,
    heroTop: 48,
    heroNoteTop: 12,
    heroMaxWidth: 468,
    heroSectionMaxWidth: 468,
    heroSubtitleMaxWidth: 468,
    heroNoteMaxWidth: 468,
    heroMetaLayout: "stack",
    heroGaps: {
      eyebrow: 7,
      numeral: 18,
      titleDisplay: 13.5,
      titleSection: 8,
      rule: 14.75,
      subtitle: 23.25,
      byline: 22,
      meta: 24.5,
    },
  },
};

export type TopLeftChrome =
  | { readonly kind: "branding"; readonly title: string; readonly subtitle?: string }
  | { readonly kind: "tracker"; readonly text: string };

export type BottomChrome =
  | {
      readonly kind: "footer";
      readonly cite: InlinesInput;
      readonly note?: InlinesInput;
      readonly credit?: InlinesInput;
      readonly pageNumber?: "page" | "pageOfTotal";
    }
  | { readonly kind: "disclaimer"; readonly runs: InlinesInput };

export interface SlidePageOptions {
  readonly id?: string;
  readonly size?: PageSizeSpec;
  readonly pageNumber?: string;
  readonly bookmark?: string;
  readonly top?: { readonly left?: TopLeftChrome; readonly right?: InlinesInput };
  readonly bottom?: BottomChrome;
  readonly eyebrow?: string;
  readonly title?: InlinesInput;
  readonly lead?: InlinesInput;
  readonly titleBand?: "fixed" | "auto";
}

function isReadonlyInlineArray(input: InlinesInput): input is readonly Maybe<InlineInput>[] {
  return Array.isArray(input);
}

function toInlineList(input: InlinesInput): readonly Maybe<InlineInput>[] {
  return isReadonlyInlineArray(input) ? input : [input];
}

function renderTopBand(top: SlidePageOptions["top"], m: FormatMetrics): NodeSpec {
  if (top === undefined) {
    return box({ height: m.topBand });
  }
  const items: FlexChildInput[] = [];
  if (top.left !== undefined) {
    const leftNode =
      top.left.kind === "branding"
        ? row({ gap: 7.5, valign: "center" }, [
            text("brandTitle", top.left.title),
            ...(top.left.subtitle !== undefined
              ? [
                  box({ width: 0.8, height: m.brandRuleLen, fill: "brandRule" }),
                  text("tracker", top.left.subtitle.toUpperCase()),
                ]
              : []),
          ])
        : text("tracker", top.left.text.toUpperCase());
    items.push(flex(1, leftNode));
  } else {
    items.push(spring(1));
  }
  if (top.right !== undefined) {
    const rightRuns = toInlineList(top.right).map((run) =>
      typeof run === "string" ? run.toUpperCase() : run,
    );
    items.push(text("tracker", rightRuns, { align: "end" }));
  }
  return box(
    {
      height: m.topBand,
      padding: { top: 0, right: 0, bottom: m.chromeTopBottom, left: 0 },
      stroke: { bottom: { weight: 0.75, color: "borderStrong" } },
      align: "stretch",
      valign: "end",
      label: "chrome-top",
    },
    row({ gap: 12, valign: "end" }, items),
  );
}

function renderBottomBand(bottom: BottomChrome | undefined, m: FormatMetrics): NodeSpec {
  if (bottom === undefined) {
    return box({ height: m.botBand });
  }
  if (bottom.kind === "disclaimer") {
    return box(
      {
        height: m.botBand,
        padding: { top: m.disclaimerTop, right: 0, bottom: 0, left: 0 },
        align: "center",
        valign: "start",
        label: "chrome-disclaimer",
      },
      box(
        { maxWidth: m.disclaimerMaxWidth, align: "center" },
        text("disclaimer", bottom.runs, { align: "center" }),
      ),
    );
  }
  const sourceRuns: Maybe<InlineInput>[] =
    bottom.note !== undefined
      ? [
          strong("Note:"),
          textRun(" "),
          ...toInlineList(bottom.note),
          textRun("\n"),
          strong("Source:"),
          textRun(" "),
          ...toInlineList(bottom.cite),
        ]
      : [strong("Source:"), textRun(" "), ...toInlineList(bottom.cite)];
  const sourceNode = text("source", sourceRuns);
  const pageNode =
    bottom.pageNumber === "page"
      ? text("pageNumber", [pageNumber()], { align: "end" })
      : bottom.pageNumber === "pageOfTotal"
        ? text("pageNumber", [pageNumber(), textRun(" / "), totalPages()], { align: "end" })
        : undefined;
  const creditNode =
    bottom.credit !== undefined ? text("source", bottom.credit, { align: "end" }) : undefined;
  const rightNode =
    pageNode !== undefined && creditNode !== undefined
      ? stack({ gap: 1, align: "end" }, [pageNode, creditNode])
      : (pageNode ?? creditNode);
  return box(
    {
      height: m.botBand,
      padding: { top: m.chromeBotTop, right: 0, bottom: 0, left: 0 },
      stroke: { top: { weight: 0.75, color: "borderStrong" } },
      align: "stretch",
      valign: "start",
      label: "chrome-footer",
    },
    rightNode !== undefined
      ? row({ gap: 12, valign: "start" }, [flex(1, sourceNode), rightNode])
      : sourceNode,
  );
}

export function slidePage(format: PageFormat, options: SlidePageOptions, body: NodeSpec): PageSpec {
  const m = FORMAT_METRICS[format];
  const headerNodes: FlexChildInput[] = [];
  if (options.title !== undefined) {
    const headerItems: FlexChildInput[] = [];
    if (options.eyebrow !== undefined) {
      headerItems.push(
        text("tracker", options.eyebrow.toUpperCase(), { color: "secondary" }),
        vSpacer(m.eyebrowGap),
      );
    }
    headerItems.push(text("slideTitle", options.title));
    if (options.lead !== undefined) {
      headerItems.push(vSpacer(m.leadGap), text("lead", options.lead));
    }
    const headerContent = stack({ align: "stretch" }, headerItems);
    const titleBand = options.titleBand ?? "fixed";
    headerNodes.push(
      box(
        {
          ...(titleBand === "fixed" ? { height: m.titleBand } : {}),
          padding: { top: m.headerTop, right: 0, bottom: 0, left: 0 },
          align: "stretch",
          valign: "start",
          label: "chrome-header",
        },
        headerContent,
      ),
    );
    if (titleBand === "auto") {
      headerNodes.push(vSpacer(m.headerBottomGap));
    }
  }

  return page(
    {
      ...(options.id !== undefined ? { id: options.id } : {}),
      ...(options.size !== undefined ? { size: options.size } : {}),
      fill: "canvas",
      ...(options.pageNumber !== undefined ? { pageNumber: options.pageNumber } : {}),
      ...(options.bookmark !== undefined ? { bookmark: options.bookmark } : {}),
    },
    box(
      {
        padding: { top: 0, right: m.padX, bottom: 0, left: m.padX },
        align: "stretch",
        valign: "stretch",
      },
      stack({ align: "stretch" }, [
        renderTopBand(options.top, m),
        ...headerNodes,
        flex(1, body),
        renderBottomBand(options.bottom, m),
      ]),
    ),
  );
}

export type PanelSide = "left" | "right" | "top" | "bottom";

interface PanelBaseOptions {
  readonly format?: PageFormat;
  readonly tag?: string;
  readonly title?: InlinesInput;
  readonly subtitle?: InlinesInput;
  readonly footer?: InlinesInput;
  readonly label?: string;
}

export type PanelOptions =
  | (PanelBaseOptions & {
      readonly dividers?: readonly PanelSide[];
      readonly fill?: undefined;
      readonly stroke?: undefined;
    })
  | (PanelBaseOptions & {
      readonly dividers?: undefined;
      readonly fill: FillInput;
      readonly stroke?: BoxStrokeInput;
    });

export function panel(options: PanelOptions, body: FlexChildInput): NodeSpec {
  const m = FORMAT_METRICS[options.format ?? "16:9"];
  const children: FlexChildInput[] = [];

  if (options.tag !== undefined) {
    children.push(text("tracker", options.tag.toUpperCase()));
    if (options.title !== undefined) {
      children.push(vSpacer(m.exhibitHeaderGap));
    }
  }
  if (options.title !== undefined) {
    children.push(text("moduleTitle", options.title));
    children.push(vSpacer(options.subtitle !== undefined ? 1.5 : 12.5));
  }
  if (options.subtitle !== undefined) {
    children.push(text("subtitle", options.subtitle), vSpacer(7.5));
  }
  children.push(body);
  if (options.footer !== undefined) {
    const hasFlex = "node" in body && body.size?.type === "flex";
    children.push(vSpacer(9));
    if (!hasFlex) {
      children.push(spring(1));
    }
    children.push(
      box(
        {
          padding: { top: m.cardFooterTop, right: 0, bottom: 0, left: 0 },
          stroke: { top: { weight: 0.5, color: "borderStrong" } },
          align: "stretch",
        },
        text("cardFooter", options.footer),
      ),
    );
  }

  const content = stack({ align: "stretch" }, children);

  if (options.fill !== undefined) {
    return box(
      {
        fill: options.fill,
        ...(options.stroke !== undefined ? { stroke: options.stroke } : {}),
        padding: 12,
        align: "stretch",
        valign: "stretch",
        ...(options.label !== undefined ? { label: options.label } : {}),
      },
      content,
    );
  }

  const dividers = new Set<PanelSide>(options.dividers);
  const hasRight = dividers.has("right");
  const hasBottom = dividers.has("bottom");
  const stroke: BoxStrokeSpec | undefined =
    hasRight || hasBottom
      ? {
          ...(hasRight ? { right: { weight: 0.5, color: "borderLight" } } : {}),
          ...(hasBottom ? { bottom: { weight: 0.5, color: "borderLight" } } : {}),
        }
      : undefined;

  return box(
    {
      padding: {
        top: dividers.has("top") ? 15 : 3,
        right: hasRight ? 16.5 : 0,
        bottom: hasBottom ? 15 : 4.5,
        left: dividers.has("left") ? 16.5 : 0,
      },
      ...(stroke !== undefined ? { stroke } : {}),
      align: "stretch",
      valign: "stretch",
      ...(options.label !== undefined ? { label: options.label } : {}),
    },
    content,
  );
}

export function twoColPanels(
  left: NodeSpec,
  right: NodeSpec,
  options?: { readonly weights?: readonly [number, number]; readonly label?: string },
): NodeSpec {
  const [wLeft, wRight] = options?.weights ?? [1, 1];
  return grid(
    {
      columns: [fr(wLeft), fr(wRight)],
      rows: [fr(1)],
      align: "stretch",
      valign: "stretch",
      ...(options?.label !== undefined ? { label: options.label } : {}),
    },
    [gridItem({ col: 0, row: 0 }, left), gridItem({ col: 1, row: 0 }, right)],
  );
}

export interface ExhibitCardOptions {
  readonly tag?: string;
  readonly title?: InlinesInput;
  readonly subtitle?: InlinesInput;
  readonly body: NodeSpec;
  readonly source?: InlinesInput;
  readonly fill?: FillInput;
  readonly stroke?: BoxStrokeInput;
  readonly padding?: EdgesInput;
  readonly label?: string;
}

export function exhibitCard(format: PageFormat, options: ExhibitCardOptions): NodeSpec {
  const m = FORMAT_METRICS[format];
  const titleNode =
    options.tag !== undefined && options.title !== undefined
      ? stack({ gap: m.exhibitHeaderGap, align: "stretch" }, [
          text("tracker", options.tag.toUpperCase()),
          text("moduleTitle", options.title),
        ])
      : options.title !== undefined
        ? text("moduleTitle", options.title)
        : options.tag !== undefined
          ? text("tracker", options.tag.toUpperCase())
          : undefined;
  const hasBox =
    options.fill !== undefined || options.stroke !== undefined || options.padding !== undefined;

  return exhibit({
    body: options.body,
    gap: m.exhibitBodyGap,
    headerGap: m.exhibitHeaderGap,
    ...(titleNode !== undefined ? { title: titleNode } : {}),
    ...(options.subtitle !== undefined ? { subtitle: text("subtitle", options.subtitle) } : {}),
    ...(options.source !== undefined ? { source: text("source", options.source) } : {}),
    ...(options.fill !== undefined ? { fill: options.fill } : {}),
    ...(options.stroke !== undefined ? { stroke: options.stroke } : {}),
    ...(options.padding !== undefined ? { padding: options.padding } : {}),
    ...(hasBox ? { align: "stretch", valign: "stretch" } : {}),
    ...(options.label !== undefined ? { label: options.label } : {}),
  });
}

export interface KpiCardOptions {
  readonly label: InlinesInput;
  readonly value: InlinesInput;
  readonly delta?: string;
  readonly deltaTone?: "primary" | "positive" | "negative" | "warning" | "muted";
  readonly deltaLayout?: "inline" | "below";
  readonly note?: InlinesInput;
  readonly nodeLabel?: string;
}

export function kpiCard(options: KpiCardOptions): NodeSpec {
  const children: NodeSpec[] = [text("kpiLabel", options.label)];
  if (options.delta !== undefined) {
    if ((options.deltaLayout ?? "inline") === "inline") {
      children.push(
        text("kpiValue", [
          ...toInlineList(options.value),
          textRun("\u00A0"),
          span(
            options.deltaTone !== undefined
              ? { textStyle: "kpiDelta", color: options.deltaTone }
              : { textStyle: "kpiDelta" },
            options.delta.replaceAll(" ", "\u00A0"),
          ),
        ]),
      );
    } else {
      children.push(
        text("kpiValue", options.value),
        text(
          "kpiDelta",
          options.delta,
          options.deltaTone !== undefined ? { color: options.deltaTone } : undefined,
        ),
      );
    }
  } else {
    children.push(text("kpiValue", options.value));
  }
  if (options.note !== undefined) {
    children.push(text("kpiNote", options.note));
  }
  return stack(
    {
      gap: 1,
      align: "stretch",
      ...(options.nodeLabel !== undefined ? { label: options.nodeLabel } : {}),
    },
    children,
  );
}

export type BulletEntry =
  | string
  | {
      readonly lead: InlinesInput;
      readonly body: InlinesInput;
      readonly children?: readonly string[];
    };

export function bulletList(
  format: PageFormat,
  items: readonly BulletEntry[],
  options?: {
    readonly marker?: "square" | "dash" | "number";
    readonly itemGap?: number;
    readonly markerColor?: string;
    readonly label?: string;
  },
): NodeSpec {
  const m = FORMAT_METRICS[format];
  const kind = options?.marker ?? "square";
  let marker: ListMarkerSpec;
  let indent: number;
  if (kind === "dash") {
    marker = dashMarker(m.bulletDashWidth, m.bulletDashThickness);
    indent = m.bulletDashIndent;
  } else if (kind === "number") {
    marker = numberMarker();
    indent = m.bulletNumberIndent;
  } else {
    marker = squareMarker(m.bulletSquareSize);
    indent = m.bulletSquareIndent;
  }

  const normalized: ListItemInput[] = items.map((entry) => {
    if (typeof entry === "string") {
      return entry;
    }
    const runs: Maybe<InlineInput>[] = [
      strong(entry.lead),
      textRun(" "),
      ...toInlineList(entry.body),
    ];
    return entry.children !== undefined && entry.children.length > 0
      ? { runs, children: entry.children }
      : { runs };
  });

  return list(
    {
      textStyle: "body",
      marker,
      markerColor: options?.markerColor ?? "muted",
      indent,
      subIndent: m.bulletSubIndent,
      itemGap: options?.itemGap ?? m.bulletItemGap,
      ...(options?.label !== undefined ? { label: options.label } : {}),
    },
    normalized,
  );
}

export function takeawayBox(
  format: PageFormat,
  runs: InlinesInput,
  options?: {
    readonly tone?: "primary" | "positive" | "accent" | "warning";
    readonly label?: string;
  },
): NodeSpec {
  const m = FORMAT_METRICS[format];
  return box(
    {
      fill: "surface",
      stroke: { left: { weight: 2.5, color: options?.tone ?? "primary" } },
      padding: [m.takeawayPad[0], m.takeawayPad[1]],
      align: "stretch",
      ...(options?.label !== undefined ? { label: options.label } : {}),
    },
    text("takeaway", runs),
  );
}

export interface HeroBlockOptions {
  readonly align?: "start" | "center";
  readonly valign?: "top" | "compact" | "optical";
  readonly eyebrow?: string;
  readonly numeral?: string;
  readonly title: InlinesInput;
  readonly titleScale?: "display" | "section";
  readonly subtitle?: InlinesInput;
  readonly byline?: { readonly author: string; readonly date: string };
  readonly meta?: readonly { readonly label: string; readonly value: InlinesInput }[];
  readonly note?: InlinesInput;
  readonly label?: string;
}

export function heroBlock(format: PageFormat, options: HeroBlockOptions): NodeSpec {
  const m = FORMAT_METRICS[format];
  const boxAlign: Align = options.align === "center" ? "center" : "start";
  const textAlign: TextAlign = options.align === "center" ? "center" : "start";
  const blocks: { readonly node: NodeSpec; readonly gap: number }[] = [];

  if (options.eyebrow !== undefined) {
    blocks.push({
      node: box(
        { maxWidth: m.heroMaxWidth, align: boxAlign },
        text("heroEyebrow", options.eyebrow.toUpperCase(), { align: textAlign }),
      ),
      gap: m.heroGaps.eyebrow,
    });
  }
  if (options.numeral !== undefined) {
    blocks.push({
      node: box(
        { maxWidth: m.heroMaxWidth, align: boxAlign },
        text("heroNumeral", options.numeral, { align: textAlign }),
      ),
      gap: m.heroGaps.numeral,
    });
  }
  const isSection = options.titleScale === "section";
  blocks.push(
    {
      node: box(
        { maxWidth: isSection ? m.heroSectionMaxWidth : m.heroMaxWidth, align: boxAlign },
        text(isSection ? "heroTitleSection" : "heroTitleDisplay", options.title, {
          align: textAlign,
        }),
      ),
      gap: isSection ? m.heroGaps.titleSection : m.heroGaps.titleDisplay,
    },
    {
      node: box({ width: 48, height: 2.5, fill: "secondary" }),
      gap: m.heroGaps.rule,
    },
  );
  if (options.subtitle !== undefined) {
    blocks.push({
      node: box(
        { maxWidth: m.heroSubtitleMaxWidth, align: boxAlign },
        text("heroSubtitle", options.subtitle, { align: textAlign }),
      ),
      gap: m.heroGaps.subtitle,
    });
  }
  if (options.byline !== undefined) {
    blocks.push({
      node: box(
        { maxWidth: m.heroMaxWidth, align: boxAlign },
        text("heroByline", [strong(options.byline.author), textRun("  ·  "), options.byline.date], {
          align: textAlign,
        }),
      ),
      gap: m.heroGaps.byline,
    });
  }
  if (options.meta !== undefined && options.meta.length > 0) {
    const metaItems = options.meta.map((entry) =>
      stack({ gap: 1, align: boxAlign }, [
        text("heroMetaLabel", entry.label.toUpperCase(), { align: textAlign }),
        text("heroMetaValue", entry.value, { align: textAlign }),
      ]),
    );
    blocks.push({
      node: box(
        { maxWidth: m.heroMaxWidth, align: boxAlign },
        m.heroMetaLayout === "row"
          ? row({ gap: 36, valign: "start" }, metaItems)
          : stack({ gap: 10, align: boxAlign }, metaItems),
      ),
      gap: m.heroGaps.meta,
    });
  }
  if (options.note !== undefined) {
    blocks.push({
      node: box(
        {
          maxWidth: m.heroNoteMaxWidth,
          padding: { top: m.heroNoteTop, right: 0, bottom: 0, left: 0 },
          stroke: { top: { weight: 0.5, color: "borderStrong" } },
          align: boxAlign,
        },
        text("heroNote", options.note, { align: textAlign }),
      ),
      gap: 0,
    });
  }

  const stackItems: FlexChildInput[] = [];
  for (let i = 0; i < blocks.length; i += 1) {
    const entry = blocks[i];
    if (entry === undefined) {
      continue;
    }
    stackItems.push(entry.node);
    if (i < blocks.length - 1 && entry.gap > 0) {
      stackItems.push(vSpacer(entry.gap));
    }
  }

  const content = stack({ align: boxAlign }, stackItems);
  const labelOpt = options.label !== undefined ? { label: options.label } : {};
  if (options.valign === "top") {
    return box(
      {
        padding: { top: m.heroTop, right: 0, bottom: 0, left: 0 },
        align: "stretch",
        valign: "start",
        ...labelOpt,
      },
      content,
    );
  }
  if (options.valign === "compact") {
    return box(
      {
        align: "stretch",
        valign: "start",
        ...labelOpt,
      },
      content,
    );
  }
  return stack({ align: "stretch", ...labelOpt }, [spring(0.85), content, spring(1.15)]);
}
