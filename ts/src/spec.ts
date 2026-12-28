/**
 * Canonical readonly `DocumentSpec` AST DTOs mirroring `crates/f10-core/src/spec/` 1:1.
 */

export type Align = "start" | "center" | "end" | "stretch";

export type TextAlign = "start" | "center" | "end";

export type Justify = "start" | "center" | "end" | "space-between";

export type Direction = "horizontal" | "vertical";

export type StrokeStyle = "solid" | "dashed" | "dotted";

export type ArrowHead = "none" | "triangle";

export type ImageFit = "contain" | "cover" | "fill";

export type TableRowKind = "data" | "section" | "subtotal" | "total";

export type ChartLegendLoc =
  | "top"
  | "bottom"
  | "upperLeft"
  | "upperRight"
  | "lowerLeft"
  | "lowerRight"
  | "none";

export type ChartMarkerShape =
  | "circle"
  | "triangleUp"
  | "square"
  | "diamond"
  | "triangleDown"
  | "plus";

export type SeriesMarker = "auto" | "none" | ChartMarkerShape;

export type ValueDomainMode = "zeroAnchored" | "autoFit";

export type NumericScaleKind = "linear" | "log10";

export type EndLabelMode = "nameAndValue" | "name" | "none";

export type LineGapMode = "break" | "connect";

export type LineInterpolation = "linear" | "smooth";

export type BarColorMode = "uniform" | "bySign";

export type BarStyle = "bar" | "lollipop";

export type FootballFieldColorMode = "uniform" | "diverging";

export type FootballFieldStyle = "bar" | "dumbbell";

export type SegmentLabelMode = "none" | "fit";

export type ChartVisibility = "visible" | "hidden";

export type XyGridlinesMode = "both" | "horizontal" | "vertical" | "none";

export type XyZeroBaselineMode = "both" | "horizontal" | "vertical" | "none";

export type XyTickMarksMode = "both" | "x" | "y" | "none";

export type XAxisPosition = "bottom" | "top";

export type TickUnitMode = "all" | "topOnly";

export type SeriesEmphasis = "primary" | "secondary" | "muted";

export type MarkerPlacement = "all" | "last" | "endpoints";

export interface BarHighlightSpec {
  readonly indices: readonly number[];
  readonly color: string;
  readonly label?: string;
}

export interface CartesianChromeOptions {
  readonly valueAxis?: ChartVisibility;
  readonly gridlines?: ChartVisibility;
  readonly axisSpine?: ChartVisibility;
  readonly zeroBaseline?: ChartVisibility;
  readonly tickMarks?: ChartVisibility;
  readonly tickUnits?: TickUnitMode;
}

export interface HorizontalCartesianChromeOptions extends CartesianChromeOptions {
  readonly xAxisPosition?: XAxisPosition;
}

export interface XyChromeOptions {
  readonly xAxis?: ChartVisibility;
  readonly yAxis?: ChartVisibility;
  readonly gridlines?: XyGridlinesMode;
  readonly xSpine?: ChartVisibility;
  readonly ySpine?: ChartVisibility;
  readonly zeroBaseline?: XyZeroBaselineMode;
  readonly tickMarks?: XyTickMarksMode;
  readonly xAxisPosition?: XAxisPosition;
  readonly tickUnits?: TickUnitMode;
}

export interface GradientPointSpec {
  readonly x: number;
  readonly y: number;
}

export interface GradientStopSpec {
  readonly offset: number;
  readonly color: string;
}

export interface SolidFillSpec {
  readonly type: "solid";
  readonly color: string;
}

export interface LinearGradientFillSpec {
  readonly type: "linearGradient";
  readonly start: GradientPointSpec;
  readonly end: GradientPointSpec;
  readonly stops: readonly GradientStopSpec[];
}

export type FillSpec = SolidFillSpec | LinearGradientFillSpec;

export interface EdgesSpec {
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  readonly left: number;
}

export interface StrokeSideSpec {
  readonly weight: number;
  readonly color: string;
  readonly style?: StrokeStyle;
}

export interface BoxStrokeSpec {
  readonly top?: StrokeSideSpec;
  readonly right?: StrokeSideSpec;
  readonly bottom?: StrokeSideSpec;
  readonly left?: StrokeSideSpec;
}

export type SlotSizeSpec =
  | { readonly type: "auto" }
  | { readonly type: "flex"; readonly weight: number };

export interface FlexItemSpec {
  readonly size?: SlotSizeSpec;
  readonly node: NodeSpec;
}

