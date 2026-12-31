//! Unit tests for `f10_core::charts` against real bundled `Instrument Sans`
//! (`f10-fonts` + `TextShaper`) and mock `FontMeasurer`s.

mod cartesian;
mod editorial_1b;
mod editorial_2a;
mod editorial_2b;
mod football_field;
mod grouped_bars;
mod grouped_horizontal_bars;
mod horizontal_bars;
mod marks;
mod multi_scenario_lines;
mod numeric_provenance;
mod polar;
mod sankey;
mod stacked_area;
mod stacked_horizontal_bars;
mod stacked_timeline_bars;
mod tagging;
mod timeline_bars;
mod treemap;
mod variance_bridge;
mod xy;
mod xy_lines;

use std::cell::RefCell;

use f10_fonts::DEFAULT_LATIN_FONTS;

use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
use crate::charts::theme::{ChartCompactThresholds, ChartLineWidths, ChartMinPlotSize};
use crate::charts::{
    CartesianFrameSpec, ChartLegendLoc, ChartMarkerShape, ChartOrientation, ChartPrimitive,
    ChartText, ChartTheme, ChartTypography, ChartTypographyScale, LegendEntry, LegendLineStroke,
    LegendSwatch, TimelineBarsInput, ValueDomainMode,
};
use crate::fonts::FontSet;
use crate::format::ValueFormatSpec;
use crate::geometry::{Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{FontMeasurer, MeasuredText, TextMeasureStyle, TextShaper, WrappedText};

pub(in crate::charts) fn pt(v: f32) -> Pt {
    Pt::new("test", v).unwrap()
}

pub(in crate::charts) fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r, g, b, a: 255 }
}

pub(in crate::charts) fn bundled_latin_fonts() -> FontSet {
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    fonts
}

pub(in crate::charts) fn sample_theme() -> ChartTheme {
    ChartTheme {
        font_families: vec!["Instrument Sans".to_owned()],
        series: vec![rgb(37, 99, 235), rgb(16, 185, 129), rgb(245, 158, 11)],
        actual_color: rgb(30, 58, 138),
        forecast_color: rgb(147, 197, 253),
        positive_color: rgb(22, 101, 52),
        negative_color: rgb(153, 27, 27),
        muted_bar_color: rgb(161, 161, 161),
        axis_color: rgb(100, 116, 139),
        grid_color: rgb(226, 232, 240),
        label_color: rgb(15, 23, 42),
        muted_label_color: rgb(71, 85, 105),
        forecast_zone_fill: Rgba {
            r: 241,
            g: 245,
            b: 249,
            a: 180,
        },
        legend_card_fill: Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 235,
        },
        legend_card_border: rgb(203, 213, 225),
        callout_fill: rgb(255, 255, 255),
        reference_line_color: rgb(100, 116, 139),
        marker_halo_color: rgb(255, 255, 255),
        compact_thresholds: ChartCompactThresholds {
            narrow_width: pt(300.0),
            short_height: pt(190.0),
        },
        min_plot_size: ChartMinPlotSize {
            width: pt(80.0),
            height: pt(50.0),
        },
        typography: ChartTypography {
            regular: ChartTypographyScale {
                tick_size: pt(8.5),
                axis_label_size: pt(9.0),
                value_size: pt(8.5),
                legend_size: pt(8.5),
            },
            compact: ChartTypographyScale {
                tick_size: pt(7.0),
                axis_label_size: pt(7.5),
                value_size: pt(7.0),
                legend_size: pt(7.0),
            },
        },
        line_widths: ChartLineWidths::default(),
    }
}

fn base_vertical_spec() -> CartesianFrameSpec {
    CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["FY22", "FY23", "FY24E", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        domain_values: vec![120.0, 145.0, 180.0, 215.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: None,
        band_padding: 0.25,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        secondary_axis: None,
        forecast_start: Some(2),
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: vec![
            LegendEntry {
                label: "Actual".to_owned(),
                color: rgb(30, 58, 138),
                swatch: LegendSwatch::Box,
            },
            LegendEntry {
                label: "Forecast".to_owned(),
                color: rgb(147, 197, 253),
                swatch: LegendSwatch::Band { stroke: None },
            },
            LegendEntry {
                label: "Margin".to_owned(),
                color: rgb(16, 185, 129),
                swatch: LegendSwatch::Line {
                    style: StrokeStyle::Dashed,
                    marker: Some(ChartMarkerShape::Diamond),
                    stroke: LegendLineStroke::Emphasis(crate::spec::SeriesEmphasis::Secondary),
                },
            },
        ],
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    }
}

/// Spy wrapper delegating to `TextShaper` while recording `(text, tnum)` queries.
pub(in crate::charts) struct RecordingMeasurer<'a> {
    inner: &'a dyn FontMeasurer,
    pub(in crate::charts) queries: RefCell<Vec<(String, bool)>>,
}

