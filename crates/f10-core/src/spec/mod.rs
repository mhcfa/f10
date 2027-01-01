//! Canonical `DocumentSpec` AST DTOs and validated domain value types.

pub mod chart;
pub mod color;
pub mod id;
pub mod node;
pub mod table;
pub mod theme;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

pub(crate) use chart::{
    AreaSeriesSpec, AxisLimitsSpec, BandSpanSpec, BarColorMode, BarSeriesSpec, BarStyle,
    BridgeStepKind, BubbleSizeLegendLoc, BubbleSizeLegendStyle, BubbleSpec, CalloutLeaderStyle,
    CalloutPointer, CalloutStyle, CategoryLinePosition, ChartLegendLoc, ChartLineWidthScaleSpec,
    ChartLineWidthsSpec, ChartMarkSpec, ChartMarkerShape, ChartNodeSpec, ChartSpec, ChartThemeSpec,
    ChartTypographyScaleSpec, ChartVisibility, DonutSpec, EndLabelMode, FootballFieldColorMode,
    FootballFieldSpec, FootballFieldStyle, GroupedBarsSpec, GroupedHorizontalBarsSpec,
    GroupedTreemapSpec, GrowthArrowStyle, HorizontalBarsSpec, LineGapMode, LineInterpolation,
    LineOverlayAxisSpec, MarkLabelPlacement, MarkerPlacement, MultiScenarioLinesSpec,
    NumericScaleKind, PieLegendLoc, PieSliceSpec, PieSpec, SankeyLinkColorMode,
    SankeyNodeLabelMode, SankeySpec, ScatterSpec, SegmentLabelMode, SeriesEmphasis, SeriesMarker,
    SliceLabelMode, SliceLabelPlacement, StackMode, StackedAreaSpec, StackedHorizontalBarsSpec,
    StackedTimelineBarsSpec, TickUnitMode, TimelineBarsSpec, TreemapItemSpec, TreemapLabelMode,
    TreemapLegendLoc, TreemapPercentBase, TreemapSort, TreemapSpec, TreemapTiling, ValueDomainMode,
    ValueLabelPlacement, VarianceBridgeSpec, XAxisPosition, XyAxis, XyBandSpanSpec,
    XyChartMarkSpec, XyGridlinesMode, XyLinesSpec, XyTickMarksMode, XyZeroBaselineMode,
    resolve_marker_cycle,
};
#[cfg(test)]
pub(crate) use chart::{
    BandMarkSpec, BarHighlightSpec, BubblePointSpec, BubbleSeriesSpec, CalloutMarkSpec,
    CategoryLineMarkSpec, ChartCompactThresholdsSpec, ChartMinPlotSizeSpec, ChartTypographySpec,
    FootballFieldRangeSpec, GrowthArrowMarkSpec, LineOverlayMarkSpec, LineSeriesSpec,
    MARKER_SHAPE_CYCLE, PointMarkerMarkSpec, ReferenceLineMarkSpec, SankeyLinkSpec, SankeyNodeSpec,
    SankeyStageSpec, ScatterPointSpec, ScatterSeriesSpec, TreemapGroupSpec, VarianceBridgeStepSpec,
    XyBandMarkSpec, XyCalloutMarkSpec, XyLinePointSpec, XyLineSeriesSpec, XyPointMarkerMarkSpec,
    XyReferenceLineMarkSpec,
};
pub(crate) use color::{
    ColorSpec, FillSpec, GradientPointSpec, GradientStopSpec, Rgba, parse_hex_rgba,
    srgb_relative_luminance,
};
pub(crate) use id::{
    AnchorId, AssetKey, ColorId, ElementId, FontRoleId, PageId, SpanId, TableStyleId, TextStyleId,
    ThemeId,
};
pub(crate) use node::{
    Align, ArrowDimensions, ArrowHead, BoxSpec, BoxStrokeSpec, BusBranchSpec, BusConnectorSpec,
    ConnectorLabelSpec, ConnectorSpec, DiagramSpec, Direction, EdgeConnectorSpec, EdgeRouteSpec,
    EdgesSpec, ElbowBendSpec, FlexItemSpec, GridColumnTrackSpec, GridItemSpec, GridRowTrackSpec,
    GridSpec, ImageFit, ImageSpec, InlineSpec, Justify, LayerSpec, ListItemSpec, ListMarkerSpec,
    ListSpec, NodeSpec, PortSide, PortSpec, RowSpec, RuleSpec, SlotSizeSpec, SpanStyleSpec,
    StackSpec, StrokeSideSpec, TextSpec,
};
#[cfg(test)]
pub(crate) use node::{LayerItemSpec, OffsetSpec};
pub use node::{StrokeStyle, TextAlign};
pub use table::TableRowKind;
pub(crate) use table::{
    CellFillSpec, TableBorderSpec, TableCellSpec, TableColumnWidthSpec, TableSpec, TableStyleSpec,
};
#[cfg(test)]
pub(crate) use table::{TableColumnSpec, TableHeaderRowSpec, TableRowSpec};
pub(crate) use theme::{TextStyleSpec, ThemeSpec};

/// Canonical top-level `DocumentSpec` JSON contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<DocumentMetadata>,
    pub default_page_size: PageSizeSpec,
    pub themes: IndexMap<String, ThemeSpec>,
    pub default_theme: String,
    pub pages: Vec<PageEntrySpec>,
}

/// Optional deterministic PDF metadata fields.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
}

/// Explicit page dimensions in PostScript points (`pt`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSizeSpec {
    pub width: f32,
    pub height: f32,
}

/// Tagged top-level entry in `DocumentSpec.pages`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PageEntrySpec {
    Page(PageSpec),
}

/// Full-bleed single-spread page canvas (`0pt` default margin).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<PageSizeSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<FillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bookmark: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<NodeSpec>,
}

#[cfg(test)]
mod tests {
    use std::borrow::Borrow;

    use serde_json::{Value, json};

    use crate::spec::{
        Align, AnchorId, AreaSeriesSpec, ArrowDimensions, ArrowHead, AssetKey, AxisLimitsSpec,
        BarColorMode, BarHighlightSpec, BarSeriesSpec, BoxSpec, BoxStrokeSpec, BridgeStepKind,
        BusBranchSpec, BusConnectorSpec, CalloutLeaderStyle, CalloutMarkSpec, CalloutPointer,
        CalloutStyle, ChartCompactThresholdsSpec, ChartLegendLoc, ChartLineWidthScaleSpec,
        ChartLineWidthsSpec, ChartMarkSpec, ChartMarkerShape, ChartMinPlotSizeSpec, ChartNodeSpec,
        ChartSpec, ChartThemeSpec, ChartTypographyScaleSpec, ChartTypographySpec, ColorId,
        ConnectorLabelSpec, ConnectorSpec, DiagramSpec, Direction, DocumentMetadata, DocumentSpec,
        EdgeConnectorSpec, EdgeRouteSpec, EdgesSpec, ElbowBendSpec, EndLabelMode, FillSpec,
        FlexItemSpec, FontRoleId, FootballFieldColorMode, FootballFieldRangeSpec,
        FootballFieldSpec, GradientPointSpec, GradientStopSpec, GridColumnTrackSpec, GridItemSpec,
        GridRowTrackSpec, GridSpec, GroupedBarsSpec, GroupedHorizontalBarsSpec, GrowthArrowStyle,
        HorizontalBarsSpec, ImageFit, ImageSpec, InlineSpec, Justify, LayerItemSpec, LayerSpec,
        LineGapMode, LineOverlayMarkSpec, LineSeriesSpec, ListItemSpec, ListMarkerSpec, ListSpec,
        MultiScenarioLinesSpec, NodeSpec, OffsetSpec, PageEntrySpec, PageId, PageSizeSpec,
        PageSpec, PortSide, PortSpec, ReferenceLineMarkSpec, RowSpec, RuleSpec, SegmentLabelMode,
        SeriesMarker, SlotSizeSpec, SpanStyleSpec, StackMode, StackSpec, StackedHorizontalBarsSpec,
        StackedTimelineBarsSpec, StrokeSideSpec, StrokeStyle, TextAlign, TextSpec, TextStyleId,
        TextStyleSpec, ThemeId, ThemeSpec, TimelineBarsSpec, ValueDomainMode, ValueLabelPlacement,
        VarianceBridgeSpec, VarianceBridgeStepSpec,
    };

    fn minimal_document_json() -> Value {
        json!({
            "defaultPageSize": { "width": 792.0, "height": 612.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": {
                            "fontRole": "sans",
                            "size": 10.0,
                            "weight": 400,
                            "leading": 14.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [
                { "type": "page" }
            ]
        })
    }

    #[test]
    fn canonical_document_round_trips_all_nodes_inlines_and_defaults() {
        let input = json!({
            "metadata": {
                "title": "Q4 Review",
                "author": "Analyst"
            },
            "defaultPageSize": { "width": 792.0, "height": 612.0 },
            "themes": {
                "light": {
                    "colors": {
                        "bg": "#ffffff",
                        "ink": "#111827",
                        "accent": "#2563ebff"
                    },
                    "fonts": {
                        "sans": ["Instrument Sans"],
                        "mono": ["JetBrains Mono"]
                    },
                    "textStyles": {
                        "body": {
                            "fontRole": "sans",
                            "size": 10.0,
                            "weight": 400,
                            "leading": 14.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "p1",
                    "fill": {
                        "type": "linearGradient",
                        "start": { "x": 0.0, "y": 0.0 },
                        "end": { "x": 1.0, "y": 1.0 },
                        "stops": [
                            { "offset": 0.0, "color": "bg" },
                            { "offset": 1.0, "color": "#f3f4f6" }
                        ]
                    },
                    "root": {
                        "type": "stack",
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
                                    "stroke": {
                                        "top": { "weight": 1.0, "color": "ink" }
                                    },
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [
                                            { "type": "text", "text": "Hello" },
                                            { "type": "strong", "runs": [{ "type": "text", "text": "bold" }] },
                                            { "type": "emph", "runs": [{ "type": "text", "text": "italic" }] },
                                            { "type": "sup", "runs": [{ "type": "text", "text": "1" }] },
                                            {
                                                "type": "link",
                                                "href": "https://example.com",
                                                "runs": [{ "type": "text", "text": "site" }]
                                            },
                                            {
                                                "type": "span",
                                                "style": {
                                                    "fontRole": "mono",
                                                    "size": 9.0,
                                                    "weight": 500,
                                                    "italic": true,
                                                    "letterSpacing": -0.25,
                                                    "color": "accent",
                                                    "tnum": true
                                                },
                                                "runs": [{ "type": "text", "text": "123" }]
                                            },
                                            { "type": "pageNumber" },
                                            { "type": "totalPages" },
                                            { "type": "pageRef", "targetId": "p1" }
                                        ]
                                    }
                                }
                            },
                            {
                                "size": { "type": "flex", "weight": 2.0 },
                                "node": {
                                    "type": "row",
                                    "justify": "space-between",
                                    "children": [
                                        {
                                            "size": { "type": "auto" },
                                            "node": {
                                                "type": "rule",
                                                "direction": "vertical",
                                                "weight": 0.5,
                                                "color": "ink"
                                            }
                                        }
                                    ]
                                }
                            }
                        ]
                    }
                }
            ]
        });

        let parsed: DocumentSpec = serde_json::from_value(input).unwrap();

        let metadata = parsed.metadata.as_ref().unwrap();
        assert_eq!(metadata.keywords, Vec::<String>::new());

        let style = &parsed.themes["light"].text_styles["body"];
        assert!(!style.italic);
        assert_eq!(style.letter_spacing, 0.0);
        assert!(!style.link_underline);
        assert!(!style.tnum);

        let PageEntrySpec::Page(page) = &parsed.pages[0];
        let Some(NodeSpec::Stack(stack)) = &page.root else {
            panic!("expected stack root");
        };
        assert_eq!(stack.gap, 0.0);
        assert_eq!(stack.align, Align::Start);
        assert_eq!(stack.justify, Justify::Start);
        assert_eq!(stack.children[0].size, SlotSizeSpec::Auto {});
        assert_eq!(stack.children[1].size, SlotSizeSpec::Flex { weight: 2.0 });

        let NodeSpec::Box(box_node) = &stack.children[0].node else {
            panic!("expected box child");
        };
        assert_eq!(box_node.radius, 0.0);
        assert!(!box_node.clip);
        assert_eq!(box_node.opacity, 1.0);
        assert_eq!(box_node.align, Align::Start);
        assert_eq!(box_node.valign, Align::Start);
        assert_eq!(
            box_node
                .stroke
                .as_ref()
                .unwrap()
                .top
                .as_ref()
                .unwrap()
                .style,
            StrokeStyle::Solid
        );

        let Some(NodeSpec::Text(text_node)) = box_node.child.as_deref() else {
            panic!("expected text child");
        };
        assert_eq!(text_node.align, TextAlign::Start);

        let NodeSpec::Row(row_node) = &stack.children[1].node else {
            panic!("expected row child");
        };
        assert_eq!(row_node.gap, 0.0);
        assert_eq!(row_node.valign, Align::Start);
        assert_eq!(row_node.justify, Justify::SpaceBetween);
        let NodeSpec::Rule(rule_node) = &row_node.children[0].node else {
            panic!("expected rule child");
        };
        assert_eq!(rule_node.direction, Direction::Vertical);
        assert_eq!(rule_node.style, StrokeStyle::Solid);