export type GridColumnTrackSpec =
  | { readonly type: "pt"; readonly value: number }
  | { readonly type: "fr"; readonly weight: number };

export type GridRowTrackSpec =
  | { readonly type: "pt"; readonly value: number }
  | { readonly type: "fr"; readonly weight: number }
  | { readonly type: "auto" };

export interface GridItemSpec {
  readonly col?: number;
  readonly row?: number;
  readonly colSpan?: number;
  readonly rowSpan?: number;
  readonly node: NodeSpec;
}

export interface LayerItemSpec {
  readonly align?: Align;
  readonly valign?: Align;
  readonly inset?: EdgesSpec;
  readonly node: NodeSpec;
}

export interface SpanStyleSpec {
  readonly textStyle?: string;
  readonly fontRole?: string;
  readonly size?: number;
  readonly weight?: number;
  readonly italic?: boolean;
  readonly letterSpacing?: number;
  readonly color?: string;
  readonly tnum?: boolean;
}

export type InlineSpec =
  | { readonly type: "text"; readonly text: string }
  | { readonly type: "strong"; readonly runs: readonly InlineSpec[] }
  | { readonly type: "emph"; readonly runs: readonly InlineSpec[] }
  | { readonly type: "sup"; readonly runs: readonly InlineSpec[] }
  | { readonly type: "link"; readonly href: string; readonly runs: readonly InlineSpec[] }
  | {
      readonly type: "span";
      readonly id?: string;
      readonly style?: SpanStyleSpec;
      readonly runs: readonly InlineSpec[];
    }
  | { readonly type: "pageNumber" }
  | { readonly type: "totalPages" }
  | { readonly type: "pageRef"; readonly targetId: string };

export interface BoxSpec {
  readonly type: "box";
  readonly id?: string;
  readonly width?: number;
  readonly height?: number;
  readonly maxWidth?: number;
  readonly aspect?: number;
  readonly padding?: EdgesSpec;
  readonly fill?: FillSpec;
  readonly stroke?: BoxStrokeSpec;
  readonly radius?: number;
  readonly clip?: boolean;
  readonly opacity?: number;
  readonly align?: Align;
  readonly valign?: Align;
  readonly theme?: string;
  readonly label?: string;
  readonly anchor?: string;
  readonly child?: NodeSpec;
}

export interface StackSpec {
  readonly type: "stack";
  readonly id?: string;
  readonly gap?: number;
  readonly align?: Align;
  readonly justify?: Justify;
  readonly label?: string;
  readonly children: readonly FlexItemSpec[];
}

export interface RowSpec {
  readonly type: "row";
  readonly id?: string;
  readonly gap?: number;
  readonly valign?: Align;
  readonly justify?: Justify;
  readonly label?: string;
  readonly children: readonly FlexItemSpec[];
}

export interface GridSpec {
  readonly type: "grid";
  readonly id?: string;
  readonly columns: readonly GridColumnTrackSpec[];
  readonly rows?: readonly GridRowTrackSpec[];
  readonly colGap?: number;
  readonly rowGap?: number;
  readonly align?: Align;
  readonly valign?: Align;
  readonly label?: string;
  readonly children: readonly GridItemSpec[];
}

export interface LayerSpec {
  readonly type: "layer";
  readonly id?: string;
  readonly label?: string;
  readonly children: readonly LayerItemSpec[];
}

export interface TextSpec {
  readonly type: "text";
  readonly id?: string;
  readonly textStyle: string;
  readonly color?: string;
  readonly align?: TextAlign;
  readonly label?: string;
  readonly runs: readonly InlineSpec[];
}

export type ListMarkerSpec =
  | { readonly type: "disc"; readonly size: number }
  | { readonly type: "square"; readonly size: number }
  | { readonly type: "dash"; readonly width: number; readonly thickness: number }
  | { readonly type: "number"; readonly start?: number; readonly suffix?: string };

export interface ListItemSpec {
  readonly runs: readonly InlineSpec[];
  readonly children?: readonly ListItemSpec[];
}

export interface ListSpec {
  readonly type: "list";
  readonly id?: string;
  readonly textStyle: string;
  readonly color?: string;
  readonly marker: ListMarkerSpec;
  readonly markerColor?: string;
  readonly markerTextStyle?: string;
  readonly indent: number;
  readonly subIndent: number;
  readonly itemGap?: number;
  readonly label?: string;
  readonly items: readonly ListItemSpec[];
}

