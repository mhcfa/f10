//! Unit tests for `f10_core::charts` against real bundled `Instrument Sans`
//! (`f10-fonts` + `TextShaper`) and mock `FontMeasurer`s.

mod cartesian;
mod football_field;
mod grouped_bars;
mod grouped_horizontal_bars;
mod horizontal_bars;
mod marks;
mod multi_scenario_lines;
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

use std::cell::RefCell;

use f10_fonts::DEFAULT_LATIN_FONTS;

use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
use crate::charts::theme::{ChartCompactThresholds, ChartMinPlotSize};
use crate::charts::{
    CartesianFrameSpec, ChartLegendLoc, ChartMarkerShape, ChartOrientation, ChartPrimitive,
    ChartText, ChartTheme, ChartTypography, ChartTypographyScale, LegendEntry, LegendSwatch,
    TimelineBarsInput, ValueDomainMode,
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
                },
            },
        ],
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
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
        show_values: true,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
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