        // Canonical round-trip preserves exact equality.
        let serialized = serde_json::to_string(&parsed).unwrap();
        let reparsed: DocumentSpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn deny_unknown_fields_rejects_extra_keys_on_all_structs_and_tagged_variants() {
        let mut doc = minimal_document_json();
        doc["extra"] = json!(true);
        assert!(serde_json::from_value::<DocumentSpec>(doc).is_err());

        assert!(
            serde_json::from_value::<DocumentMetadata>(json!({ "title": "A", "extra": 1 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<PageSizeSpec>(
                json!({ "width": 100.0, "height": 100.0, "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<PageEntrySpec>(json!({ "type": "page", "extra": 1 })).is_err()
        );
        assert!(serde_json::from_value::<PageSpec>(json!({ "extra": 1 })).is_err());
        assert!(
            serde_json::from_value::<ThemeSpec>(
                json!({ "colors": {}, "fonts": {}, "textStyles": {}, "tableStyles": {}, "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<TextStyleSpec>(json!({
                "fontRole": "sans",
                "size": 10.0,
                "weight": 400,
                "leading": 12.0,
                "color": "ink",
                "uppercase": true
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<FillSpec>(
                json!({ "type": "solid", "color": "ink", "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<FillSpec>(json!({
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [],
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<GradientPointSpec>(json!({ "x": 0.0, "y": 0.0, "z": 0.0 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<GradientStopSpec>(
                json!({ "offset": 0.0, "color": "ink", "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<EdgesSpec>(
                json!({ "top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0, "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<StrokeSideSpec>(
                json!({ "weight": 1.0, "color": "ink", "extra": 1 })
            )
            .is_err()
        );
        assert!(serde_json::from_value::<BoxStrokeSpec>(json!({ "extra": 1 })).is_err());
        assert!(
            serde_json::from_value::<SlotSizeSpec>(json!({ "type": "auto", "extra": 1 })).is_err()
        );
        assert!(
            serde_json::from_value::<SlotSizeSpec>(
                json!({ "type": "flex", "weight": 1.0, "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<FlexItemSpec>(
                json!({ "node": { "type": "box" }, "extra": 1 })
            )
            .is_err()
        );
        assert!(serde_json::from_value::<NodeSpec>(json!({ "type": "box", "extra": 1 })).is_err());
        assert!(
            serde_json::from_value::<NodeSpec>(
                json!({ "type": "stack", "children": [], "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<NodeSpec>(
                json!({ "type": "row", "children": [], "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<NodeSpec>(
                json!({ "type": "text", "textStyle": "body", "runs": [], "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<NodeSpec>(json!({
                "type": "rule",
                "direction": "horizontal",
                "weight": 1.0,
                "color": "ink",
                "extra": 1
            }))
            .is_err()
        );
        assert!(serde_json::from_value::<BoxSpec>(json!({ "margin": 8.0 })).is_err());
        assert!(
            serde_json::from_value::<StackSpec>(json!({ "children": [], "valign": "start" }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<RowSpec>(json!({ "children": [], "align": "start" })).is_err()
        );
        assert!(
            serde_json::from_value::<TextSpec>(
                json!({ "textStyle": "body", "runs": [], "leading": 12.0 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<RuleSpec>(json!({
                "direction": "horizontal",
                "weight": 1.0,
                "color": "ink",
                "extra": 1
            }))
            .is_err()
        );

        // Inline::Span supports optional `id` and optional `style` (defaulting to empty).
        let id_only_span: InlineSpec = serde_json::from_value(json!({
            "type": "span",
            "id": "kpi-rev",
            "runs": [{ "type": "text", "text": "$1.2B" }]
        }))
        .unwrap();
        assert_eq!(
            id_only_span,
            InlineSpec::Span {
                id: Some("kpi-rev".to_owned()),
                style: SpanStyleSpec::default(),
                runs: vec![InlineSpec::Text {
                    text: "$1.2B".to_owned()
                }],
            }
        );

        // All 9 InlineSpec variants reject unknown fields, including zero-field variants.
        for bad_inline in [
            json!({ "type": "text", "text": "hi", "extra": 1 }),
            json!({ "type": "strong", "runs": [], "extra": 1 }),
            json!({ "type": "emph", "runs": [], "extra": 1 }),
            json!({ "type": "sup", "runs": [], "extra": 1 }),
            json!({ "type": "link", "href": "https://a.com", "runs": [], "extra": 1 }),
            json!({ "type": "span", "style": {}, "runs": [], "extra": 1 }),
            json!({ "type": "pageNumber", "extra": 1 }),
            json!({ "type": "totalPages", "extra": 1 }),
            json!({ "type": "pageRef", "targetId": "p1", "extra": 1 }),
        ] {
            assert!(
                serde_json::from_value::<InlineSpec>(bad_inline.clone()).is_err(),
                "expected unknown field rejection for {bad_inline}"
            );
        }

        // Inline::Span.style rejects block/non-inline style axes.
        for forbidden_span_field in [
            json!({ "leading": 14.0 }),
            json!({ "align": "center" }),
            json!({ "strongWeight": 700 }),
            json!({ "strongColor": "ink" }),
            json!({ "linkColor": "ink" }),
            json!({ "linkUnderline": true }),
        ] {
            assert!(
                serde_json::from_value::<SpanStyleSpec>(forbidden_span_field.clone()).is_err(),
                "expected SpanStyleSpec rejection for {forbidden_span_field}"
            );
        }
    }

    #[test]
    fn shorthand_sugar_and_missing_required_fields_are_rejected() {
        // Shorthand IR sugar and partial canonical structs rejected.
        assert!(
            serde_json::from_value::<NodeSpec>(json!({ "type": "box", "padding": 12 })).is_err()
        );
        assert!(
            serde_json::from_value::<NodeSpec>(json!({ "type": "box", "padding": { "top": 4.0 } }))
                .is_err()
        );
        assert!(serde_json::from_value::<PageSizeSpec>(json!("A4")).is_err());
        assert!(serde_json::from_value::<FillSpec>(json!("#ffffff")).is_err());
        assert!(serde_json::from_value::<SlotSizeSpec>(json!("auto")).is_err());

        // Missing required fields rejected.
        assert!(
            serde_json::from_value::<TextStyleSpec>(json!({
                "fontRole": "sans",
                "size": 10.0,
                "weight": 400,
                "color": "ink"
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<RuleSpec>(json!({ "weight": 1.0, "color": "ink" })).is_err()
        );
        assert!(serde_json::from_value::<StackSpec>(json!({})).is_err());
        assert!(serde_json::from_value::<PageEntrySpec>(json!({})).is_err());
    }

    #[test]
    fn validated_id_newtypes_expose_display_borrow_as_ref_and_transparent_serde() {
        let theme = ThemeId::new_unchecked("dark".to_owned());
        let color = ColorId::new_unchecked("ink".to_owned());
        let role = FontRoleId::new_unchecked("sans".to_owned());
        let style = TextStyleId::new_unchecked("body".to_owned());
        let page = PageId::new_unchecked("exec-summary".to_owned());

        assert_eq!(theme.as_str(), "dark");
        assert_eq!(theme.to_string(), "dark");
        assert_eq!(<ThemeId as AsRef<str>>::as_ref(&theme), "dark");
        assert_eq!(<ThemeId as Borrow<str>>::borrow(&theme), "dark");
        assert_eq!(serde_json::to_string(&theme).unwrap(), "\"dark\"");

        assert_eq!(color.as_str(), "ink");
        assert_eq!(color.to_string(), "ink");
        assert_eq!(<ColorId as AsRef<str>>::as_ref(&color), "ink");
        assert_eq!(<ColorId as Borrow<str>>::borrow(&color), "ink");
        assert_eq!(serde_json::to_string(&color).unwrap(), "\"ink\"");

        assert_eq!(role.as_str(), "sans");
        assert_eq!(role.to_string(), "sans");
        assert_eq!(<FontRoleId as AsRef<str>>::as_ref(&role), "sans");
        assert_eq!(<FontRoleId as Borrow<str>>::borrow(&role), "sans");
        assert_eq!(serde_json::to_string(&role).unwrap(), "\"sans\"");

        assert_eq!(style.as_str(), "body");
        assert_eq!(style.to_string(), "body");
        assert_eq!(<TextStyleId as AsRef<str>>::as_ref(&style), "body");
        assert_eq!(<TextStyleId as Borrow<str>>::borrow(&style), "body");
        assert_eq!(serde_json::to_string(&style).unwrap(), "\"body\"");

        assert_eq!(page.as_str(), "exec-summary");
        assert_eq!(page.to_string(), "exec-summary");
        assert_eq!(<PageId as AsRef<str>>::as_ref(&page), "exec-summary");
        assert_eq!(<PageId as Borrow<str>>::borrow(&page), "exec-summary");
        assert_eq!(serde_json::to_string(&page).unwrap(), "\"exec-summary\"");
    }

    #[test]
    fn grid_spec_round_trips_defaults_tracks_and_rejects_invalid_schema() {
        let pinned_grid_json = json!({
            "type": "grid",
            "columns": [
                { "type": "pt", "value": 80.0 },
                { "type": "fr", "weight": 1.0 },
                { "type": "fr", "weight": 2.0 }
            ],
            "rows": [
                { "type": "pt", "value": 24.0 },
                { "type": "auto" },
                { "type": "fr", "weight": 1.5 }
            ],
            "children": [
                {
                    "col": 0,
                    "row": 0,
                    "colSpan": 2,
                    "node": { "type": "box" }
                },
                {
                    "col": 2,
                    "row": 0,
                    "rowSpan": 1,
                    "node": { "type": "box" }
                }
            ]
        });
        let parsed_pinned: NodeSpec = serde_json::from_value(pinned_grid_json).unwrap();
        let NodeSpec::Grid(pinned_grid) = &parsed_pinned else {
            panic!("expected grid node");
        };
        assert_eq!(
            pinned_grid.columns,
            vec![
                GridColumnTrackSpec::Pt { value: 80.0 },
                GridColumnTrackSpec::Fr { weight: 1.0 },
                GridColumnTrackSpec::Fr { weight: 2.0 },
            ]
        );
        assert_eq!(
            pinned_grid.rows,
            Some(vec![
                GridRowTrackSpec::Pt { value: 24.0 },
                GridRowTrackSpec::Auto {},
                GridRowTrackSpec::Fr { weight: 1.5 },
            ])
        );
        assert_eq!(pinned_grid.col_gap, 0.0);
        assert_eq!(pinned_grid.row_gap, 0.0);
        assert_eq!(pinned_grid.align, Align::Start);
        assert_eq!(pinned_grid.valign, Align::Start);
        assert_eq!(pinned_grid.label, None);
        assert_eq!(pinned_grid.children[0].col, Some(0));
        assert_eq!(pinned_grid.children[0].row, Some(0));
        assert_eq!(pinned_grid.children[0].col_span, 2);
        assert_eq!(pinned_grid.children[0].row_span, 1);
        assert_eq!(pinned_grid.children[1].col_span, 1);
        assert_eq!(pinned_grid.children[1].row_span, 1);

        let serialized_pinned = serde_json::to_string(&parsed_pinned).unwrap();
        let reparsed_pinned: NodeSpec = serde_json::from_str(&serialized_pinned).unwrap();
        assert_eq!(reparsed_pinned, parsed_pinned);

        let auto_grid_json = json!({
            "type": "grid",
            "columns": [{ "type": "fr", "weight": 1.0 }],
            "colGap": 8.0,
            "rowGap": 12.0,
            "align": "center",
            "valign": "stretch",
            "label": "cards",
            "children": [
                { "node": { "type": "box" } }
            ]
        });
        let parsed_auto: NodeSpec = serde_json::from_value(auto_grid_json).unwrap();
        let NodeSpec::Grid(auto_grid) = &parsed_auto else {
            panic!("expected auto grid node");
        };
        assert_eq!(auto_grid.rows, None);
        assert_eq!(auto_grid.col_gap, 8.0);
        assert_eq!(auto_grid.row_gap, 12.0);
        assert_eq!(auto_grid.align, Align::Center);
        assert_eq!(auto_grid.valign, Align::Stretch);
        assert_eq!(auto_grid.label.as_deref(), Some("cards"));
        assert_eq!(auto_grid.children[0].col, None);
        assert_eq!(auto_grid.children[0].row, None);
        assert_eq!(auto_grid.children[0].col_span, 1);
        assert_eq!(auto_grid.children[0].row_span, 1);

        let serialized_auto = serde_json::to_string(&parsed_auto).unwrap();
        assert!(!serialized_auto.contains("\"rows\""));
        let reparsed_auto: NodeSpec = serde_json::from_str(&serialized_auto).unwrap();
        assert_eq!(reparsed_auto, parsed_auto);

        // `auto` columns are unrepresentable at the serde boundary.
        assert!(serde_json::from_value::<GridColumnTrackSpec>(json!({ "type": "auto" })).is_err());
        assert!(
            serde_json::from_value::<NodeSpec>(json!({
                "type": "grid",
                "columns": [{ "type": "auto" }],
                "children": []
            }))
            .is_err()
        );

        // Unknown fields rejected on all grid structs and tagged track variants.
        for bad_col in [
            json!({ "type": "pt", "value": 10.0, "extra": 1 }),
            json!({ "type": "fr", "weight": 1.0, "extra": 1 }),
            json!("1fr"),
        ] {
            assert!(
                serde_json::from_value::<GridColumnTrackSpec>(bad_col.clone()).is_err(),
                "expected GridColumnTrackSpec rejection for {bad_col}"
            );
        }
        for bad_row in [
            json!({ "type": "pt", "value": 10.0, "extra": 1 }),
            json!({ "type": "fr", "weight": 1.0, "extra": 1 }),
            json!({ "type": "auto", "extra": 1 }),
            json!("auto"),
        ] {
            assert!(
                serde_json::from_value::<GridRowTrackSpec>(bad_row.clone()).is_err(),
                "expected GridRowTrackSpec rejection for {bad_row}"
            );
        }
        for bad_item in [
            json!({ "node": { "type": "box" }, "extra": 1 }),
            json!({ "node": { "type": "box" }, "align": "center" }),
            json!({ "node": { "type": "box" }, "valign": "end" }),
            json!({ "col": -1, "row": 0, "node": { "type": "box" } }),
        ] {
            assert!(
                serde_json::from_value::<GridItemSpec>(bad_item.clone()).is_err(),
                "expected GridItemSpec rejection for {bad_item}"
            );
        }
        for bad_grid in [
            json!({ "columns": [], "children": [], "extra": 1 }),
            json!({ "columns": [], "children": [], "gap": 12.0 }),
            json!({ "cols": 3, "children": [] }),
        ] {
            assert!(
                serde_json::from_value::<GridSpec>(bad_grid.clone()).is_err(),
                "expected GridSpec rejection for {bad_grid}"
            );
        }
        assert!(
            serde_json::from_value::<NodeSpec>(json!({
                "type": "grid",
                "columns": [{ "type": "fr", "weight": 1.0 }],
                "children": [],
                "extra": 1
            }))
            .is_err()
        );
    }

    #[test]
    fn layer_bookmark_and_internal_link_round_trip_and_reject_unknown_or_sugar() {
        let doc_json = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "bg": "#ffffff" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": {
                            "fontRole": "sans",
                            "size": 10.0,
                            "weight": 400,
                            "leading": 14.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "cover",
                    "bookmark": "Executive Summary — 概览",
                    "root": {
                        "type": "layer",
                        "label": "hero-layer",
                        "children": [
                            {
                                "node": { "type": "box" }
                            },
                            {
                                "align": "end",
                                "valign": "center",
                                "inset": { "top": 12.0, "right": 16.0, "bottom": 12.0, "left": 16.0 },
                                "node": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [
                                        {
                                            "type": "link",
                                            "href": "#summary",
                                            "runs": [{ "type": "text", "text": "Jump" }]
                                        }
                                    ]
                                }
                            }
                        ]
                    }
                },
                {
                    "type": "page",
                    "id": "summary",
                    "root": {
                        "type": "layer",
                        "children": []
                    }
                }
            ]
        });

        let parsed: DocumentSpec = serde_json::from_value(doc_json).unwrap();
        let PageEntrySpec::Page(cover) = &parsed.pages[0];
        assert_eq!(cover.bookmark.as_deref(), Some("Executive Summary — 概览"));
        let Some(NodeSpec::Layer(layer)) = &cover.root else {
            panic!("expected layer root on page 0");
        };
        assert_eq!(layer.label.as_deref(), Some("hero-layer"));
        assert_eq!(layer.children.len(), 2);
        assert_eq!(layer.children[0].align, Align::Start);
        assert_eq!(layer.children[0].valign, Align::Start);
        assert_eq!(layer.children[0].inset, None);
        assert_eq!(layer.children[1].align, Align::End);
        assert_eq!(layer.children[1].valign, Align::Center);
        assert_eq!(
            layer.children[1].inset,
            Some(EdgesSpec {
                top: 12.0,
                right: 16.0,
                bottom: 12.0,
                left: 16.0,
            })
        );

        let PageEntrySpec::Page(summary) = &parsed.pages[1];
        assert_eq!(summary.bookmark, None);
        let Some(NodeSpec::Layer(empty_layer)) = &summary.root else {
            panic!("expected empty layer root on page 1");
        };
        assert_eq!(empty_layer.label, None);
        assert!(empty_layer.children.is_empty());

        let serialized = serde_json::to_string(&parsed).unwrap();
        let reparsed: DocumentSpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);

        // Omitted optional fields are skipped during serialization.
        let summary_json = serde_json::to_string(summary).unwrap();
        assert!(!summary_json.contains("\"bookmark\""));
        let default_item_json = serde_json::to_string(&layer.children[0]).unwrap();
        assert!(!default_item_json.contains("\"inset\""));

        // `deny_unknown_fields` and zero IR sugar on PageSpec, LayerSpec, LayerItemSpec, and NodeSpec::Layer.
        assert!(
            serde_json::from_value::<PageSpec>(json!({ "bookmark": "Intro", "extra": 1 })).is_err()
        );
        assert!(
            serde_json::from_value::<PageEntrySpec>(
                json!({ "type": "page", "bookmark": "Intro", "extra": 1 })
            )
            .is_err()
        );
        for bad_layer in [
            json!({ "children": [], "extra": 1 }),
            json!({ "children": [], "align": "center" }),
            json!({ "children": [], "valign": "end" }),
            json!({}),
        ] {
            assert!(
                serde_json::from_value::<LayerSpec>(bad_layer.clone()).is_err(),
                "expected LayerSpec rejection for {bad_layer}"
            );
        }
        assert!(
            serde_json::from_value::<NodeSpec>(
                json!({ "type": "layer", "children": [], "extra": 1 })
            )
            .is_err()
        );
        for bad_item in [
            json!({ "node": { "type": "box" }, "extra": 1 }),
            json!({ "node": { "type": "box" }, "inset": 12 }),
            json!({ "node": { "type": "box" }, "inset": { "top": 4.0 } }),
            json!({ "align": "center" }),
        ] {
            assert!(
                serde_json::from_value::<LayerItemSpec>(bad_item.clone()).is_err(),
                "expected LayerItemSpec rejection for {bad_item}"
            );
        }
    }

    #[test]
    fn list_spec_round_trips_all_markers_defaults_and_rejects_unknown_or_sugar() {
        let list_nodes = json!({
            "type": "stack",
            "children": [
                {
                    "node": {
                        "type": "list",
                        "textStyle": "body",
                        "color": "ink",
                        "marker": { "type": "disc", "size": 4.0 },
                        "markerColor": "accent",
                        "markerTextStyle": "body",
                        "indent": 12.0,
                        "subIndent": 16.0,
                        "itemGap": 4.0,
                        "label": "key-points",
                        "items": [
                            {
                                "runs": [{ "type": "text", "text": "Parent" }],
                                "children": [
                                    { "runs": [{ "type": "text", "text": "Nested" }] }
                                ]
                            }
                        ]
                    }
                },
                {
                    "node": {
                        "type": "list",
                        "textStyle": "body",
                        "marker": { "type": "square", "size": 3.5 },
                        "indent": 10.0,
                        "subIndent": 12.0,
                        "items": []
                    }
                },
                {
                    "node": {
                        "type": "list",
                        "textStyle": "body",
                        "marker": { "type": "dash", "width": 6.0, "thickness": 1.0 },
                        "indent": 12.0,
                        "subIndent": 14.0,
                        "items": [{ "runs": [{ "type": "text", "text": "Dash item" }] }]
                    }
                },
                {
                    "node": {
                        "type": "list",
                        "textStyle": "body",
                        "marker": { "type": "number" },
                        "indent": 14.0,
                        "subIndent": 14.0,
                        "items": [{ "runs": [{ "type": "text", "text": "Default number" }] }]
                    }
                },
                {
                    "node": {
                        "type": "list",
                        "textStyle": "body",
                        "marker": { "type": "number", "start": 3, "suffix": "" },
                        "indent": 14.0,
                        "subIndent": 14.0,
                        "items": [{ "runs": [{ "type": "text", "text": "Custom number" }] }]
                    }
                }
            ]
        });

        let parsed: NodeSpec = serde_json::from_value(list_nodes).unwrap();
        let NodeSpec::Stack(stack) = &parsed else {
            panic!("expected stack");
        };
        assert_eq!(stack.children.len(), 5);

        let NodeSpec::List(disc_list) = &stack.children[0].node else {
            panic!("expected disc list");
        };
        assert_eq!(disc_list.marker, ListMarkerSpec::Disc { size: 4.0 });
        assert_eq!(disc_list.color.as_deref(), Some("ink"));
        assert_eq!(disc_list.marker_color.as_deref(), Some("accent"));
        assert_eq!(disc_list.marker_text_style.as_deref(), Some("body"));
        assert_eq!(disc_list.indent, 12.0);
        assert_eq!(disc_list.sub_indent, 16.0);
        assert_eq!(disc_list.item_gap, 4.0);
        assert_eq!(disc_list.label.as_deref(), Some("key-points"));
        assert_eq!(disc_list.items.len(), 1);
        assert_eq!(disc_list.items[0].children.len(), 1);
        assert!(disc_list.items[0].children[0].children.is_empty());

        let NodeSpec::List(square_list) = &stack.children[1].node else {
            panic!("expected square list");
        };
        assert_eq!(square_list.marker, ListMarkerSpec::Square { size: 3.5 });
        assert_eq!(square_list.item_gap, 0.0);
        assert_eq!(square_list.color, None);
        assert_eq!(square_list.marker_color, None);
        assert_eq!(square_list.marker_text_style, None);
        assert_eq!(square_list.label, None);
        assert!(square_list.items.is_empty());

        let NodeSpec::List(dash_list) = &stack.children[2].node else {
            panic!("expected dash list");
        };
        assert_eq!(
            dash_list.marker,
            ListMarkerSpec::Dash {
                width: 6.0,
                thickness: 1.0,
            }
        );

        let NodeSpec::List(default_num) = &stack.children[3].node else {
            panic!("expected default number list");
        };
        assert_eq!(
            default_num.marker,
            ListMarkerSpec::Number {
                start: 1,
                suffix: ".".to_owned(),
            }
        );

        let NodeSpec::List(custom_num) = &stack.children[4].node else {
            panic!("expected custom number list");
        };
        assert_eq!(
            custom_num.marker,
            ListMarkerSpec::Number {
                start: 3,
                suffix: String::new(),
            }
        );

        // Round-trip preserves exact equality and skips omitted optional fields / empty children.
        let serialized = serde_json::to_string(&parsed).unwrap();
        let reparsed: NodeSpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);

        let square_json = serde_json::to_string(square_list).unwrap();
        assert!(!square_json.contains("\"color\""));
        assert!(!square_json.contains("\"markerColor\""));
        assert!(!square_json.contains("\"markerTextStyle\""));
        assert!(!square_json.contains("\"label\""));
        let leaf_item_json = serde_json::to_string(&disc_list.items[0].children[0]).unwrap();
        assert!(!leaf_item_json.contains("\"children\""));

        // Reject unknown fields and shorthand sugar on ListMarkerSpec, ListItemSpec, ListSpec, NodeSpec::List.
        for bad_marker in [
            json!("disc"),
            json!("number"),
            json!({ "type": "disc" }),
            json!({ "type": "disc", "size": 4.0, "extra": 1 }),
            json!({ "type": "square" }),
            json!({ "type": "square", "size": 4.0, "extra": 1 }),
            json!({ "type": "dash", "width": 6.0 }),
            json!({ "type": "dash", "width": 6.0, "thickness": 1.0, "extra": 1 }),
            json!({ "type": "number", "start": 1, "suffix": ".", "extra": 1 }),
            json!({ "type": "number", "start": -1 }),
            json!({ "type": "bullet", "size": 4.0 }),
        ] {
            assert!(
                serde_json::from_value::<ListMarkerSpec>(bad_marker.clone()).is_err(),
                "expected ListMarkerSpec rejection for {bad_marker}"
            );
        }

        for bad_item in [
            json!("plain text item"),
            json!({}),
            json!({ "runs": [], "extra": 1 }),
            json!({ "runs": [], "items": [] }),
        ] {
            assert!(
                serde_json::from_value::<ListItemSpec>(bad_item.clone()).is_err(),
                "expected ListItemSpec rejection for {bad_item}"
            );
        }

        for bad_list in [
            json!({
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": [],
                "extra": 1
            }),
            json!({
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "subIndent": 16.0,
                "items": []
            }),
            json!({
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "indent": 12.0,
                "items": []
            }),
            json!({
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "align": "center",
                "items": []
            }),
            json!({
                "textStyle": "body",
                "marker": "disc",
                "indent": 12.0,
                "subIndent": 16.0,
                "items": []
            }),
        ] {
            assert!(
                serde_json::from_value::<ListSpec>(bad_list.clone()).is_err(),
                "expected ListSpec rejection for {bad_list}"
            );
        }

        assert!(
            serde_json::from_value::<NodeSpec>(json!({
                "type": "list",
                "textStyle": "body",
                "marker": { "type": "disc", "size": 4.0 },
                "indent": 12.0,
                "subIndent": 16.0,
                "items": [],
                "extra": 1
            }))
            .is_err()
        );
    }

    #[test]
    fn image_spec_and_asset_key_round_trip_defaults_and_reject_unknown_fields() {
        let asset_key = AssetKey::new_unchecked("charts/hero".to_owned());
        assert_eq!(asset_key.as_str(), "charts/hero");
        assert_eq!(asset_key.to_string(), "charts/hero");
        assert_eq!(<AssetKey as AsRef<str>>::as_ref(&asset_key), "charts/hero");
        assert_eq!(<AssetKey as Borrow<str>>::borrow(&asset_key), "charts/hero");
        assert_eq!(
            serde_json::to_string(&asset_key).unwrap(),
            "\"charts/hero\""
        );

        // Omitted `fit` defaults to ImageFit::Contain.
        let minimal: NodeSpec =
            serde_json::from_value(json!({ "type": "image", "key": "hero" })).unwrap();
        let NodeSpec::Image(minimal_img) = &minimal else {
            panic!("expected NodeSpec::Image");
        };
        assert_eq!(minimal_img.key, "hero");
        assert_eq!(minimal_img.fit, ImageFit::Contain);
        assert_eq!(minimal_img.label, None);
        let serialized = serde_json::to_string(&minimal).unwrap();
        assert!(!serialized.contains("\"label\""));
        assert_eq!(
            serde_json::from_str::<NodeSpec>(&serialized).unwrap(),
            minimal
        );

        // All fit modes and optional label round-trip cleanly.
        for (raw_fit, expected_fit) in [
            ("contain", ImageFit::Contain),
            ("cover", ImageFit::Cover),
            ("fill", ImageFit::Fill),
        ] {
            let parsed: NodeSpec = serde_json::from_value(json!({
                "type": "image",
                "key": "banner",
                "fit": raw_fit,
                "label": "hero-img"
            }))
            .unwrap();
            let NodeSpec::Image(img) = &parsed else {
                panic!("expected NodeSpec::Image");
            };
            assert_eq!(img.fit, expected_fit);
            assert_eq!(img.label.as_deref(), Some("hero-img"));
            assert_eq!(
                serde_json::from_str::<NodeSpec>(&serde_json::to_string(&parsed).unwrap()).unwrap(),
                parsed
            );
        }

        // Unknown fields, shorthand sugar, missing key, and invalid fit rejected.
        for bad in [
            json!({ "type": "image", "key": "hero", "extra": 1 }),
            json!({ "type": "image", "key": "hero", "aspect": 1.5 }),
            json!({ "type": "image", "key": "hero", "radius": 8.0 }),
            json!({ "type": "image", "key": "hero", "width": 100.0 }),
            json!({ "type": "image", "key": "hero", "fit": "stretch" }),
            json!({ "type": "image" }),
        ] {
            assert!(
                serde_json::from_value::<NodeSpec>(bad.clone()).is_err(),
                "expected NodeSpec::Image rejection for {bad}"
            );
        }
        assert!(
            serde_json::from_value::<ImageSpec>(json!({ "key": "hero", "extra": true })).is_err()
        );
    }

    #[test]
    fn theme_table_styles_and_table_node_spec_round_trip_and_reject_missing_or_unknown() {
        let doc_json = json!({
            "defaultPageSize": { "width": 792.0, "height": 612.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "tint": "#f3f4f6" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": {
                            "fontRole": "sans",
                            "size": 10.0,
                            "weight": 400,
                            "leading": 14.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {
                        "financial": {
                            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
                            "textStyle": "body",
                            "stripeFill": { "type": "solid", "color": "tint" },
                            "bottomRule": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "ink" }
                        }
                    }
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "table",
                    "tableStyle": "financial",
                    "label": "summary-tbl",
                    "columns": [
                        { "width": { "type": "auto" } },
                        { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
                    ],
                    "headers": [{
                        "cells": [
                            { "runs": [{ "type": "text", "text": "Item" }] },
                            { "runs": [{ "type": "text", "text": "FY25" }] }
                        ]
                    }],
                    "rows": [{
                        "cells": [
                            { "runs": [{ "type": "text", "text": "Revenue" }] },
                            { "runs": [{ "type": "text", "text": "1,250" }] }
                        ]
                    }]
                }
            }]
        });

        let parsed: DocumentSpec = serde_json::from_value(doc_json).unwrap();
        assert!(
            parsed.themes["light"]
                .table_styles
                .contains_key("financial")
        );
        let PageEntrySpec::Page(page) = &parsed.pages[0];
        let Some(NodeSpec::Table(tbl)) = &page.root else {
            panic!("expected NodeSpec::Table root");
        };
        assert_eq!(tbl.table_style, "financial");
        assert_eq!(tbl.label.as_deref(), Some("summary-tbl"));
        assert_eq!(tbl.columns.len(), 2);

        let serialized = serde_json::to_string(&parsed).unwrap();
        let reparsed: DocumentSpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);

        // Omitting `tableStyles` in ThemeSpec is rejected (required registry, no #[serde(default)]).
        assert!(
            serde_json::from_value::<ThemeSpec>(json!({
                "colors": {},
                "fonts": {},
                "textStyles": {}
            }))
            .is_err()
        );

        // Unknown field on NodeSpec::Table is rejected.
        assert!(
            serde_json::from_value::<NodeSpec>(json!({
                "type": "table",
                "tableStyle": "financial",
                "columns": [{ "width": { "type": "auto" } }],
                "rows": [{ "cells": [{ "runs": [] }] }],
                "extra": 1
            }))
            .is_err()
        );
    }

    #[test]
    fn s20_scenario_1_chart_theme_and_node_spec_round_trip_and_deny_unknown_fields() {
        let valid_chart_theme = json!({
            "fontRole": "sans",
            "series": ["accent", "#10b981", "#f59e0b"],
            "actualColor": "accent",
            "forecastColor": "#93c5fd",
            "positiveColor": "#166534",
            "negativeColor": "#991b1b",
            "mutedBarColor": "#a1a1a1",
            "axisColor": "#64748b",
            "gridColor": "#e2e8f0",
            "labelColor": "ink",
            "mutedLabelColor": "#475569",
            "forecastZoneFill": "#f1f5f9b4",
            "legendCardFill": "#ffffffeb",
            "legendCardBorder": "#cbd5e1",
            "calloutFill": "#ffffff",
            "referenceLineColor": "#64748b",
            "markerHaloColor": "#ffffff",
            "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
            "minPlotSize": { "width": 80.0, "height": 50.0 },
            "typography": {
                "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
            }
        });

        let doc_json = json!({
            "defaultPageSize": { "width": 792.0, "height": 612.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "accent": "#2563eb" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": {
                            "fontRole": "sans",
                            "size": 10.0,
                            "weight": 400,
                            "leading": 14.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {},
                    "chart": valid_chart_theme.clone()
                },
                "minimal": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {},
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "root": {
                        "type": "chart",
                        "label": "rev-chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["FY22", "FY23", "FY24E", "FY25E"],
                            "values": [120.0, 145.0, 180.0, 215.0],
                            "forecastStart": 2,
                            "actualColor": "accent",
                            "forecastColor": "#93c5fdcc",
                            "actualLabel": "Historical",
                            "forecastLabel": "Projected",
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "yLim": { "min": 0.0, "max": 250.0 },
                            "legendLoc": "upperLeft",
                            "legendNcol": 2
                        }
                    }
                },
                {
                    "type": "page",
                    "root": {
                        "type": "chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1"],
                            "values": [42.0],
                            "showValues": false,
                            "legendLoc": "none"
                        }
                    }
                }
            ]
        });

        let parsed: DocumentSpec = serde_json::from_value(doc_json).unwrap();
        assert!(parsed.themes["light"].chart.is_some());
        assert!(parsed.themes["minimal"].chart.is_none());

        // `showValues` defaults to `true` when omitted; explicit `false` is preserved.
        let PageEntrySpec::Page(page0) = &parsed.pages[0];
        let Some(NodeSpec::Chart(chart0)) = &page0.root else {
            panic!("expected NodeSpec::Chart on page 0");
        };
        assert_eq!(chart0.label.as_deref(), Some("rev-chart"));
        let ChartSpec::TimelineBars(tb0) = &chart0.spec else {
            panic!("expected ChartSpec::TimelineBars on page 0");
        };
        assert!(tb0.show_values);
        assert_eq!(tb0.legend_loc, Some(ChartLegendLoc::UpperLeft));
        assert_eq!(
            tb0.y_lim,
            Some(AxisLimitsSpec {
                min: 0.0,
                max: 250.0
            })
        );
        assert_eq!(tb0.forecast_start, Some(2));
        assert_eq!(tb0.legend_ncol, Some(2));

        let PageEntrySpec::Page(page1) = &parsed.pages[1];
        let Some(NodeSpec::Chart(chart1)) = &page1.root else {
            panic!("expected NodeSpec::Chart on page 1");
        };
        assert_eq!(chart1.label, None);
        let ChartSpec::TimelineBars(tb1) = &chart1.spec else {
            panic!("expected ChartSpec::TimelineBars on page 1");
        };
        assert!(!tb1.show_values);
        assert_eq!(tb1.legend_loc, Some(ChartLegendLoc::None));

        // Round-trip equality and skipped `None` fields.
        let serialized = serde_json::to_string(&parsed).unwrap();
        let reparsed: DocumentSpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);

        let minimal_json = serde_json::to_string(&parsed.themes["minimal"]).unwrap();
        assert!(!minimal_json.contains("\"chart\""));

        // All 7 canonical `ChartLegendLoc` camelCase tags round-trip.
        for (tag, expected) in [
            ("top", ChartLegendLoc::Top),
            ("bottom", ChartLegendLoc::Bottom),
            ("upperLeft", ChartLegendLoc::UpperLeft),
            ("upperRight", ChartLegendLoc::UpperRight),
            ("lowerLeft", ChartLegendLoc::LowerLeft),
            ("lowerRight", ChartLegendLoc::LowerRight),
            ("none", ChartLegendLoc::None),
        ] {
            let decoded: ChartLegendLoc = serde_json::from_value(json!(tag)).unwrap();
            assert_eq!(decoded, expected);
            assert_eq!(serde_json::to_value(decoded).unwrap(), json!(tag));
        }

        // Strict `deny_unknown_fields` on `ChartThemeSpec`, sub-structs, `ChartNodeSpec`,
        // `TimelineBarsSpec`, `ChartSpec`, and `AxisLimitsSpec` (including outer `title`/`titleSize`).
        let mut bad_chart_theme = valid_chart_theme.clone();
        bad_chart_theme["titleSize"] = json!(14.0);
        assert!(serde_json::from_value::<ChartThemeSpec>(bad_chart_theme).is_err());

        assert!(
            serde_json::from_value::<ChartCompactThresholdsSpec>(json!({
                "narrowWidth": 300.0,
                "shortHeight": 190.0,
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ChartMinPlotSizeSpec>(json!({
                "width": 80.0,
                "height": 50.0,
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ChartTypographyScaleSpec>(json!({
                "tickSize": 8.5,
                "axisLabelSize": 9.0,
                "valueSize": 8.5,
                "legendSize": 8.5,
                "titleSize": 12.0
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ChartTypographySpec>(json!({
                "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 },
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ChartLineWidthScaleSpec>(json!({
                "primary": 2.0,
                "secondary": 1.4,
                "muted": 0.95,
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ChartLineWidthsSpec>(json!({
                "regular": { "primary": 2.0, "secondary": 1.4, "muted": 0.95 },
                "compact": { "primary": 1.6, "secondary": 1.15, "muted": 0.8 },
                "extra": 1
            }))
            .is_err()
        );
        // Partial ChartLineWidthsSpec / ChartLineWidthScaleSpec are rejected at serde boundary.
        assert!(
            serde_json::from_value::<ChartLineWidthsSpec>(json!({
                "regular": { "primary": 2.0, "secondary": 1.4, "muted": 0.95 }
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ChartLineWidthScaleSpec>(json!({
                "primary": 2.0,
                "secondary": 1.4
            }))
            .is_err()
        );
        // Optional `lineWidths` omits cleanly when None and round-trips when present.
        let omitted_theme: ChartThemeSpec =
            serde_json::from_value(valid_chart_theme.clone()).unwrap();
        assert_eq!(omitted_theme.line_widths, None);
        assert!(
            !serde_json::to_string(&omitted_theme)
                .unwrap()
                .contains("\"lineWidths\"")
        );
        let mut with_line_widths = valid_chart_theme.clone();
        with_line_widths["lineWidths"] = json!({
            "regular": { "primary": 2.2, "secondary": 1.5, "muted": 0.9 },
            "compact": { "primary": 1.8, "secondary": 1.2, "muted": 0.75 }
        });
        let parsed_with_lw: ChartThemeSpec =
            serde_json::from_value(with_line_widths.clone()).unwrap();
        assert_eq!(
            parsed_with_lw.line_widths,
            Some(ChartLineWidthsSpec {
                regular: ChartLineWidthScaleSpec {
                    primary: 2.2,
                    secondary: 1.5,
                    muted: 0.9,
                },
                compact: ChartLineWidthScaleSpec {
                    primary: 1.8,
                    secondary: 1.2,
                    muted: 0.75,
                },
            })
        );
        let lw_json = serde_json::to_string(&parsed_with_lw).unwrap();
        assert_eq!(
            serde_json::from_str::<ChartThemeSpec>(&lw_json).unwrap(),
            parsed_with_lw
        );
        assert!(
            serde_json::from_value::<AxisLimitsSpec>(json!({
                "min": 0.0,
                "max": 100.0,
                "extra": 1
            }))
            .is_err()
        );
        for bad_tb in [
            json!({ "categories": ["Q1"], "values": [10.0], "title": "Forbidden outer title" }),
            json!({ "categories": ["Q1"], "values": [10.0], "width": 300.0 }),
            json!({ "categories": ["Q1"], "values": [10.0], "yLim": { "min": 0.0 } }),
            json!({ "categories": ["Q1"], "values": [10.0], "yLim": 100.0 }),
            json!({ "categories": ["Q1"], "values": [10.0], "legendLoc": "upper_left" }),
            // Fixed-width u32 contract: integers above u32::MAX fail deterministically on 64-bit and wasm32.
            json!({ "categories": ["Q1"], "values": [10.0], "forecastStart": 5_000_000_000_u64 }),
            json!({ "categories": ["Q1"], "values": [10.0], "legendNcol": 5_000_000_000_u64 }),
        ] {
            assert!(
                serde_json::from_value::<TimelineBarsSpec>(bad_tb.clone()).is_err(),
                "expected TimelineBarsSpec rejection for {bad_tb}"
            );
        }
        for bad_node in [
            json!({
                "type": "chart",
                "title": "Forbidden outer title",
                "spec": { "type": "timelineBars", "categories": ["Q1"], "values": [10.0] }
            }),
            json!({
                "type": "chart",
                "spec": { "type": "timelineBars", "categories": ["Q1"], "values": [10.0], "title": "Bad" }
            }),
            json!({
                "type": "chart",
                "spec": { "type": "unknownPreset", "categories": ["Q1"], "values": [10.0] }
            }),
            json!({
                "type": "chart",
                "categories": ["Q1"],
                "values": [10.0]
            }),
        ] {
            assert!(
                serde_json::from_value::<NodeSpec>(bad_node.clone()).is_err(),
                "expected NodeSpec::Chart rejection for {bad_node}"
            );
        }
        assert!(
            serde_json::from_value::<ChartNodeSpec>(json!({
                "spec": { "type": "timelineBars", "categories": ["Q1"], "values": [10.0] },
                "extra": true
            }))
            .is_err()
        );
    }

    #[test]
    fn s21_scenario_1_multi_scenario_lines_marks_enums_serde_and_deny_unknown_fields() {
        // 1. All enum variants round-trip in camelCase and `SeriesMarker::resolve` cycles all 6 shapes.
        let marker_cases = [
            ("auto", SeriesMarker::Auto, true),
            ("none", SeriesMarker::None, false),
            ("circle", SeriesMarker::Circle, false),
            ("triangleUp", SeriesMarker::TriangleUp, false),
            ("square", SeriesMarker::Square, false),
            ("diamond", SeriesMarker::Diamond, false),
            ("triangleDown", SeriesMarker::TriangleDown, false),
            ("plus", SeriesMarker::Plus, false),
        ];
        for (tag, expected, is_auto) in marker_cases {
            let decoded: SeriesMarker = serde_json::from_value(json!(tag)).unwrap();
            assert_eq!(decoded, expected);
            assert_eq!(decoded.is_auto(), is_auto);
            assert_eq!(serde_json::to_value(decoded).unwrap(), json!(tag));
        }

        let expected_cycle = [
            ChartMarkerShape::Circle,
            ChartMarkerShape::TriangleUp,
            ChartMarkerShape::Square,
            ChartMarkerShape::Diamond,
            ChartMarkerShape::TriangleDown,
            ChartMarkerShape::Plus,
        ];
        for (idx, expected) in expected_cycle.iter().enumerate() {
            assert_eq!(SeriesMarker::Auto.resolve(idx), Some(*expected));
            assert_eq!(SeriesMarker::Auto.resolve(idx + 6), Some(*expected));
        }
        assert_eq!(SeriesMarker::None.resolve(0), None);
        assert_eq!(
            SeriesMarker::Diamond.resolve(0),
            Some(ChartMarkerShape::Diamond)
        );
        assert_eq!(
            SeriesMarker::TriangleDown.resolve(3),
            Some(ChartMarkerShape::TriangleDown)
        );

        for (tag, expected) in [
            ("circle", ChartMarkerShape::Circle),
            ("triangleUp", ChartMarkerShape::TriangleUp),
            ("square", ChartMarkerShape::Square),
            ("diamond", ChartMarkerShape::Diamond),
            ("triangleDown", ChartMarkerShape::TriangleDown),
            ("plus", ChartMarkerShape::Plus),
        ] {
            let decoded: ChartMarkerShape = serde_json::from_value(json!(tag)).unwrap();
            assert_eq!(decoded, expected);
            assert_eq!(serde_json::to_value(decoded).unwrap(), json!(tag));
        }

        for (tag, expected) in [
            ("zeroAnchored", ValueDomainMode::ZeroAnchored),
            ("autoFit", ValueDomainMode::AutoFit),
        ] {
            let decoded: ValueDomainMode = serde_json::from_value(json!(tag)).unwrap();
            assert_eq!(decoded, expected);
            assert_eq!(serde_json::to_value(decoded).unwrap(), json!(tag));
        }

        for (tag, expected, is_def) in [
            ("nameAndValue", EndLabelMode::NameAndValue, true),
            ("name", EndLabelMode::Name, false),
            ("none", EndLabelMode::None, false),
        ] {
            let decoded: EndLabelMode = serde_json::from_value(json!(tag)).unwrap();
            assert_eq!(decoded, expected);
            assert_eq!(decoded.is_default(), is_def);
            assert_eq!(serde_json::to_value(decoded).unwrap(), json!(tag));
        }

        // 2. Canonical `multiScenarioLines` with sparse nulls, explicit & default fields, and marks.
        let msl_json = json!({
            "type": "multiScenarioLines",
            "categories": ["FY23", "FY24", "FY25E", "FY26E"],
            "series": [
                {
                    "name": "Historical",
                    "values": [90.0, 100.0, null, null],
                    "color": "ink",
                    "lineStyle": "solid"
                },
                {
                    "name": "Bull",
                    "values": [null, 100.0, 120.0, 145.0],
                    "color": "#10b981",
                    "lineStyle": "dashed",
                    "marker": "diamond"
                },
                {
                    "name": "Bear",
                    "values": [null, 100.0, 95.0, 88.0],
                    "marker": "none"
                }
            ],
            "forecastStart": 2,
            "axisLabel": "Revenue ($M)",
            "valueFmt": "${:.0f}M",
            "yLim": { "min": 60.0, "max": 160.0 },
            "domainMode": "autoFit",
            "endLabels": "name",
            "legendLoc": "upperLeft",
            "legendNcol": 2,
            "marks": [
                {
                    "type": "referenceLine",
                    "value": 125.0,
                    "label": "Target",
                    "color": "accent",
                    "lineStyle": "dotted"
                },
                {
                    "type": "callout",
                    "categoryIndex": 2,
                    "value": 120.0,
                    "text": "Inflection",
                    "color": "#ef4444"
                }
            ]
        });
        let parsed: ChartSpec = serde_json::from_value(msl_json).unwrap();
        let ChartSpec::MultiScenarioLines(msl) = &parsed else {
            panic!("expected ChartSpec::MultiScenarioLines");
        };
        assert_eq!(msl.categories.len(), 4);
        assert_eq!(msl.series.len(), 3);
        assert_eq!(msl.series[0].marker, SeriesMarker::Auto);
        assert_eq!(msl.series[1].marker, SeriesMarker::Diamond);
        assert_eq!(msl.series[2].marker, SeriesMarker::None);
        assert_eq!(
            msl.series[0].values,
            vec![Some(90.0), Some(100.0), None, None]
        );
        assert_eq!(msl.domain_mode, Some(ValueDomainMode::AutoFit));
        assert_eq!(msl.end_labels, EndLabelMode::Name);
        assert_eq!(msl.marks.len(), 2);
        assert!(matches!(msl.marks[0], ChartMarkSpec::ReferenceLine(_)));
        assert!(matches!(msl.marks[1], ChartMarkSpec::Callout(_)));

        let serialized = serde_json::to_string(&parsed).unwrap();
        let reparsed: ChartSpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);

        // 3. Minimal `multiScenarioLines` omits default `marker`, `endLabels`, and empty `marks`.
        let minimal_msl: MultiScenarioLinesSpec = serde_json::from_value(json!({
            "categories": ["Q1", "Q2"],
            "series": [{ "name": "Base", "values": [10.0, 20.0] }]
        }))
        .unwrap();
        assert_eq!(minimal_msl.end_labels, EndLabelMode::NameAndValue);
        assert_eq!(minimal_msl.series[0].marker, SeriesMarker::Auto);
        assert!(minimal_msl.marks.is_empty());
        let minimal_str = serde_json::to_string(&minimal_msl).unwrap();
        assert!(!minimal_str.contains("\"marker\""));
        assert!(!minimal_str.contains("\"endLabels\""));
        assert!(!minimal_str.contains("\"marks\""));

        // 4. `timelineBars` with marks round-trips and omits empty `marks`.
        let tb_with_marks: TimelineBarsSpec = serde_json::from_value(json!({
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [
                { "type": "referenceLine", "value": 15.0 },
                { "type": "callout", "categoryIndex": 1, "value": 20.0, "text": "Peak" }
            ]
        }))
        .unwrap();
        assert_eq!(tb_with_marks.marks.len(), 2);
        let tb_str = serde_json::to_string(&tb_with_marks).unwrap();
        let tb_reparsed: TimelineBarsSpec = serde_json::from_str(&tb_str).unwrap();
        assert_eq!(tb_reparsed, tb_with_marks);

        let tb_no_marks: TimelineBarsSpec = serde_json::from_value(json!({
            "categories": ["Q1"],
            "values": [10.0]
        }))
        .unwrap();
        assert!(tb_no_marks.marks.is_empty());
        assert!(
            !serde_json::to_string(&tb_no_marks)
                .unwrap()
                .contains("\"marks\"")
        );

        // 5. `deny_unknown_fields` and u32 bounds on all new structs/variants.
        assert!(
            serde_json::from_value::<ReferenceLineMarkSpec>(json!({
                "value": 10.0,
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<CalloutMarkSpec>(json!({
                "categoryIndex": 0,
                "value": 10.0,
                "text": "Hi",
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<CalloutMarkSpec>(json!({
                "categoryIndex": 5_000_000_000_u64,
                "value": 10.0,
                "text": "Hi"
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ChartMarkSpec>(json!({
                "type": "referenceLine",
                "value": 10.0,
                "axis": "x"
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ChartMarkSpec>(json!({
                "type": "band",
                "min": 0.0,
                "max": 10.0
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<LineSeriesSpec>(json!({
                "name": "Base",
                "values": [1.0],
                "extra": true
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<MultiScenarioLinesSpec>(json!({
                "categories": ["Q1"],
                "series": [{ "name": "Base", "values": [1.0] }],
                "title": "Forbidden"
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<MultiScenarioLinesSpec>(json!({
                "categories": ["Q1"],
                "series": [{ "name": "Base", "values": [1.0] }],
                "forecastStart": 5_000_000_000_u64
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<MultiScenarioLinesSpec>(json!({
                "categories": ["Q1"],
                "series": [{ "name": "Base", "values": [1.0] }],
                "legendNcol": 5_000_000_000_u64
            }))
            .is_err()
        );
    }

    #[test]
    fn stacked_timeline_bars_spec_round_trips_defaults_and_rejects_unknown_fields() {
        let full_json = json!({
            "type": "stackedTimelineBars",
            "categories": ["FY22", "FY23", "FY24E"],
            "series": [
                { "name": "Core", "values": [40.0, 50.0, 60.0], "color": "accent" },
                { "name": "Cloud", "values": [20.0, 30.0, 45.0] }
            ],
            "forecastStart": 2,
            "axisLabel": "Revenue ($M)",
            "valueFmt": "${:.0f}M",
            "yLim": { "min": 0.0, "max": 120.0 },
            "showTotals": false,
            "legendLoc": "bottom",
            "legendNcol": 2,
            "marks": [
                { "type": "referenceLine", "value": 100.0, "label": "Target" },
                { "type": "callout", "categoryIndex": 2, "value": 105.0, "text": "Peak" }
            ]
        });
        let parsed: ChartSpec = serde_json::from_value(full_json).unwrap();
        let ChartSpec::StackedTimelineBars(stb) = &parsed else {
            panic!("expected ChartSpec::StackedTimelineBars");
        };
        assert_eq!(stb.series.len(), 2);
        assert_eq!(stb.series[0].color.as_deref(), Some("accent"));
        assert_eq!(stb.series[1].color, None);
        assert!(!stb.show_totals);
        assert_eq!(stb.forecast_start, Some(2));
        assert_eq!(stb.legend_loc, Some(ChartLegendLoc::Bottom));
        assert_eq!(stb.legend_ncol, Some(2));
        assert_eq!(stb.marks.len(), 2);

        let serialized = serde_json::to_string(&parsed).unwrap();
        let reparsed: ChartSpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);

        let minimal: StackedTimelineBarsSpec = serde_json::from_value(json!({
            "categories": ["Q1"],
            "series": [{ "name": "A", "values": [12.5] }]
        }))
        .unwrap();
        assert!(minimal.show_totals);
        assert_eq!(minimal.segment_labels, SegmentLabelMode::None);
        assert!(minimal.marks.is_empty());
        let minimal_json = serde_json::to_string(&minimal).unwrap();
        for omitted in [
            "\"color\"",
            "\"forecastStart\"",
            "\"axisLabel\"",
            "\"valueFmt\"",
            "\"yLim\"",
            "\"segmentLabels\"",
            "\"legendLoc\"",
            "\"legendNcol\"",
            "\"marks\"",
        ] {
            assert!(
                !minimal_json.contains(omitted),
                "expected {omitted} omitted from {minimal_json}"
            );
        }
        assert!(minimal_json.contains("\"showTotals\":true"));

        let fit_stb: ChartSpec = serde_json::from_value(json!({
            "type": "stackedTimelineBars",
            "categories": ["Q1"],
            "series": [{ "name": "A", "values": [12.5] }],
            "segmentLabels": "fit"
        }))
        .unwrap();
        let ChartSpec::StackedTimelineBars(ref fit_stb_spec) = fit_stb else {
            panic!("expected ChartSpec::StackedTimelineBars");
        };
        assert_eq!(fit_stb_spec.segment_labels, SegmentLabelMode::Fit);
        let fit_stb_json = serde_json::to_string(&fit_stb).unwrap();
        assert!(fit_stb_json.contains("\"segmentLabels\":\"fit\""));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&fit_stb_json).unwrap(),
            fit_stb
        );

        let none_stb: ChartSpec = serde_json::from_value(json!({
            "type": "stackedTimelineBars",
            "categories": ["Q1"],
            "series": [{ "name": "A", "values": [12.5] }],
            "segmentLabels": "none"
        }))
        .unwrap();
        assert!(
            !serde_json::to_string(&none_stb)
                .unwrap()
                .contains("\"segmentLabels\"")
        );

        assert!(
            serde_json::from_value::<StackedTimelineBarsSpec>(json!({
                "categories": ["Q1"],
                "series": [{ "name": "A", "values": [1.0] }],
                "segmentLabels": "all"
            }))
            .is_err()
        );

        // Unknown fields, dense null rejection, and u32 bounds.
        assert!(
            serde_json::from_value::<BarSeriesSpec>(json!({
                "name": "A",
                "values": [1.0],
                "extra": true
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<BarSeriesSpec>(json!({
                "name": "A",
                "values": [1.0, null]
            }))
            .is_err()
        );
        for bad in [
            json!({ "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "title": "No" }),
            json!({ "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "showValues": true }),
            json!({ "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "forecastStart": 5_000_000_000_u64 }),
            json!({ "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "legendNcol": 5_000_000_000_u64 }),
        ] {
            assert!(
                serde_json::from_value::<StackedTimelineBarsSpec>(bad.clone()).is_err(),
                "expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn grouped_bars_spec_round_trips_defaults_and_rejects_unknown_fields() {
        let full_json = json!({
            "type": "groupedBars",
            "categories": ["North", "South", "EMEA"],
            "series": [
                { "name": "FY23", "values": [40.0, 50.0, 60.0], "color": "accent" },
                { "name": "FY24", "values": [45.0, 55.0, 72.0] }
            ],
            "axisLabel": "Revenue ($M)",
            "valueFmt": "${:.0f}M",
            "yLim": { "min": 0.0, "max": 80.0 },
            "showValues": false,
            "legendLoc": "bottom",
            "legendNcol": 2,
            "marks": [
                { "type": "referenceLine", "value": 65.0, "label": "Target" },
                { "type": "callout", "categoryIndex": 2, "value": 72.0, "text": "Leader" }
            ]
        });
        let parsed: ChartSpec = serde_json::from_value(full_json).unwrap();
        let ChartSpec::GroupedBars(gb) = &parsed else {
            panic!("expected ChartSpec::GroupedBars");
        };
        assert_eq!(gb.series.len(), 2);
        assert_eq!(gb.series[0].color.as_deref(), Some("accent"));
        assert_eq!(gb.series[1].color, None);
        assert!(!gb.show_values);
        assert_eq!(gb.legend_loc, Some(ChartLegendLoc::Bottom));
        assert_eq!(gb.legend_ncol, Some(2));
        assert_eq!(gb.marks.len(), 2);

        let serialized = serde_json::to_string(&parsed).unwrap();
        assert!(serialized.contains("\"type\":\"groupedBars\""));
        let reparsed: ChartSpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);

        let minimal_tagged: ChartSpec = serde_json::from_value(json!({
            "type": "groupedBars",
            "categories": ["Q1"],
            "series": [{ "name": "A", "values": [12.5] }]
        }))
        .unwrap();
        let ChartSpec::GroupedBars(minimal) = &minimal_tagged else {
            panic!("expected ChartSpec::GroupedBars");
        };
        assert!(minimal.show_values);
        assert!(minimal.marks.is_empty());
        let minimal_json = serde_json::to_string(&minimal_tagged).unwrap();
        assert!(minimal_json.contains("\"type\":\"groupedBars\""));
        for omitted in [
            "\"color\"",
            "\"axisLabel\"",
            "\"valueFmt\"",
            "\"yLim\"",
            "\"legendLoc\"",
            "\"legendNcol\"",
            "\"marks\"",
        ] {
            assert!(
                !minimal_json.contains(omitted),
                "expected {omitted} omitted from {minimal_json}"
            );
        }
        assert!(minimal_json.contains("\"showValues\":true"));

        // Unknown fields (`forecastStart`, `groups`, `showTotals`, arbitrary), missing required fields, and u32 bounds.
        for bad in [
            json!({ "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "forecastStart": 0 }),
            json!({ "categories": ["Q1"], "groups": [{ "name": "A", "values": [1.0] }] }),
            json!({ "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "groups": [] }),
            json!({ "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "showTotals": true }),
            json!({ "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "title": "No" }),
            json!({ "categories": ["Q1"] }),
            json!({ "series": [{ "name": "A", "values": [1.0] }] }),
            json!({ "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "legendNcol": 5_000_000_000_u64 }),
        ] {
            assert!(
                serde_json::from_value::<GroupedBarsSpec>(bad.clone()).is_err(),
                "expected rejection for {bad}"
            );
        }
        assert!(
            serde_json::from_value::<ChartSpec>(json!({
                "type": "groupedBars",
                "categories": ["Q1"],
                "series": [{ "name": "A", "values": [1.0] }],
                "forecastStart": 0
            }))
            .is_err()
        );
    }

    #[test]
    fn c02_chart_theme_rejects_missing_new_slots_and_preserves_field_order() {
        let base = json!({
            "fontRole": "sans",
            "series": ["accent"],
            "actualColor": "accent",
            "forecastColor": "#93c5fd",
            "positiveColor": "#166534",
            "negativeColor": "#991b1b",
            "mutedBarColor": "#a1a1a1",
            "axisColor": "#64748b",
            "gridColor": "#e2e8f0",
            "labelColor": "ink",
            "mutedLabelColor": "#475569",
            "forecastZoneFill": "#f1f5f9b4",
            "legendCardFill": "#ffffffeb",
            "legendCardBorder": "#cbd5e1",
            "calloutFill": "#ffffff",
            "referenceLineColor": "#64748b",
            "markerHaloColor": "#ffffff",
            "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
            "minPlotSize": { "width": 80.0, "height": 50.0 },
            "typography": {
                "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
            }
        });
        let parsed: ChartThemeSpec = serde_json::from_value(base.clone()).unwrap();
        let serialized = serde_json::to_string(&parsed).unwrap();
        let fc_idx = serialized.find("\"forecastColor\"").unwrap();
        let pos_idx = serialized.find("\"positiveColor\"").unwrap();
        let neg_idx = serialized.find("\"negativeColor\"").unwrap();
        let muted_idx = serialized.find("\"mutedBarColor\"").unwrap();
        let axis_idx = serialized.find("\"axisColor\"").unwrap();
        assert!(
            fc_idx < pos_idx && pos_idx < neg_idx && neg_idx < muted_idx && muted_idx < axis_idx
        );

        for slot in ["positiveColor", "negativeColor", "mutedBarColor"] {
            let mut missing = base.clone();
            missing.as_object_mut().unwrap().remove(slot);
            let err = serde_json::from_value::<ChartThemeSpec>(missing)
                .unwrap_err()
                .to_string();
            assert!(
                err.contains(slot),
                "expected missing field `{slot}` in error: {err}"
            );
        }
    }

    #[test]
    fn c02_variance_bridge_spec_round_trips_defaults_and_rejects_unknown_fields() {
        let full_json = json!({
            "type": "varianceBridge",
            "steps": [
                { "label": "FY25", "kind": "total", "value": 100.0 },
                { "label": "Vol", "kind": "delta", "value": 30.0 },
                { "label": "Mix", "kind": "delta", "value": -12.0 },
                { "label": "FY26", "kind": "total", "value": 118.0 }
            ],
            "totalColor": "accent",
            "positiveColor": "#166534",
            "negativeColor": "#991b1b",
            "totalLabel": "Totals",
            "positiveLabel": "Gains",
            "negativeLabel": "Drags",
            "axisLabel": "Revenue ($M)",
            "valueFmt": "${:,.0f}M",
            "yLim": { "min": 0.0, "max": 150.0 },
            "showValues": false,
            "legendLoc": "top",
            "legendNcol": 3,
            "marks": [
                { "type": "referenceLine", "value": 120.0, "label": "Plan" },
                { "type": "callout", "categoryIndex": 1, "value": 130.0, "text": "Peak" }
            ]
        });
        let parsed: ChartSpec = serde_json::from_value(full_json).unwrap();
        let ChartSpec::VarianceBridge(vb) = &parsed else {
            panic!("expected ChartSpec::VarianceBridge");
        };
        assert_eq!(vb.steps.len(), 4);
        assert_eq!(vb.steps[0].kind, BridgeStepKind::Total);
        assert_eq!(vb.steps[1].kind, BridgeStepKind::Delta);
        assert_eq!(vb.total_color.as_deref(), Some("accent"));
        assert_eq!(vb.positive_color.as_deref(), Some("#166534"));
        assert_eq!(vb.negative_color.as_deref(), Some("#991b1b"));
        assert_eq!(vb.total_label.as_deref(), Some("Totals"));
        assert_eq!(vb.positive_label.as_deref(), Some("Gains"));
        assert_eq!(vb.negative_label.as_deref(), Some("Drags"));
        assert!(!vb.show_values);
        assert_eq!(vb.legend_loc, Some(ChartLegendLoc::Top));
        assert_eq!(vb.legend_ncol, Some(3));
        assert_eq!(vb.marks.len(), 2);

        let serialized = serde_json::to_string(&parsed).unwrap();
        assert!(serialized.contains("\"type\":\"varianceBridge\""));
        let reparsed: ChartSpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);

        let minimal_tagged: ChartSpec = serde_json::from_value(json!({
            "type": "varianceBridge",
            "steps": [{ "label": "Start", "kind": "total", "value": 50.0 }]
        }))
        .unwrap();
        let ChartSpec::VarianceBridge(minimal) = &minimal_tagged else {
            panic!("expected ChartSpec::VarianceBridge");
        };
        assert!(minimal.show_values);
        assert!(minimal.marks.is_empty());
        let minimal_json = serde_json::to_string(&minimal_tagged).unwrap();
        for omitted in [
            "\"totalColor\"",
            "\"positiveColor\"",
            "\"negativeColor\"",
            "\"totalLabel\"",
            "\"positiveLabel\"",
            "\"negativeLabel\"",
            "\"axisLabel\"",
            "\"valueFmt\"",
            "\"yLim\"",
            "\"legendLoc\"",
            "\"legendNcol\"",
            "\"marks\"",
        ] {
            assert!(
                !minimal_json.contains(omitted),
                "expected {omitted} omitted from {minimal_json}"
            );
        }
        assert!(minimal_json.contains("\"showValues\":true"));

        for bad in [
            json!({ "steps": [{ "label": "A", "kind": "total", "value": 1.0 }], "extra": true }),
            json!({ "steps": [{ "label": "A", "kind": "total", "value": 1.0 }], "forecastStart": 0 }),
            json!({ "steps": [{ "label": "A", "kind": "total", "value": 1.0, "extraStepField": "ink" }] }),
            json!({ "steps": [{ "label": "A", "kind": "subtotal", "value": 1.0 }] }),
            json!({ "steps": [{ "label": "A", "kind": "total" }] }),
            json!({}),
            json!({ "steps": [{ "label": "A", "kind": "total", "value": 1.0 }], "legendNcol": 5_000_000_000_u64 }),
        ] {
            assert!(
                serde_json::from_value::<VarianceBridgeSpec>(bad.clone()).is_err(),
                "expected rejection for {bad}"
            );
        }
        assert!(
            serde_json::from_value::<VarianceBridgeStepSpec>(json!({
                "label": "A",
                "kind": "delta",
                "value": 1.0,
                "unknown": 1
            }))
            .is_err()
        );
    }

    #[test]
    fn c03_scenario_8_horizontal_bars_and_grouped_horizontal_bars_serde() {
        let full_hb = json!({
            "type": "horizontalBars",
            "categories": ["Alpha", "Beta", "Gamma"],
            "values": [100.0, -25.5, 60.0],
            "highlightIndex": 0,
            "barColor": "#a1a1a1",
            "highlightColor": "accent",
            "barLabel": "Peers",
            "highlightLabel": "Target",
            "axisLabel": "Revenue ($M)",
            "valueFmt": "${:,.1f}M",
            "xLim": { "min": -50.0, "max": 120.0 },
            "showValues": false,
            "legendLoc": "bottom",
            "legendNcol": 2,
            "marks": [
                { "type": "referenceLine", "value": 50.0, "label": "Median" },
                { "type": "callout", "categoryIndex": 0, "value": 100.0, "text": "Leader" }
            ]
        });
        let parsed_hb: ChartSpec = serde_json::from_value(full_hb).unwrap();
        let ChartSpec::HorizontalBars(hb) = &parsed_hb else {
            panic!("expected ChartSpec::HorizontalBars");
        };
        assert_eq!(hb.highlight_index, Some(0));
        assert_eq!(
            hb.x_lim,
            Some(AxisLimitsSpec {
                min: -50.0,
                max: 120.0
            })
        );
        assert!(!hb.show_values);
        assert_eq!(hb.marks.len(), 2);
        let ser_hb = serde_json::to_string(&parsed_hb).unwrap();
        assert!(ser_hb.contains("\"type\":\"horizontalBars\""));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_hb).unwrap(),
            parsed_hb
        );

        let min_hb: ChartSpec = serde_json::from_value(json!({
            "type": "horizontalBars",
            "categories": ["A"],
            "values": [10.0]
        }))
        .unwrap();
        let ChartSpec::HorizontalBars(hb_min) = &min_hb else {
            panic!("expected HorizontalBars");
        };
        assert!(hb_min.show_values);
        assert!(hb_min.marks.is_empty());
        let min_hb_json = serde_json::to_string(&min_hb).unwrap();
        assert!(min_hb_json.contains("\"showValues\":true"));
        for omitted in [
            "\"colorMode\"",
            "\"highlightIndex\"",
            "\"barColor\"",
            "\"positiveColor\"",
            "\"negativeColor\"",
            "\"highlightColor\"",
            "\"barLabel\"",
            "\"positiveLabel\"",
            "\"negativeLabel\"",
            "\"highlightLabel\"",
            "\"axisLabel\"",
            "\"valueFmt\"",
            "\"xLim\"",
            "\"legendLoc\"",
            "\"legendNcol\"",
            "\"marks\"",
        ] {
            assert!(!min_hb_json.contains(omitted), "expected {omitted} omitted");
        }
        assert_eq!(hb_min.color_mode, BarColorMode::Uniform);

        // FB-007: `colorMode: "bySign"` round-trips with positive/negative color & label slots.
        let by_sign_hb = json!({
            "type": "horizontalBars",
            "categories": ["Gain", "Loss"],
            "values": [0.03, -0.047],
            "colorMode": "bySign",
            "positiveColor": "positive",
            "negativeColor": "#b91c1c",
            "positiveLabel": "Positive",
            "negativeLabel": "Negative"
        });
        let parsed_sign: ChartSpec = serde_json::from_value(by_sign_hb).unwrap();
        let ChartSpec::HorizontalBars(hb_sign) = &parsed_sign else {
            panic!("expected ChartSpec::HorizontalBars");
        };
        assert_eq!(hb_sign.color_mode, BarColorMode::BySign);
        assert_eq!(hb_sign.positive_color.as_deref(), Some("positive"));
        assert_eq!(hb_sign.negative_color.as_deref(), Some("#b91c1c"));
        assert_eq!(hb_sign.positive_label.as_deref(), Some("Positive"));
        assert_eq!(hb_sign.negative_label.as_deref(), Some("Negative"));
        let ser_sign = serde_json::to_string(&parsed_sign).unwrap();
        assert!(ser_sign.contains("\"colorMode\":\"bySign\""));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_sign).unwrap(),
            parsed_sign
        );
        // Invalid colorMode enum value rejected at serde boundary.
        assert!(
            serde_json::from_value::<ChartSpec>(json!({
                "type": "horizontalBars",
                "categories": ["A"],
                "values": [1.0],
                "colorMode": "byValue"
            }))
            .is_err()
        );

        for bad_hb in [
            json!({ "categories": ["A"], "values": [1.0], "yLim": { "min": 0.0, "max": 10.0 } }),
            json!({ "categories": ["A"], "values": [1.0], "forecastStart": 0 }),
            json!({ "categories": ["A"], "values": [1.0], "extra": true }),
            json!({ "categories": ["A"], "values": [1.0], "highlightIndex": -1 }),
            json!({ "categories": ["A"], "values": [1.0], "highlightIndex": 5_000_000_000_u64 }),
            json!({ "categories": ["A"] }),
        ] {
            assert!(
                serde_json::from_value::<HorizontalBarsSpec>(bad_hb.clone()).is_err(),
                "expected HorizontalBarsSpec rejection for {bad_hb}"
            );
        }

        let full_ghb = json!({
            "type": "groupedHorizontalBars",
            "categories": ["Americas", "EMEA"],
            "series": [
                { "name": "FY25", "values": [40.0, 30.0], "color": "accent" },
                { "name": "FY26", "values": [55.0, 42.0] }
            ],
            "axisLabel": "Share (%)",
            "valueFmt": "{:.0f}%",
            "xLim": { "min": 0.0, "max": 80.0 },
            "showValues": true,
            "legendLoc": "top",
            "legendNcol": 2,
            "marks": [
                { "type": "referenceLine", "value": 50.0, "label": "Half" }
            ]
        });
        let parsed_ghb: ChartSpec = serde_json::from_value(full_ghb).unwrap();
        let ChartSpec::GroupedHorizontalBars(ghb) = &parsed_ghb else {
            panic!("expected ChartSpec::GroupedHorizontalBars");
        };
        assert_eq!(ghb.series.len(), 2);
        assert_eq!(
            ghb.x_lim,
            Some(AxisLimitsSpec {
                min: 0.0,
                max: 80.0
            })
        );
        let ser_ghb = serde_json::to_string(&parsed_ghb).unwrap();
        assert!(ser_ghb.contains("\"type\":\"groupedHorizontalBars\""));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_ghb).unwrap(),
            parsed_ghb
        );

        let min_ghb: ChartSpec = serde_json::from_value(json!({
            "type": "groupedHorizontalBars",
            "categories": ["A"],
            "series": [{ "name": "S", "values": [1.0] }]
        }))
        .unwrap();
        let min_ghb_json = serde_json::to_string(&min_ghb).unwrap();
        assert!(min_ghb_json.contains("\"showValues\":true"));
        for omitted in [
            "\"axisLabel\"",
            "\"valueFmt\"",
            "\"xLim\"",
            "\"legendLoc\"",
            "\"legendNcol\"",
            "\"marks\"",
        ] {
            assert!(
                !min_ghb_json.contains(omitted),
                "expected {omitted} omitted"
            );
        }

        for bad_ghb in [
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "yLim": { "min": 0.0, "max": 5.0 } }),
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "forecastStart": 0 }),
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "highlightIndex": 0 }),
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "extra": 1 }),
        ] {
            assert!(
                serde_json::from_value::<GroupedHorizontalBarsSpec>(bad_ghb.clone()).is_err(),
                "expected GroupedHorizontalBarsSpec rejection for {bad_ghb}"
            );
        }
    }

    #[test]
    fn stacked_horizontal_bars_spec_round_trips_defaults_and_rejects_unknown_fields() {
        let full_shb = json!({
            "type": "stackedHorizontalBars",
            "categories": ["Engineering", "Go-to-Market"],
            "series": [
                { "name": "Core", "values": [60.0, 45.0], "color": "accent" },
                { "name": "Growth", "values": [40.0, 55.0] }
            ],
            "axisLabel": "Share of Budget",
            "valueFmt": "{:.0f}%",
            "xLim": { "min": 0.0, "max": 100.0 },
            "showTotals": false,
            "segmentLabels": "fit",
            "legendLoc": "bottom",
            "legendNcol": 2,
            "marks": [
                { "type": "referenceLine", "value": 50.0, "label": "Midpoint" },
                { "type": "callout", "categoryIndex": 0, "value": 100.0, "text": "Cap" }
            ]
        });
        let parsed_shb: ChartSpec = serde_json::from_value(full_shb).unwrap();
        let ChartSpec::StackedHorizontalBars(shb) = &parsed_shb else {
            panic!("expected ChartSpec::StackedHorizontalBars");
        };
        assert_eq!(shb.categories, vec!["Engineering", "Go-to-Market"]);
        assert_eq!(shb.series.len(), 2);
        assert_eq!(shb.series[0].color.as_deref(), Some("accent"));
        assert_eq!(shb.series[1].color, None);
        assert_eq!(shb.axis_label.as_deref(), Some("Share of Budget"));
        assert_eq!(shb.value_fmt.as_deref(), Some("{:.0f}%"));
        assert_eq!(
            shb.x_lim,
            Some(AxisLimitsSpec {
                min: 0.0,
                max: 100.0
            })
        );
        assert!(!shb.show_totals);
        assert_eq!(shb.segment_labels, SegmentLabelMode::Fit);
        assert_eq!(shb.legend_loc, Some(ChartLegendLoc::Bottom));
        assert_eq!(shb.legend_ncol, Some(2));
        assert_eq!(shb.marks.len(), 2);

        let ser_shb = serde_json::to_string(&parsed_shb).unwrap();
        assert!(ser_shb.contains("\"type\":\"stackedHorizontalBars\""));
        assert!(ser_shb.contains("\"showTotals\":false"));
        assert!(ser_shb.contains("\"segmentLabels\":\"fit\""));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_shb).unwrap(),
            parsed_shb
        );

        let min_shb: ChartSpec = serde_json::from_value(json!({
            "type": "stackedHorizontalBars",
            "categories": ["Dept A"],
            "series": [{ "name": "Capex", "values": [25.0] }]
        }))
        .unwrap();
        let ChartSpec::StackedHorizontalBars(min_spec) = &min_shb else {
            panic!("expected ChartSpec::StackedHorizontalBars");
        };
        assert!(min_spec.show_totals);
        assert_eq!(min_spec.segment_labels, SegmentLabelMode::None);
        assert!(min_spec.marks.is_empty());

        let min_shb_json = serde_json::to_string(&min_shb).unwrap();
        assert!(min_shb_json.contains("\"showTotals\":true"));
        for omitted in [
            "\"axisLabel\"",
            "\"valueFmt\"",
            "\"xLim\"",
            "\"segmentLabels\"",
            "\"legendLoc\"",
            "\"legendNcol\"",
            "\"marks\"",
        ] {
            assert!(
                !min_shb_json.contains(omitted),
                "expected {omitted} omitted from {min_shb_json}"
            );
        }

        // Explicit `"none"` also skips serialization on round-trip.
        let none_shb: StackedHorizontalBarsSpec = serde_json::from_value(json!({
            "categories": ["Dept A"],
            "series": [{ "name": "Capex", "values": [25.0] }],
            "segmentLabels": "none"
        }))
        .unwrap();
        assert_eq!(none_shb.segment_labels, SegmentLabelMode::None);
        assert!(
            !serde_json::to_string(&none_shb)
                .unwrap()
                .contains("\"segmentLabels\"")
        );

        for bad_shb in [
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "yLim": { "min": 0.0, "max": 5.0 } }),
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "forecastStart": 0 }),
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "showValues": true }),
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "segmentLabels": "all" }),
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "stackMode": "percent" }),
            json!({ "categories": ["A"], "series": [{ "name": "S", "values": [1.0] }], "extra": 1 }),
        ] {
            assert!(
                serde_json::from_value::<StackedHorizontalBarsSpec>(bad_shb.clone()).is_err(),
                "expected StackedHorizontalBarsSpec rejection for {bad_shb}"
            );
        }
    }

    #[test]
    fn c04_scenario_1_football_field_serde_round_trip_and_strict_rejection() {
        let full_ff = json!({
            "type": "footballField",
            "ranges": [
                { "label": "DCF", "low": 100.0, "high": 160.0, "midpoint": 130.0, "color": "accent" },
                { "label": "Trading Comps", "low": 110.0, "high": 145.0 }
            ],
            "barColor": "#00356b",
            "midpointColor": "#d97706",
            "rangeLabel": "Valuation Range",
            "midpointLabel": "Midpoint",
            "axisLabel": "Implied Share Price ($)",
            "valueFmt": "${:,.0f}",
            "xLim": { "min": 80.0, "max": 180.0 },
            "domainMode": "zeroAnchored",
            "showValues": false,
            "legendLoc": "bottom",
            "legendNcol": 2,
            "marks": [
                { "type": "referenceLine", "value": 125.0, "label": "Spot" },
                { "type": "callout", "categoryIndex": 0, "value": 160.0, "text": "Bull" }
            ]
        });
        let parsed: ChartSpec = serde_json::from_value(full_ff).unwrap();
        let ChartSpec::FootballField(ff) = &parsed else {
            panic!("expected ChartSpec::FootballField");
        };
        assert_eq!(ff.ranges.len(), 2);
        assert_eq!(ff.ranges[0].midpoint, Some(130.0));
        assert_eq!(ff.ranges[0].color.as_deref(), Some("accent"));
        assert_eq!(ff.ranges[1].midpoint, None);
        assert_eq!(ff.ranges[1].color, None);
        assert_eq!(
            ff.x_lim,
            Some(AxisLimitsSpec {
                min: 80.0,
                max: 180.0
            })
        );
        assert_eq!(ff.domain_mode, Some(ValueDomainMode::ZeroAnchored));
        assert!(!ff.show_values);
        assert_eq!(ff.marks.len(), 2);
        let ser = serde_json::to_string(&parsed).unwrap();
        assert!(ser.contains("\"type\":\"footballField\""));
        assert_eq!(serde_json::from_str::<ChartSpec>(&ser).unwrap(), parsed);

        let min_ff: ChartSpec = serde_json::from_value(json!({
            "type": "footballField",
            "ranges": [{ "label": "Spot", "low": 100.0, "high": 120.0 }]
        }))
        .unwrap();
        let ChartSpec::FootballField(ff_min) = &min_ff else {
            panic!("expected FootballField");
        };
        assert!(ff_min.show_values);
        assert_eq!(ff_min.color_mode, FootballFieldColorMode::Uniform);
        assert!(ff_min.color_mode.is_default());
        assert!(!FootballFieldColorMode::Diverging.is_default());
        assert!(ff_min.marks.is_empty());
        let min_json = serde_json::to_string(&min_ff).unwrap();
        assert!(min_json.contains("\"showValues\":true"));
        for omitted in [
            "\"colorMode\"",
            "\"midpoint\"",
            "\"color\"",
            "\"lowColor\"",
            "\"highColor\"",
            "\"barColor\"",
            "\"midpointColor\"",
            "\"rangeLabel\"",
            "\"lowLabel\"",
            "\"highLabel\"",
            "\"midpointLabel\"",
            "\"axisLabel\"",
            "\"valueFmt\"",
            "\"xLim\"",
            "\"domainMode\"",
            "\"legendLoc\"",
            "\"legendNcol\"",
            "\"marks\"",
        ] {
            assert!(!min_json.contains(omitted), "expected {omitted} omitted");
        }

        // Diverging mode round-trip preserves colorMode, low/high colors & labels, and per-range overrides.
        let diverging_ff = json!({
            "type": "footballField",
            "ranges": [
                {
                    "label": "WACC",
                    "low": 88.0,
                    "high": 142.0,
                    "midpoint": 115.0,
                    "lowColor": "#15803d",
                    "highColor": "#b91c1c"
                },
                {
                    "label": "Terminal Growth",
                    "low": 100.0,
                    "high": 135.0,
                    "midpoint": 115.0
                }
            ],
            "colorMode": "diverging",
            "lowColor": "negative",
            "highColor": "positive",
            "midpointColor": "#111827",
            "lowLabel": "Downside",
            "highLabel": "Upside",
            "midpointLabel": "Base"
        });
        let parsed_div: ChartSpec = serde_json::from_value(diverging_ff).unwrap();
        let ChartSpec::FootballField(ff_div) = &parsed_div else {
            panic!("expected ChartSpec::FootballField");
        };
        assert_eq!(ff_div.color_mode, FootballFieldColorMode::Diverging);
        assert_eq!(ff_div.low_color.as_deref(), Some("negative"));
        assert_eq!(ff_div.high_color.as_deref(), Some("positive"));
        assert_eq!(ff_div.low_label.as_deref(), Some("Downside"));
        assert_eq!(ff_div.high_label.as_deref(), Some("Upside"));
        assert_eq!(ff_div.ranges[0].low_color.as_deref(), Some("#15803d"));
        assert_eq!(ff_div.ranges[0].high_color.as_deref(), Some("#b91c1c"));
        let div_ser = serde_json::to_string(&parsed_div).unwrap();
        assert!(div_ser.contains("\"colorMode\":\"diverging\""));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&div_ser).unwrap(),
            parsed_div
        );

        for bad_ff in [
            json!({ "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "colorMode": "bySign" }),
            json!({ "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "yLim": { "min": 0.0, "max": 5.0 } }),
            json!({ "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "forecastStart": 0 }),
            json!({ "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "categories": ["A"] }),
            json!({ "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "extra": true }),
            json!({}),
        ] {
            assert!(
                serde_json::from_value::<FootballFieldSpec>(bad_ff.clone()).is_err(),
                "expected FootballFieldSpec rejection for {bad_ff}"
            );
        }
        for bad_range in [
            json!({ "label": "A", "low": 1.0, "high": 2.0, "extra": 1 }),
            json!({ "label": "A", "low": 1.0 }),
        ] {
            assert!(
                serde_json::from_value::<FootballFieldRangeSpec>(bad_range.clone()).is_err(),
                "expected FootballFieldRangeSpec rejection for {bad_range}"
            );
        }
    }

    #[test]
    fn c05_scenario_1_chart_marks_round_trip_canonical_keys_and_deny_unknown_fields() {
        use crate::spec::{BandMarkSpec, BandSpanSpec, MarkLabelPlacement, PointMarkerMarkSpec};

        let all_shapes = [
            ("circle", ChartMarkerShape::Circle),
            ("triangleUp", ChartMarkerShape::TriangleUp),
            ("square", ChartMarkerShape::Square),
            ("diamond", ChartMarkerShape::Diamond),
            ("triangleDown", ChartMarkerShape::TriangleDown),
            ("plus", ChartMarkerShape::Plus),
        ];

        let mut marks_json = vec![
            json!({
                "type": "referenceLine",
                "value": 125.0,
                "label": "Target",
                "labelPlacement": "legend",
                "color": "accent",
                "lineStyle": "dashed"
            }),
            json!({
                "type": "band",
                "span": { "type": "value", "start": 100.0, "end": 150.0 },
                "label": "Target Band",
                "labelPlacement": "inline",
                "color": "#2563eb80",
                "opacity": 0.25,
                "edgeStyle": "dotted"
            }),
            json!({
                "type": "band",
                "span": { "type": "category", "startIndex": 1, "endIndex": 3 },
                "label": "Recession",
                "labelPlacement": "legend"
            }),
        ];
        for (shape_tag, _) in all_shapes {
            marks_json.push(json!({
                "type": "pointMarker",
                "categoryIndex": 2,
                "value": 140.0,
                "shape": shape_tag,
                "label": format!("Marker {shape_tag}"),
                "labelPlacement": "inline",
                "color": "ink"
            }));
        }

        let parsed: Vec<ChartMarkSpec> = serde_json::from_value(Value::Array(marks_json)).unwrap();
        assert_eq!(parsed.len(), 3 + all_shapes.len());

        // Verify exact canonical key order in serialized JSON strings.
        let ref_ser = serde_json::to_string(&parsed[0]).unwrap();
        assert_eq!(
            ref_ser,
            r#"{"type":"referenceLine","value":125.0,"label":"Target","labelPlacement":"legend","color":"accent","lineStyle":"dashed"}"#
        );

        let val_band_ser = serde_json::to_string(&parsed[1]).unwrap();
        assert_eq!(
            val_band_ser,
            r##"{"type":"band","span":{"type":"value","start":100.0,"end":150.0},"label":"Target Band","labelPlacement":"inline","color":"#2563eb80","opacity":0.25,"edgeStyle":"dotted"}"##
        );

        let cat_band_ser = serde_json::to_string(&parsed[2]).unwrap();
        assert_eq!(
            cat_band_ser,
            r#"{"type":"band","span":{"type":"category","startIndex":1,"endIndex":3},"label":"Recession","labelPlacement":"legend"}"#
        );
        for omitted in ["\"color\"", "\"opacity\"", "\"edgeStyle\""] {
            assert!(
                !cat_band_ser.contains(omitted),
                "expected {omitted} omitted"
            );
        }

        for (i, (shape_tag, expected_shape)) in all_shapes.into_iter().enumerate() {
            let ChartMarkSpec::PointMarker(pm) = &parsed[3 + i] else {
                panic!("expected PointMarker at {}", 3 + i);
            };
            assert_eq!(pm.shape, Some(expected_shape));
            assert_eq!(pm.label_placement, Some(MarkLabelPlacement::Inline));
            let ser = serde_json::to_string(&parsed[3 + i]).unwrap();
            assert_eq!(
                ser,
                format!(
                    r#"{{"type":"pointMarker","categoryIndex":2,"value":140.0,"shape":"{shape_tag}","label":"Marker {shape_tag}","labelPlacement":"inline","color":"ink"}}"#
                )
            );
        }

        // Round-trip equality across all marks.
        let full_ser = serde_json::to_string(&parsed).unwrap();
        assert_eq!(
            serde_json::from_str::<Vec<ChartMarkSpec>>(&full_ser).unwrap(),
            parsed
        );

        // Minimal variants omit every optional field.
        let min_ref: ChartMarkSpec =
            serde_json::from_value(json!({ "type": "referenceLine", "value": 10.0 })).unwrap();
        assert_eq!(
            serde_json::to_string(&min_ref).unwrap(),
            r#"{"type":"referenceLine","value":10.0}"#
        );
        let min_band: ChartMarkSpec = serde_json::from_value(json!({
            "type": "band",
            "span": { "type": "value", "start": 0.0, "end": 5.0 }
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_string(&min_band).unwrap(),
            r#"{"type":"band","span":{"type":"value","start":0.0,"end":5.0}}"#
        );
        let min_pm: ChartMarkSpec = serde_json::from_value(json!({
            "type": "pointMarker",
            "categoryIndex": 0,
            "value": 12.5
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_string(&min_pm).unwrap(),
            r#"{"type":"pointMarker","categoryIndex":0,"value":12.5}"#
        );

        // Snake-case and unknown fields rejected on BandSpanSpec::Category and all mark structs.
        for bad_span in [
            json!({ "type": "category", "start_index": 0, "end_index": 1 }),
            json!({ "type": "category", "startIndex": 0, "end_index": 1 }),
            json!({ "type": "category", "startIndex": 0, "endIndex": 1, "extra": 1 }),
            json!({ "type": "value", "start": 0.0, "end": 1.0, "extra": 1 }),
            json!({ "type": "value", "startIndex": 0, "endIndex": 1 }),
            json!({ "type": "category", "start": 0, "end": 1 }),
        ] {
            assert!(
                serde_json::from_value::<BandSpanSpec>(bad_span.clone()).is_err(),
                "expected BandSpanSpec rejection for {bad_span}"
            );
        }

        for bad_mark in [
            json!({ "type": "referenceLine", "value": 1.0, "label_placement": "inline" }),
            json!({ "type": "referenceLine", "value": 1.0, "extra": true }),
            json!({ "type": "band", "span": { "type": "value", "start": 0.0, "end": 1.0 }, "edge_style": "solid" }),
            json!({ "type": "band", "span": { "type": "value", "start": 0.0, "end": 1.0 }, "extra": 1 }),
            json!({ "type": "band", "span": { "type": "category", "start_index": 0, "end_index": 1 } }),
            json!({ "type": "band", "span": { "type": "category", "startIndex": 0, "endIndex": 1, "extra": 1 } }),
            json!({ "type": "pointMarker", "categoryIndex": 0, "value": 1.0, "extra": 1 }),
            json!({ "type": "pointMarker", "category_index": 0, "value": 1.0 }),
            json!({ "type": "pointMarker", "categoryIndex": 0, "value": 1.0, "shape": "star" }),
            json!({ "type": "referenceLine", "value": 1.0, "label": "A", "labelPlacement": "margin" }),
        ] {
            assert!(
                serde_json::from_value::<ChartMarkSpec>(bad_mark.clone()).is_err(),
                "expected ChartMarkSpec rejection for {bad_mark}"
            );
        }

        assert!(
            serde_json::from_value::<BandMarkSpec>(json!({
                "span": { "type": "value", "start": 0.0, "end": 1.0 },
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<PointMarkerMarkSpec>(json!({
                "categoryIndex": 0,
                "value": 1.0,
                "extra": 1
            }))
            .is_err()
        );
    }

    #[test]
    fn c06_scenario_1_growth_arrow_mark_serde_roundtrip_and_strict_fields() {
        use super::GrowthArrowMarkSpec;

        let with_color = json!({
            "type": "growthArrow",
            "startIndex": 0,
            "endIndex": 4,
            "startValue": 100.0,
            "endValue": 185.5,
            "label": "+16.7% CAGR",
            "color": "accent"
        });
        let parsed: ChartMarkSpec = serde_json::from_value(with_color.clone()).unwrap();
        assert_eq!(
            parsed,
            ChartMarkSpec::GrowthArrow(GrowthArrowMarkSpec {
                start_index: 0,
                end_index: 4,
                start_series_index: None,
                end_series_index: None,
                start_value: 100.0,
                end_value: 185.5,
                label: "+16.7% CAGR".to_owned(),
                color: Some("accent".to_owned()),
                style: GrowthArrowStyle::Pill,
            })
        );
        assert_eq!(serde_json::to_value(&parsed).unwrap(), with_color);

        let min_arrow: ChartMarkSpec = serde_json::from_value(json!({
            "type": "growthArrow",
            "startIndex": 3,
            "endIndex": 0,
            "startValue": 50.0,
            "endValue": 25.0,
            "label": "-50%"
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_string(&min_arrow).unwrap(),
            r#"{"type":"growthArrow","startIndex":3,"endIndex":0,"startValue":50.0,"endValue":25.0,"label":"-50%"}"#
        );

        let with_series = json!({
            "type": "growthArrow",
            "startIndex": 1,
            "endIndex": 1,
            "startSeriesIndex": 0,
            "endSeriesIndex": 2,
            "startValue": 40.0,
            "endValue": 90.0,
            "label": "+50"
        });
        let parsed_series: ChartMarkSpec = serde_json::from_value(with_series.clone()).unwrap();
        assert_eq!(
            parsed_series,
            ChartMarkSpec::GrowthArrow(GrowthArrowMarkSpec {
                start_index: 1,
                end_index: 1,
                start_series_index: Some(0),
                end_series_index: Some(2),
                start_value: 40.0,
                end_value: 90.0,
                label: "+50".to_owned(),
                color: None,
                style: GrowthArrowStyle::Pill,
            })
        );
        assert_eq!(serde_json::to_value(&parsed_series).unwrap(), with_series);

        for bad in [
            json!({ "type": "growthArrow", "start_index": 0, "endIndex": 1, "startValue": 1.0, "endValue": 2.0, "label": "+100%" }),
            json!({ "type": "growthArrow", "startIndex": 0, "end_index": 1, "startValue": 1.0, "endValue": 2.0, "label": "+100%" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "start_series_index": 0, "startValue": 1.0, "endValue": 2.0, "label": "+100%" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "end_series_index": 0, "startValue": 1.0, "endValue": 2.0, "label": "+100%" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startSeriesIndex": -1, "startValue": 1.0, "endValue": 2.0, "label": "+100%" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "seriesIndex": 0, "startValue": 1.0, "endValue": 2.0, "label": "+100%" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "start_value": 1.0, "endValue": 2.0, "label": "+100%" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 1.0, "end_value": 2.0, "label": "+100%" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 1.0, "endValue": 2.0, "label": "+100%", "labelPlacement": "legend" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 1.0, "endValue": 2.0, "label": "+100%", "lineStyle": "dashed" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 1.0, "endValue": 2.0, "label": "+100%", "extra": true }),
            json!({ "type": "growthArrow", "startIndex": -1, "endIndex": 1, "startValue": 1.0, "endValue": 2.0, "label": "+100%" }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 1.0, "endValue": 2.0 }),
        ] {
            assert!(
                serde_json::from_value::<ChartMarkSpec>(bad.clone()).is_err(),
                "expected ChartMarkSpec::GrowthArrow rejection for {bad}"
            );
        }

        assert!(
            serde_json::from_value::<GrowthArrowMarkSpec>(json!({
                "startIndex": 0,
                "endIndex": 1,
                "startValue": 1.0,
                "endValue": 2.0,
                "label": "+1",
                "unknown": 1
            }))
            .is_err()
        );
    }

    #[test]
    fn c07_scenario_1_line_overlay_mark_serde_roundtrip_and_strict_fields() {
        use super::{LineOverlayAxisSpec, LineOverlayMarkSpec};

        // Full secondary variant round-trips with canonical camelCase keys.
        let full_secondary = json!({
            "type": "lineOverlay",
            "values": [0.22, null, 0.28, 0.31],
            "axis": {
                "type": "secondary",
                "axisLabel": "EBITDA Margin (%)",
                "valueFmt": "{:.0%}",
                "yLim": { "min": 0.0, "max": 0.5 },
                "domainMode": "zeroAnchored"
            },
            "label": "EBITDA Margin",
            "color": "accent",
            "lineStyle": "dashed",
            "marker": "diamond",
            "showValues": true
        });
        let parsed_sec: ChartMarkSpec = serde_json::from_value(full_secondary.clone()).unwrap();
        assert_eq!(
            parsed_sec,
            ChartMarkSpec::LineOverlay(LineOverlayMarkSpec {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(0.22), None, Some(0.28), Some(0.31)],
                axis: LineOverlayAxisSpec::Secondary {
                    axis_label: Some("EBITDA Margin (%)".to_owned()),
                    value_fmt: Some("{:.0%}".to_owned()),
                    y_lim: Some(AxisLimitsSpec { min: 0.0, max: 0.5 }),
                    domain_mode: Some(ValueDomainMode::ZeroAnchored),
                },
                label: Some("EBITDA Margin".to_owned()),
                color: Some("accent".to_owned()),
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::Diamond,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
                show_values: true,
            })
        );
        assert_eq!(serde_json::to_value(&parsed_sec).unwrap(), full_secondary);

        // Minimal primary variant omits default `marker: auto`, `showValues: false`, and None fields.
        let min_primary: ChartMarkSpec = serde_json::from_value(json!({
            "type": "lineOverlay",
            "values": [10.0, null, 30.0],
            "axis": { "type": "primary" }
        }))
        .unwrap();
        assert_eq!(
            min_primary,
            ChartMarkSpec::LineOverlay(LineOverlayMarkSpec {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(10.0), None, Some(30.0)],
                axis: LineOverlayAxisSpec::Primary {},
                label: None,
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
                show_values: false,
            })
        );
        let ser_primary = serde_json::to_string(&min_primary).unwrap();
        assert_eq!(
            ser_primary,
            r#"{"type":"lineOverlay","values":[10.0,null,30.0],"axis":{"type":"primary"}}"#
        );
        assert_eq!(
            serde_json::from_str::<ChartMarkSpec>(&ser_primary).unwrap(),
            min_primary
        );

        // Minimal secondary variant omits optional fields cleanly.
        let min_sec: ChartMarkSpec = serde_json::from_value(json!({
            "type": "lineOverlay",
            "values": [0.2],
            "axis": { "type": "secondary" }
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_string(&min_sec).unwrap(),
            r#"{"type":"lineOverlay","values":[0.2],"axis":{"type":"secondary"}}"#
        );

        // Explicit defaults `marker: "auto"` and `showValues: false` omit cleanly on serialize.
        let explicit_defaults: ChartMarkSpec = serde_json::from_value(json!({
            "type": "lineOverlay",
            "values": [1.0],
            "axis": { "type": "primary" },
            "marker": "auto",
            "showValues": false
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_string(&explicit_defaults).unwrap(),
            r#"{"type":"lineOverlay","values":[1.0],"axis":{"type":"primary"}}"#
        );

        // Strict rejections: extra keys on primary/secondary/mark, snake_case fields, missing axis,
        // forbidden labelPlacement, unknown axis type.
        for bad in [
            json!({ "type": "lineOverlay", "values": [1.0] }),
            json!({ "type": "lineOverlay", "axis": { "type": "primary" } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": "primary" }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "tertiary" } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "primary", "yLim": { "min": 0.0, "max": 1.0 } } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "primary", "axisLabel": "X" } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "primary", "valueFmt": "{:.0%}" } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "primary", "domainMode": "autoFit" } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "secondary", "axis_label": "X" } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "secondary", "value_fmt": "{:.0%}" } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "secondary", "y_lim": { "min": 0.0, "max": 1.0 } } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "secondary", "domain_mode": "autoFit" } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "secondary", "extra": 1 } }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "primary" }, "show_values": true }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "primary" }, "line_style": "dashed" }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "primary" }, "labelPlacement": "legend" }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "primary" }, "extra": true }),
        ] {
            assert!(
                serde_json::from_value::<ChartMarkSpec>(bad.clone()).is_err(),
                "expected ChartMarkSpec::LineOverlay rejection for {bad}"
            );
        }

        assert!(
            serde_json::from_value::<LineOverlayMarkSpec>(json!({
                "values": [1.0],
                "axis": { "type": "primary" },
                "unknown": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<LineOverlayAxisSpec>(json!({
                "type": "primary",
                "unknown": 1
            }))
            .is_err()
        );
    }

    #[test]
    fn c08_scenario_1_scatter_bubble_and_xy_marks_round_trip_and_reject_invalid_schema() {
        use crate::spec::{
            BubblePointSpec, BubbleSeriesSpec, BubbleSizeLegendLoc, BubbleSpec, MARKER_SHAPE_CYCLE,
            MarkLabelPlacement, ScatterPointSpec, ScatterSeriesSpec, ScatterSpec, XyAxis,
            XyBandMarkSpec, XyBandSpanSpec, XyCalloutMarkSpec, XyChartMarkSpec,
            XyPointMarkerMarkSpec, XyReferenceLineMarkSpec, resolve_marker_cycle,
        };

        // Shared 6-shape cycle parity with SeriesMarker::Auto.
        assert_eq!(MARKER_SHAPE_CYCLE.len(), 6);
        for idx in 0..12 {
            assert_eq!(
                SeriesMarker::Auto.resolve(idx),
                Some(resolve_marker_cycle(idx))
            );
        }

        let full_scatter_json = json!({
            "type": "scatter",
            "series": [
                {
                    "name": "Alpha",
                    "points": [
                        { "x": -10.5, "y": 20.0, "label": "A1" },
                        { "x": 15.0, "y": 42.5 }
                    ],
                    "color": "accent",
                    "shape": "diamond"
                }
            ],
            "xAxisLabel": "Risk (%)",
            "yAxisLabel": "Return (%)",
            "xValueFmt": "{:.1f}%",
            "yValueFmt": "{:.1f}%",
            "xLim": { "min": -20.0, "max": 30.0 },
            "yLim": { "min": 0.0, "max": 50.0 },
            "xDomainMode": "autoFit",
            "yDomainMode": "zeroAnchored",
            "legendLoc": "bottom",
            "legendNcol": 2,
            "marks": [
                {
                    "type": "referenceLine",
                    "axis": "x",
                    "value": 0.0,
                    "label": "Zero X",
                    "labelPlacement": "inline",
                    "color": "ink",
                    "lineStyle": "dashed"
                },
                {
                    "type": "band",
                    "span": { "type": "y", "start": 10.0, "end": 30.0 },
                    "label": "Target Zone",
                    "labelPlacement": "legend",
                    "color": "#2563eb",
                    "opacity": 0.15,
                    "edgeStyle": "dotted"
                },
                {
                    "type": "pointMarker",
                    "x": 5.0,
                    "y": 25.0,
                    "shape": "triangleUp",
                    "label": "Benchmark",
                    "labelPlacement": "inline",
                    "color": "accent"
                },
                {
                    "type": "callout",
                    "x": 15.0,
                    "y": 42.5,
                    "text": "Outlier",
                    "color": "ink"
                }
            ]
        });
        let parsed_scatter: ChartSpec = serde_json::from_value(full_scatter_json).unwrap();
        let ChartSpec::Scatter(ref sc) = parsed_scatter else {
            panic!("expected ChartSpec::Scatter");
        };
        assert_eq!(
            sc,
            &ScatterSpec {
                series: vec![ScatterSeriesSpec {
                    name: "Alpha".to_owned(),
                    points: vec![
                        ScatterPointSpec {
                            x: -10.5,
                            y: 20.0,
                            label: Some("A1".to_owned()),
                        },
                        ScatterPointSpec {
                            x: 15.0,
                            y: 42.5,
                            label: None,
                        },
                    ],
                    color: Some("accent".to_owned()),
                    shape: Some(ChartMarkerShape::Diamond),
                }],
                x_axis_label: Some("Risk (%)".to_owned()),
                y_axis_label: Some("Return (%)".to_owned()),
                x_value_fmt: Some("{:.1f}%".to_owned()),
                y_value_fmt: Some("{:.1f}%".to_owned()),
                x_lim: Some(AxisLimitsSpec {
                    min: -20.0,
                    max: 30.0,
                }),
                y_lim: Some(AxisLimitsSpec {
                    min: 0.0,
                    max: 50.0,
                }),
                x_domain_mode: Some(ValueDomainMode::AutoFit),
                y_domain_mode: Some(ValueDomainMode::ZeroAnchored),
                x_scale: crate::spec::NumericScaleKind::Linear,
                y_scale: crate::spec::NumericScaleKind::Linear,
                legend_loc: Some(ChartLegendLoc::Bottom),
                legend_ncol: Some(2),
                x_axis: crate::spec::ChartVisibility::Visible,
                y_axis: crate::spec::ChartVisibility::Visible,
                gridlines: crate::spec::XyGridlinesMode::Both,
                x_spine: crate::spec::ChartVisibility::Visible,
                y_spine: crate::spec::ChartVisibility::Visible,
                zero_baseline: crate::spec::XyZeroBaselineMode::Both,
                tick_marks: crate::spec::XyTickMarksMode::None,
                x_axis_position: crate::spec::XAxisPosition::Bottom,
                tick_units: crate::spec::TickUnitMode::All,
                marks: vec![
                    XyChartMarkSpec::ReferenceLine(XyReferenceLineMarkSpec {
                        axis: XyAxis::X,
                        value: 0.0,
                        label: Some("Zero X".to_owned()),
                        label_placement: Some(MarkLabelPlacement::Inline),
                        color: Some("ink".to_owned()),
                        line_style: Some(StrokeStyle::Dashed),
                    }),
                    XyChartMarkSpec::Band(XyBandMarkSpec {
                        span: XyBandSpanSpec::Y {
                            start: 10.0,
                            end: 30.0,
                        },
                        label: Some("Target Zone".to_owned()),
                        label_placement: Some(MarkLabelPlacement::Legend),
                        color: Some("#2563eb".to_owned()),
                        opacity: Some(0.15),
                        edge_style: Some(StrokeStyle::Dotted),
                    }),
                    XyChartMarkSpec::PointMarker(XyPointMarkerMarkSpec {
                        x: 5.0,
                        y: 25.0,
                        shape: Some(ChartMarkerShape::TriangleUp),
                        label: Some("Benchmark".to_owned()),
                        label_placement: Some(MarkLabelPlacement::Inline),
                        color: Some("accent".to_owned()),
                    }),
                    XyChartMarkSpec::Callout(XyCalloutMarkSpec {
                        x: 15.0,
                        y: 42.5,
                        text: "Outlier".to_owned(),
                        color: Some("ink".to_owned()),
                        style: CalloutStyle::Card,
                        leader_style: CalloutLeaderStyle::Straight,
                        pointer: CalloutPointer::None,
                    }),
                ],
            }
        );
        let ser_scatter = serde_json::to_string(&parsed_scatter).unwrap();
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_scatter).unwrap(),
            parsed_scatter
        );

        let min_scatter: ChartSpec = serde_json::from_value(json!({
            "type": "scatter",
            "series": [{ "name": "S", "points": [{ "x": 1.0, "y": 2.0 }] }]
        }))
        .unwrap();
        let ser_min_scatter = serde_json::to_string(&min_scatter).unwrap();
        assert_eq!(
            ser_min_scatter,
            r#"{"type":"scatter","series":[{"name":"S","points":[{"x":1.0,"y":2.0}]}]}"#
        );
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_min_scatter).unwrap(),
            min_scatter
        );

        let full_bubble_json = json!({
            "type": "bubble",
            "series": [
                {
                    "name": "EMEA",
                    "points": [
                        { "x": 12.0, "y": 18.0, "size": 100.0, "label": "DE" },
                        { "x": 8.0, "y": 11.0, "size": 25.0 }
                    ],
                    "color": "#10b981"
                }
            ],
            "xAxisLabel": "Growth",
            "yAxisLabel": "Margin",
            "xValueFmt": "{:.0%}",
            "yValueFmt": "{:.0%}",
            "xLim": { "min": 0.0, "max": 20.0 },
            "yLim": { "min": 0.0, "max": 25.0 },
            "xDomainMode": "zeroAnchored",
            "yDomainMode": "autoFit",
            "sizeLabel": "Revenue",
            "sizeFmt": "${:,.0f}M",
            "sizeMax": 200.0,
            "sizeLegendLoc": "top",
            "fillOpacity": 0.65,
            "legendLoc": "upperRight",
            "legendNcol": 1,
            "marks": [
                { "type": "referenceLine", "axis": "y", "value": 15.0 },
                { "type": "band", "span": { "type": "x", "start": 5.0, "end": 15.0 } }
            ]
        });
        let parsed_bubble: ChartSpec = serde_json::from_value(full_bubble_json).unwrap();
        let ChartSpec::Bubble(ref bb) = parsed_bubble else {
            panic!("expected ChartSpec::Bubble");
        };
        assert_eq!(
            bb,
            &BubbleSpec {
                size_legend_style: None,
                series: vec![BubbleSeriesSpec {
                    name: "EMEA".to_owned(),
                    points: vec![
                        BubblePointSpec {
                            x: 12.0,
                            y: 18.0,
                            size: 100.0,
                            label: Some("DE".to_owned()),
                        },
                        BubblePointSpec {
                            x: 8.0,
                            y: 11.0,
                            size: 25.0,
                            label: None,
                        },
                    ],
                    color: Some("#10b981".to_owned()),
                }],
                x_axis_label: Some("Growth".to_owned()),
                y_axis_label: Some("Margin".to_owned()),
                x_value_fmt: Some("{:.0%}".to_owned()),
                y_value_fmt: Some("{:.0%}".to_owned()),
                x_lim: Some(AxisLimitsSpec {
                    min: 0.0,
                    max: 20.0,
                }),
                y_lim: Some(AxisLimitsSpec {
                    min: 0.0,
                    max: 25.0,
                }),
                x_domain_mode: Some(ValueDomainMode::ZeroAnchored),
                y_domain_mode: Some(ValueDomainMode::AutoFit),
                x_scale: crate::spec::NumericScaleKind::Linear,
                y_scale: crate::spec::NumericScaleKind::Linear,
                size_label: Some("Revenue".to_owned()),
                size_fmt: Some("${:,.0f}M".to_owned()),
                size_max: Some(200.0),
                size_legend_loc: Some(BubbleSizeLegendLoc::Top),
                fill_opacity: Some(0.65),
                legend_loc: Some(ChartLegendLoc::UpperRight),
                legend_ncol: Some(1),
                x_axis: crate::spec::ChartVisibility::Visible,
                y_axis: crate::spec::ChartVisibility::Visible,
                gridlines: crate::spec::XyGridlinesMode::Both,
                x_spine: crate::spec::ChartVisibility::Visible,
                y_spine: crate::spec::ChartVisibility::Visible,
                zero_baseline: crate::spec::XyZeroBaselineMode::Both,
                tick_marks: crate::spec::XyTickMarksMode::None,
                x_axis_position: crate::spec::XAxisPosition::Bottom,
                tick_units: crate::spec::TickUnitMode::All,
                marks: vec![
                    XyChartMarkSpec::ReferenceLine(XyReferenceLineMarkSpec {
                        axis: XyAxis::Y,
                        value: 15.0,
                        label: None,
                        label_placement: None,
                        color: None,
                        line_style: None,
                    }),
                    XyChartMarkSpec::Band(XyBandMarkSpec {
                        span: XyBandSpanSpec::X {
                            start: 5.0,
                            end: 15.0,
                        },
                        label: None,
                        label_placement: None,
                        color: None,
                        opacity: None,
                        edge_style: None,
                    }),
                ],
            }
        );
        let ser_bubble = serde_json::to_string(&parsed_bubble).unwrap();
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_bubble).unwrap(),
            parsed_bubble
        );

        let min_bubble: ChartSpec = serde_json::from_value(json!({
            "type": "bubble",
            "series": [{ "name": "B", "points": [{ "x": 1.0, "y": 2.0, "size": 3.0 }] }]
        }))
        .unwrap();
        let ser_min_bubble = serde_json::to_string(&min_bubble).unwrap();
        assert_eq!(
            ser_min_bubble,
            r#"{"type":"bubble","series":[{"name":"B","points":[{"x":1.0,"y":2.0,"size":3.0}]}]}"#
        );
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_min_bubble).unwrap(),
            min_bubble
        );

        // Strict rejection: unknown fields, cross-preset fields, shape "none", snake_case, and
        // categorical marks/fields inside XY specs.
        for bad_chart in [
            json!({ "type": "scatter", "series": [], "extra": 1 }),
            json!({ "type": "scatter", "series": [], "sizeMax": 100.0 }),
            json!({ "type": "scatter", "series": [], "sizeFmt": "{:.0f}" }),
            json!({ "type": "scatter", "series": [], "fillOpacity": 0.5 }),
            json!({ "type": "scatter", "series": [{ "name": "S", "points": [{ "x": 1.0, "y": 2.0, "size": 3.0 }] }] }),
            json!({ "type": "scatter", "series": [{ "name": "S", "points": [], "shape": "none" }] }),
            json!({ "type": "scatter", "series": [{ "name": "S", "points": [], "shape": "auto" }] }),
            json!({ "type": "scatter", "series": [{ "name": "S", "points": [], "extra": true }] }),
            json!({ "type": "scatter", "series": [], "x_axis_label": "X" }),
            json!({ "type": "bubble", "series": [], "extra": 1 }),
            json!({ "type": "bubble", "series": [{ "name": "B", "points": [], "shape": "diamond" }] }),
            json!({ "type": "bubble", "series": [{ "name": "B", "points": [{ "x": 1.0, "y": 2.0 }] }] }),
            json!({ "type": "bubble", "series": [{ "name": "B", "points": [{ "x": 1.0, "y": 2.0, "size": 3.0, "extra": 1 }] }] }),
            json!({ "type": "bubble", "series": [], "sizeLegendLoc": "right" }),
            json!({ "type": "bubble", "series": [], "size_max": 10.0 }),
        ] {
            assert!(
                serde_json::from_value::<ChartSpec>(bad_chart.clone()).is_err(),
                "expected ChartSpec rejection for {bad_chart}"
            );
        }

        for bad_mark in [
            json!({ "type": "referenceLine", "value": 10.0 }),
            json!({ "type": "referenceLine", "axis": "z", "value": 10.0 }),
            json!({ "type": "referenceLine", "axis": "x", "value": 10.0, "extra": 1 }),
            json!({ "type": "band", "span": { "type": "category", "startIndex": 0, "endIndex": 1 } }),
            json!({ "type": "band", "span": { "type": "value", "start": 0.0, "end": 1.0 } }),
            json!({ "type": "band", "span": { "type": "x", "start": 0.0, "end": 1.0, "extra": 1 } }),
            json!({ "type": "band", "span": { "type": "y", "start": 0.0, "end": 1.0 }, "extra": 1 }),
            json!({ "type": "pointMarker", "categoryIndex": 0, "value": 10.0 }),
            json!({ "type": "pointMarker", "x": 1.0, "y": 2.0, "extra": 1 }),
            json!({ "type": "callout", "categoryIndex": 0, "value": 10.0, "text": "hi" }),
            json!({ "type": "callout", "x": 1.0, "y": 2.0, "text": "hi", "extra": 1 }),
            json!({ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 1.0, "endValue": 2.0, "label": "+1" }),
            json!({ "type": "lineOverlay", "values": [1.0], "axis": { "type": "primary" } }),
        ] {
            assert!(
                serde_json::from_value::<XyChartMarkSpec>(bad_mark.clone()).is_err(),
                "expected XyChartMarkSpec rejection for {bad_mark}"
            );
        }
    }

    #[test]
    fn c10_scenario_1_pie_and_donut_canonical_serde_round_trip_and_strict_rejections() {
        use crate::spec::{
            DonutSpec, PieLegendLoc, PieSliceSpec, PieSpec, SliceLabelMode, SliceLabelPlacement,
        };

        // Explicit PieSpec with every field set.
        let pie_full_json = json!({
            "type": "pie",
            "slices": [
                { "label": "Equities", "value": 55.0, "color": "accent" },
                { "label": "Fixed Income", "value": 30.0, "color": "#10b981cc" },
                { "label": "Cash", "value": 15.0 }
            ],
            "valueFmt": "${:,.0f}M",
            "percentFmt": "{:.1%}",
            "sliceLabels": "nameAndPercent",
            "labelPlacement": "outside",
            "legendLoc": "bottom",
            "legendNcol": 2
        });
        let parsed_pie: ChartSpec = serde_json::from_value(pie_full_json.clone()).unwrap();
        let ChartSpec::Pie(ref pie) = parsed_pie else {
            panic!("expected ChartSpec::Pie");
        };
        assert_eq!(pie.slices.len(), 3);
        assert_eq!(pie.slices[0].label, "Equities");
        assert_eq!(pie.slices[0].value, 55.0);
        assert_eq!(pie.slices[0].color.as_deref(), Some("accent"));
        assert_eq!(pie.slices[2].color, None);
        assert_eq!(pie.value_fmt.as_deref(), Some("${:,.0f}M"));
        assert_eq!(pie.percent_fmt.as_deref(), Some("{:.1%}"));
        assert_eq!(pie.slice_labels, SliceLabelMode::NameAndPercent);
        assert_eq!(pie.label_placement, SliceLabelPlacement::Outside);
        assert_eq!(pie.legend_loc, Some(PieLegendLoc::Bottom));
        assert_eq!(pie.legend_ncol, Some(2));
        let ser_pie = serde_json::to_string(&parsed_pie).unwrap();
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_pie).unwrap(),
            parsed_pie
        );
        assert_eq!(
            serde_json::from_str::<Value>(&ser_pie).unwrap(),
            pie_full_json
        );

        // Minimal PieSpec omits default `sliceLabels` ("percent") and `labelPlacement` ("auto").
        let pie_min: ChartSpec = serde_json::from_value(json!({
            "type": "pie",
            "slices": [{ "label": "Only", "value": 100.0 }]
        }))
        .unwrap();
        let ChartSpec::Pie(ref pie_min_inner) = pie_min else {
            panic!("expected ChartSpec::Pie");
        };
        assert_eq!(pie_min_inner.slice_labels, SliceLabelMode::Percent);
        assert_eq!(pie_min_inner.label_placement, SliceLabelPlacement::Auto);
        assert_eq!(pie_min_inner.legend_loc, None);
        let ser_pie_min = serde_json::to_string(&pie_min).unwrap();
        assert_eq!(
            ser_pie_min,
            r#"{"type":"pie","slices":[{"label":"Only","value":100.0}]}"#
        );
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_pie_min).unwrap(),
            pie_min
        );

        // Explicit DonutSpec with every field set.
        let donut_full_json = json!({
            "type": "donut",
            "slices": [
                { "label": "Americas", "value": 420.5, "color": "accent" },
                { "label": "EMEA", "value": 280.0 }
            ],
            "innerRadiusRatio": 0.625,
            "centerValue": "$700.5M",
            "centerLabel": "Total ARR",
            "valueFmt": "${:,.1f}M",
            "percentFmt": "{:.0%}",
            "sliceLabels": "nameAndValue",
            "labelPlacement": "inside",
            "legendLoc": "top",
            "legendNcol": 2
        });
        let parsed_donut: ChartSpec = serde_json::from_value(donut_full_json.clone()).unwrap();
        let ChartSpec::Donut(ref donut) = parsed_donut else {
            panic!("expected ChartSpec::Donut");
        };
        assert_eq!(donut.inner_radius_ratio, Some(0.625));
        assert_eq!(donut.center_value.as_deref(), Some("$700.5M"));
        assert_eq!(donut.center_label.as_deref(), Some("Total ARR"));
        assert_eq!(donut.slice_labels, SliceLabelMode::NameAndValue);
        assert_eq!(donut.label_placement, SliceLabelPlacement::Inside);
        assert_eq!(donut.legend_loc, Some(PieLegendLoc::Top));
        let ser_donut = serde_json::to_string(&parsed_donut).unwrap();
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_donut).unwrap(),
            parsed_donut
        );
        assert_eq!(
            serde_json::from_str::<Value>(&ser_donut).unwrap(),
            donut_full_json
        );

        // Minimal DonutSpec omits default `sliceLabels` and `labelPlacement`.
        let donut_min: ChartSpec = serde_json::from_value(json!({
            "type": "donut",
            "slices": [{ "label": "Core", "value": 1.0 }]
        }))
        .unwrap();
        let ser_donut_min = serde_json::to_string(&donut_min).unwrap();
        assert_eq!(
            ser_donut_min,
            r#"{"type":"donut","slices":[{"label":"Core","value":1.0}]}"#
        );
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_donut_min).unwrap(),
            donut_min
        );

        // Every enum variant round-trips in camelCase.
        for (loc, expected) in [
            (PieLegendLoc::Right, "\"right\""),
            (PieLegendLoc::Bottom, "\"bottom\""),
            (PieLegendLoc::Top, "\"top\""),
            (PieLegendLoc::None, "\"none\""),
        ] {
            let s = serde_json::to_string(&loc).unwrap();
            assert_eq!(s, expected);
            assert_eq!(serde_json::from_str::<PieLegendLoc>(&s).unwrap(), loc);
        }
        for (mode, expected) in [
            (SliceLabelMode::Percent, "\"percent\""),
            (SliceLabelMode::Value, "\"value\""),
            (SliceLabelMode::NameAndPercent, "\"nameAndPercent\""),
            (SliceLabelMode::NameAndValue, "\"nameAndValue\""),
            (SliceLabelMode::None, "\"none\""),
        ] {
            let s = serde_json::to_string(&mode).unwrap();
            assert_eq!(s, expected);
            assert_eq!(serde_json::from_str::<SliceLabelMode>(&s).unwrap(), mode);
        }
        for (place, expected) in [
            (SliceLabelPlacement::Auto, "\"auto\""),
            (SliceLabelPlacement::Inside, "\"inside\""),
            (SliceLabelPlacement::Outside, "\"outside\""),
        ] {
            let s = serde_json::to_string(&place).unwrap();
            assert_eq!(s, expected);
            assert_eq!(
                serde_json::from_str::<SliceLabelPlacement>(&s).unwrap(),
                place
            );
        }

        // Strict unknown-field and cross-preset rejections.
        for bad_chart in [
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0 }], "extra": 1 }),
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0 }], "innerRadiusRatio": 0.5 }),
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0 }], "centerValue": "$1M" }),
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0 }], "centerLabel": "Total" }),
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0 }], "marks": [] }),
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0, "extra": true }] }),
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0 }], "legendLoc": "upperRight" }),
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0 }], "legendLoc": "left" }),
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0 }], "slice_labels": "value" }),
            json!({ "type": "donut", "slices": [{ "label": "A", "value": 1.0 }], "extra": 1 }),
            json!({ "type": "donut", "slices": [{ "label": "A", "value": 1.0 }], "marks": [] }),
            json!({ "type": "donut", "slices": [{ "label": "A", "value": 1.0 }], "inner_radius_ratio": 0.5 }),
            json!({ "type": "donut", "slices": [{ "label": "A", "value": 1.0 }], "labelPlacement": "center" }),
        ] {
            assert!(
                serde_json::from_value::<ChartSpec>(bad_chart.clone()).is_err(),
                "expected ChartSpec rejection for {bad_chart}"
            );
        }
        assert!(
            serde_json::from_value::<PieSliceSpec>(json!({ "label": "A", "value": 1.0, "x": 1 }))
                .is_err()
        );
        assert!(serde_json::from_value::<PieSpec>(json!({ "slices": [], "extra": 1 })).is_err());
        assert!(serde_json::from_value::<DonutSpec>(json!({ "slices": [], "extra": 1 })).is_err());
    }

    #[test]
    fn category_line_scenario_1_serde_round_trip_defaults_and_rejections() {
        use crate::spec::{
            CategoryLineMarkSpec, CategoryLinePosition, MarkLabelPlacement, XyChartMarkSpec,
        };

        // Every CategoryLinePosition variant round-trips in camelCase and reports is_default().
        for (pos, expected, is_def) in [
            (CategoryLinePosition::Start, "\"start\"", false),
            (CategoryLinePosition::Center, "\"center\"", true),
            (CategoryLinePosition::End, "\"end\"", false),
        ] {
            assert_eq!(pos.is_default(), is_def);
            let s = serde_json::to_string(&pos).unwrap();
            assert_eq!(s, expected);
            assert_eq!(
                serde_json::from_str::<CategoryLinePosition>(&s).unwrap(),
                pos
            );
        }

        // Omitted position deserializes as Center and omits `"position"` on serialize.
        let omitted: ChartMarkSpec = serde_json::from_value(json!({
            "type": "categoryLine",
            "categoryIndex": 2
        }))
        .unwrap();
        assert_eq!(
            omitted,
            ChartMarkSpec::CategoryLine(CategoryLineMarkSpec {
                category_index: 2,
                position: CategoryLinePosition::Center,
                label: None,
                label_placement: None,
                color: None,
                line_style: None,
            })
        );
        let ser_omitted = serde_json::to_string(&omitted).unwrap();
        assert_eq!(ser_omitted, r#"{"type":"categoryLine","categoryIndex":2}"#);
        assert_eq!(
            serde_json::from_str::<ChartMarkSpec>(&ser_omitted).unwrap(),
            omitted
        );

        // Explicit `"position": "center"` also omits `"position"` on serialize.
        let explicit_center: ChartMarkSpec = serde_json::from_value(json!({
            "type": "categoryLine",
            "categoryIndex": 0,
            "position": "center"
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_string(&explicit_center).unwrap(),
            r#"{"type":"categoryLine","categoryIndex":0}"#
        );

        // Explicit `"start"` and `"end"` with optional fields round-trip verbatim.
        let full_start_json = json!({
            "type": "categoryLine",
            "categoryIndex": 1,
            "position": "start",
            "label": "Launch",
            "labelPlacement": "inline",
            "color": "accent",
            "lineStyle": "dotted"
        });
        let parsed_start: ChartMarkSpec = serde_json::from_value(full_start_json.clone()).unwrap();
        assert_eq!(
            parsed_start,
            ChartMarkSpec::CategoryLine(CategoryLineMarkSpec {
                category_index: 1,
                position: CategoryLinePosition::Start,
                label: Some("Launch".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some("accent".to_owned()),
                line_style: Some(StrokeStyle::Dotted),
            })
        );
        let ser_start = serde_json::to_string(&parsed_start).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&ser_start).unwrap(),
            full_start_json
        );

        let full_end_json = json!({
            "type": "categoryLine",
            "categoryIndex": 3,
            "position": "end",
            "label": "Cutoff",
            "labelPlacement": "legend",
            "color": "#dc2626",
            "lineStyle": "solid"
        });
        let parsed_end: ChartMarkSpec = serde_json::from_value(full_end_json.clone()).unwrap();
        assert_eq!(
            parsed_end,
            ChartMarkSpec::CategoryLine(CategoryLineMarkSpec {
                category_index: 3,
                position: CategoryLinePosition::End,
                label: Some("Cutoff".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: Some("#dc2626".to_owned()),
                line_style: Some(StrokeStyle::Solid),
            })
        );
        let ser_end = serde_json::to_string(&parsed_end).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&ser_end).unwrap(),
            full_end_json
        );

        // Strict rejections: unknown fields, invalid/null position, negative categoryIndex,
        // missing required field, snake_case fields, and disallowed XY union usage.
        for bad in [
            json!({ "type": "categoryLine" }),
            json!({ "type": "categoryLine", "categoryIndex": -1 }),
            json!({ "type": "categoryLine", "categoryIndex": 1.5 }),
            json!({ "type": "categoryLine", "categoryIndex": 0, "position": "middle" }),
            json!({ "type": "categoryLine", "categoryIndex": 0, "position": null }),
            json!({ "type": "categoryLine", "categoryIndex": 0, "extra": true }),
            json!({ "type": "categoryLine", "category_index": 0 }),
            json!({ "type": "categoryLine", "categoryIndex": 0, "label_placement": "legend", "label": "X" }),
            json!({ "type": "categoryLine", "categoryIndex": 0, "line_style": "dashed" }),
            json!({ "type": "categoryLine", "categoryIndex": 0, "value": 10.0 }),
        ] {
            assert!(
                serde_json::from_value::<ChartMarkSpec>(bad.clone()).is_err(),
                "expected ChartMarkSpec::CategoryLine rejection for {bad}"
            );
        }
        assert!(
            serde_json::from_value::<CategoryLineMarkSpec>(json!({
                "categoryIndex": 0,
                "unknown": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<XyChartMarkSpec>(json!({
                "type": "categoryLine",
                "categoryIndex": 0
            }))
            .is_err()
        );
    }

    #[test]
    fn c11_scenario_1_stacked_area_serde_round_trip_defaults_and_rejections() {
        use crate::spec::StackedAreaSpec;

        // 1. Minimal canonical JSON deserializes with defaults (`endLabels = NameAndValue`, `marks = []`)
        //    and omits default/None fields on re-serialize.
        let minimal_json = json!({
            "type": "stackedArea",
            "categories": ["Q1", "Q2", "Q3"],
            "series": [
                { "name": "Core", "values": [40.0, 45.0, 50.0] },
                { "name": "Cloud", "values": [20.0, 28.0, 35.0] }
            ]
        });
        let parsed_min: ChartSpec = serde_json::from_value(minimal_json.clone()).unwrap();
        assert_eq!(
            parsed_min,
            ChartSpec::StackedArea(StackedAreaSpec {
                categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
                series: vec![
                    AreaSeriesSpec {
                        name: "Core".to_owned(),
                        values: vec![40.0, 45.0, 50.0],
                        color: None,
                    },
                    AreaSeriesSpec {
                        name: "Cloud".to_owned(),
                        values: vec![20.0, 28.0, 35.0],
                        color: None,
                    },
                ],
                forecast_start: None,
                axis_label: None,
                value_fmt: None,
                y_lim: None,
                fill_opacity: None,
                stack_mode: StackMode::Absolute,
                end_labels: EndLabelMode::NameAndValue,
                category_tick_step: None,
                legend_loc: None,
                legend_ncol: None,
                value_axis: crate::spec::ChartVisibility::Visible,
                gridlines: crate::spec::ChartVisibility::Visible,
                axis_spine: crate::spec::ChartVisibility::Visible,
                zero_baseline: crate::spec::ChartVisibility::Visible,
                tick_marks: crate::spec::ChartVisibility::Hidden,
                tick_units: crate::spec::TickUnitMode::All,
                marks: Vec::new(),
            })
        );
        let ser_min = serde_json::to_string(&parsed_min).unwrap();
        assert!(!ser_min.contains("stackMode"));
        assert!(!ser_min.contains("categoryTickStep"));
        assert!(!ser_min.contains("endLabels"));
        assert!(!ser_min.contains("marks"));
        assert!(!ser_min.contains("fillOpacity"));
        assert_eq!(
            serde_json::from_str::<Value>(&ser_min).unwrap(),
            minimal_json
        );
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_min).unwrap(),
            parsed_min
        );

        // Explicit default `endLabels: "nameAndValue"` also omits `"endLabels"` on serialize.
        let explicit_default: ChartSpec = serde_json::from_value(json!({
            "type": "stackedArea",
            "categories": ["Q1", "Q2"],
            "series": [{ "name": "Core", "values": [10.0, 20.0] }],
            "endLabels": "nameAndValue"
        }))
        .unwrap();
        assert!(
            !serde_json::to_string(&explicit_default)
                .unwrap()
                .contains("endLabels")
        );

        // 2. Full option set round-trips verbatim (including `endLabels: "none"`, `fillOpacity`, marks).
        let full_json = json!({
            "type": "stackedArea",
            "categories": ["FY23", "FY24", "FY25E", "FY26E"],
            "series": [
                { "name": "Core", "values": [60.0, 65.0, 70.0, 75.0], "color": "accent" },
                { "name": "Cloud", "values": [20.0, 30.0, 45.0, 60.0], "color": "#10b981" }
            ],
            "forecastStart": 2,
            "axisLabel": "ARR ($M)",
            "valueFmt": "${:.0f}M",
            "yLim": { "min": 0.0, "max": 160.0 },
            "fillOpacity": 0.65,
            "endLabels": "none",
            "legendLoc": "top",
            "legendNcol": 2,
            "marks": [
                {
                    "type": "referenceLine",
                    "value": 100.0,
                    "label": "Target",
                    "color": "ink"
                },
                {
                    "type": "callout",
                    "categoryIndex": 3,
                    "value": 135.0,
                    "text": "Scale inflection"
                }
            ]
        });
        let parsed_full: ChartSpec = serde_json::from_value(full_json.clone()).unwrap();
        let ser_full = serde_json::to_string(&parsed_full).unwrap();
        let reparsed_full: ChartSpec = serde_json::from_str(&ser_full).unwrap();
        assert_eq!(reparsed_full, parsed_full);
        assert!(ser_full.contains("\"endLabels\":\"none\""));
        assert!(ser_full.contains("\"fillOpacity\":0.65"));

        // `endLabels: "name"` also round-trips verbatim.
        let name_mode: ChartSpec = serde_json::from_value(json!({
            "type": "stackedArea",
            "categories": ["Q1", "Q2"],
            "series": [{ "name": "Core", "values": [10.0, 20.0] }],
            "endLabels": "name"
        }))
        .unwrap();
        assert!(
            serde_json::to_string(&name_mode)
                .unwrap()
                .contains("\"endLabels\":\"name\"")
        );

        // 2b. `stackMode: "percent"` and `categoryTickStep` round-trip; `stackMode: "absolute"` omits default on re-serialize.
        let pct_json = json!({
            "type": "stackedArea",
            "categories": ["Q1", "Q2", "Q3"],
            "series": [
                { "name": "Core", "values": [40.0, 45.0, 50.0] },
                { "name": "Cloud", "values": [20.0, 28.0, 35.0] }
            ],
            "stackMode": "percent",
            "categoryTickStep": 2
        });
        let parsed_pct: ChartSpec = serde_json::from_value(pct_json).unwrap();
        let ser_pct = serde_json::to_string(&parsed_pct).unwrap();
        assert!(ser_pct.contains("\"stackMode\":\"percent\""));
        assert!(ser_pct.contains("\"categoryTickStep\":2"));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_pct).unwrap(),
            parsed_pct
        );

        let abs_json = json!({
            "type": "stackedArea",
            "categories": ["Q1", "Q2"],
            "series": [{ "name": "A", "values": [1.0, 2.0] }],
            "stackMode": "absolute"
        });
        let parsed_abs: ChartSpec = serde_json::from_value(abs_json).unwrap();
        assert!(
            !serde_json::to_string(&parsed_abs)
                .unwrap()
                .contains("stackMode")
        );

        // 3. Full DocumentSpec round-trip with stackedArea node.
        let mut doc = minimal_document_json();
        doc["pages"][0]["root"] = json!({
            "type": "chart",
            "label": "arr-mix",
            "spec": full_json
        });
        let parsed_doc: DocumentSpec = serde_json::from_value(doc).unwrap();
        let ser_doc = serde_json::to_string(&parsed_doc).unwrap();
        assert_eq!(
            serde_json::from_str::<DocumentSpec>(&ser_doc).unwrap(),
            parsed_doc
        );

        // 4. Strict unknown-field and missing-field rejections.
        for bad in [
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "domainMode": "autoFit" }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "showTotals": true }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "segmentLabels": "fit" }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "showValues": true }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "xLim": { "min": 0.0, "max": 10.0 } }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "stackMode": "relative" }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "stack_mode": "percent" }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "category_tick_step": 2 }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "fill_opacity": 0.5 }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "end_labels": "none" }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0], "marker": "circle" }] }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, null] }] }),
            json!({ "type": "stackedArea", "series": [{ "name": "A", "values": [1.0, 2.0] }] }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"] }),
        ] {
            assert!(
                serde_json::from_value::<ChartSpec>(bad.clone()).is_err(),
                "expected ChartSpec::StackedArea rejection for {bad}"
            );
        }
        assert!(
            serde_json::from_value::<StackedAreaSpec>(json!({
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "A", "values": [1.0, 2.0] }],
                "extra": 1
            }))
            .is_err()
        );
    }

    #[test]
    fn sankey_spec_round_trips_defaults_full_fields_and_rejects_unknown_fields() {
        use crate::spec::{
            SankeyLinkColorMode, SankeyLinkSpec, SankeyNodeLabelMode, SankeyNodeSpec, SankeySpec,
            SankeyStageSpec,
        };

        // 1. Minimal Sankey defaults `nodeLabels` to `nameAndValue` and `linkColorMode` to `source`,
        //    omitting both defaults and all `None` optionals on canonical serialization.
        let minimal_json = json!({
            "type": "sankey",
            "stages": [
                { "nodes": [{ "id": "rev", "label": "Revenue" }] },
                { "nodes": [{ "id": "gp", "label": "Gross Profit" }] }
            ],
            "links": [
                { "source": "rev", "target": "gp", "value": 100.0 }
            ]
        });
        let parsed_min: ChartSpec = serde_json::from_value(minimal_json).unwrap();
        let ChartSpec::Sankey(ref sk) = parsed_min else {
            panic!("expected ChartSpec::Sankey");
        };
        assert_eq!(sk.node_labels, SankeyNodeLabelMode::NameAndValue);
        assert_eq!(sk.link_color_mode, SankeyLinkColorMode::Source);
        assert_eq!(sk.value_fmt, None);
        assert_eq!(sk.percent_fmt, None);
        assert_eq!(sk.fill_opacity, None);
        assert_eq!(sk.stages[0].label, None);
        assert_eq!(sk.stages[0].nodes[0].color, None);
        assert_eq!(sk.stages[0].nodes[0].value, None);
        assert_eq!(sk.links[0].color, None);

        let ser_min = serde_json::to_string(&parsed_min).unwrap();
        assert!(!ser_min.contains("nodeLabels"));
        assert!(!ser_min.contains("linkColorMode"));
        assert!(!ser_min.contains("fillOpacity"));
        assert!(!ser_min.contains("valueFmt"));
        assert!(!ser_min.contains("percentFmt"));
        let reparsed_min: ChartSpec = serde_json::from_str(&ser_min).unwrap();
        assert_eq!(reparsed_min, parsed_min);

        // 2. Full Sankey with all fields, explicit non-default modes, optional node.value & colors.
        let full_json = json!({
            "type": "sankey",
            "stages": [
                {
                    "label": "Sources",
                    "nodes": [
                        { "id": "visitors", "label": "Visitors", "color": "accent", "value": 1000.0 }
                    ]
                },
                {
                    "label": "Conversion",
                    "nodes": [
                        { "id": "signups", "label": "Signups", "color": "#10b981" }
                    ]
                }
            ],
            "links": [
                { "source": "visitors", "target": "signups", "value": 400.0, "color": "#38bdf8cc" }
            ],
            "valueFmt": "{:,.0f}",
            "percentFmt": "{:.1%}",
            "nodeLabels": "nameValueAndPercent",
            "linkColorMode": "target",
            "fillOpacity": 0.45
        });
        let parsed_full: ChartSpec = serde_json::from_value(full_json.clone()).unwrap();
        let ser_full = serde_json::to_string(&parsed_full).unwrap();
        let reparsed_full: ChartSpec = serde_json::from_str(&ser_full).unwrap();
        assert_eq!(reparsed_full, parsed_full);
        assert!(ser_full.contains("\"nodeLabels\":\"nameValueAndPercent\""));
        assert!(ser_full.contains("\"linkColorMode\":\"target\""));
        assert!(ser_full.contains("\"fillOpacity\":0.45"));

        // Verify all enum variants round-trip cleanly.
        for mode_str in [
            "nameAndValue",
            "nameAndPercent",
            "nameValueAndPercent",
            "name",
            "none",
        ] {
            let spec: ChartSpec = serde_json::from_value(json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 1.0 }],
                "nodeLabels": mode_str
            }))
            .unwrap();
            let round =
                serde_json::from_str::<ChartSpec>(&serde_json::to_string(&spec).unwrap()).unwrap();
            assert_eq!(round, spec);
        }
        for color_mode_str in ["source", "target", "neutral"] {
            let spec: ChartSpec = serde_json::from_value(json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 1.0 }],
                "linkColorMode": color_mode_str
            }))
            .unwrap();
            let round =
                serde_json::from_str::<ChartSpec>(&serde_json::to_string(&spec).unwrap()).unwrap();
            assert_eq!(round, spec);
        }

        // 3. Full DocumentSpec round-trip with sankey chart node.
        let mut doc = minimal_document_json();
        doc["pages"][0]["root"] = json!({
            "type": "chart",
            "label": "pnl-flow",
            "spec": full_json
        });
        let parsed_doc: DocumentSpec = serde_json::from_value(doc).unwrap();
        let ser_doc = serde_json::to_string(&parsed_doc).unwrap();
        assert_eq!(
            serde_json::from_str::<DocumentSpec>(&ser_doc).unwrap(),
            parsed_doc
        );

        // 4. Strict unknown-field (`marks`, `legendLoc`, snake_case, extra) and missing-field rejections.
        for bad in [
            json!({ "type": "sankey", "stages": [], "links": [], "marks": [] }),
            json!({ "type": "sankey", "stages": [], "links": [], "legendLoc": "top" }),
            json!({ "type": "sankey", "stages": [], "links": [], "node_labels": "name" }),
            json!({ "type": "sankey", "stages": [], "links": [], "link_color_mode": "neutral" }),
            json!({ "type": "sankey", "stages": [], "links": [], "fill_opacity": 0.3 }),
            json!({ "type": "sankey", "stages": [] }),
            json!({ "type": "sankey", "links": [] }),
        ] {
            assert!(
                serde_json::from_value::<ChartSpec>(bad.clone()).is_err(),
                "expected ChartSpec::Sankey rejection for {bad}"
            );
        }
        assert!(
            serde_json::from_value::<SankeySpec>(json!({ "stages": [], "links": [], "extra": 1 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<SankeyStageSpec>(json!({ "nodes": [], "extra": 1 })).is_err()
        );
        assert!(
            serde_json::from_value::<SankeyNodeSpec>(
                json!({ "id": "a", "label": "A", "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<SankeyLinkSpec>(
                json!({ "source": "a", "target": "b", "value": 1.0, "extra": 1 })
            )
            .is_err()
        );
    }

    #[test]
    fn treemap_and_grouped_treemap_spec_round_trip_defaults_full_and_reject_unknown_fields() {
        use crate::spec::{
            GroupedTreemapSpec, TreemapGroupSpec, TreemapItemSpec, TreemapLabelMode,
            TreemapLegendLoc, TreemapSort, TreemapSpec,
        };

        // 1. Minimal `treemap` defaults `sort: descending`, `tileLabels: nameAndPercent`,
        //    and omits defaults and `None` optionals on canonical serialization.
        let minimal_tm_json = json!({
            "type": "treemap",
            "items": [
                { "label": "Equities", "value": 60.0 },
                { "label": "Bonds", "value": 40.0 }
            ]
        });
        let parsed_min_tm: ChartSpec = serde_json::from_value(minimal_tm_json).unwrap();
        let ChartSpec::Treemap(ref tm) = parsed_min_tm else {
            panic!("expected ChartSpec::Treemap");
        };
        assert_eq!(tm.sort, TreemapSort::Descending);
        assert_eq!(tm.tile_labels, TreemapLabelMode::NameAndPercent);
        assert_eq!(tm.value_fmt, None);
        assert_eq!(tm.percent_fmt, None);
        assert_eq!(tm.legend_loc, None);
        assert_eq!(tm.legend_ncol, None);
        assert_eq!(tm.items[0].color, None);

        let ser_min_tm = serde_json::to_string(&parsed_min_tm).unwrap();
        assert!(!ser_min_tm.contains("sort"));
        assert!(!ser_min_tm.contains("tileLabels"));
        assert!(!ser_min_tm.contains("valueFmt"));
        assert!(!ser_min_tm.contains("percentFmt"));
        assert!(!ser_min_tm.contains("legendLoc"));
        assert!(!ser_min_tm.contains("legendNcol"));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_min_tm).unwrap(),
            parsed_min_tm
        );

        // 2. Full `treemap` with explicit non-default options round-trips verbatim.
        let full_tm_json = json!({
            "type": "treemap",
            "items": [
                { "label": "US Equity", "value": 450.0, "color": "accent" },
                { "label": "Intl Equity", "value": 250.0, "color": "#10b981cc" }
            ],
            "sort": "none",
            "valueFmt": "${:,.0f}M",
            "percentFmt": "{:.1%}",
            "tileLabels": "nameValueAndPercent",
            "legendLoc": "bottom",
            "legendNcol": 2
        });
        let parsed_full_tm: ChartSpec = serde_json::from_value(full_tm_json.clone()).unwrap();
        let ser_full_tm = serde_json::to_string(&parsed_full_tm).unwrap();
        assert!(ser_full_tm.contains("\"sort\":\"none\""));
        assert!(ser_full_tm.contains("\"tileLabels\":\"nameValueAndPercent\""));
        assert!(ser_full_tm.contains("\"legendLoc\":\"bottom\""));
        assert!(ser_full_tm.contains("\"legendNcol\":2"));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_full_tm).unwrap(),
            parsed_full_tm
        );

        // 3. Minimal `groupedTreemap` defaults `sort: descending`, `tileLabels: nameAndPercent`,
        //    `groupLabels: name`, omitting all defaults and `None` optionals on serialization.
        let minimal_gtm_json = json!({
            "type": "groupedTreemap",
            "groups": [
                {
                    "label": "Technology",
                    "items": [
                        { "label": "Cloud", "value": 120.0 },
                        { "label": "Hardware", "value": 80.0 }
                    ]
                }
            ]
        });
        let parsed_min_gtm: ChartSpec = serde_json::from_value(minimal_gtm_json).unwrap();
        let ChartSpec::GroupedTreemap(ref gtm) = parsed_min_gtm else {
            panic!("expected ChartSpec::GroupedTreemap");
        };
        assert_eq!(gtm.sort, TreemapSort::Descending);
        assert_eq!(gtm.tile_labels, TreemapLabelMode::NameAndPercent);
        assert_eq!(gtm.group_labels, TreemapLabelMode::Name);
        assert_eq!(gtm.value_fmt, None);
        assert_eq!(gtm.percent_fmt, None);
        assert_eq!(gtm.legend_loc, None);
        assert_eq!(gtm.legend_ncol, None);
        assert_eq!(gtm.groups[0].color, None);

        let ser_min_gtm = serde_json::to_string(&parsed_min_gtm).unwrap();
        assert!(!ser_min_gtm.contains("sort"));
        assert!(!ser_min_gtm.contains("tileLabels"));
        assert!(!ser_min_gtm.contains("groupLabels"));
        assert!(!ser_min_gtm.contains("valueFmt"));
        assert!(!ser_min_gtm.contains("percentFmt"));
        assert!(!ser_min_gtm.contains("legendLoc"));
        assert!(!ser_min_gtm.contains("legendNcol"));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_min_gtm).unwrap(),
            parsed_min_gtm
        );

        // 4. Full `groupedTreemap` and every enum variant round-trips cleanly.
        let full_gtm_json = json!({
            "type": "groupedTreemap",
            "groups": [
                {
                    "label": "Tech",
                    "color": "accent",
                    "items": [
                        { "label": "Cloud", "value": 240.0 },
                        { "label": "AI", "value": 160.0, "color": "#f59e0b" }
                    ]
                }
            ],
            "sort": "none",
            "valueFmt": "${:.0f}M",
            "percentFmt": "{:.1%}",
            "tileLabels": "nameAndValue",
            "groupLabels": "nameAndPercent",
            "legendLoc": "right",
            "legendNcol": 1
        });
        let parsed_full_gtm: ChartSpec = serde_json::from_value(full_gtm_json.clone()).unwrap();
        let ser_full_gtm = serde_json::to_string(&parsed_full_gtm).unwrap();
        assert!(ser_full_gtm.contains("\"groupLabels\":\"nameAndPercent\""));
        assert!(ser_full_gtm.contains("\"tileLabels\":\"nameAndValue\""));
        assert!(ser_full_gtm.contains("\"legendLoc\":\"right\""));
        assert_eq!(
            serde_json::from_str::<ChartSpec>(&ser_full_gtm).unwrap(),
            parsed_full_gtm
        );

        for mode_str in [
            "nameAndPercent",
            "nameAndValue",
            "nameValueAndPercent",
            "name",
            "none",
        ] {
            let tm_m: ChartSpec = serde_json::from_value(json!({
                "type": "treemap",
                "items": [{ "label": "A", "value": 1.0 }],
                "tileLabels": mode_str
            }))
            .unwrap();
            assert_eq!(
                serde_json::from_str::<ChartSpec>(&serde_json::to_string(&tm_m).unwrap()).unwrap(),
                tm_m
            );
            let gtm_m: ChartSpec = serde_json::from_value(json!({
                "type": "groupedTreemap",
                "groups": [{ "label": "G", "items": [{ "label": "A", "value": 1.0 }] }],
                "groupLabels": mode_str
            }))
            .unwrap();
            assert_eq!(
                serde_json::from_str::<ChartSpec>(&serde_json::to_string(&gtm_m).unwrap()).unwrap(),
                gtm_m
            );
        }
        for (loc_str, expected) in [
            ("top", TreemapLegendLoc::Top),
            ("bottom", TreemapLegendLoc::Bottom),
            ("right", TreemapLegendLoc::Right),
            ("none", TreemapLegendLoc::None),
        ] {
            let spec: ChartSpec = serde_json::from_value(json!({
                "type": "treemap",
                "items": [{ "label": "A", "value": 1.0 }],
                "legendLoc": loc_str
            }))
            .unwrap();
            let ChartSpec::Treemap(ref inner) = spec else {
                panic!("expected treemap");
            };
            assert_eq!(inner.legend_loc, Some(expected));
            assert_eq!(
                serde_json::from_str::<ChartSpec>(&serde_json::to_string(&spec).unwrap()).unwrap(),
                spec
            );
        }

        // 5. Full DocumentSpec round-trip with both treemap and groupedTreemap nodes.
        let mut doc = minimal_document_json();
        doc["pages"][0]["root"] = json!({
            "type": "stack",
            "children": [
                { "node": { "type": "chart", "label": "tm", "spec": full_tm_json } },
                { "node": { "type": "chart", "label": "gtm", "spec": full_gtm_json } }
            ]
        });
        let parsed_doc: DocumentSpec = serde_json::from_value(doc).unwrap();
        let ser_doc = serde_json::to_string(&parsed_doc).unwrap();
        assert_eq!(
            serde_json::from_str::<DocumentSpec>(&ser_doc).unwrap(),
            parsed_doc
        );

        // 6. Strict `deny_unknown_fields`, cross-variant field, snake_case, and missing-field rejections.
        for bad in [
            json!({ "type": "treemap", "items": [{ "label": "A", "value": 1.0 }], "marks": [] }),
            json!({ "type": "treemap", "items": [{ "label": "A", "value": 1.0 }], "groups": [] }),
            json!({ "type": "treemap", "items": [{ "label": "A", "value": 1.0 }], "groupLabels": "name" }),
            json!({ "type": "treemap", "items": [{ "label": "A", "value": 1.0 }], "tile_labels": "name" }),
            json!({ "type": "treemap", "items": [{ "label": "A", "value": 1.0 }], "legendLoc": "upperRight" }),
            json!({ "type": "treemap" }),
            json!({ "type": "groupedTreemap", "groups": [{ "label": "G", "items": [{ "label": "A", "value": 1.0 }] }], "marks": [] }),
            json!({ "type": "groupedTreemap", "groups": [{ "label": "G", "items": [{ "label": "A", "value": 1.0 }] }], "items": [] }),
            json!({ "type": "groupedTreemap", "groups": [{ "label": "G", "items": [{ "label": "A", "value": 1.0 }] }], "group_labels": "none" }),
            json!({ "type": "groupedTreemap", "groups": [{ "label": "G", "items": [{ "label": "A", "value": 1.0 }] }], "legendLoc": "lowerLeft" }),
            json!({ "type": "groupedTreemap" }),
        ] {
            assert!(
                serde_json::from_value::<ChartSpec>(bad.clone()).is_err(),
                "expected treemap ChartSpec rejection for {bad}"
            );
        }
        assert!(serde_json::from_value::<TreemapSpec>(json!({ "items": [], "extra": 1 })).is_err());
        assert!(
            serde_json::from_value::<GroupedTreemapSpec>(json!({ "groups": [], "extra": 1 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<TreemapGroupSpec>(
                json!({ "label": "G", "items": [], "extra": 1 })
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<TreemapItemSpec>(
                json!({ "label": "A", "value": 1.0, "extra": 1 })
            )
            .is_err()
        );
    }

    #[test]
    fn rule_arrowheads_canonical_round_trip_and_strict_deserialization() {
        // Omitted arrows default to `ArrowHead::None` and are omitted on re-serialization.
        let omitted: RuleSpec = serde_json::from_value(json!({
            "direction": "horizontal",
            "weight": 1.5,
            "color": "ink"
        }))
        .unwrap();
        assert_eq!(omitted.start_arrow, ArrowHead::None);
        assert_eq!(omitted.end_arrow, ArrowHead::None);
        let omitted_val = serde_json::to_value(&omitted).unwrap();
        assert!(omitted_val.get("startArrow").is_none());
        assert!(omitted_val.get("endArrow").is_none());

        // Explicit `"none"` resolves to `ArrowHead::None` and is omitted on re-serialization.
        let explicit_none: RuleSpec = serde_json::from_value(json!({
            "direction": "vertical",
            "weight": 1.0,
            "color": "ink",
            "startArrow": "none",
            "endArrow": "none"
        }))
        .unwrap();
        assert_eq!(explicit_none.start_arrow, ArrowHead::None);
        assert_eq!(explicit_none.end_arrow, ArrowHead::None);
        let explicit_none_val = serde_json::to_value(&explicit_none).unwrap();
        assert!(explicit_none_val.get("startArrow").is_none());
        assert!(explicit_none_val.get("endArrow").is_none());

        // `"triangle"` round-trips under camelCase `startArrow`/`endArrow`.
        let both: RuleSpec = serde_json::from_value(json!({
            "direction": "horizontal",
            "weight": 2.0,
            "color": "ink",
            "style": "dashed",
            "startArrow": "triangle",
            "endArrow": "triangle",
            "label": "flow"
        }))
        .unwrap();
        assert_eq!(both.start_arrow, ArrowHead::Triangle);
        assert_eq!(both.end_arrow, ArrowHead::Triangle);
        let both_val = serde_json::to_value(&both).unwrap();
        assert_eq!(both_val["startArrow"], json!("triangle"));
        assert_eq!(both_val["endArrow"], json!("triangle"));
        let reparsed: RuleSpec = serde_json::from_value(both_val).unwrap();
        assert_eq!(reparsed, both);

        // Single-ended arrow omits the inactive side only.
        let end_only: RuleSpec = serde_json::from_value(json!({
            "direction": "horizontal",
            "weight": 1.5,
            "color": "ink",
            "endArrow": "triangle"
        }))
        .unwrap();
        assert_eq!(end_only.start_arrow, ArrowHead::None);
        assert_eq!(end_only.end_arrow, ArrowHead::Triangle);
        let end_only_val = serde_json::to_value(&end_only).unwrap();
        assert!(end_only_val.get("startArrow").is_none());
        assert_eq!(end_only_val["endArrow"], json!("triangle"));

        // Invalid enum values and unknown keys fail strict deserialization.
        for bad in [
            json!({ "direction": "horizontal", "weight": 1.5, "color": "ink", "endArrow": "open" }),
            json!({ "direction": "horizontal", "weight": 1.5, "color": "ink", "startArrow": "Triangle" }),
            json!({ "direction": "horizontal", "weight": 1.5, "color": "ink", "end_arrow": "triangle" }),
            json!({ "direction": "horizontal", "weight": 1.5, "color": "ink", "start_arrow": "triangle" }),
            json!({ "direction": "horizontal", "weight": 1.5, "color": "ink", "arrow": "triangle" }),
        ] {
            assert!(
                serde_json::from_value::<RuleSpec>(bad.clone()).is_err(),
                "expected RuleSpec deserialization error for {bad}"
            );
        }
    }

    #[test]
    fn arrowhead_dimensions_curve_matches_powerpoint_med_scaling() {
        assert!(ArrowHead::None.is_none());
        assert!(!ArrowHead::Triangle.is_none());

        for (weight, expected_len, expected_width) in [
            (0.75_f64, 6.0_f64, 5.6_f64),
            (1.5_f64, 6.0_f64, 5.6_f64),
            (2.0_f64, 6.0_f64, 5.6_f64),
            (3.0_f64, 9.0_f64, 8.4_f64),
            (5.0_f64, 15.0_f64, 14.0_f64),
        ] {
            assert_eq!(ArrowHead::None.dimensions(weight), None);
            let dims = ArrowHead::Triangle.dimensions(weight).unwrap();
            let base = weight.max(2.0);
            assert_eq!(
                dims,
                ArrowDimensions {
                    length: 3.0 * base,
                    width: 2.8 * base,
                },
                "unexpected ArrowDimensions for weight {weight}"
            );
            assert!(
                (dims.length - expected_len).abs() < 1e-12,
                "length mismatch for weight {weight}: got {}, expected {expected_len}",
                dims.length
            );
            assert!(
                (dims.width - expected_width).abs() < 1e-12,
                "width mismatch for weight {weight}: got {}, expected {expected_width}",
                dims.width
            );
        }
    }

    #[test]
    fn scenario_1_diagram_canonical_schema_roundtrip_defaults_and_strict_deserialization() {
        // AnchorId traits and borrowing match other SpecIds.
        let aid = AnchorId::new_unchecked("box-a".to_owned());
        assert_eq!(aid.as_str(), "box-a");
        assert_eq!(<AnchorId as Borrow<str>>::borrow(&aid), "box-a");
        assert_eq!(format!("{aid}"), "box-a");

        // Canonical full document with box.anchor, straight/elbow/corridor edges, labels, and omitted defaults.
        let raw = json!({
            "defaultPageSize": { "width": 600.0, "height": 400.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "surface": "#f8fafc" },
                    "fonts": { "sans": ["Inter"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "diagram",
                    "label": "flow",
                    "child": {
                        "type": "row",
                        "gap": 40.0,
                        "children": [
                            { "node": { "type": "box", "anchor": "a", "width": 80.0, "height": 40.0 } },
                            { "node": { "type": "box", "anchor": "b", "width": 80.0, "height": 40.0 } }
                        ]
                    },
                    "connectors": [
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "right" },
                            "to": { "anchor": "b", "side": "left" },
                            "stroke": { "weight": 1.5, "color": "ink" },
                            "labels": [
                                {
                                    "node": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "sync" }]
                                    }
                                }
                            ]
                        },
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "right", "at": 0.25 },
                            "to": { "anchor": "b", "side": "left", "at": 0.75 },
                            "route": { "type": "elbow", "bend": { "type": "ratio", "value": 0.4 } },
                            "stroke": { "weight": 1.0, "color": "ink", "style": "dashed" },
                            "startArrow": "triangle",
                            "endArrow": "triangle",
                            "labels": [
                                {
                                    "node": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "elbow" }]
                                    },
                                    "at": 0.2,
                                    "segment": 1,
                                    "offset": { "x": 4.0, "y": -6.0 }
                                }
                            ]
                        },
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "right" },
                            "to": { "anchor": "b", "side": "left" },
                            "route": { "type": "elbow", "bend": { "type": "offset", "value": 12.0 } },
                            "stroke": { "weight": 1.0, "color": "ink" }
                        },
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "top" },
                            "to": { "anchor": "b", "side": "top" },
                            "route": { "type": "corridor", "clearance": 18.0 },
                            "stroke": { "weight": 1.25, "color": "ink", "style": "dotted" },
                            "endArrow": "triangle"
                        }
                    ]
                }
            }]
        });

        let doc: DocumentSpec = serde_json::from_value(raw).unwrap();
        let crate::spec::PageEntrySpec::Page(page) = &doc.pages[0];
        let Some(NodeSpec::Diagram(diag)) = &page.root else {
            panic!("expected NodeSpec::Diagram");
        };
        assert_eq!(diag.label.as_deref(), Some("flow"));
        assert_eq!(diag.connectors.len(), 4);

        // Edge 0 hydrated defaults: route = Straight {}, startArrow/endArrow = None, label.at = 0.5.
        let ConnectorSpec::Edge(e0) = &diag.connectors[0] else {
            panic!("expected ConnectorSpec::Edge");
        };
        assert_eq!(e0.route, EdgeRouteSpec::Straight {});
        assert_eq!(e0.start_arrow, ArrowHead::None);
        assert_eq!(e0.end_arrow, ArrowHead::None);
        assert_eq!(e0.from.side, PortSide::Right);
        assert_eq!(e0.from.at, None);
        assert_eq!(e0.labels.len(), 1);
        assert_eq!(e0.labels[0].at, 0.5);
        assert_eq!(e0.labels[0].segment, None);
        assert_eq!(e0.labels[0].offset, None);

        // Edge 1 explicit elbow ratio, arrows, segment, offset.
        let ConnectorSpec::Edge(e1) = &diag.connectors[1] else {
            panic!("expected ConnectorSpec::Edge");
        };
        assert_eq!(
            e1.route,
            EdgeRouteSpec::Elbow {
                bend: Some(ElbowBendSpec::Ratio { value: 0.4 })
            }
        );
        assert_eq!(e1.start_arrow, ArrowHead::Triangle);
        assert_eq!(e1.end_arrow, ArrowHead::Triangle);
        assert_eq!(e1.labels[0].at, 0.2);
        assert_eq!(e1.labels[0].segment, Some(1));
        assert_eq!(e1.labels[0].offset, Some(OffsetSpec { x: 4.0, y: -6.0 }));

        // Edge 2 explicit elbow offset.
        let ConnectorSpec::Edge(e2) = &diag.connectors[2] else {
            panic!("expected ConnectorSpec::Edge");
        };
        assert_eq!(
            e2.route,
            EdgeRouteSpec::Elbow {
                bend: Some(ElbowBendSpec::Offset { value: 12.0 })
            }
        );

        // Edge 3 corridor.
        let ConnectorSpec::Edge(e3) = &diag.connectors[3] else {
            panic!("expected ConnectorSpec::Edge");
        };
        assert_eq!(e3.route, EdgeRouteSpec::Corridor { clearance: 18.0 });
        assert_eq!(e3.start_arrow, ArrowHead::None);
        assert_eq!(e3.end_arrow, ArrowHead::Triangle);

        // Re-serialization round-trip preserves exact equality and omits none arrows / empty labels.
        let serialized = serde_json::to_value(&doc).unwrap();
        let conn0_json = &serialized["pages"][0]["root"]["connectors"][0];
        assert!(conn0_json.get("startArrow").is_none());
        assert!(conn0_json.get("endArrow").is_none());
        let conn2_json = &serialized["pages"][0]["root"]["connectors"][2];
        assert!(conn2_json.get("labels").is_none());
        let reparsed: DocumentSpec = serde_json::from_value(serialized).unwrap();
        assert_eq!(reparsed, doc);

        // Strict deny_unknown_fields across every new diagram/connector/port/route/bend/label/offset struct.
        assert!(
            serde_json::from_value::<PortSpec>(json!({
                "anchor": "a", "side": "left", "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ElbowBendSpec>(json!({
                "type": "ratio", "value": 0.5, "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ElbowBendSpec>(json!({
                "type": "offset", "value": 10.0, "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<EdgeRouteSpec>(json!({
                "type": "straight", "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<EdgeRouteSpec>(json!({
                "type": "elbow", "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<EdgeRouteSpec>(json!({
                "type": "corridor", "clearance": 10.0, "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<OffsetSpec>(json!({
                "x": 1.0, "y": 2.0, "z": 3.0
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ConnectorLabelSpec>(json!({
                "node": { "type": "box" }, "extra": true
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<EdgeConnectorSpec>(json!({
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "extra": true
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ConnectorSpec>(json!({
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "extra": true
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<DiagramSpec>(json!({
                "child": { "type": "box" },
                "connectors": [],
                "extra": true
            }))
            .is_err()
        );
    }

    #[test]
    fn bus_connector_spec_round_trips_defaults_and_rejects_unknown_fields() {
        let minimal_bus = json!({
            "type": "bus",
            "from": { "anchor": "hub", "side": "bottom" },
            "branches": [
                { "to": { "anchor": "b1", "side": "top" } },
                { "to": { "anchor": "b2", "side": "top", "at": 0.25 } }
            ],
            "stroke": { "weight": 1.5, "color": "ink" }
        });
        let parsed_min: ConnectorSpec = serde_json::from_value(minimal_bus).unwrap();
        let ConnectorSpec::Bus(b_min) = &parsed_min else {
            panic!("expected ConnectorSpec::Bus");
        };
        assert_eq!(b_min.from.anchor, "hub");
        assert_eq!(b_min.from.side, PortSide::Bottom);
        assert_eq!(b_min.from.at, None);
        assert_eq!(b_min.branches.len(), 2);
        assert!(b_min.branches[0].labels.is_empty());
        assert_eq!(b_min.branches[1].to.at, Some(0.25));
        assert_eq!(b_min.bend, None);
        assert_eq!(b_min.start_arrow, ArrowHead::None);
        assert_eq!(b_min.end_arrow, ArrowHead::None);
        assert!(b_min.labels.is_empty());

        let ser_min = serde_json::to_value(&parsed_min).unwrap();
        assert_eq!(ser_min["type"], "bus");
        assert!(ser_min.get("bend").is_none());
        assert!(ser_min.get("startArrow").is_none());
        assert!(ser_min.get("endArrow").is_none());
        assert!(ser_min.get("labels").is_none());
        assert!(ser_min["branches"][0].get("labels").is_none());
        let reparsed_min: ConnectorSpec = serde_json::from_value(ser_min).unwrap();
        assert_eq!(reparsed_min, parsed_min);

        let full_bus = json!({
            "type": "bus",
            "from": { "anchor": "hub", "side": "right", "at": 0.5 },
            "branches": [
                {
                    "to": { "anchor": "b1", "side": "left" },
                    "labels": [{
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "B1" }]
                        },
                        "at": 0.0,
                        "segment": 0,
                        "offset": { "x": 2.0, "y": -4.0 }
                    }]
                }
            ],
            "bend": { "type": "offset", "value": 16.0 },
            "stroke": { "weight": 1.25, "color": "ink", "style": "dashed" },
            "startArrow": "triangle",
            "endArrow": "triangle",
            "labels": [{
                "node": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "TRUNK" }]
                },
                "at": 1.0,
                "offset": { "x": 0.0, "y": -8.0 }
            }]
        });
        let parsed_full: ConnectorSpec = serde_json::from_value(full_bus).unwrap();
        let ConnectorSpec::Bus(b_full) = &parsed_full else {
            panic!("expected ConnectorSpec::Bus");
        };
        assert_eq!(b_full.bend, Some(ElbowBendSpec::Offset { value: 16.0 }));
        assert_eq!(b_full.start_arrow, ArrowHead::Triangle);
        assert_eq!(b_full.end_arrow, ArrowHead::Triangle);
        assert_eq!(b_full.labels.len(), 1);
        assert_eq!(b_full.labels[0].at, 1.0);
        assert_eq!(b_full.branches[0].labels.len(), 1);
        assert_eq!(b_full.branches[0].labels[0].at, 0.0);
        assert_eq!(b_full.branches[0].labels[0].segment, Some(0));
        assert_eq!(
            b_full.branches[0].labels[0].offset,
            Some(OffsetSpec { x: 2.0, y: -4.0 })
        );
        let ser_full = serde_json::to_string(&parsed_full).unwrap();
        let reparsed_full: ConnectorSpec = serde_json::from_str(&ser_full).unwrap();
        assert_eq!(reparsed_full, parsed_full);

        // Strict deny_unknown_fields on BusBranchSpec, BusConnectorSpec, and ConnectorSpec::Bus.
        assert!(
            serde_json::from_value::<BusBranchSpec>(json!({
                "to": { "anchor": "b1", "side": "top" },
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<BusConnectorSpec>(json!({
                "from": { "anchor": "hub", "side": "bottom" },
                "branches": [{ "to": { "anchor": "b1", "side": "top" } }],
                "stroke": { "weight": 1.0, "color": "ink" },
                "extra": true
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ConnectorSpec>(json!({
                "type": "bus",
                "from": { "anchor": "hub", "side": "bottom" },
                "branches": [{ "to": { "anchor": "b1", "side": "top" } }],
                "stroke": { "weight": 1.0, "color": "ink" },
                "extra": true
            }))
            .is_err()
        );
        // Unknown field via ingest_json fails with ErrorCode::InvalidJson.
        let mut doc_bad = minimal_document_json();
        doc_bad["pages"][0]["root"] = json!({
            "type": "diagram",
            "child": { "type": "box", "anchor": "hub", "width": 40.0, "height": 20.0 },
            "connectors": [{
                "type": "bus",
                "from": { "anchor": "hub", "side": "bottom" },
                "branches": [{ "to": { "anchor": "hub", "side": "top" }, "extra": 1 }],
                "stroke": { "weight": 1.0, "color": "ink" }
            }]
        });
        let err = crate::compiler::ingest::ingest_json(&doc_bad.to_string()).unwrap_err();
        assert_eq!(err.code(), crate::ErrorCode::InvalidJson);
    }

    #[test]
    fn multi_scenario_lines_gap_mode_serde_defaults_key_order_and_rejections() {
        assert_eq!(LineGapMode::default(), LineGapMode::Break);
        assert!(LineGapMode::Break.is_default());
        assert!(!LineGapMode::Connect.is_default());

        // 1. Omitted `gapMode` defaults to `Break` and omits `"gapMode"` on serialize.
        let omitted: MultiScenarioLinesSpec = serde_json::from_value(json!({
            "categories": ["Q1", "Q2", "Q3"],
            "series": [{ "name": "Base", "values": [10.0, null, 30.0] }]
        }))
        .unwrap();
        assert_eq!(omitted.gap_mode, LineGapMode::Break);
        let omitted_json = serde_json::to_string(&omitted).unwrap();
        assert!(!omitted_json.contains("\"gapMode\""));

        // 2. Explicit `"gapMode": "break"` deserializes to `Break` and omits `"gapMode"` on re-serialize.
        let explicit_break: MultiScenarioLinesSpec = serde_json::from_value(json!({
            "categories": ["Q1", "Q2", "Q3"],
            "series": [{ "name": "Base", "values": [10.0, null, 30.0] }],
            "gapMode": "break"
        }))
        .unwrap();
        assert_eq!(explicit_break, omitted);
        let break_json = serde_json::to_string(&explicit_break).unwrap();
        assert_eq!(break_json, omitted_json);
        assert!(!break_json.contains("\"gapMode\""));

        // 3. Explicit `"gapMode": "connect"` round-trips and serializes immediately before `"endLabels"`.
        let connect: MultiScenarioLinesSpec = serde_json::from_value(json!({
            "categories": ["Q1", "Q2", "Q3"],
            "series": [{ "name": "Base", "values": [10.0, null, 30.0] }],
            "domainMode": "autoFit",
            "gapMode": "connect",
            "endLabels": "name"
        }))
        .unwrap();
        assert_eq!(connect.gap_mode, LineGapMode::Connect);
        let connect_json = serde_json::to_string(&connect).unwrap();
        let reparsed: MultiScenarioLinesSpec = serde_json::from_str(&connect_json).unwrap();
        assert_eq!(reparsed, connect);
        let domain_pos = connect_json.find("\"domainMode\"").unwrap();
        let gap_pos = connect_json.find("\"gapMode\":\"connect\"").unwrap();
        let end_pos = connect_json.find("\"endLabels\":\"name\"").unwrap();
        assert!(domain_pos < gap_pos && gap_pos < end_pos);

        // 4. Invalid `gapMode` values, snake_case `gap_mode`, and `lineOverlay.gapMode` are rejected.
        for bad_spec in [
            json!({
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "Base", "values": [10.0, 20.0] }],
                "gapMode": "bridge"
            }),
            json!({
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "Base", "values": [10.0, 20.0] }],
                "gapMode": "Break"
            }),
            json!({
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "Base", "values": [10.0, 20.0] }],
                "gapMode": true
            }),
            json!({
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "Base", "values": [10.0, 20.0] }],
                "gap_mode": "connect"
            }),
        ] {
            assert!(
                serde_json::from_value::<MultiScenarioLinesSpec>(bad_spec.clone()).is_err(),
                "expected rejection for {bad_spec}"
            );
        }

        assert!(
            serde_json::from_value::<LineOverlayMarkSpec>(json!({
                "values": [10.0, null, 20.0],
                "axis": { "type": "primary" },
                "gapMode": "connect"
            }))
            .is_err()
        );
    }

    #[test]
    fn xy_lines_serde_roundtrip_defaults_and_strict_rejections() {
        use super::{
            XyAxis, XyLinePointSpec, XyLineSeriesSpec, XyLinesSpec, XyReferenceLineMarkSpec,
        };

        let full = json!({
            "type": "xyLines",
            "series": [
                {
                    "name": "Cohort A",
                    "points": [
                        { "x": 0.0, "y": 1.0 },
                        { "x": 4.0, "y": 0.72 },
                        { "x": 13.0, "y": 0.41 },
                        { "x": 19.0, "y": 0.28 }
                    ],
                    "color": "accent",
                    "lineStyle": "dashed",
                    "marker": "diamond"
                }
            ],
            "xAxisLabel": "Lag Months",
            "yAxisLabel": "Retention",
            "xValueFmt": "{:.0f} mo",
            "yValueFmt": "{:.1%}",
            "xLim": { "min": 0.0, "max": 24.0 },
            "yLim": { "min": 0.0, "max": 1.0 },
            "xDomainMode": "zeroAnchored",
            "yDomainMode": "autoFit",
            "endLabels": "name",
            "legendLoc": "top",
            "legendNcol": 2,
            "marks": [
                { "type": "referenceLine", "axis": "x", "value": 12.0, "label": "1Y" }
            ]
        });

        let parsed: ChartSpec = serde_json::from_value(full.clone()).unwrap();
        assert_eq!(
            parsed,
            ChartSpec::XyLines(XyLinesSpec {
                interpolation: crate::spec::LineInterpolation::Linear,
                series: vec![XyLineSeriesSpec {
                    name: "Cohort A".to_owned(),
                    points: vec![
                        XyLinePointSpec { x: 0.0, y: 1.0 },
                        XyLinePointSpec { x: 4.0, y: 0.72 },
                        XyLinePointSpec { x: 13.0, y: 0.41 },
                        XyLinePointSpec { x: 19.0, y: 0.28 },
                    ],
                    color: Some("accent".to_owned()),
                    line_style: Some(StrokeStyle::Dashed),
                    marker: SeriesMarker::Diamond,
                    emphasis: crate::spec::SeriesEmphasis::Secondary,
                    marker_placement: None,
                }],
                x_axis_label: Some("Lag Months".to_owned()),
                y_axis_label: Some("Retention".to_owned()),
                x_value_fmt: Some("{:.0f} mo".to_owned()),
                y_value_fmt: Some("{:.1%}".to_owned()),
                x_lim: Some(AxisLimitsSpec {
                    min: 0.0,
                    max: 24.0
                }),
                y_lim: Some(AxisLimitsSpec { min: 0.0, max: 1.0 }),
                x_domain_mode: Some(ValueDomainMode::ZeroAnchored),
                y_domain_mode: Some(ValueDomainMode::AutoFit),
                x_scale: crate::spec::NumericScaleKind::Linear,
                y_scale: crate::spec::NumericScaleKind::Linear,
                end_labels: EndLabelMode::Name,
                legend_loc: Some(ChartLegendLoc::Top),
                legend_ncol: Some(2),
                x_axis: crate::spec::ChartVisibility::Visible,
                y_axis: crate::spec::ChartVisibility::Visible,
                gridlines: crate::spec::XyGridlinesMode::Both,
                x_spine: crate::spec::ChartVisibility::Visible,
                y_spine: crate::spec::ChartVisibility::Visible,
                zero_baseline: crate::spec::XyZeroBaselineMode::Both,
                tick_marks: crate::spec::XyTickMarksMode::None,
                x_axis_position: crate::spec::XAxisPosition::Bottom,
                tick_units: crate::spec::TickUnitMode::All,
                marks: vec![super::XyChartMarkSpec::ReferenceLine(
                    XyReferenceLineMarkSpec {
                        axis: XyAxis::X,
                        value: 12.0,
                        label: Some("1Y".to_owned()),
                        label_placement: None,
                        color: None,
                        line_style: None,
                    }
                )],
            })
        );
        assert_eq!(serde_json::to_value(&parsed).unwrap(), full);

        // Minimal spec omits default `marker: "auto"`, `endLabels: "nameAndValue"`, and empty `marks`.
        let minimal: ChartSpec = serde_json::from_value(json!({
            "type": "xyLines",
            "series": [{ "name": "Curve", "points": [{ "x": 0.0, "y": 1.0 }] }]
        }))
        .unwrap();
        let minimal_json = serde_json::to_string(&minimal).unwrap();
        assert_eq!(
            minimal_json,
            r#"{"type":"xyLines","series":[{"name":"Curve","points":[{"x":0.0,"y":1.0}]}]}"#
        );

        // Strict rejections: unknown keys on spec/series/point, categorical marks on xyLines, snake_case.
        for bad in [
            json!({ "type": "xyLines", "series": [{ "name": "A", "points": [{ "x": 0.0, "y": 1.0 }] }], "extra": 1 }),
            json!({ "type": "xyLines", "series": [{ "name": "A", "points": [{ "x": 0.0, "y": 1.0 }], "extra": 1 }] }),
            json!({ "type": "xyLines", "series": [{ "name": "A", "points": [{ "x": 0.0, "y": 1.0, "label": "no" }] }] }),
            json!({ "type": "xyLines", "series": [{ "name": "A", "points": [{ "x": 0.0, "y": 1.0 }] }], "end_labels": "none" }),
            json!({ "type": "xyLines", "series": [{ "name": "A", "points": [{ "x": 0.0, "y": 1.0 }] }], "gapMode": "connect" }),
            json!({
                "type": "xyLines",
                "series": [{ "name": "A", "points": [{ "x": 0.0, "y": 1.0 }] }],
                "marks": [{ "type": "categoryLine", "categoryIndex": 0 }]
            }),
            json!({
                "type": "xyLines",
                "series": [{ "name": "A", "points": [{ "x": 0.0, "y": 1.0 }] }],
                "marks": [{ "type": "referenceLine", "value": 0.5 }]
            }),
        ] {
            assert!(
                serde_json::from_value::<ChartSpec>(bad.clone()).is_err(),
                "expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn editorial_2b_xy_numeric_scale_serde_roundtrip_omits_linear_and_rejects_invalid() {
        use crate::spec::NumericScaleKind;

        for (preset, base_series) in [
            (
                "scatter",
                json!([{ "name": "A", "points": [{ "x": 10.0, "y": 100.0 }] }]),
            ),
            (
                "bubble",
                json!([{ "name": "A", "points": [{ "x": 10.0, "y": 100.0, "size": 5.0 }] }]),
            ),
            (
                "xyLines",
                json!([{ "name": "A", "points": [{ "x": 10.0, "y": 100.0 }] }]),
            ),
        ] {
            let log_spec: ChartSpec = serde_json::from_value(json!({
                "type": preset,
                "series": base_series,
                "xScale": "log10",
                "yScale": "log10"
            }))
            .unwrap();
            match &log_spec {
                ChartSpec::Scatter(s) => {
                    assert_eq!(s.x_scale, NumericScaleKind::Log10);
                    assert_eq!(s.y_scale, NumericScaleKind::Log10);
                }
                ChartSpec::Bubble(b) => {
                    assert_eq!(b.x_scale, NumericScaleKind::Log10);
                    assert_eq!(b.y_scale, NumericScaleKind::Log10);
                }
                ChartSpec::XyLines(l) => {
                    assert_eq!(l.x_scale, NumericScaleKind::Log10);
                    assert_eq!(l.y_scale, NumericScaleKind::Log10);
                }
                _ => panic!("unexpected variant"),
            }
            let serialized = serde_json::to_value(&log_spec).unwrap();
            assert_eq!(serialized["xScale"], json!("log10"));
            assert_eq!(serialized["yScale"], json!("log10"));
            assert_eq!(
                serde_json::from_value::<ChartSpec>(serialized).unwrap(),
                log_spec
            );

            // Explicit `"linear"` deserializes cleanly and is omitted on canonical re-serialization.
            let linear_spec: ChartSpec = serde_json::from_value(json!({
                "type": preset,
                "series": base_series,
                "xScale": "linear",
                "yScale": "linear"
            }))
            .unwrap();
            let linear_serialized = serde_json::to_value(&linear_spec).unwrap();
            assert!(linear_serialized.get("xScale").is_none());
            assert!(linear_serialized.get("yScale").is_none());

            // Unsupported scale strings are rejected strictly.
            for bad_scale in ["log", "log2", "symlog", "Log10"] {
                assert!(
                    serde_json::from_value::<ChartSpec>(json!({
                        "type": preset,
                        "series": base_series,
                        "xScale": bad_scale
                    }))
                    .is_err(),
                    "expected rejection for {preset} xScale={bad_scale}"
                );
                assert!(
                    serde_json::from_value::<ChartSpec>(json!({
                        "type": preset,
                        "series": base_series,
                        "yScale": bad_scale
                    }))
                    .is_err(),
                    "expected rejection for {preset} yScale={bad_scale}"
                );
            }
        }

        // Categorical presets reject `xScale` / `yScale` via deny_unknown_fields.
        assert!(
            serde_json::from_value::<ChartSpec>(json!({
                "type": "timelineBars",
                "categories": ["Q1"],
                "values": [10.0],
                "yScale": "log10"
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ChartSpec>(json!({
                "type": "multiScenarioLines",
                "categories": ["Q1"],
                "series": [{ "name": "A", "values": [10.0] }],
                "yScale": "log10"
            }))
            .is_err()
        );
    }

    #[test]
    fn editorial_tier_1a_fields_round_trip_omit_defaults_and_reject_unknown_keys() {
        // 1. Vertical timelineBars with chrome + highlights + lineOverlay emphasis/markerPlacement.
        let tb_full = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2", "Q3"],
            "values": [10.0, 20.0, 30.0],
            "highlights": [
                { "indices": [1], "color": "accent", "label": "Shock" },
                { "indices": [2], "color": "#2563eb" }
            ],
            "showValues": true,
            "valueAxis": "hidden",
            "gridlines": "hidden",
            "axisSpine": "hidden",
            "zeroBaseline": "hidden",
            "tickMarks": "visible",
            "tickUnits": "topOnly",
            "marks": [
                {
                    "type": "lineOverlay",
                    "values": [12.0, 22.0, 28.0],
                    "axis": { "type": "primary" },
                    "emphasis": "primary",
                    "markerPlacement": "endpoints"
                }
            ]
        });
        let parsed_tb: ChartSpec = serde_json::from_value(tb_full.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed_tb).unwrap(), tb_full);

        // Minimal timelineBars omits all default Tier 1a fields.
        let tb_min: ChartSpec = serde_json::from_value(json!({
            "type": "timelineBars",
            "categories": ["Q1"],
            "values": [10.0]
        }))
        .unwrap();
        let tb_min_str = serde_json::to_string(&tb_min).unwrap();
        assert!(!tb_min_str.contains("valueAxis"));
        assert!(!tb_min_str.contains("gridlines"));
        assert!(!tb_min_str.contains("axisSpine"));
        assert!(!tb_min_str.contains("zeroBaseline"));
        assert!(!tb_min_str.contains("tickMarks"));
        assert!(!tb_min_str.contains("tickUnits"));
        assert!(!tb_min_str.contains("highlights"));

        // 2. Horizontal bars with xAxisPosition: "top" and all chrome fields.
        let hb_full = json!({
            "type": "horizontalBars",
            "categories": ["A", "B"],
            "values": [10.0, 20.0],
            "showValues": true,
            "valueAxis": "hidden",
            "gridlines": "hidden",
            "axisSpine": "hidden",
            "zeroBaseline": "hidden",
            "tickMarks": "visible",
            "xAxisPosition": "top",
            "tickUnits": "topOnly"
        });
        let parsed_hb: ChartSpec = serde_json::from_value(hb_full.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed_hb).unwrap(), hb_full);

        // 3. XY lines with all XY chrome fields + series emphasis & markerPlacement.
        let xy_full = json!({
            "type": "xyLines",
            "series": [{
                "name": "Lead",
                "points": [{ "x": 0.0, "y": 1.0 }, { "x": 1.0, "y": 2.0 }],
                "emphasis": "primary",
                "markerPlacement": "last"
            }, {
                "name": "Peer",
                "points": [{ "x": 0.0, "y": 0.5 }, { "x": 1.0, "y": 1.0 }],
                "emphasis": "muted",
                "markerPlacement": "all"
            }],
            "xAxis": "hidden",
            "yAxis": "hidden",
            "gridlines": "horizontal",
            "xSpine": "hidden",
            "ySpine": "hidden",
            "zeroBaseline": "vertical",
            "tickMarks": "both",
            "xAxisPosition": "top",
            "tickUnits": "topOnly"
        });
        let parsed_xy: ChartSpec = serde_json::from_value(xy_full.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed_xy).unwrap(), xy_full);

        // 4. VarianceBridgeStepSpec.color round-trips and omits when None.
        let vb_full = json!({
            "type": "varianceBridge",
            "steps": [
                { "label": "Start", "kind": "total", "value": 100.0 },
                { "label": "FX", "kind": "delta", "value": -12.0, "color": "accent" }
            ],
            "showValues": true
        });
        let parsed_vb: ChartSpec = serde_json::from_value(vb_full.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed_vb).unwrap(), vb_full);

        // 5. Reject xAxisPosition on vertical presets, Cartesian/XY keys on non-Cartesian presets,
        //    and unknown fields on BarHighlightSpec.
        for bad in [
            json!({ "type": "timelineBars", "categories": ["Q1"], "values": [10.0], "xAxisPosition": "top" }),
            json!({ "type": "stackedTimelineBars", "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "xAxisPosition": "top" }),
            json!({ "type": "groupedBars", "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "xAxisPosition": "top" }),
            json!({ "type": "varianceBridge", "steps": [{ "label": "S", "kind": "total", "value": 1.0 }], "xAxisPosition": "top" }),
            json!({ "type": "multiScenarioLines", "categories": ["Q1"], "series": [{ "name": "A", "values": [1.0] }], "xAxisPosition": "top" }),
            json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "A", "values": [1.0, 2.0] }], "xAxisPosition": "top" }),
            json!({ "type": "timelineBars", "categories": ["Q1"], "values": [10.0], "highlights": [{ "indices": [0], "color": "accent", "extra": true }] }),
            json!({ "type": "pie", "slices": [{ "label": "A", "value": 1.0 }], "gridlines": "hidden" }),
            json!({ "type": "donut", "slices": [{ "label": "A", "value": 1.0 }], "valueAxis": "hidden" }),
            json!({ "type": "treemap", "items": [{ "label": "A", "value": 1.0 }], "tickUnits": "topOnly" }),
            json!({ "type": "groupedTreemap", "groups": [{ "label": "G", "items": [{ "label": "A", "value": 1.0 }] }], "axisSpine": "hidden" }),
            json!({ "type": "sankey", "stages": [{ "nodes": [{ "id": "a", "label": "A" }] }, { "nodes": [{ "id": "b", "label": "B" }] }], "links": [{ "source": "a", "target": "b", "value": 1.0 }], "gridlines": "hidden" }),
        ] {
            assert!(
                serde_json::from_value::<ChartSpec>(bad.clone()).is_err(),
                "expected deserialization error for {bad}"
            );
        }
        assert!(
            serde_json::from_value::<BarHighlightSpec>(json!({
                "indices": [0, 2],
                "color": "accent"
            }))
            .is_ok()
        );
        assert!(
            serde_json::from_value::<BarHighlightSpec>(json!({
                "indices": [0],
                "color": "accent",
                "extra": 1
            }))
            .is_err()
        );
    }

    #[test]
    fn editorial_1b_default_serialization_omits_new_fields_and_roundtrips_non_defaults() {
        // 1. Exhaustive default / is_default() checks on every new Increment 2 enum.
        assert_eq!(ValueLabelPlacement::default(), ValueLabelPlacement::Outside);

        assert!(CalloutStyle::Card.is_default());
        assert!(!CalloutStyle::Plain.is_default());

        assert!(CalloutLeaderStyle::Straight.is_default());
        assert!(!CalloutLeaderStyle::Curved.is_default());

        assert!(CalloutPointer::None.is_default());
        assert!(!CalloutPointer::Anchor.is_default());
        assert!(!CalloutPointer::Label.is_default());

        assert!(GrowthArrowStyle::Pill.is_default());
        assert!(!GrowthArrowStyle::Plain.is_default());

        // 2. Minimal default serialization omits all new Increment 2 fields.
        let min_tb: ChartSpec = serde_json::from_value(json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [
                { "type": "callout", "categoryIndex": 0, "value": 10.0, "text": "Note" },
                { "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 10.0, "endValue": 20.0, "label": "+100%" }
            ]
        }))
        .unwrap();
        let min_tb_str = serde_json::to_string(&min_tb).unwrap();
        for omitted in [
            "valueLabelPlacement",
            "valueLabels",
            "totalLabels",
            "valueLabel",
            "\"style\"",
            "leaderStyle",
            "pointer",
        ] {
            assert!(
                !min_tb_str.contains(omitted),
                "default JSON must omit {omitted}, got: {min_tb_str}"
            );
        }

        // 3. Non-default fields round-trip cleanly across all specs & marks.
        let full_tb = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "showValues": true,
            "valueLabelPlacement": "insideEnd",
            "valueLabels": ["$10M\nBase", null],
            "marks": [
                {
                    "type": "callout",
                    "categoryIndex": 1,
                    "value": 20.0,
                    "text": "Peak\nNote",
                    "style": "plain",
                    "leaderStyle": "curved",
                    "pointer": "anchor"
                },
                {
                    "type": "growthArrow",
                    "startIndex": 0,
                    "endIndex": 1,
                    "startValue": 10.0,
                    "endValue": 20.0,
                    "label": "+100%",
                    "style": "plain"
                }
            ]
        });
        let parsed_tb: ChartSpec = serde_json::from_value(full_tb.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed_tb).unwrap(), full_tb);

        let full_stb = json!({
            "type": "stackedTimelineBars",
            "categories": ["Q1", "Q2"],
            "series": [
                { "name": "Core", "values": [60.0, 70.0], "valueLabels": ["60\n(60%)", null] }
            ],
            "showTotals": true,
            "totalLabels": ["60\nTot", null]
        });
        let parsed_stb: ChartSpec = serde_json::from_value(full_stb.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed_stb).unwrap(), full_stb);

        let full_vb = json!({
            "type": "varianceBridge",
            "steps": [
                { "label": "Start", "kind": "total", "value": 100.0, "valueLabel": "$100M" },
                { "label": "FX", "kind": "delta", "value": -10.0, "valueLabel": "-10\n(FX)" }
            ],
            "showValues": true,
            "valueLabelPlacement": "insideCenter"
        });
        let parsed_vb: ChartSpec = serde_json::from_value(full_vb.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed_vb).unwrap(), full_vb);

        let full_xy = json!({
            "type": "scatter",
            "series": [{ "name": "S", "points": [{ "x": 1.0, "y": 2.0 }] }],
            "marks": [{
                "type": "callout",
                "x": 1.0,
                "y": 2.0,
                "text": "Outlier",
                "style": "plain",
                "leaderStyle": "curved",
                "pointer": "label"
            }]
        });
        let parsed_xy: ChartSpec = serde_json::from_value(full_xy.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed_xy).unwrap(), full_xy);

        // 4. StackedArea uses AreaSeriesSpec and rejects valueLabels at serde boundary.
        assert!(
            serde_json::from_value::<ChartSpec>(json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "A", "values": [1.0, 2.0], "valueLabels": ["1", "2"] }]
            }))
            .is_err()
        );
    }
}