export type TableBorderSpec =
  | { readonly type: "solid"; readonly weight: number; readonly color: string }
  | { readonly type: "dashed"; readonly weight: number; readonly color: string }
  | { readonly type: "dotted"; readonly weight: number; readonly color: string }
  | {
      readonly type: "double";
      readonly weight: number;
      readonly gap: number;
      readonly color: string;
    };

export type TableColumnWidthSpec =
  | { readonly type: "auto" }
  | { readonly type: "pt"; readonly value: number }
  | { readonly type: "fr"; readonly weight: number };

export interface TableColumnSpec {
  readonly width: TableColumnWidthSpec;
  readonly align?: TextAlign;
  readonly fill?: FillSpec;
  readonly color?: string;
  readonly textStyle?: string;
}

export type CellFillSpec = { readonly type: "none" } | SolidFillSpec | LinearGradientFillSpec;

export interface TableCellSpec {
  readonly colSpan?: number;
  readonly align?: TextAlign;
  readonly valign?: TextAlign;
  readonly indent?: number;
  readonly fill?: CellFillSpec;
  readonly color?: string;
  readonly textStyle?: string;
  readonly runs: readonly InlineSpec[];
}

export interface TableHeaderRowSpec {
  readonly fill?: FillSpec;
  readonly cells: readonly TableCellSpec[];
}

export interface TableRowSpec {
  readonly kind?: TableRowKind;
  readonly fill?: FillSpec;
  readonly cells: readonly TableCellSpec[];
}

export interface TableSpec {
  readonly type: "table";
  readonly id?: string;
  readonly tableStyle: string;
  readonly columns: readonly TableColumnSpec[];
  readonly headers?: readonly TableHeaderRowSpec[];
  readonly rows?: readonly TableRowSpec[];
  readonly label?: string;
}

export interface ImageSpec {
  readonly type: "image";
  readonly id?: string;
  readonly key: string;
  readonly fit?: ImageFit;
  readonly label?: string;
}

export interface AxisLimitsSpec {
  readonly min: number;
  readonly max: number;
}

export type MarkLabelPlacement = "inline" | "legend";

export interface ReferenceLineMarkSpec {
  readonly type: "referenceLine";
  readonly value: number;
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
}

export type CategoryLinePosition = "start" | "center" | "end";

export interface CategoryLineMarkSpec {
  readonly type: "categoryLine";
  readonly categoryIndex: number;
  readonly position?: CategoryLinePosition;
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
}

export interface ValueBandSpanSpec {
  readonly type: "value";
  readonly start: number;
  readonly end: number;
}

export interface CategoryBandSpanSpec {
  readonly type: "category";
  readonly startIndex: number;
  readonly endIndex: number;
}

export type BandSpanSpec = ValueBandSpanSpec | CategoryBandSpanSpec;

export interface BandMarkSpec {
  readonly type: "band";
  readonly span: BandSpanSpec;
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
  readonly opacity?: number;
  readonly edgeStyle?: StrokeStyle;
}

export interface PointMarkerMarkSpec {
  readonly type: "pointMarker";
  readonly categoryIndex: number;
  readonly value: number;
  readonly shape?: ChartMarkerShape;
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
}

export type ValueLabelPlacement = "outside" | "insideCenter" | "insideEnd";

export type CalloutStyle = "card" | "plain";

export type CalloutLeaderStyle = "straight" | "curved";

export type CalloutPointer = "none" | "anchor" | "label";

export type GrowthArrowStyle = "pill" | "plain";

export interface CalloutMarkSpec {
  readonly type: "callout";
  readonly categoryIndex: number;
  readonly value: number;
  readonly text: string;
  readonly color?: string;
  readonly style?: CalloutStyle;
  readonly leaderStyle?: CalloutLeaderStyle;
  readonly pointer?: CalloutPointer;
}

export interface GrowthArrowMarkSpec {
  readonly type: "growthArrow";
  readonly startIndex: number;
  readonly endIndex: number;
  readonly startSeriesIndex?: number;
  readonly endSeriesIndex?: number;
  readonly startValue: number;
  readonly endValue: number;
  readonly label: string;
  readonly color?: string;
  readonly style?: GrowthArrowStyle;
}

export interface PrimaryLineOverlayAxisSpec {
  readonly type: "primary";
}

export interface SecondaryLineOverlayAxisSpec {
  readonly type: "secondary";
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsSpec;
  readonly domainMode?: ValueDomainMode;
}

export type LineOverlayAxisSpec = PrimaryLineOverlayAxisSpec | SecondaryLineOverlayAxisSpec;