impl<'a> RecordingMeasurer<'a> {
    pub(in crate::charts) fn new(inner: &'a dyn FontMeasurer) -> Self {
        Self {
            inner,
            queries: RefCell::new(Vec::new()),
        }
    }
}

impl FontMeasurer for RecordingMeasurer<'_> {
    fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
        self.queries
            .borrow_mut()
            .push((text.to_owned(), style.tnum));
        self.inner.measure_text(text, style)
    }

    fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
        self.inner.cap_height_pt(style)
    }

    fn wrap_text(&self, text: &str, style: &TextMeasureStyle<'_>, max_width: Pt) -> WrappedText {
        self.queries
            .borrow_mut()
            .push((text.to_owned(), style.tnum));
        self.inner.wrap_text(text, style, max_width)
    }
}

fn base_timeline_bars_input() -> TimelineBarsInput {
    TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY22", "FY23", "FY24E", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![120.0, 145.0, 180.0, 215.0],
        forecast_start: Some(2),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    }
}

fn extract_clipped_bar_rects(
    primitives: &[ChartPrimitive],
    plot_box: Rect,
) -> Vec<(Rect, Option<Rgba>)> {
    let mut out = Vec::new();
    for prim in primitives {
        if let ChartPrimitive::ClipRect { rect, children } = prim
            && *rect == plot_box
        {
            for child in ChartPrimitive::iter_leaves(children) {
                if let ChartPrimitive::Rect {
                    rect: bar_rect,
                    fill,
                    radius,
                    stroke,
                } = child
                {
                    assert_eq!(*radius, Pt::ZERO, "bar rects must be crisp-cornered");
                    assert!(stroke.is_none(), "bar rects must not be stroked");
                    out.push((*bar_rect, *fill));
                }
            }
        }
    }
    out
}

fn clipped_children_for_plot(
    primitives: &[ChartPrimitive],
    plot_box: Rect,
) -> Vec<&ChartPrimitive> {
    primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::ClipRect { rect, children } if *rect == plot_box => {
                Some(ChartPrimitive::iter_leaves(children).collect())
            }
            _ => None,
        })
        .unwrap_or_default()
}

pub(in crate::charts) fn iter_unclipped_leaves(
    primitives: &[ChartPrimitive],
) -> impl Iterator<Item = &ChartPrimitive> {
    let mut leaves = Vec::new();
    collect_unclipped_leaves(primitives, &mut leaves);
    leaves.into_iter()
}

fn collect_unclipped_leaves<'a>(
    primitives: &'a [ChartPrimitive],
    out: &mut Vec<&'a ChartPrimitive>,
) {
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Tagged { children, .. } => collect_unclipped_leaves(children, out),
            ChartPrimitive::ClipRect { .. } => {}
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Text(_) => out.push(primitive),
        }
    }
}

fn measure_chart_text_aabb(
    shaper: &TextShaper<'_>,
    font_families: &[String],
    txt: &ChartText,
) -> Rect {
    let fam_refs: Vec<&str> = font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &txt.content,
        &TextMeasureStyle {
            families: &fam_refs,
            size: txt.size,
            weight: txt.weight,
            italic: txt.italic,
            letter_spacing: Pt::ZERO,
            tnum: txt.tnum,
        },
    );
    chart_text_aabb(
        txt.position,
        txt.anchor,
        txt.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap()
}