export interface LineOverlayMarkSpec {
  readonly type: "lineOverlay";
  readonly values: readonly (number | null)[];
  readonly axis: LineOverlayAxisSpec;
  readonly label?: string;
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
  readonly interpolation?: LineInterpolation;
  readonly marker?: SeriesMarker;
  readonly emphasis?: SeriesEmphasis;
  readonly markerPlacement?: MarkerPlacement;
  readonly showValues?: boolean;
}

export type ChartMarkSpec =
  | ReferenceLineMarkSpec
  | CategoryLineMarkSpec
  | BandMarkSpec
  | PointMarkerMarkSpec
  | CalloutMarkSpec
  | GrowthArrowMarkSpec
  | LineOverlayMarkSpec;

export type BridgeStepKind = "total" | "delta";

export interface VarianceBridgeStepSpec {
  readonly label: string;
  readonly kind: BridgeStepKind;
  readonly value: number;
  readonly color?: string;
  readonly valueLabel?: string;
}

export interface BarSeriesSpec {
  readonly name: string;
  readonly values: readonly number[];
  readonly color?: string;
  readonly valueLabels?: readonly (string | null)[];
}

export interface AreaSeriesSpec {
  readonly name: string;
  readonly values: readonly number[];
  readonly color?: string;
}

export type StackMode = "absolute" | "percent";

export interface LineSeriesSpec {
  readonly name: string;
  readonly values: readonly (number | null)[];
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
  readonly marker?: SeriesMarker;
  readonly emphasis?: SeriesEmphasis;
  readonly markerPlacement?: MarkerPlacement;
}