#[test]
fn excel_parity_rounding_propagates_to_chart_labels_and_axis_ticks() {
    use crate::charts::{
        ChartViewport, EndLabelMode, FootballFieldInput, FootballFieldMode,
        FootballFieldRangeInput, LineGapMode, LineSeriesInput, MultiScenarioLinesInput,
        SeriesMarker, render_football_field, render_multi_scenario_lines, render_timeline_bars,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. multiScenarioLines: `0.7 + 0.1435` with `{:.1%}` renders `"84.4%"` (not `"84.3%"`).
    let lines = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![LineSeriesInput {
            name: "Share".to_owned(),
            values: vec![Some(0.70), Some(0.7 + 0.1435)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.1%}").unwrap()),
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let lines_out = render_multi_scenario_lines(&lines, vp, &theme, &shaper).unwrap();
    assert!(lines_out.diagnostics.is_empty());
    let line_texts: Vec<&str> = lines_out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        line_texts.iter().any(|t| t.contains("84.4%")),
        "expected `84.4%` in multiScenarioLines text primitives, got {line_texts:?}"
    );
    assert!(
        !line_texts.iter().any(|t| t.contains("84.3%")),
        "unexpected `84.3%` in multiScenarioLines text primitives: {line_texts:?}"
    );

    // 2. timelineBars: `14.35` with `{:+.1f} pp` renders `"+14.4 pp"`.
    let bars_pp = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        values: vec![8.25, 14.35],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:+.1f} pp").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let bars_pp_out = render_timeline_bars(&bars_pp, vp, &theme, &shaper).unwrap();
    assert!(bars_pp_out.diagnostics.is_empty());
    let bars_pp_texts: Vec<&str> = bars_pp_out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        bars_pp_texts.contains(&"+14.4 pp"),
        "expected `+14.4 pp` in timelineBars text primitives, got {bars_pp_texts:?}"
    );
    assert!(
        !bars_pp_texts.contains(&"+14.3 pp"),
        "unexpected `+14.3 pp` in timelineBars text primitives: {bars_pp_texts:?}"
    );

    // 3. timelineBars compact height (< short_height = 190pt -> max_ticks = 5) with yLim [0, 10]
    //    and `{:.0f}` produces step = 2.5 ticks [0, 2.5, 5, 7.5, 10] -> tick `"3"` (not `"2"`).
    let compact_vp = ChartViewport::new(pt(420.0), pt(160.0)).unwrap();
    let bars_tick = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        values: vec![4.0, 8.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 10.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let bars_tick_out = render_timeline_bars(&bars_tick, compact_vp, &theme, &shaper).unwrap();
    assert!(bars_tick_out.diagnostics.is_empty());
    let tick_texts: Vec<&str> = bars_tick_out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        tick_texts.contains(&"3") && tick_texts.contains(&"8"),
        "expected rounded ticks `3` and `8` from step=2.5, got {tick_texts:?}"
    );
    assert!(
        !tick_texts.contains(&"2"),
        "unexpected banker-rounded tick `2` in {tick_texts:?}"
    );

    // 4. footballField: `14.35` with `{:+.1f} pp` renders `"+14.4 pp"`.
    let ff = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![FootballFieldRangeInput {
                label: "Spread".to_owned(),
                low: 8.25,
                high: 14.35,
                midpoint: None,
                color: None,
            }],
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:+.1f} pp").unwrap()),
        x_lim: None,
        domain_mode: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let ff_out = render_football_field(&ff, vp, &theme, &shaper).unwrap();
    assert!(ff_out.diagnostics.is_empty());
    let ff_texts: Vec<&str> = ff_out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        ff_texts.contains(&"+14.4 pp"),
        "expected `+14.4 pp` in footballField text primitives, got {ff_texts:?}"
    );

    // 5. Full Rust `compile()` pipeline parity (mirrors WASM/TS PPTX assertions).
    let pct_val = 0.7_f64 + 0.1435_f64;
    let doc_json = format!(
        r##"{{
            "defaultPageSize": {{ "width": 480, "height": 240 }},
            "defaultTheme": "light",
            "themes": {{
                "light": {{
                    "colors": {{
                        "canvas": "#FFFFFF",
                        "surface": "#F8FAFC",
                        "ink": "#0F172A",
                        "muted": "#475569",
                        "accent": "#1D4ED8",
                        "border": "#CBD5E1"
                    }},
                    "fonts": {{ "sans": ["Instrument Sans"] }},
                    "textStyles": {{
                        "body": {{ "fontRole": "sans", "size": 10, "weight": 400, "leading": 14, "color": "ink" }}
                    }},
                    "tableStyles": {{}},
                    "chart": {{
                        "fontRole": "sans",
                        "series": ["accent", "#0F766E"],
                        "actualColor": "accent",
                        "forecastColor": "#93C5FD",
                        "positiveColor": "#166534",
                        "negativeColor": "#991B1B",
                        "mutedBarColor": "#A1A1A1",
                        "axisColor": "ink",
                        "gridColor": "border",
                        "labelColor": "ink",
                        "mutedLabelColor": "muted",
                        "forecastZoneFill": "surface",
                        "legendCardFill": "canvas",
                        "legendCardBorder": "border",
                        "calloutFill": "canvas",
                        "referenceLineColor": "#DC2626",
                        "markerHaloColor": "canvas",
                        "compactThresholds": {{ "narrowWidth": 260, "shortHeight": 150 }},
                        "minPlotSize": {{ "width": 80, "height": 50 }},
                        "typography": {{
                            "regular": {{ "tickSize": 8.5, "axisLabelSize": 9, "valueSize": 8.5, "legendSize": 8.5 }},
                            "compact": {{ "tickSize": 7, "axisLabelSize": 7.5, "valueSize": 7, "legendSize": 7 }}
                        }}
                    }}
                }}
            }},
            "pages": [
                {{
                    "type": "page",
                    "id": "pct-line",
                    "root": {{
                        "type": "box",
                        "padding": {{ "top": 12, "right": 12, "bottom": 12, "left": 12 }},
                        "child": {{
                            "type": "chart",
                            "spec": {{
                                "type": "multiScenarioLines",
                                "categories": ["Q1", "Q2"],
                                "series": [{{ "name": "Share", "values": [0.7, {pct_val:?}] }}],
                                "valueFmt": "{{:.1%}}",
                                "endLabels": "nameAndValue"
                            }}
                        }}
                    }}
                }},
                {{
                    "type": "page",
                    "id": "pp-bars",
                    "root": {{
                        "type": "box",
                        "padding": {{ "top": 12, "right": 12, "bottom": 12, "left": 12 }},
                        "child": {{
                            "type": "chart",
                            "spec": {{
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2"],
                                "values": [8.25, 14.35],
                                "valueFmt": "{{:+.1f}} pp",
                                "showValues": true
                            }}
                        }}
                    }}
                }},
                {{
                    "type": "page",
                    "id": "half-tick-bars",
                    "root": {{
                        "type": "box",
                        "padding": {{ "top": 12, "right": 12, "bottom": 12, "left": 12 }},
                        "child": {{
                            "type": "box",
                            "width": 420,
                            "height": 140,
                            "child": {{
                                "type": "chart",
                                "spec": {{
                                    "type": "timelineBars",
                                    "categories": ["Q1", "Q2"],
                                    "values": [4.0, 8.0],
                                    "yLim": {{ "min": 0.0, "max": 10.0 }},
                                    "valueFmt": "{{:.0f}}",
                                    "showValues": false
                                }}
                            }}
                        }}
                    }}
                }},
                {{
                    "type": "page",
                    "id": "pp-football",
                    "root": {{
                        "type": "box",
                        "padding": {{ "top": 12, "right": 12, "bottom": 12, "left": 12 }},
                        "child": {{
                            "type": "chart",
                            "spec": {{
                                "type": "footballField",
                                "ranges": [{{ "label": "Spread", "low": 8.25, "high": 14.35 }}],
                                "valueFmt": "{{:+.1f}} pp",
                                "showValues": true
                            }}
                        }}
                    }}
                }}
            ]
        }}"##
    );

    let compiled = crate::compile(&doc_json, &fonts, &crate::ImageAssets::new()).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "expected clean compile, got {:?}",
        compiled.diagnostics()
    );
    #[cfg(feature = "pptx")]
    {
        let pptx = compiled.emit_pptx(&crate::PptxOptions::default()).unwrap();
        let parsed = crate::pptx_inspector::ParsedPptx::parse_and_validate(&pptx).unwrap();
        let slide_texts = |slide_no: usize| -> Vec<String> {
            parsed
                .slide(slide_no)
                .unwrap()
                .descendants_named("a:t")
                .into_iter()
                .map(|el| el.text_content())
                .collect()
        };
        let s1 = slide_texts(1);
        let s2 = slide_texts(2);
        let s3 = slide_texts(3);
        let s4 = slide_texts(4);
        assert!(s1.iter().any(|t| t.contains("84.4%")) && !s1.iter().any(|t| t.contains("84.3%")));
        assert!(s2.iter().any(|t| t == "+14.4 pp") && !s2.iter().any(|t| t == "+14.3 pp"));
        assert!(
            s3.iter().any(|t| t == "3")
                && s3.iter().any(|t| t == "8")
                && !s3.iter().any(|t| t == "2")
        );
        assert!(s4.iter().any(|t| t == "+14.4 pp") && !s4.iter().any(|t| t == "+14.3 pp"));
    }
}