export interface TimelineBarsSpec extends CartesianChromeOptions {
  readonly type: "timelineBars";
  readonly categories: readonly string[];
  readonly values: readonly number[];
  readonly style?: BarStyle;
  readonly forecastStart?: number;
  readonly actualColor?: string;
  readonly forecastColor?: string;
  readonly actualLabel?: string;
  readonly forecastLabel?: string;
  readonly highlights?: readonly BarHighlightSpec[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsSpec;
  readonly showValues?: boolean;
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly valueLabels?: readonly (string | null)[];
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export interface StackedTimelineBarsSpec extends CartesianChromeOptions {
  readonly type: "stackedTimelineBars";
  readonly categories: readonly string[];
  readonly series: readonly BarSeriesSpec[];
  readonly forecastStart?: number;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsSpec;
  readonly showTotals?: boolean;
  readonly totalLabels?: readonly (string | null)[];
  readonly segmentLabels?: SegmentLabelMode;
  readonly endLabels?: EndLabelMode;
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export interface GroupedBarsSpec extends CartesianChromeOptions {
  readonly type: "groupedBars";
  readonly categories: readonly string[];
  readonly series: readonly BarSeriesSpec[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsSpec;
  readonly showValues?: boolean;
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export interface MultiScenarioLinesSpec extends CartesianChromeOptions {
  readonly type: "multiScenarioLines";
  readonly categories: readonly string[];
  readonly series: readonly LineSeriesSpec[];
  readonly forecastStart?: number;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsSpec;
  readonly domainMode?: ValueDomainMode;
  readonly gapMode?: LineGapMode;
  readonly interpolation?: LineInterpolation;
  readonly endLabels?: EndLabelMode;
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export interface StackedAreaSpec extends CartesianChromeOptions {
  readonly type: "stackedArea";
  readonly categories: readonly string[];
  readonly series: readonly AreaSeriesSpec[];
  readonly forecastStart?: number;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsSpec;
  readonly fillOpacity?: number;
  readonly stackMode?: StackMode;
  readonly endLabels?: EndLabelMode;
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export interface VarianceBridgeSpec extends CartesianChromeOptions {
  readonly type: "varianceBridge";
  readonly steps: readonly VarianceBridgeStepSpec[];
  readonly totalColor?: string;
  readonly positiveColor?: string;
  readonly negativeColor?: string;
  readonly totalLabel?: string;
  readonly positiveLabel?: string;
  readonly negativeLabel?: string;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsSpec;
  readonly showValues?: boolean;
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export interface HorizontalBarsSpec extends HorizontalCartesianChromeOptions {
  readonly type: "horizontalBars";
  readonly categories: readonly string[];
  readonly values: readonly number[];
  readonly style?: BarStyle;
  readonly colorMode?: BarColorMode;
  readonly highlightIndex?: number;
  readonly barColor?: string;
  readonly positiveColor?: string;
  readonly negativeColor?: string;
  readonly highlightColor?: string;
  readonly barLabel?: string;
  readonly positiveLabel?: string;
  readonly negativeLabel?: string;
  readonly highlightLabel?: string;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsSpec;
  readonly showValues?: boolean;
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly valueLabels?: readonly (string | null)[];
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export interface GroupedHorizontalBarsSpec extends HorizontalCartesianChromeOptions {
  readonly type: "groupedHorizontalBars";
  readonly categories: readonly string[];
  readonly series: readonly BarSeriesSpec[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsSpec;
  readonly showValues?: boolean;
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export interface StackedHorizontalBarsSpec extends HorizontalCartesianChromeOptions {
  readonly type: "stackedHorizontalBars";
  readonly categories: readonly string[];
  readonly series: readonly BarSeriesSpec[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsSpec;
  readonly showTotals?: boolean;
  readonly totalLabels?: readonly (string | null)[];
  readonly segmentLabels?: SegmentLabelMode;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export interface FootballFieldRangeSpec {
  readonly label: string;
  readonly low: number;
  readonly high: number;
  readonly midpoint?: number;
  readonly color?: string;
  readonly lowColor?: string;
  readonly highColor?: string;
}

export interface FootballFieldSpec extends HorizontalCartesianChromeOptions {
  readonly type: "footballField";
  readonly ranges: readonly FootballFieldRangeSpec[];
  readonly style?: FootballFieldStyle;
  readonly colorMode?: FootballFieldColorMode;
  readonly barColor?: string;
  readonly lowColor?: string;
  readonly highColor?: string;
  readonly midpointColor?: string;
  readonly rangeLabel?: string;
  readonly lowLabel?: string;
  readonly highLabel?: string;
  readonly midpointLabel?: string;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsSpec;
  readonly domainMode?: ValueDomainMode;
  readonly showValues?: boolean;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly ChartMarkSpec[];
}

export type XyAxis = "x" | "y";

export interface XBandSpanSpec {
  readonly type: "x";
  readonly start: number;
  readonly end: number;
}

export interface YBandSpanSpec {
  readonly type: "y";
  readonly start: number;
  readonly end: number;
}

export type XyBandSpanSpec = XBandSpanSpec | YBandSpanSpec;

export interface XyReferenceLineMarkSpec {
  readonly type: "referenceLine";
  readonly axis: XyAxis;
  readonly value: number;
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
}

export interface XyBandMarkSpec {
  readonly type: "band";
  readonly span: XyBandSpanSpec;
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
  readonly opacity?: number;
  readonly edgeStyle?: StrokeStyle;
}

export interface XyPointMarkerMarkSpec {
  readonly type: "pointMarker";
  readonly x: number;
  readonly y: number;
  readonly shape?: ChartMarkerShape;
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
}

export interface XyCalloutMarkSpec {
  readonly type: "callout";
  readonly x: number;
  readonly y: number;
  readonly text: string;
  readonly color?: string;
  readonly style?: CalloutStyle;
  readonly leaderStyle?: CalloutLeaderStyle;
  readonly pointer?: CalloutPointer;
}

export type XyChartMarkSpec =
  | XyReferenceLineMarkSpec
  | XyBandMarkSpec
  | XyPointMarkerMarkSpec
  | XyCalloutMarkSpec;

export type BubbleSizeLegendLoc = "bottom" | "top" | "none";

export type BubbleSizeLegendStyle = "inline" | "nested";

export interface ScatterPointSpec {
  readonly x: number;
  readonly y: number;
  readonly label?: string;
}

export interface ScatterSeriesSpec {
  readonly name: string;
  readonly points: readonly ScatterPointSpec[];
  readonly color?: string;
  readonly shape?: ChartMarkerShape;
}

export interface ScatterSpec extends XyChromeOptions {
  readonly type: "scatter";
  readonly series: readonly ScatterSeriesSpec[];
  readonly xAxisLabel?: string;
  readonly yAxisLabel?: string;
  readonly xValueFmt?: string;
  readonly yValueFmt?: string;
  readonly xLim?: AxisLimitsSpec;
  readonly yLim?: AxisLimitsSpec;
  readonly xDomainMode?: ValueDomainMode;
  readonly yDomainMode?: ValueDomainMode;
  readonly xScale?: NumericScaleKind;
  readonly yScale?: NumericScaleKind;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly XyChartMarkSpec[];
}

export interface BubblePointSpec {
  readonly x: number;
  readonly y: number;
  readonly size: number;
  readonly label?: string;
}

export interface BubbleSeriesSpec {
  readonly name: string;
  readonly points: readonly BubblePointSpec[];
  readonly color?: string;
}

export interface BubbleSpec extends XyChromeOptions {
  readonly type: "bubble";
  readonly series: readonly BubbleSeriesSpec[];
  readonly xAxisLabel?: string;
  readonly yAxisLabel?: string;
  readonly xValueFmt?: string;
  readonly yValueFmt?: string;
  readonly xLim?: AxisLimitsSpec;
  readonly yLim?: AxisLimitsSpec;
  readonly xDomainMode?: ValueDomainMode;
  readonly yDomainMode?: ValueDomainMode;
  readonly xScale?: NumericScaleKind;
  readonly yScale?: NumericScaleKind;
  readonly sizeLabel?: string;
  readonly sizeFmt?: string;
  readonly sizeMax?: number;
  readonly sizeLegendLoc?: BubbleSizeLegendLoc;
  readonly sizeLegendStyle?: BubbleSizeLegendStyle;
  readonly fillOpacity?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly XyChartMarkSpec[];
}

export interface XyLinePointSpec {
  readonly x: number;
  readonly y: number;
}

export interface XyLineSeriesSpec {
  readonly name: string;
  readonly points: readonly XyLinePointSpec[];
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
  readonly marker?: SeriesMarker;
  readonly emphasis?: SeriesEmphasis;
  readonly markerPlacement?: MarkerPlacement;
}

export interface XyLinesSpec extends XyChromeOptions {
  readonly type: "xyLines";
  readonly series: readonly XyLineSeriesSpec[];
  readonly xAxisLabel?: string;
  readonly yAxisLabel?: string;
  readonly xValueFmt?: string;
  readonly yValueFmt?: string;
  readonly xLim?: AxisLimitsSpec;
  readonly yLim?: AxisLimitsSpec;
  readonly xDomainMode?: ValueDomainMode;
  readonly yDomainMode?: ValueDomainMode;
  readonly xScale?: NumericScaleKind;
  readonly yScale?: NumericScaleKind;
  readonly interpolation?: LineInterpolation;
  readonly endLabels?: EndLabelMode;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly XyChartMarkSpec[];
}

export type PieLegendLoc = "right" | "bottom" | "top" | "none";

export type SliceLabelMode = "percent" | "value" | "nameAndPercent" | "nameAndValue" | "none";

export type SliceLabelPlacement = "auto" | "inside" | "outside";

export interface PieSliceSpec {
  readonly label: string;
  readonly value: number;
  readonly color?: string;
}

export interface PieSpec {
  readonly type: "pie";
  readonly slices: readonly PieSliceSpec[];
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly sliceLabels?: SliceLabelMode;
  readonly labelPlacement?: SliceLabelPlacement;
  readonly legendLoc?: PieLegendLoc;
  readonly legendNcol?: number;
}

export interface DonutSpec {
  readonly type: "donut";
  readonly slices: readonly PieSliceSpec[];
  readonly innerRadiusRatio?: number;
  readonly centerValue?: string;
  readonly centerLabel?: string;
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly sliceLabels?: SliceLabelMode;
  readonly labelPlacement?: SliceLabelPlacement;
  readonly legendLoc?: PieLegendLoc;
  readonly legendNcol?: number;
}

export type SankeyLinkColorMode = "source" | "target" | "neutral";

export type SankeyNodeLabelMode =
  | "nameAndValue"
  | "nameAndPercent"
  | "nameValueAndPercent"
  | "name"
  | "none";

export interface SankeyNodeSpec {
  readonly id: string;
  readonly label: string;
  readonly color?: string;
  readonly value?: number;
}

export interface SankeyStageSpec {
  readonly label?: string;
  readonly nodes: readonly SankeyNodeSpec[];
}

export interface SankeyLinkSpec {
  readonly source: string;
  readonly target: string;
  readonly value: number;
  readonly color?: string;
}

export interface SankeySpec {
  readonly type: "sankey";
  readonly stages: readonly SankeyStageSpec[];
  readonly links: readonly SankeyLinkSpec[];
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly nodeLabels?: SankeyNodeLabelMode;
  readonly linkColorMode?: SankeyLinkColorMode;
  readonly fillOpacity?: number;
}

export type TreemapSort = "descending" | "none";

export type TreemapTiling = "squarified" | "columns";

export type TreemapPercentBase = "total" | "group";

export type TreemapLabelMode =
  | "nameAndPercent"
  | "nameAndValue"
  | "nameValueAndPercent"
  | "name"
  | "none";

export type TreemapLegendLoc = "top" | "bottom" | "right" | "none";

export interface TreemapItemSpec {
  readonly label: string;
  readonly value: number;
  readonly color?: string;
}

export interface TreemapGroupSpec {
  readonly label: string;
  readonly items: readonly TreemapItemSpec[];
  readonly color?: string;
}

export interface TreemapSpec {
  readonly type: "treemap";
  readonly items: readonly TreemapItemSpec[];
  readonly sort?: TreemapSort;
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly tileLabels?: TreemapLabelMode;
  readonly legendLoc?: TreemapLegendLoc;
  readonly legendNcol?: number;
}

export interface GroupedTreemapSpec {
  readonly type: "groupedTreemap";
  readonly groups: readonly TreemapGroupSpec[];
  readonly tiling?: TreemapTiling;
  readonly sort?: TreemapSort;
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly tileLabels?: TreemapLabelMode;
  readonly tilePercentBase?: TreemapPercentBase;
  readonly groupLabels?: TreemapLabelMode;
  readonly showGroupTotals?: boolean;
  readonly legendLoc?: TreemapLegendLoc;
  readonly legendNcol?: number;
}

export type ChartSpec =
  | TimelineBarsSpec
  | StackedTimelineBarsSpec
  | GroupedBarsSpec
  | MultiScenarioLinesSpec
  | StackedAreaSpec
  | VarianceBridgeSpec
  | HorizontalBarsSpec
  | GroupedHorizontalBarsSpec
  | StackedHorizontalBarsSpec
  | FootballFieldSpec
  | ScatterSpec
  | BubbleSpec
  | XyLinesSpec
  | PieSpec
  | DonutSpec
  | SankeySpec
  | TreemapSpec
  | GroupedTreemapSpec;

export interface ChartNodeSpec {
  readonly type: "chart";
  readonly id?: string;
  readonly spec: ChartSpec;
  readonly label?: string;
}

export interface RuleSpec {
  readonly type: "rule";
  readonly id?: string;
  readonly direction: Direction;
  readonly weight: number;
  readonly color: string;
  readonly style?: StrokeStyle;
  readonly startArrow?: ArrowHead;
  readonly endArrow?: ArrowHead;
  readonly label?: string;
}

export type PortSide = "top" | "right" | "bottom" | "left";

export interface PortSpec {
  readonly anchor: string;
  readonly side: PortSide;
  readonly at?: number;
}

export type ElbowBendSpec =
  | { readonly type: "ratio"; readonly value: number }
  | { readonly type: "offset"; readonly value: number };

export type EdgeRouteSpec =
  | { readonly type: "straight" }
  | { readonly type: "elbow"; readonly bend?: ElbowBendSpec }
  | { readonly type: "corridor"; readonly clearance: number };

export interface OffsetSpec {
  readonly x: number;
  readonly y: number;
}

export interface ConnectorLabelSpec {
  readonly node: NodeSpec;
  readonly at?: number;
  readonly segment?: number;
  readonly offset?: OffsetSpec;
}

export interface EdgeConnectorSpec {
  readonly type: "edge";
  readonly from: PortSpec;
  readonly to: PortSpec;
  readonly route?: EdgeRouteSpec;
  readonly stroke: StrokeSideSpec;
  readonly startArrow?: ArrowHead;
  readonly endArrow?: ArrowHead;
  readonly labels?: readonly ConnectorLabelSpec[];
}

export interface BusBranchSpec {
  readonly to: PortSpec;
  readonly labels?: readonly ConnectorLabelSpec[];
}

export interface BusConnectorSpec {
  readonly type: "bus";
  readonly from: PortSpec;
  readonly branches: readonly BusBranchSpec[];
  readonly bend?: ElbowBendSpec;
  readonly stroke: StrokeSideSpec;
  readonly startArrow?: ArrowHead;
  readonly endArrow?: ArrowHead;
  readonly labels?: readonly ConnectorLabelSpec[];
}

export type ConnectorSpec = EdgeConnectorSpec | BusConnectorSpec;

export interface DiagramSpec {
  readonly type: "diagram";
  readonly id?: string;
  readonly child: NodeSpec;
  readonly connectors: readonly ConnectorSpec[];
  readonly label?: string;
}

export type NodeSpec =
  | BoxSpec
  | StackSpec
  | RowSpec
  | GridSpec
  | LayerSpec
  | DiagramSpec
  | TextSpec
  | ListSpec
  | TableSpec
  | ImageSpec
  | ChartNodeSpec
  | RuleSpec;

export interface TextStyleSpec {
  readonly fontRole: string;
  readonly size: number;
  readonly weight: number;
  readonly italic?: boolean;
  readonly leading: number;
  readonly letterSpacing?: number;
  readonly color: string;
  readonly strongWeight?: number;
  readonly strongColor?: string;
  readonly linkColor?: string;
  readonly linkUnderline?: boolean;
  readonly tnum?: boolean;
}

export interface TableStyleSpec {
  readonly cellPadding: EdgesSpec;
  readonly headerPadding?: EdgesSpec;
  readonly valign?: TextAlign;
  readonly headerValign?: TextAlign;
  readonly sectionValign?: TextAlign;
  readonly subtotalValign?: TextAlign;
  readonly totalValign?: TextAlign;
  readonly textStyle: string;
  readonly headerTextStyle?: string;
  readonly sectionTextStyle?: string;
  readonly subtotalTextStyle?: string;
  readonly totalTextStyle?: string;
  readonly baseFill?: FillSpec;
  readonly headerFill?: FillSpec;
  readonly stripeFill?: FillSpec;
  readonly sectionFill?: FillSpec;
  readonly subtotalFill?: FillSpec;
  readonly totalFill?: FillSpec;
  readonly topRule?: TableBorderSpec;
  readonly bottomRule?: TableBorderSpec;
  readonly headerRowRule?: TableBorderSpec;
  readonly headerBottom?: TableBorderSpec;
  readonly rowRule?: TableBorderSpec;
  readonly sectionTop?: TableBorderSpec;
  readonly sectionBottom?: TableBorderSpec;
  readonly subtotalTop?: TableBorderSpec;
  readonly subtotalBottom?: TableBorderSpec;
  readonly totalTop?: TableBorderSpec;
  readonly totalBottom?: TableBorderSpec;
  readonly colRule?: TableBorderSpec;
}

export interface ChartCompactThresholdsSpec {
  readonly narrowWidth: number;
  readonly shortHeight: number;
}

export interface ChartMinPlotSizeSpec {
  readonly width: number;
  readonly height: number;
}

export interface ChartTypographyScaleSpec {
  readonly tickSize: number;
  readonly axisLabelSize: number;
  readonly valueSize: number;
  readonly legendSize: number;
}

export interface ChartTypographySpec {
  readonly regular: ChartTypographyScaleSpec;
  readonly compact: ChartTypographyScaleSpec;
}

export interface ChartLineWidthScaleSpec {
  readonly primary: number;
  readonly secondary: number;
  readonly muted: number;
}

export interface ChartLineWidthsSpec {
  readonly regular: ChartLineWidthScaleSpec;
  readonly compact: ChartLineWidthScaleSpec;
}

export interface ChartThemeSpec {
  readonly fontRole: string;
  readonly series: readonly string[];
  readonly actualColor: string;
  readonly forecastColor: string;
  readonly positiveColor: string;
  readonly negativeColor: string;
  readonly mutedBarColor: string;
  readonly axisColor: string;
  readonly gridColor: string;
  readonly labelColor: string;
  readonly mutedLabelColor: string;
  readonly forecastZoneFill: string;
  readonly legendCardFill: string;
  readonly legendCardBorder: string;
  readonly calloutFill: string;
  readonly referenceLineColor: string;
  readonly markerHaloColor: string;
  readonly compactThresholds: ChartCompactThresholdsSpec;
  readonly minPlotSize: ChartMinPlotSizeSpec;
  readonly typography: ChartTypographySpec;
  readonly lineWidths?: ChartLineWidthsSpec;
}

export interface ThemeSpec {
  readonly colors: Readonly<Record<string, string>>;
  readonly fonts: Readonly<Record<string, readonly string[]>>;
  readonly textStyles: Readonly<Record<string, TextStyleSpec>>;
  readonly tableStyles: Readonly<Record<string, TableStyleSpec>>;
  readonly chart?: ChartThemeSpec;
}

export interface DocumentMetadata {
  readonly title?: string;
  readonly author?: string;
  readonly subject?: string;
  readonly keywords?: readonly string[];
}

export interface PageSizeSpec {
  readonly width: number;
  readonly height: number;
}

export interface PageSpec {
  readonly type: "page";
  readonly id?: string;
  readonly size?: PageSizeSpec;
  readonly fill?: FillSpec;
  readonly pageNumber?: string;
  readonly bookmark?: string;
  readonly theme?: string;
  readonly root?: NodeSpec;
}

export type PageEntrySpec = PageSpec;

export interface DocumentSpec {
  readonly metadata?: DocumentMetadata;
  readonly defaultPageSize: PageSizeSpec;
  readonly themes: Readonly<Record<string, ThemeSpec>>;
  readonly defaultTheme: string;
  readonly pages: readonly PageEntrySpec[];
}
