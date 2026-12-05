//! Integration unit tests for `f10_core::charts` covering Scenarios 4–7 against real bundled
//! `Instrument Sans` (`f10-fonts` + `TextShaper`) and mock `FontMeasurer`s.

use std::cell::RefCell;
use std::num::NonZeroUsize;

use f10_fonts::DEFAULT_LATIN_FONTS;

use crate::charts::marks::{
    Aabb, Segment2D, segment_interior_overlap_length, segment_intersects_aabb, segments_intersect,
};
use crate::charts::multi_scenario_lines::{
    PavLabelInput, clip_segment_to_value_slab, solve_pav_1d,
};
use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
use crate::charts::theme::{ChartCompactThresholds, ChartMinPlotSize};
use crate::charts::{
    BandScale, BarSeriesInput, CalloutMark, CartesianFrameSpec, ChartClipState, ChartDiagnostic,
    ChartError, ChartLegendLoc, ChartMark, ChartMarkerShape, ChartOrientation, ChartPrimitive,
    ChartRenderSpec, ChartTextAnchor, ChartTextBaseline, ChartTheme, ChartTypography,
    ChartTypographyScale, ChartViewport, EndLabelMode, GROUPED_BARS_BAND_PADDING,
    GROUPED_BARS_INNER_FILL_RATIO, GroupedBarsInput, LegendEntry, LegendSwatch, LineSeriesInput,
    LinearScale, MultiScenarioLinesInput, PathCommand, ReferenceLineMark,
    STACKED_TIMELINE_BARS_BAND_PADDING, SeriesMarker, StackedTimelineBarsInput,
    TIMELINE_BARS_BAND_PADDING, TimelineBarsInput, ValueDomainMode, collect_mark_domain_values,
    render_cartesian_frame, render_cartesian_frame_with, render_chart, render_grouped_bars,
    render_multi_scenario_lines, render_stacked_timeline_bars, render_timeline_bars,
    solve_plot_box, solve_value_domain,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::fonts::FontSet;
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{
    FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, TextShaper,
    format_missing_glyphs_message,
};

fn pt(v: f32) -> Pt {
    Pt::new("test", v).unwrap()
}

fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r, g, b, a: 255 }
}

fn bundled_latin_fonts() -> FontSet {
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    fonts
}

fn sample_theme() -> ChartTheme {
    ChartTheme {
        font_families: vec!["Instrument Sans".to_owned()],
        series: vec![rgb(37, 99, 235), rgb(16, 185, 129), rgb(245, 158, 11)],
        actual_color: rgb(30, 58, 138),
        forecast_color: rgb(147, 197, 253),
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
        forecast_start: Some(2),
        legend_entries: vec![
            LegendEntry {
                label: "Actual".to_owned(),
                color: rgb(30, 58, 138),
                swatch: LegendSwatch::Box,
            },
            LegendEntry {
                label: "Forecast".to_owned(),
                color: rgb(147, 197, 253),
                swatch: LegendSwatch::Band,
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
        right_pad: Pt::ZERO,
    }
}

/// Spy wrapper delegating to `TextShaper` while recording `(text, tnum)` queries.
struct RecordingMeasurer<'a> {
    inner: &'a dyn FontMeasurer,
    queries: RefCell<Vec<(String, bool)>>,
}

impl<'a> RecordingMeasurer<'a> {
    fn new(inner: &'a dyn FontMeasurer) -> Self {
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
}

#[test]
fn scenario_4_vertical_and_horizontal_plot_box_tnum_forecast_cliprect_legends_and_determinism() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let recorder = RecordingMeasurer::new(&shaper);
    let theme = sample_theme();
    let viewport = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. Vertical spec with Top legend, forecast zone, and callback primitives.
    let spec = base_vertical_spec();
    let solved = solve_plot_box(&spec, viewport, &theme, &recorder).unwrap();
    assert!(!solved.too_small);
    assert!(!solved.resolved_viewport.is_compact);
    assert_eq!(solved.legend_loc, ChartLegendLoc::Top);
    assert_eq!(solved.legend_card_box, None);

    // Every numeric value tick must be measured with `tnum: true`.
    let queries = recorder.queries.borrow();
    for tick_label in &solved.formatted_ticks {
        assert!(
            queries
                .iter()
                .any(|(text, tnum)| text == tick_label && *tnum),
            "expected tick `{tick_label}` measured with tnum=true"
        );
    }
    drop(queries);

    // Verify exact FontMeasurer tick width drives plot_box.x (pad_outer=6 + max_tick_w + tick_gap=6).
    let families = ["Instrument Sans"];
    let tick_style = TextMeasureStyle {
        families: &families,
        size: theme.typography.regular.tick_size,
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let expected_max_tick_w = solved
        .formatted_ticks
        .iter()
        .map(|t| f64::from(shaper.measure_text(t, &tick_style).width.get()))
        .fold(0.0_f64, f64::max);
    assert!(
        (f64::from(solved.plot_box.x().get()) - (6.0 + expected_max_tick_w + 6.0)).abs() < 1e-4
    );

    // Increasing `right_pad` shrinks plot_box.width deterministically by exact right_pad.
    let mut padded_spec = spec.clone();
    padded_spec.right_pad = pt(36.0);
    let solved_padded = solve_plot_box(&padded_spec, viewport, &theme, &shaper).unwrap();
    assert!(
        ((solved.raw_plot_width - solved_padded.raw_plot_width) - 36.0).abs() < 1e-9,
        "plot width must shrink by exact right_pad"
    );

    // Wider formatted ticks shrink plot_box.width deterministically (no 0.26*width cap).
    let mut wider_ticks_spec = spec.clone();
    wider_ticks_spec.value_fmt = Some(ValueFormatSpec::parse("USD {:,.2f} Million").unwrap());
    let solved_wider = solve_plot_box(&wider_ticks_spec, viewport, &theme, &shaper).unwrap();
    assert!(solved_wider.plot_box.x() > solved.plot_box.x());
    assert!(solved_wider.plot_box.width() < solved.plot_box.width());

    // Bottom legend also sets legend_card_box = None.
    let mut bottom_spec = spec.clone();
    bottom_spec.legend_loc = Some(ChartLegendLoc::Bottom);
    let solved_bottom = solve_plot_box(&bottom_spec, viewport, &theme, &shaper).unwrap();
    assert_eq!(solved_bottom.legend_loc, ChartLegendLoc::Bottom);
    assert_eq!(solved_bottom.legend_card_box, None);

    // Corner legend (UpperRight) populates legend_card_box inside plot_box and leaves top margin larger.
    let mut corner_spec = spec.clone();
    corner_spec.legend_loc = Some(ChartLegendLoc::UpperRight);
    let solved_corner = solve_plot_box(&corner_spec, viewport, &theme, &shaper).unwrap();
    assert_eq!(solved_corner.legend_loc, ChartLegendLoc::UpperRight);
    let card = solved_corner
        .legend_card_box
        .expect("UpperRight legend must populate legend_card_box");
    assert!(card.x() >= solved_corner.plot_box.x());
    assert!(card.y() >= solved_corner.plot_box.y());
    assert!(solved_corner.plot_box.height() > solved.plot_box.height());

    // Render with callback pushing both clipped and unclipped primitives; verify z-order & ClipRect.
    let render_once = || {
        render_cartesian_frame_with(&corner_spec, viewport, &theme, &shaper, |ctx| {
            assert_eq!(ctx.legend_card_box, Some(card));
            let bar_x = ctx.category_scale.start(0).unwrap();
            let bar_w = ctx.category_scale.band_width();
            let y0 = ctx.value_scale.map(0.0)?;
            let y1 = ctx.value_scale.map(120.0)?;
            ctx.clipped_primitives.push(ChartPrimitive::Rect {
                rect: Rect::new(
                    bar_x,
                    y1,
                    bar_w,
                    Pt::non_negative("h", y0.get() - y1.get())?,
                )?,
                radius: Pt::ZERO,
                fill: Some(ctx.theme.actual_color),
                stroke: None,
            });
            ctx.unclipped_primitives.push(ChartPrimitive::Circle {
                center: Point {
                    x: ctx.category_scale.center(3).unwrap(),
                    y: ctx.value_scale.map(215.0)?,
                },
                radius: pt(3.0),
                fill: Some(ctx.theme.forecast_color),
                stroke: None,
            });
            Ok(())
        })
        .unwrap()
    };

    let out_a = render_once();
    let out_b = render_once();
    assert_eq!(out_a, out_b, "identical inputs must produce == ChartOutput");
    assert!(out_a.diagnostics.is_empty());
    assert_eq!(out_a.scene.font_families, theme.font_families);

    // First primitive must be forecast zone starting at exact `category_scale.slot_start(2)`.
    let expected_band = BandScale::new(
        &corner_spec.categories,
        (
            out_a.scene.plot_box.x(),
            out_a.scene.plot_box.right().unwrap(),
        ),
        corner_spec.band_padding,
    )
    .unwrap();
    let expected_zone_x = expected_band.slot_start(2).unwrap();
    match &out_a.scene.primitives[0] {
        ChartPrimitive::Rect { rect, fill, .. } => {
            assert_eq!(*fill, Some(theme.forecast_zone_fill));
            assert_eq!(rect.x(), expected_zone_x);
            assert_eq!(rect.y(), out_a.scene.plot_box.y());
            assert_eq!(rect.height(), out_a.scene.plot_box.height());
        }
        other => panic!("expected forecast zone Rect first, got {other:?}"),
    }

    // Plot clipped primitives wrapped inside exactly one ClipRect matching plot_box, while axes/ticks/legends stay unclipped.
    let clip_indices: Vec<usize> = out_a
        .scene
        .primitives
        .iter()
        .enumerate()
        .filter_map(|(i, p)| matches!(p, ChartPrimitive::ClipRect { .. }).then_some(i))
        .collect();
    assert_eq!(clip_indices.len(), 1);
    let clip_idx = clip_indices[0];
    match &out_a.scene.primitives[clip_idx] {
        ChartPrimitive::ClipRect { rect, children } => {
            assert_eq!(*rect, out_a.scene.plot_box);
            assert_eq!(children.len(), 1);
            assert!(matches!(children[0], ChartPrimitive::Rect { .. }));
        }
        _ => unreachable!(),
    }
    // Unclipped plot primitive follows ClipRect, and legend follows after that.
    assert!(matches!(
        out_a.scene.primitives[clip_idx + 1],
        ChartPrimitive::Circle { .. }
    ));
    assert!(
        out_a.scene.primitives[clip_idx + 2..]
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Rect { rect, .. } if *rect == card)),
        "expected corner legend card rendered after plot primitives"
    );
    // Numeric tick ChartText primitives outside ClipRect have tnum == true.
    let tick_texts: Vec<_> = out_a.scene.primitives[..clip_idx]
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.tnum => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        tick_texts,
        solved_corner
            .formatted_ticks
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    );

    // 2. Horizontal orientation with explicit limits, forecast zone, and multi-column bottom legend.
    let horiz_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Horizontal,
        categories: ["North America", "Europe", "APAC"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        domain_values: vec![25.0, 55.0, 75.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: Some((15.0, 85.0)),
        band_padding: 0.2,
        axis_label: Some("Share (%)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}%").unwrap()),
        forecast_start: Some(2),
        legend_entries: vec![
            LegendEntry {
                label: "Region".to_owned(),
                color: rgb(37, 99, 235),
                swatch: LegendSwatch::Box,
            },
            LegendEntry {
                label: "Target".to_owned(),
                color: rgb(16, 185, 129),
                swatch: LegendSwatch::Line {
                    style: StrokeStyle::Dotted,
                    marker: None,
                },
            },
        ],
        legend_loc: Some(ChartLegendLoc::Bottom),
        legend_ncol: Some(NonZeroUsize::new(2).unwrap()),
        top_pad: Pt::ZERO,
        right_pad: pt(12.0),
    };
    let horiz_out = render_cartesian_frame(&horiz_spec, viewport, &theme, &shaper).unwrap();
    assert!(horiz_out.diagnostics.is_empty());
    let horiz_solved = solve_plot_box(&horiz_spec, viewport, &theme, &shaper).unwrap();
    assert_eq!(horiz_solved.domain.ticks, vec![20.0, 40.0, 60.0, 80.0]);
    assert_eq!(
        horiz_solved.formatted_ticks,
        vec!["20%", "40%", "60%", "80%"]
    );
    let horiz_band = BandScale::new(
        &horiz_spec.categories,
        (
            horiz_out.scene.plot_box.y(),
            horiz_out.scene.plot_box.bottom().unwrap(),
        ),
        horiz_spec.band_padding,
    )
    .unwrap();
    match &horiz_out.scene.primitives[0] {
        ChartPrimitive::Rect { rect, fill, .. } => {
            assert_eq!(*fill, Some(theme.forecast_zone_fill));
            assert_eq!(rect.y(), horiz_band.slot_start(2).unwrap());
            assert_eq!(rect.x(), horiz_out.scene.plot_box.x());
            assert_eq!(rect.width(), horiz_out.scene.plot_box.width());
        }
        other => panic!("expected horizontal forecast zone Rect, got {other:?}"),
    }
}

#[test]
fn scenario_5_chart_too_small_emits_diagnostic_clamps_plot_box_and_draws_no_primitives() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let spec = base_vertical_spec();

    // 1. Short viewport leaving positive height below min_plot_size.height (50pt).
    let short_vp = ChartViewport::new(pt(240.0), pt(90.0)).unwrap();
    let solved_short = solve_plot_box(&spec, short_vp, &theme, &shaper).unwrap();
    assert!(solved_short.too_small);
    assert!(solved_short.raw_plot_height < f64::from(theme.min_plot_size.height.get()));
    let out_short = render_cartesian_frame(&spec, short_vp, &theme, &shaper).unwrap();
    assert!(out_short.scene.primitives.is_empty());
    assert_eq!(out_short.diagnostics.len(), 1);
    assert_eq!(out_short.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert_eq!(out_short.diagnostics[0].severity, Severity::Error);
    assert!(
        out_short.diagnostics[0]
            .message
            .contains("below minimum 80x50pt")
    );
    assert!(out_short.scene.plot_box.width() >= Pt::ZERO);
    assert!(out_short.scene.plot_box.height() >= Pt::ZERO);

    // 2. Long formatted tick labels driving raw_plot_width below minimum without 0.26*width clipping,
    //    and narrower viewport driving raw_plot_width strictly negative.
    let mut long_tick_spec = spec.clone();
    long_tick_spec.value_fmt =
        Some(ValueFormatSpec::parse("Very Long Financial Prefix {:,.2f} Millions USD").unwrap());
    let squeezed_vp = ChartViewport::new(pt(180.0), pt(240.0)).unwrap();
    let solved_squeezed = solve_plot_box(&long_tick_spec, squeezed_vp, &theme, &shaper).unwrap();
    assert!(solved_squeezed.too_small);
    assert!(
        solved_squeezed.raw_plot_width > 0.0 && solved_squeezed.raw_plot_width < 40.0,
        "expected unclipped sub-40pt raw_plot_width (no 40pt floor or 0.26*w cap), got {}",
        solved_squeezed.raw_plot_width
    );
    assert!(
        f64::from(solved_squeezed.plot_box.x().get()) > 0.26 * 180.0,
        "left margin must not be capped at 0.26 * width"
    );

    let neg_width_vp = ChartViewport::new(pt(120.0), pt(240.0)).unwrap();
    let solved_neg = solve_plot_box(&long_tick_spec, neg_width_vp, &theme, &shaper).unwrap();
    assert!(solved_neg.too_small);
    assert!(
        solved_neg.raw_plot_width < 0.0,
        "expected unclipped negative raw_plot_width, got {}",
        solved_neg.raw_plot_width
    );
    assert_eq!(solved_neg.plot_box.width(), Pt::ZERO);
    assert_eq!(solved_neg.legend_card_box, None);
    let out_neg = render_cartesian_frame(&long_tick_spec, neg_width_vp, &theme, &shaper).unwrap();
    assert!(out_neg.scene.primitives.is_empty());
    assert_eq!(out_neg.diagnostics.len(), 1);
    assert_eq!(out_neg.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert!(out_neg.diagnostics[0].message.starts_with("plot area 0x"));
    assert!(
        out_neg.diagnostics[0]
            .message
            .contains("below minimum 80x50pt")
    );

    // 2b. Horizontal orientation with long category label driving raw_plot_width negative.
    let mut long_cat_horiz = base_vertical_spec();
    long_cat_horiz.orientation = ChartOrientation::Horizontal;
    long_cat_horiz.categories[0] = "Extremely Long Operating Segment Description Label".to_owned();
    let solved_horiz_neg = solve_plot_box(&long_cat_horiz, neg_width_vp, &theme, &shaper).unwrap();
    assert!(solved_horiz_neg.too_small);
    assert!(solved_horiz_neg.raw_plot_width < 0.0);
    assert_eq!(solved_horiz_neg.plot_box.width(), Pt::ZERO);

    // 3. Zero-sized 0x0 viewport.
    let zero_vp = ChartViewport::new(Pt::ZERO, Pt::ZERO).unwrap();
    let solved_zero = solve_plot_box(&spec, zero_vp, &theme, &shaper).unwrap();
    assert!(solved_zero.too_small);
    assert!(solved_zero.raw_plot_width < 0.0);
    assert!(solved_zero.raw_plot_height < 0.0);
    assert_eq!(
        solved_zero.plot_box,
        Rect::new(Pt::ZERO, Pt::ZERO, Pt::ZERO, Pt::ZERO).unwrap()
    );
    let out_zero = render_cartesian_frame(&spec, zero_vp, &theme, &shaper).unwrap();
    assert!(out_zero.scene.primitives.is_empty());
    assert_eq!(out_zero.diagnostics.len(), 1);
    assert_eq!(
        out_zero.diagnostics[0],
        ChartDiagnostic {
            code: DiagnosticCode::ChartTooSmall,
            severity: Severity::Error,
            message: "plot area 0x0pt below minimum 80x50pt".to_owned(),
        }
    );

    // Callback must NOT execute when too_small is true.
    let mut callback_ran = false;
    let out_cb = render_cartesian_frame_with(&spec, zero_vp, &theme, &shaper, |_| {
        callback_ran = true;
        Ok(())
    })
    .unwrap();
    assert!(!callback_ran);
    assert!(out_cb.scene.primitives.is_empty());
}

#[test]
fn scenario_6_missing_glyph_deduplication_and_truncation_parity_readable_and_too_small() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 12 unique CJK codepoints spread across categories, axis_label, and legend_entries, plus duplicates.
    let mut spec = base_vertical_spec();
    spec.categories = vec![
        "营收一二".to_owned(),
        "二三四".to_owned(),
        "五六".to_owned(),
        "FY25".to_owned(),
    ];
    spec.axis_label = Some("七八一".to_owned());
    spec.legend_entries = vec![
        LegendEntry {
            label: "九十".to_owned(),
            color: rgb(30, 58, 138),
            swatch: LegendSwatch::Box,
        },
        LegendEntry {
            label: "营收".to_owned(),
            color: rgb(147, 197, 253),
            swatch: LegendSwatch::Box,
        },
    ];

    // Expected canonical first-seen unique codepoints: 营, 收, 一, 二, 三, 四, 五, 六, 七, 八, 九, 十 (12 unique).
    let expected_chars = [
        '营', '收', '一', '二', '三', '四', '五', '六', '七', '八', '九', '十',
    ];
    let synthetic_missing: Vec<MissingGlyph> = expected_chars
        .into_iter()
        .map(|codepoint| MissingGlyph {
            codepoint,
            byte_offset: 0,
            run_index: 0,
        })
        .collect();
    let expected_msg = format_missing_glyphs_message(&synthetic_missing).unwrap();
    assert!(expected_msg.contains("missing 12 unique glyphs:"));
    assert!(expected_msg.ends_with("(+4 more)"));

    // Readable viewport: exactly one deduplicated MissingGlyph diagnostic.
    let readable_vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let out_readable = render_cartesian_frame(&spec, readable_vp, &theme, &shaper).unwrap();
    assert_eq!(out_readable.diagnostics.len(), 1);
    assert_eq!(
        out_readable.diagnostics[0],
        ChartDiagnostic {
            code: DiagnosticCode::MissingGlyph,
            severity: Severity::Error,
            message: expected_msg.clone(),
        }
    );

    // Under CHART_TOO_SMALL: ChartTooSmall first, then exactly one MissingGlyph with identical message.
    let tiny_vp = ChartViewport::new(pt(40.0), pt(40.0)).unwrap();
    let out_tiny = render_cartesian_frame(&spec, tiny_vp, &theme, &shaper).unwrap();
    assert!(out_tiny.scene.primitives.is_empty());
    assert_eq!(out_tiny.diagnostics.len(), 2);
    assert_eq!(out_tiny.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert_eq!(out_tiny.diagnostics[0].severity, Severity::Error);
    assert_eq!(
        out_tiny.diagnostics[1],
        ChartDiagnostic {
            code: DiagnosticCode::MissingGlyph,
            severity: Severity::Error,
            message: expected_msg,
        }
    );

    // Callback diagnostics appear before the single deduplicated MissingGlyph diagnostic,
    // and callback missing_glyphs merge into that same MissingGlyph diagnostic.
    let mut small_spec = base_vertical_spec();
    small_spec.categories = vec!["一".to_owned(), "FY23".to_owned()];
    small_spec.domain_values = vec![10.0, 20.0];
    small_spec.forecast_start = None;
    small_spec.legend_entries.clear();
    let out_with_cb =
        render_cartesian_frame_with(&small_spec, readable_vp, &theme, &shaper, |ctx| {
            ctx.diagnostics.push(ChartDiagnostic {
                code: DiagnosticCode::ChartLabelCollision,
                severity: Severity::Warning,
                message: "synthetic collision".to_owned(),
            });
            let measured = ctx.fonts.measure_text(
                "一二",
                &TextMeasureStyle {
                    families: &["Instrument Sans"],
                    size: ctx.resolved_viewport.typography.value_size,
                    weight: 400,
                    italic: false,
                    letter_spacing: Pt::ZERO,
                    tnum: false,
                },
            );
            ctx.missing_glyphs.extend(measured.missing_glyphs);
            Ok(())
        })
        .unwrap();
    assert_eq!(out_with_cb.diagnostics.len(), 2);
    assert_eq!(
        out_with_cb.diagnostics[0].code,
        DiagnosticCode::ChartLabelCollision
    );
    assert_eq!(
        out_with_cb.diagnostics[1].code,
        DiagnosticCode::MissingGlyph
    );
    assert_eq!(
        out_with_cb.diagnostics[1].message,
        "missing glyphs: U+4E00, U+4E8C"
    );
}

#[test]
fn scenario_7_cartesian_frame_and_domain_reject_invalid_inputs_without_panicking() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let viewport = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // solve_value_domain invalid cases.
    assert!(matches!(
        solve_value_domain(&[], &[], ValueDomainMode::ZeroAnchored, None, 6),
        Err(ChartError::InvalidInput { .. })
    ));
    assert!(matches!(
        solve_value_domain(&[f64::NAN], &[], ValueDomainMode::AutoFit, None, 6),
        Err(ChartError::InvalidInput { .. })
    ));
    assert!(matches!(
        solve_value_domain(&[10.0], &[f64::INFINITY], ValueDomainMode::AutoFit, None, 6),
        Err(ChartError::InvalidInput { .. })
    ));
    assert!(matches!(
        solve_value_domain(
            &[10.0],
            &[],
            ValueDomainMode::AutoFit,
            Some((20.0, 20.0)),
            6
        ),
        Err(ChartError::InvalidInput { .. })
    ));
    assert!(matches!(
        solve_value_domain(&[10.0], &[], ValueDomainMode::AutoFit, None, 1),
        Err(ChartError::InvalidInput { .. })
    ));

    // Out-of-range forecast_start.
    let mut bad_forecast = base_vertical_spec();
    bad_forecast.forecast_start = Some(bad_forecast.categories.len());
    assert!(matches!(
        solve_plot_box(&bad_forecast, viewport, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "forecast_start",
            ..
        })
    ));

    // Negative right_pad.
    let mut bad_pad = base_vertical_spec();
    bad_pad.right_pad = pt(-5.0);
    assert!(matches!(
        solve_plot_box(&bad_pad, viewport, &theme, &shaper),
        Err(ChartError::Geometry(_))
    ));

    // NaN domain value.
    let mut nan_domain = base_vertical_spec();
    nan_domain.domain_values.push(f64::NAN);
    assert!(matches!(
        render_cartesian_frame(&nan_domain, viewport, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "domain_values",
            ..
        })
    ));

    // Empty categories and blank category.
    let mut empty_cats = base_vertical_spec();
    empty_cats.categories.clear();
    empty_cats.forecast_start = None;
    assert!(matches!(
        solve_plot_box(&empty_cats, viewport, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "categories",
            ..
        })
    ));

    let mut blank_cat = base_vertical_spec();
    blank_cat.categories[1] = "  ".to_owned();
    assert!(matches!(
        solve_plot_box(&blank_cat, viewport, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "categories",
            ..
        })
    ));

    // Invalid band_padding and negative top_pad.
    let mut bad_band_pad = base_vertical_spec();
    bad_band_pad.band_padding = 1.0;
    assert!(matches!(
        solve_plot_box(&bad_band_pad, viewport, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "band_padding",
            ..
        })
    ));

    let mut bad_top_pad = base_vertical_spec();
    bad_top_pad.top_pad = pt(-2.0);
    assert!(matches!(
        solve_plot_box(&bad_top_pad, viewport, &theme, &shaper),
        Err(ChartError::Geometry(err)) if err.field == "top_pad"
    ));

    // Invalid theme rejected by solve_plot_box and render_cartesian_frame.
    let mut bad_theme = sample_theme();
    bad_theme.series.clear();
    assert!(matches!(
        render_cartesian_frame(&base_vertical_spec(), viewport, &bad_theme, &shaper),
        Err(ChartError::InvalidTheme { .. })
    ));

    // Control characters and blank strings in axis_label / legend_entries.
    let mut bad_axis_label = base_vertical_spec();
    bad_axis_label.axis_label = Some("Bad\tLabel".to_owned());
    assert!(matches!(
        solve_plot_box(&bad_axis_label, viewport, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "axis_label",
            ..
        })
    ));

    let mut blank_axis_label = base_vertical_spec();
    blank_axis_label.axis_label = Some("   ".to_owned());
    assert!(matches!(
        solve_plot_box(&blank_axis_label, viewport, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "axis_label",
            ..
        })
    ));

    let mut bad_legend_label = base_vertical_spec();
    bad_legend_label.legend_entries[0].label = "Bad\nLegend".to_owned();
    assert!(matches!(
        solve_plot_box(&bad_legend_label, viewport, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "legend_entries",
            ..
        })
    ));

    let mut blank_legend_label = base_vertical_spec();
    blank_legend_label.legend_entries[0].label = "   ".to_owned();
    assert!(matches!(
        solve_plot_box(&blank_legend_label, viewport, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "legend_entries",
            ..
        })
    ));
}

#[test]
fn corner_legends_zero_crossing_baseline_and_extra_domain_values() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let viewport = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // All four corner locations place legend_card_box inside plot_box; ChartLegendLoc::None suppresses it.
    let mut spec = base_vertical_spec();
    spec.domain_values = vec![-35.0, 20.0, 45.0, 70.0];
    spec.extra_domain_values = vec![95.0];
    spec.domain_mode = ValueDomainMode::AutoFit;

    let mut card_origins = Vec::new();
    for loc in [
        ChartLegendLoc::UpperLeft,
        ChartLegendLoc::UpperRight,
        ChartLegendLoc::LowerLeft,
        ChartLegendLoc::LowerRight,
    ] {
        spec.legend_loc = Some(loc);
        let solved = solve_plot_box(&spec, viewport, &theme, &shaper).unwrap();
        assert!(!solved.too_small);
        assert!(solved.domain.min <= -35.0 && solved.domain.max >= 95.0);
        let card = solved
            .legend_card_box
            .expect("corner legend must populate legend_card_box");
        assert!(card.x() >= solved.plot_box.x());
        assert!(card.y() >= solved.plot_box.y());
        card_origins.push((card.x(), card.y()));

        let out = render_cartesian_frame(&spec, viewport, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty());
        // Zero-crossing domain emits two axis-colored lines (bottom spine + zero baseline).
        let axis_line_count = out
            .scene
            .primitives
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == theme.axis_color))
            .count();
        assert_eq!(axis_line_count, 2);
    }

    // All four corner card origins are pairwise distinct.
    for i in 0..card_origins.len() {
        for j in (i + 1)..card_origins.len() {
            assert_ne!(card_origins[i], card_origins[j]);
        }
    }

    // Explicit ChartLegendLoc::None suppresses legend rendering and missing-glyph collection on hidden labels.
    spec.legend_entries[0].label = "隐藏图例".to_owned();
    spec.legend_loc = Some(ChartLegendLoc::None);
    let out_none = render_cartesian_frame(&spec, viewport, &theme, &shaper).unwrap();
    assert!(out_none.diagnostics.is_empty());
    let solved_none = solve_plot_box(&spec, viewport, &theme, &shaper).unwrap();
    assert_eq!(solved_none.legend_loc, ChartLegendLoc::None);
    assert_eq!(solved_none.legend_card_box, None);
}

#[test]
fn regression_horizontal_left_tick_overhang_keeps_all_x_ticks_on_canvas() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let viewport = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    let spec = CartesianFrameSpec {
        orientation: ChartOrientation::Horizontal,
        categories: vec!["A".to_owned(), "B".to_owned()],
        domain_values: vec![-1_234_567.0, 1_234_567.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: None,
        band_padding: 0.2,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.2f}M").unwrap()),
        forecast_start: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        top_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
    };

    let solved = solve_plot_box(&spec, viewport, &theme, &shaper).unwrap();
    assert!(!solved.too_small);
    let out = render_cartesian_frame(&spec, viewport, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty());

    let families = ["Instrument Sans"];
    let tick_style = TextMeasureStyle {
        families: &families,
        size: solved.resolved_viewport.typography.tick_size,
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let first_tick_w = f64::from(
        shaper
            .measure_text(&solved.formatted_ticks[0], &tick_style)
            .width
            .get(),
    );
    let pad_outer = 6.0_f64;
    assert!(
        f64::from(solved.plot_box.x().get()) + 1e-4 >= pad_outer + 0.5 * first_tick_w,
        "plot_box.x ({}) must reserve pad_outer + 0.5 * first_tick_w ({})",
        solved.plot_box.x().get(),
        pad_outer + 0.5 * first_tick_w
    );

    // Every emitted X-axis value tick must stay strictly inside [0, viewport.width].
    let vw = f64::from(viewport.width().get());
    let mut tick_count = 0_usize;
    for prim in &out.scene.primitives {
        if let ChartPrimitive::Text(text) = prim
            && text.tnum
        {
            tick_count += 1;
            let w = f64::from(shaper.measure_text(&text.content, &tick_style).width.get());
            let left_edge = f64::from(text.position.x.get()) - 0.5 * w;
            let right_edge = f64::from(text.position.x.get()) + 0.5 * w;
            assert!(
                left_edge >= -1e-4,
                "X-tick `{}` clipped off left canvas at {left_edge}",
                text.content
            );
            assert!(
                right_edge <= vw + 1e-4,
                "X-tick `{}` clipped off right canvas at {right_edge} > {vw}",
                text.content
            );
        }
    }
    assert_eq!(tick_count, solved.formatted_ticks.len());
}

#[test]
fn regression_chart_too_small_floors_under_minimum_axis_instead_of_rounding_up_to_minimum() {
    struct FixedWidthMeasurer {
        char_width: f32,
    }

    impl FontMeasurer for FixedWidthMeasurer {
        fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
            MeasuredText {
                width: Pt::non_negative("w", (text.chars().count() as f32) * self.char_width)
                    .unwrap(),
                ascent: style.size,
                descent: Pt::ZERO,
                cap_height: style.size,
                missing_glyphs: Vec::new(),
            }
        }

        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            style.size
        }
    }

    let measurer = FixedWidthMeasurer { char_width: 5.0 };
    let theme = sample_theme(); // min_plot_size = 80x50pt, compact_thresholds = 300x190pt
    let mut spec = base_vertical_spec();
    spec.value_fmt = Some(ValueFormatSpec::parse("{:.0f}").unwrap());
    spec.axis_label = None;
    spec.legend_entries.clear();
    spec.forecast_start = None;

    // Under narrow viewport (< 300pt), compact spacing has pad_outer=4, tick_gap=4.
    // Widest tick is "250" (3 chars * 5pt = 15pt), so left = 4 + 15 + 4 = 23pt, right = 4pt.
    // Viewport width = 23 + 4 + 79.96 = 106.96pt -> raw_plot_width = 79.96pt (< 80pt).
    let vp = ChartViewport::new(pt(106.96), pt(240.0)).unwrap();
    let solved = solve_plot_box(&spec, vp, &theme, &measurer).unwrap();
    assert!(solved.too_small);
    assert!(
        solved.raw_plot_width > 79.95 && solved.raw_plot_width < 80.0,
        "expected raw_plot_width in (79.95, 80.0), got {}",
        solved.raw_plot_width
    );

    let out = render_cartesian_frame(&spec, vp, &theme, &measurer).unwrap();
    assert!(out.scene.primitives.is_empty());
    assert_eq!(out.diagnostics.len(), 1);
    assert_eq!(out.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert!(
        out.diagnostics[0].message.starts_with("plot area 79.9x"),
        "expected floored under-minimum width 79.9, got `{}`",
        out.diagnostics[0].message
    );
    assert!(out.diagnostics[0].message.contains("below minimum 80x50pt"));

    // Fractional minimum where both floored actual and rounded minimum land on the same tenth
    // (79.91 vs 79.94 -> min displays as 79.9, actual clamps strictly below to 79.8).
    let mut frac_theme = sample_theme();
    frac_theme.min_plot_size.width = pt(79.94);
    let frac_vp = ChartViewport::new(pt(106.91), pt(240.0)).unwrap();
    let out_frac = render_cartesian_frame(&spec, frac_vp, &frac_theme, &measurer).unwrap();
    assert_eq!(out_frac.diagnostics.len(), 1);
    assert_eq!(out_frac.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert!(
        out_frac.diagnostics[0]
            .message
            .starts_with("plot area 79.8x"),
        "expected strictly smaller width 79.8 below fractional min 79.9, got `{}`",
        out_frac.diagnostics[0].message
    );
    assert!(
        out_frac.diagnostics[0]
            .message
            .contains("below minimum 79.9x50pt")
    );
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
            for child in children {
                if let ChartPrimitive::Rect {
                    rect: bar_rect,
                    fill,
                    radius,
                    stroke,
                } = child
                {
                    assert_eq!(
                        *radius,
                        Pt::ZERO,
                        "timelineBars bars must be crisp-cornered"
                    );
                    assert!(stroke.is_none(), "timelineBars bars must not be stroked");
                    out.push((*bar_rect, *fill));
                }
            }
        }
    }
    out
}

#[test]
fn s20_scenario_4_timeline_bars_actual_forecast_negative_headroom_labels_and_ylim_clip() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // (a) Actual + forecast split (`forecastStart: Some(2)`), exact BandScale/LinearScale geometry,
    // forecast zone fill, auto Actual/Forecast legend with LegendSwatch::Box, and tnum value labels.
    let input_a = base_timeline_bars_input();
    let wrapped = ChartRenderSpec::TimelineBars(input_a.clone());
    assert_eq!(wrapped.preset_name(), "timelineBars");
    let out_a = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    let out_a_direct = render_timeline_bars(&input_a, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_a, out_a_direct,
        "render_chart must delegate identically"
    );
    assert!(
        out_a.diagnostics.is_empty(),
        "expected zero diagnostics on standard timelineBars, got {:?}",
        out_a.diagnostics
    );

    let plot_a = out_a.scene.plot_box;
    let bars_a = extract_clipped_bar_rects(&out_a.scene.primitives, plot_a);
    assert_eq!(bars_a.len(), 4);
    assert_eq!(bars_a[0].1, Some(theme.actual_color));
    assert_eq!(bars_a[1].1, Some(theme.actual_color));
    assert_eq!(bars_a[2].1, Some(theme.forecast_color));
    assert_eq!(bars_a[3].1, Some(theme.forecast_color));

    // Verify exact BandScale geometry and LinearScale domain with 12% headroom (`215 * 1.12 = 240.8`).
    let expected_band = BandScale::new(
        &input_a.categories,
        (plot_a.x(), pt(plot_a.x().get() + plot_a.width().get())),
        TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let expected_domain = solve_value_domain(
        &[120.0, 145.0, 180.0, 215.0],
        &[215.0 * 1.12],
        ValueDomainMode::ZeroAnchored,
        None,
        6,
    )
    .unwrap();
    let expected_scale = LinearScale::new(
        (expected_domain.min, expected_domain.max),
        (pt(plot_a.y().get() + plot_a.height().get()), plot_a.y()),
    )
    .unwrap();
    let y_zero = expected_scale.map(0.0).unwrap().get();
    for (idx, (&val, (bar_rect, _))) in input_a.values.iter().zip(&bars_a).enumerate() {
        let bx = expected_band.start(idx).unwrap().get();
        let bw = expected_band.band_width().get();
        let y_val = expected_scale.map(val).unwrap().get();
        assert!((bar_rect.x().get() - bx).abs() < 1e-3);
        assert!((bar_rect.width().get() - bw).abs() < 1e-3);
        assert!((bar_rect.y().get() - y_val).abs() < 1e-3);
        assert!((bar_rect.height().get() - (y_zero - y_val)).abs() < 1e-3);
    }

    // Forecast zone fill rect must appear with `theme.forecast_zone_fill`.
    assert!(out_a.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill: Some(c), .. } if *c == theme.forecast_zone_fill
    )));
    // Auto legend must contain "Actual" and "Forecast" with box swatches.
    assert!(out_a.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "Actual"
    )));
    assert!(out_a.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "Forecast"
    )));
    // Value labels must exist with `tnum: true`, `weight: 500`, `size: regular.value_size`, `color: label_color`.
    for expected_text in ["$120M", "$145M", "$180M", "$215M"] {
        let found = out_a.scene.primitives.iter().find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == expected_text => Some(t),
            _ => None,
        });
        let label = found.unwrap_or_else(|| panic!("missing value label {expected_text}"));
        assert!(label.tnum, "value label must set tnum: true");
        assert_eq!(label.weight, 500);
        assert_eq!(label.size, theme.typography.regular.value_size);
        assert_eq!(label.color, theme.label_color);
        assert_eq!(label.anchor, ChartTextAnchor::Middle);
        assert_eq!(label.baseline, ChartTextBaseline::Alphabetic);
    }

    // (b) Positive and negative bars crossing zero: zero baseline line + above/below anchors.
    let input_b = TimelineBarsInput {
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![45.0, -30.0, 0.0, -55.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_b = render_timeline_bars(&input_b, vp, &theme, &shaper).unwrap();
    assert!(out_b.diagnostics.is_empty());
    let plot_b = out_b.scene.plot_box;
    let bars_b = extract_clipped_bar_rects(&out_b.scene.primitives, plot_b);
    assert_eq!(bars_b.len(), 4);
    // Zero baseline line sits strictly inside plot_box vertically.
    let zero_y = bars_b[2].0.y().get();
    assert!(zero_y > plot_b.y().get() && zero_y < plot_b.y().get() + plot_b.height().get());
    // Positive bar sits above zero_y; negative bars start at zero_y and go downward.
    assert!(bars_b[0].0.y().get() < zero_y);
    assert!((bars_b[0].0.y().get() + bars_b[0].0.height().get() - zero_y).abs() < 1e-3);
    assert!((bars_b[1].0.y().get() - zero_y).abs() < 1e-3);
    assert!(bars_b[1].0.height().get() > 10.0);
    assert_eq!(bars_b[2].0.height(), Pt::ZERO);
    // Positive / zero labels anchor Alphabetic above; negative labels anchor Hanging below.
    let pos_lbl = out_b
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "45" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    let neg_lbl = out_b
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "-55" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(pos_lbl.baseline, ChartTextBaseline::Alphabetic);
    assert!(pos_lbl.position.y.get() < bars_b[0].0.y().get());
    assert_eq!(neg_lbl.baseline, ChartTextBaseline::Hanging);
    assert!(neg_lbl.position.y.get() > bars_b[3].0.y().get() + bars_b[3].0.height().get());

    // (c) `showValues: true` auto-domain headroom vs `showValues: false`.
    let mut input_c_no_vals = TimelineBarsInput {
        categories: ["A", "B"].into_iter().map(str::to_owned).collect(),
        values: vec![100.0, 200.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_no_vals = render_timeline_bars(&input_c_no_vals, vp, &theme, &shaper).unwrap();
    input_c_no_vals.show_values = true;
    let out_with_vals = render_timeline_bars(&input_c_no_vals, vp, &theme, &shaper).unwrap();
    assert!(out_no_vals.diagnostics.is_empty());
    assert!(out_with_vals.diagnostics.is_empty());
    // Without values, max bar (200) hits exact top of plot_box (domain max = 200);
    // with values, 12% headroom expands domain max (224 -> nice ceiling >= 240), making the 200 bar shorter!
    let bars_no_vals =
        extract_clipped_bar_rects(&out_no_vals.scene.primitives, out_no_vals.scene.plot_box);
    let bars_with_vals = extract_clipped_bar_rects(
        &out_with_vals.scene.primitives,
        out_with_vals.scene.plot_box,
    );
    assert!(
        bars_with_vals[1].0.height().get() < bars_no_vals[1].0.height().get() - 5.0,
        "showValues: true headroom must leave taller headroom above max bar"
    );
    assert!(
        !out_no_vals.scene.primitives.iter().any(|p| matches!(
            p,
            ChartPrimitive::Text(t) if t.weight == 500
        )),
        "showValues: false must emit zero value labels"
    );

    // (d) Custom `actualLabel`/`forecastLabel`, custom colors, `legendLoc: None`, and `forecastStart: Some(0)`.
    let custom_actual = rgb(16, 185, 129);
    let custom_forecast = rgb(245, 158, 11);
    let input_d = TimelineBarsInput {
        actual_color: Some(custom_actual),
        forecast_color: Some(custom_forecast),
        actual_label: Some("Reported".to_owned()),
        forecast_label: Some("Guidance".to_owned()),
        legend_loc: Some(ChartLegendLoc::Bottom),
        ..input_a.clone()
    };
    let out_d = render_timeline_bars(&input_d, vp, &theme, &shaper).unwrap();
    assert!(out_d.diagnostics.is_empty());
    let bars_d = extract_clipped_bar_rects(&out_d.scene.primitives, out_d.scene.plot_box);
    assert_eq!(bars_d[0].1, Some(custom_actual));
    assert_eq!(bars_d[2].1, Some(custom_forecast));
    assert!(
        out_d
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Reported"))
    );
    assert!(
        out_d
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Guidance"))
    );

    let input_d_none = TimelineBarsInput {
        legend_loc: Some(ChartLegendLoc::None),
        ..input_d
    };
    let out_d_none = render_timeline_bars(&input_d_none, vp, &theme, &shaper).unwrap();
    assert!(out_d_none.diagnostics.is_empty());
    assert!(!out_d_none.scene.primitives.iter().any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Reported" || t.content == "Guidance")));

    // `forecastStart: Some(0)` with no custom `actual_label` synthesizes only `[Forecast]` legend entry.
    let input_all_forecast = TimelineBarsInput {
        forecast_start: Some(0),
        actual_label: None,
        forecast_label: None,
        ..input_a.clone()
    };
    let out_all_forecast = render_timeline_bars(&input_all_forecast, vp, &theme, &shaper).unwrap();
    assert!(out_all_forecast.diagnostics.is_empty());
    assert!(
        !out_all_forecast
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Actual"))
    );
    assert!(
        out_all_forecast
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Forecast"))
    );

    // (e) Explicit `yLim` clips taller bars inside `ClipRect { rect: plot_box }` and clamps label anchors.
    let input_e = TimelineBarsInput {
        categories: ["FY22", "FY23", "FY24"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![50.0, 120.0, 250.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((20.0, 150.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_e = render_timeline_bars(&input_e, vp, &theme, &shaper).unwrap();
    assert!(out_e.diagnostics.is_empty());
    let plot_e = out_e.scene.plot_box;
    let bars_e = extract_clipped_bar_rects(&out_e.scene.primitives, plot_e);
    assert_eq!(bars_e.len(), 3);
    // Bar for value 250 extends strictly above `plot_e.y()` (clipped by `ClipRect { rect: plot_e }`),
    // anchored at baseline `20.0` (`plot_e.y() + plot_e.height()`).
    assert!(
        bars_e[2].0.y().get() < plot_e.y().get(),
        "bar exceeding yLim.max must extend above plot_e.y() inside ClipRect"
    );
    assert!(
        ((bars_e[2].0.y().get() + bars_e[2].0.height().get())
            - (plot_e.y().get() + plot_e.height().get()))
        .abs()
            < 1e-3
    );
    // Value label "250" is emitted outside ClipRect, anchored right above plot_e.y().
    let lbl_250 = out_e
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "250" && t.weight == 500 => Some(t),
            _ => None,
        })
        .expect("expected unclipped value label 250");
    assert!(lbl_250.position.y.get() < plot_e.y().get());
    assert!(lbl_250.position.y.get() >= 0.0);
}

#[test]
fn s20_scenario_5_chart_level_too_small_collisions_missing_glyph_and_errors() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. `CHART_TOO_SMALL` on undersized viewport.
    let tiny_vp = ChartViewport::new(pt(90.0), pt(60.0)).unwrap();
    let out_small =
        render_timeline_bars(&base_timeline_bars_input(), tiny_vp, &theme, &shaper).unwrap();
    assert!(out_small.scene.primitives.is_empty());
    assert_eq!(out_small.diagnostics.len(), 1);
    assert_eq!(out_small.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert_eq!(out_small.diagnostics[0].severity, Severity::Error);

    // 2. `CHART_LABEL_COLLISION` from overlapping adjacent formatted bar value labels (1 diagnostic per chart).
    let crowded_input = TimelineBarsInput {
        categories: ["A", "B", "C", "D", "E", "F", "G", "H"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![123_456.0; 8],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.2f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let narrow_vp = ChartViewport::new(pt(180.0), pt(160.0)).unwrap();
    let out_collide_a = render_timeline_bars(&crowded_input, narrow_vp, &theme, &shaper).unwrap();
    let out_collide_b = render_timeline_bars(&crowded_input, narrow_vp, &theme, &shaper).unwrap();
    assert_eq!(out_collide_a, out_collide_b);
    let collisions: Vec<_> = out_collide_a
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .collect();
    assert_eq!(
        collisions.len(),
        1,
        "expected exactly one deterministic CHART_LABEL_COLLISION, got {:?}",
        out_collide_a.diagnostics
    );
    assert_eq!(collisions[0].severity, Severity::Error);

    // 3. `CHART_LABEL_COLLISION` against corner `legendLoc: UpperRight` card (without pairwise label collision).
    let legend_collide_input = TimelineBarsInput {
        categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
        values: vec![10.0, 88.0],
        forecast_start: Some(1),
        actual_color: None,
        forecast_color: None,
        actual_label: Some("Actual Series".to_owned()),
        forecast_label: Some("Forecast Series".to_owned()),
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let vp_leg = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();
    let out_leg = render_timeline_bars(&legend_collide_input, vp_leg, &theme, &shaper).unwrap();
    assert!(
        out_leg.diagnostics.iter().any(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error),
        "expected value label vs UpperRight legend card collision, got {:?}",
        out_leg.diagnostics
    );

    // 4. Deduplicated `MISSING_GLYPH` across categories, valueFmt, axisLabel, and legend under Latin font.
    let cjk_input = TimelineBarsInput {
        categories: vec!["中文".to_owned(), "中文".to_owned()],
        values: vec![10.0, 20.0],
        forecast_start: Some(1),
        actual_color: None,
        forecast_color: None,
        actual_label: Some("实际".to_owned()),
        forecast_label: Some("预测".to_owned()),
        axis_label: Some("收入".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}元").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let vp_wide = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let out_cjk = render_timeline_bars(&cjk_input, vp_wide, &theme, &shaper).unwrap();
    let mg: Vec<_> = out_cjk
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::MissingGlyph)
        .collect();
    assert_eq!(
        mg.len(),
        1,
        "expected deduplicated single MISSING_GLYPH diagnostic"
    );
    assert_eq!(mg[0].severity, Severity::Error);
    assert!(
        mg[0].message.starts_with("missing 9 unique glyphs:"),
        "expected 9 deduplicated unique missing glyphs, got `{}`",
        mg[0].message
    );
    for codepoint in [
        "U+4E2D", "U+6587", "U+5143", "U+6536", "U+5165", "U+5B9E", "U+9645", "U+9884",
    ] {
        assert!(
            mg[0].message.contains(codepoint),
            "expected missing glyph `{codepoint}` in message `{}`",
            mg[0].message
        );
    }
    assert!(mg[0].message.contains("(+1 more)"));

    // 5. Programmatic `ChartError` rejections on invalid `TimelineBarsInput`.
    let mut bad_len = base_timeline_bars_input();
    bad_len.values.pop();
    assert!(matches!(
        render_timeline_bars(&bad_len, vp_wide, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "values",
            ..
        })
    ));
    let mut bad_nan = base_timeline_bars_input();
    bad_nan.values[0] = f64::NAN;
    assert!(matches!(
        render_timeline_bars(&bad_nan, vp_wide, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "values",
            ..
        })
    ));
    let mut bad_forecast = base_timeline_bars_input();
    bad_forecast.forecast_start = Some(4);
    assert!(matches!(
        render_timeline_bars(&bad_forecast, vp_wide, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "forecast_start",
            ..
        })
    ));
}

#[test]
fn s20_regression_bottom_clamped_value_label_collision_with_category_axis_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(260.0)).unwrap();

    // Negative bar clipped at `yLim.min` anchors downward value label directly over X-axis category label ->
    // must emit deterministic `CHART_LABEL_COLLISION` (`Severity::Error`) rather than silently overlapping.
    let neg_clipped = TimelineBarsInput {
        categories: ["FY22", "FY23"].into_iter().map(str::to_owned).collect(),
        values: vec![-150.0, 50.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-100.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_neg = render_timeline_bars(&neg_clipped, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_neg.diagnostics.len(),
        1,
        "expected single CHART_LABEL_COLLISION on bottom-clamped negative bar, got {:?}",
        out_neg.diagnostics
    );
    assert_eq!(
        out_neg.diagnostics[0].code,
        DiagnosticCode::ChartLabelCollision
    );
    assert_eq!(out_neg.diagnostics[0].severity, Severity::Error);
    assert!(
        out_neg.diagnostics[0].message.contains("axis labels"),
        "expected axis-label collision detail, got `{}`",
        out_neg.diagnostics[0].message
    );

    // Same spec with `show_values: false` emits zero diagnostics.
    let mut neg_hidden = neg_clipped.clone();
    neg_hidden.show_values = false;
    let out_hidden = render_timeline_bars(&neg_hidden, vp, &theme, &shaper).unwrap();
    assert!(
        out_hidden.diagnostics.is_empty(),
        "expected 0 diagnostics with show_values: false, got {:?}",
        out_hidden.diagnostics
    );

    // Bar below a positive `yLim.min` (`50 < 100`) also clamps downward over category label -> `CHART_LABEL_COLLISION`.
    let below_pos_ylim = TimelineBarsInput {
        values: vec![50.0, 150.0],
        y_lim: Some((100.0, 200.0)),
        ..neg_clipped
    };
    let out_below = render_timeline_bars(&below_pos_ylim, vp, &theme, &shaper).unwrap();
    assert_eq!(out_below.diagnostics.len(), 1);
    assert_eq!(
        out_below.diagnostics[0].code,
        DiagnosticCode::ChartLabelCollision
    );
    assert_eq!(out_below.diagnostics[0].severity, Severity::Error);

    // Extreme out-of-range value overflowing `f32` in `LinearScale::map` (e.g. `1e308` under `yLim: [0, 1]`)
    // must still clip cleanly without triggering `Err(_)` fallback paths.
    let extreme_ylim = TimelineBarsInput {
        categories: ["High", "Low"].into_iter().map(str::to_owned).collect(),
        values: vec![1e308, -1e308],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 1.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_extreme = render_timeline_bars(&extreme_ylim, vp, &theme, &shaper).unwrap();
    assert!(out_extreme.diagnostics.is_empty());
    let extreme_bars =
        extract_clipped_bar_rects(&out_extreme.scene.primitives, out_extreme.scene.plot_box);
    assert_eq!(extreme_bars.len(), 2);
    assert!(extreme_bars[0].0.y().get() < out_extreme.scene.plot_box.y().get());
    assert!(
        extreme_bars[1].0.y().get() + extreme_bars[1].0.height().get()
            > out_extreme.scene.plot_box.y().get() + out_extreme.scene.plot_box.height().get()
    );
}

#[test]
fn s20_regression_top_clamped_clearance_external_legend_and_viewport_bounds_collisions() {
    use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
    use crate::text::{FontMeasurer, TextMeasureStyle};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let base_theme = sample_theme();

    // Helper: compute exact AABB of a rendered value label `ChartText`.
    let value_label_aabb = |scene: &crate::charts::ChartScene, content: &str| -> Rect {
        let txt = scene
            .primitives
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == content && t.weight == 500 => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing value label `{content}`"));
        let fam_refs: Vec<&str> = scene.font_families.iter().map(String::as_str).collect();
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
    };

    // 1. Top-clamped `yLim` bar with no legend/axisLabel must reserve top clearance so its value
    // label stays strictly inside `[0, viewport]` (`aabb.y >= 0`) with zero diagnostics.
    let vp_reg = ChartViewport::new(pt(400.0), pt(240.0)).unwrap();
    let top_clamped_plain = TimelineBarsInput {
        categories: ["FY22", "FY23"].into_iter().map(str::to_owned).collect(),
        values: vec![150.0, 50.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_plain = render_timeline_bars(&top_clamped_plain, vp_reg, &base_theme, &shaper).unwrap();
    assert!(
        out_plain.diagnostics.is_empty(),
        "top-clamped plain chart should reserve top clearance cleanly, got {:?}",
        out_plain.diagnostics
    );
    let aabb_150_plain = value_label_aabb(&out_plain.scene, "150");
    assert!(
        aabb_150_plain.y().get() >= 0.0,
        "top-clamped value label must stay inside viewport (got top={}pt)",
        aabb_150_plain.y().get()
    );

    // 2. Top-clamped `yLim` bar with `legendLoc: Top` and tall `valueSize: 14pt` must reserve
    // top clearance below the `Top` legend so `"150"` never overlaps the `"Forecast"` swatch/text.
    let mut tall_val_theme = base_theme.clone();
    tall_val_theme.typography.regular.value_size = pt(14.0);
    tall_val_theme.typography.compact.value_size = pt(14.0);
    let top_clamped_legend = TimelineBarsInput {
        categories: ["FY22", "FY23", "FY24E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![150.0, 50.0, 60.0],
        forecast_start: Some(2),
        legend_loc: Some(ChartLegendLoc::Top),
        ..top_clamped_plain.clone()
    };
    let out_top_leg =
        render_timeline_bars(&top_clamped_legend, vp_reg, &tall_val_theme, &shaper).unwrap();
    assert!(
        out_top_leg.diagnostics.is_empty(),
        "top-clamped chart with Top legend should clear legend cleanly, got {:?}",
        out_top_leg.diagnostics
    );
    let aabb_150_leg = value_label_aabb(&out_top_leg.scene, "150");
    let max_legend_swatch_bottom = out_top_leg
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect { rect, .. }
                if rect.y().get() < out_top_leg.scene.plot_box.y().get() =>
            {
                Some(rect.y().get() + rect.height().get())
            }
            _ => None,
        })
        .fold(0.0_f32, f32::max);
    assert!(
        max_legend_swatch_bottom > 0.0 && aabb_150_leg.y().get() > max_legend_swatch_bottom,
        "clamped value label top ({}pt) must sit strictly below Top legend swatch bottom ({}pt)",
        aabb_150_leg.y().get(),
        max_legend_swatch_bottom
    );

    // 3. Auto-domain short chart where an oversized value label reaches into a `Top` external
    // legend must emit `CHART_LABEL_COLLISION` (`overlapping legend`) rather than silently drawing over it.
    let mut huge_val_theme = base_theme.clone();
    huge_val_theme.typography.regular.value_size = pt(20.0);
    huge_val_theme.typography.compact.value_size = pt(20.0);
    let vp_short = ChartViewport::new(pt(240.0), pt(125.0)).unwrap();
    let auto_top_overlap = TimelineBarsInput {
        categories: ["FY22", "FY23", "FY24E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![89.2, 50.0, 60.0],
        forecast_start: Some(2),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_auto_top =
        render_timeline_bars(&auto_top_overlap, vp_short, &huge_val_theme, &shaper).unwrap();
    assert_eq!(
        out_auto_top.diagnostics.len(),
        1,
        "expected single CHART_LABEL_COLLISION against Top legend, got {:?}",
        out_auto_top.diagnostics
    );
    assert_eq!(
        out_auto_top.diagnostics[0].code,
        DiagnosticCode::ChartLabelCollision
    );
    assert_eq!(out_auto_top.diagnostics[0].severity, Severity::Error);
    assert!(
        out_auto_top.diagnostics[0].message.contains("legend"),
        "expected legend overlap detail, got `{}`",
        out_auto_top.diagnostics[0].message
    );

    // 4. Value label extending past the right viewport edge (`x + w > viewport.width`) must emit
    // `CHART_LABEL_COLLISION` (`outside chart bounds`) without needing a sibling collision.
    let vp_narrow = ChartViewport::new(pt(160.0), pt(160.0)).unwrap();
    let right_overflow = TimelineBarsInput {
        categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
        values: vec![10.0, 123_456_789.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.2f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_right = render_timeline_bars(&right_overflow, vp_narrow, &base_theme, &shaper).unwrap();
    assert_eq!(
        out_right.diagnostics.len(),
        1,
        "expected CHART_LABEL_COLLISION for right-edge viewport overflow, got {:?}",
        out_right.diagnostics
    );
    assert_eq!(
        out_right.diagnostics[0].code,
        DiagnosticCode::ChartLabelCollision
    );
    assert_eq!(out_right.diagnostics[0].severity, Severity::Error);
    assert!(
        out_right.diagnostics[0]
            .message
            .contains("outside chart bounds"),
        "expected viewport bounds detail, got `{}`",
        out_right.diagnostics[0].message
    );

    // 5. Auto-domain short chart where an oversized value label extends above `y = 0` with no
    // legend/axisLabel must also emit `CHART_LABEL_COLLISION` (`outside chart bounds`).
    let top_escape = TimelineBarsInput {
        categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
        values: vec![89.2, 10.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let vp_short_plain = ChartViewport::new(pt(240.0), pt(100.0)).unwrap();
    let out_escape =
        render_timeline_bars(&top_escape, vp_short_plain, &huge_val_theme, &shaper).unwrap();
    assert_eq!(
        out_escape.diagnostics.len(),
        1,
        "expected CHART_LABEL_COLLISION for top viewport escape, got {:?}",
        out_escape.diagnostics
    );
    assert_eq!(
        out_escape.diagnostics[0].code,
        DiagnosticCode::ChartLabelCollision
    );
    assert!(
        out_escape.diagnostics[0]
            .message
            .contains("outside chart bounds"),
        "expected viewport bounds detail, got `{}`",
        out_escape.diagnostics[0].message
    );

    // 6. Verify `CartesianPlotContext.external_legend_boxes` populates per-entry rects for `Top`
    // and `Bottom` legends (staying empty for corner legends and `None`).
    let mut frame_spec = base_vertical_spec();
    for (loc, expected_len) in [
        (ChartLegendLoc::Top, 3),
        (ChartLegendLoc::Bottom, 3),
        (ChartLegendLoc::UpperRight, 0),
        (ChartLegendLoc::None, 0),
    ] {
        frame_spec.legend_loc = Some(loc);
        let mut captured_boxes = Vec::new();
        let _ = render_cartesian_frame_with(&frame_spec, vp_reg, &base_theme, &shaper, |ctx| {
            captured_boxes.extend_from_slice(ctx.external_legend_boxes);
            Ok(())
        })
        .unwrap();
        assert_eq!(
            captured_boxes.len(),
            expected_len,
            "unexpected external_legend_boxes count for {loc:?}"
        );
        for b in &captured_boxes {
            assert!(b.width().get() > 0.0 && b.height().get() > 0.0);
            if loc == ChartLegendLoc::Top {
                assert!(b.y().get() + b.height().get() <= vp_reg.height().get());
            } else if loc == ChartLegendLoc::Bottom {
                assert!(b.y().get() > 0.0);
            }
        }
    }

    // 7. Bottom external legend collision with bottom-clamped negative value label emits `CHART_LABEL_COLLISION` mentioning `legend`.
    let bottom_leg_overlap = TimelineBarsInput {
        categories: ["FY22", "FY23", "FY24E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![-120.0, -20.0, -20.0],
        forecast_start: Some(2),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-100.0, 0.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Bottom),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let vp_bottom = ChartViewport::new(pt(240.0), pt(140.0)).unwrap();
    let out_bottom =
        render_timeline_bars(&bottom_leg_overlap, vp_bottom, &huge_val_theme, &shaper).unwrap();
    assert_eq!(
        out_bottom.diagnostics.len(),
        1,
        "expected single CHART_LABEL_COLLISION on bottom legend overlap, got {:?}",
        out_bottom.diagnostics
    );
    assert_eq!(
        out_bottom.diagnostics[0].code,
        DiagnosticCode::ChartLabelCollision
    );
    assert!(
        out_bottom.diagnostics[0].message.contains("legend"),
        "expected bottom legend collision detail, got `{}`",
        out_bottom.diagnostics[0].message
    );
}

fn clipped_children_for_plot(primitives: &[ChartPrimitive], plot_box: Rect) -> &[ChartPrimitive] {
    primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::ClipRect { rect, children } if *rect == plot_box => {
                Some(children.as_slice())
            }
            _ => None,
        })
        .unwrap_or(&[])
}

fn measure_chart_text_aabb(
    shaper: &TextShaper<'_>,
    font_families: &[String],
    txt: &crate::charts::ChartText,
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
fn s21_scenario_3_multi_scenario_lines_sparse_curves_markers_halo_and_f64_slab_clip() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();

    // 1. Direct unit test of overflow-safe f64 vertical slab clipping.
    assert_eq!(
        clip_segment_to_value_slab(0.0, 200.0, 100.0, 300.0, 0.0, 100.0),
        None
    );
    assert_eq!(
        clip_segment_to_value_slab(0.0, -50.0, 100.0, -10.0, 0.0, 100.0),
        None
    );
    // Exact slope check: (0, -100) -> (100, 300) crossing [0, 100] enters at x=25, exits at x=50.
    let ((cx0, cv0), (cx1, cv1)) =
        clip_segment_to_value_slab(0.0, -100.0, 100.0, 300.0, 0.0, 100.0).unwrap();
    assert!((cx0 - 25.0).abs() < 1e-9 && (cv0 - 0.0).abs() < 1e-9);
    assert!((cx1 - 50.0).abs() < 1e-9 && (cv1 - 100.0).abs() < 1e-9);
    // Extreme ±1e308 crossing [-10, 10] both ascending and descending without f64 overflow.
    let ((ex0, ev0), (ex1, ev1)) =
        clip_segment_to_value_slab(10.0, -1e308, 110.0, 1e308, -10.0, 10.0).unwrap();
    assert!((ex0 - 60.0).abs() < 1e-9 && (ev0 - (-10.0)).abs() < 1e-9);
    assert!((ex1 - 60.0).abs() < 1e-9 && (ev1 - 10.0).abs() < 1e-9);
    let ((dx0, dv0), (dx1, dv1)) =
        clip_segment_to_value_slab(10.0, 1e308, 110.0, -1e308, -10.0, 10.0).unwrap();
    assert!((dx0 - 60.0).abs() < 1e-9 && (dv0 - 10.0).abs() < 1e-9);
    assert!((dx1 - 60.0).abs() < 1e-9 && (dv1 - (-10.0)).abs() < 1e-9);

    // 2. Branching dataset: Historical ending at FY24, Bull/Base/Bear starting at FY24,
    // gapped series with None in the middle, isolated single-point series, and SeriesMarker::None series.
    let input = MultiScenarioLinesInput {
        categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Historical".to_owned(),
                values: vec![Some(80.0), Some(92.0), Some(100.0), None, None],
                color: Some(rgb(30, 41, 59)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Auto, // idx 0 -> Circle
            },
            LineSeriesInput {
                name: "Bull".to_owned(),
                values: vec![None, None, Some(100.0), Some(130.0), Some(165.0)],
                color: Some(rgb(16, 185, 129)),
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::Auto, // idx 1 -> TriangleUp (3-pt Polygon)
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![None, None, Some(100.0), Some(115.0), Some(130.0)],
                color: Some(rgb(37, 99, 235)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Auto, // idx 2 -> Square (Rect)
            },
            LineSeriesInput {
                name: "Bear".to_owned(),
                values: vec![None, None, Some(100.0), Some(90.0), Some(75.0)],
                color: Some(rgb(239, 68, 68)),
                line_style: Some(StrokeStyle::Dotted),
                marker: SeriesMarker::Diamond, // explicit override -> 4-pt Polygon
            },
            LineSeriesInput {
                name: "Gapped".to_owned(),
                values: vec![Some(60.0), Some(68.0), None, Some(58.0), Some(50.0)],
                color: Some(rgb(139, 92, 246)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::None, // omitted markers
            },
            LineSeriesInput {
                name: "Spot".to_owned(),
                values: vec![None, Some(140.0), None, None, None],
                color: Some(rgb(245, 158, 11)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Plus, // isolated single point -> 12-pt Polygon, no polyline
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        domain_mode: None,
        end_labels: EndLabelMode::None, // test clean curves/markers without crowded early labels
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };

    let wrapped = ChartRenderSpec::MultiScenarioLines(input.clone());
    assert_eq!(wrapped.preset_name(), "multiScenarioLines");
    let out = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    let out_direct = render_multi_scenario_lines(&input, vp, &theme, &shaper).unwrap();
    assert_eq!(out, out_direct, "render_chart must delegate identically");
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out.diagnostics
    );

    let plot = out.scene.plot_box;
    let clipped = clipped_children_for_plot(&out.scene.primitives, plot);

    // Polylines:
    // - Historical: 1 path (3 pts)
    // - Bull: 1 path (3 pts, Dashed)
    // - Base: 1 path (3 pts)
    // - Bear: 1 path (3 pts, Dotted)
    // - Gapped: 2 separate paths (2 pts + 2 pts across None gap!)
    // - Spot: 0 paths (single isolated point)
    // Total = 6 Path primitives strictly inside ClipRect { rect: plot_box }.
    let paths: Vec<_> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands, stroke, ..
            } => Some((commands, stroke.unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(
        paths.len(),
        6,
        "expected 6 split polyline paths across sparse/gapped/isolated series, got {}",
        paths.len()
    );
    let gapped_paths: Vec<_> = paths
        .iter()
        .filter(|(_, s)| s.color == rgb(139, 92, 246))
        .collect();
    assert_eq!(
        gapped_paths.len(),
        2,
        "gapped series must split into 2 disconnected paths across None"
    );
    assert!(gapped_paths.iter().all(|(cmds, _)| cmds.len() == 2));
    assert!(
        paths.iter().all(|(_, s)| s.color != rgb(245, 158, 11)),
        "isolated single-point series must emit zero polyline paths"
    );
    assert!(
        paths
            .iter()
            .any(|(_, s)| s.color == rgb(16, 185, 129) && s.style == StrokeStyle::Dashed)
    );
    assert!(
        paths
            .iter()
            .any(|(_, s)| s.color == rgb(239, 68, 68) && s.style == StrokeStyle::Dotted)
    );

    // Markers inside ClipRect, all stroked with theme.marker_halo_color:
    // - Historical (Circle): 3 Circles
    // - Bull (TriangleUp): 3 3-vertex Polygons
    // - Base (Square): 3 Rects
    // - Bear (Diamond): 3 4-vertex Polygons
    // - Gapped (None): 0 markers with purple fill
    // - Spot (Plus): 1 12-vertex Polygon
    let circles: Vec<_> = clipped
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Circle { fill: Some(c), stroke: Some(st), .. }
                if *c == rgb(30, 41, 59) && st.color == theme.marker_halo_color
            )
        })
        .collect();
    assert_eq!(circles.len(), 3);

    let tri_ups: Vec<_> = clipped
        .iter()
        .filter(|p| matches!(
            p,
            ChartPrimitive::Polygon { points, fill: Some(c), stroke: Some(st) }
            if points.len() == 3 && *c == rgb(16, 185, 129) && st.color == theme.marker_halo_color
        ))
        .collect();
    assert_eq!(tri_ups.len(), 3);

    let squares: Vec<_> = clipped
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Rect { fill: Some(c), stroke: Some(st), .. }
                if *c == rgb(37, 99, 235) && st.color == theme.marker_halo_color
            )
        })
        .collect();
    assert_eq!(squares.len(), 3);

    let diamonds: Vec<_> = clipped
        .iter()
        .filter(|p| matches!(
            p,
            ChartPrimitive::Polygon { points, fill: Some(c), stroke: Some(st) }
            if points.len() == 4 && *c == rgb(239, 68, 68) && st.color == theme.marker_halo_color
        ))
        .collect();
    assert_eq!(diamonds.len(), 3);

    let plus_markers: Vec<_> = clipped
        .iter()
        .filter(|p| matches!(
            p,
            ChartPrimitive::Polygon { points, fill: Some(c), stroke: Some(st) }
            if points.len() == 12 && *c == rgb(245, 158, 11) && st.color == theme.marker_halo_color
        ))
        .collect();
    assert_eq!(plus_markers.len(), 1);

    // Gapped series with `SeriesMarker::None` emits ZERO markers anywhere.
    let gapped_markers = clipped.iter().filter(|p| match p {
        ChartPrimitive::Circle { fill: Some(c), .. }
        | ChartPrimitive::Rect { fill: Some(c), .. }
        | ChartPrimitive::Polygon { fill: Some(c), .. } => *c == rgb(139, 92, 246),
        _ => false,
    });
    assert_eq!(gapped_markers.count(), 0);

    // Zero Path/marker primitives leak outside ClipRect.
    assert!(!out.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Path { .. } | ChartPrimitive::Circle { .. }
    )));

    // 3. Extreme out-of-range points under explicit `yLim` clip cleanly in f64 without error or drift.
    let extreme_input = MultiScenarioLinesInput {
        categories: ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![LineSeriesInput {
            name: "Extreme".to_owned(),
            values: vec![Some(-1e308), Some(50.0), Some(1e308), Some(200.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_ext = render_multi_scenario_lines(&extreme_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_ext.diagnostics.is_empty(),
        "extreme yLim clipped line must produce zero diagnostics, got {:?}",
        out_ext.diagnostics
    );
    let ext_plot = out_ext.scene.plot_box;
    let ext_clipped = clipped_children_for_plot(&out_ext.scene.primitives, ext_plot);
    // Only index 1 (`50.0`) is inside `[0.0, 100.0]`, so exactly 1 Circle marker emits.
    let ext_circles: Vec<_> = ext_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Circle { .. }))
        .collect();
    assert_eq!(ext_circles.len(), 1);
    // Clipped polyline segments must have all coordinates strictly inside plot_box.
    let ext_paths: Vec<_> = ext_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => Some(commands),
            _ => None,
        })
        .collect();
    assert_eq!(ext_paths.len(), 1);
    for cmd in ext_paths[0] {
        let pt_pos = match *cmd {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => p,
            _ => continue,
        };
        assert!(pt_pos.x.get() >= ext_plot.x().get() - 1e-3);
        assert!(pt_pos.x.get() <= ext_plot.x().get() + ext_plot.width().get() + 1e-3);
        assert!(pt_pos.y.get() >= ext_plot.y().get() - 1e-3);
        assert!(pt_pos.y.get() <= ext_plot.y().get() + ext_plot.height().get() + 1e-3);
    }
}

#[test]
fn s21_scenario_4_right_pad_pav_1d_relaxation_connectors_early_end_and_legend_suppression() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(220.0)).unwrap();

    // 1. Direct exact unit tests of `solve_pav_1d`:
    // Three tightly clustered labels at y = 100, 100.5, 101 with top=5, bot=4, min_gap=2 (sep=11).
    let clustered_pav = solve_pav_1d(
        &[
            PavLabelInput {
                target_y: 100.0,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
            PavLabelInput {
                target_y: 100.5,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
            PavLabelInput {
                target_y: 101.0,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
        ],
        2.0,
        10.0,
        200.0,
    );
    assert_eq!(clustered_pav.len(), 3);
    // L2-optimal mean center is 100.5, so optimal y = [89.5, 100.5, 111.5]!
    assert!((clustered_pav[0] - 89.5).abs() < 1e-9);
    assert!((clustered_pav[1] - 100.5).abs() < 1e-9);
    assert!((clustered_pav[2] - 111.5).abs() < 1e-9);

    // Box-constrained clamping at allowed_top = 10.0 (lo_0 = 15.0):
    let top_clamped_pav = solve_pav_1d(
        &[
            PavLabelInput {
                target_y: 12.0,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
            PavLabelInput {
                target_y: 13.0,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
        ],
        2.0,
        10.0,
        200.0,
    );
    assert!((top_clamped_pav[0] - 15.0).abs() < 1e-9);
    assert!((top_clamped_pav[1] - 26.0).abs() < 1e-9);

    // 2. Clustered terminal values (`100.0`, `100.5`, `101.0`) with default `endLabels: NameAndValue`
    // and omitted `legendLoc`: measured right_pad keeps labels inside viewport, legend suppressed,
    // 1D PAV separates strictly >= min_gap (2.0pt) with 0.6pt connectors and 0 collisions.
    let clustered_input = MultiScenarioLinesInput {
        categories: ["FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Bull Case".to_owned(),
                values: vec![Some(80.0), Some(90.0), Some(98.0), Some(101.0)],
                color: Some(rgb(16, 185, 129)),
                line_style: None,
                marker: SeriesMarker::Auto,
            },
            LineSeriesInput {
                name: "Base Case".to_owned(),
                values: vec![Some(80.0), Some(88.0), Some(95.0), Some(100.5)],
                color: Some(rgb(37, 99, 235)),
                line_style: None,
                marker: SeriesMarker::Auto,
            },
            LineSeriesInput {
                name: "Bear Case".to_owned(),
                values: vec![Some(80.0), Some(85.0), Some(92.0), Some(100.0)],
                color: Some(rgb(239, 68, 68)),
                line_style: None,
                marker: SeriesMarker::Auto,
            },
        ],
        forecast_start: Some(2),
        axis_label: Some("Index".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}").unwrap()),
        y_lim: None,
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };

    let out_clustered = render_multi_scenario_lines(&clustered_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_clustered.diagnostics.is_empty(),
        "PAV must cleanly separate clustered endpoint labels, got {:?}",
        out_clustered.diagnostics
    );

    let plot = out_clustered.scene.plot_box;
    let plot_right = plot.x().get() + plot.width().get();
    // Measured right_pad reserves substantial space on the right for "Bull Case 101.0".
    assert!(
        vp.width().get() - plot_right > 60.0,
        "expected FontMeasurer right_pad > 60pt, got {}",
        vp.width().get() - plot_right
    );

    // Default legend suppressed: no standalone "Bull Case" / "Base Case" legend text exists.
    assert!(
        !out_clustered
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Bull Case"))
    );

    // Find all 3 endpoint labels and verify viewport bounds & vertical gap >= 2.0pt.
    let mut end_label_aabbs: Vec<Rect> = Vec::new();
    for expected in ["Bull Case 101.0", "Base Case 100.5", "Bear Case 100.0"] {
        let txt = out_clustered
            .scene
            .primitives
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == expected => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing endpoint label `{expected}`"));
        assert!(txt.position.x.get() > plot_right);
        let aabb = measure_chart_text_aabb(&shaper, &out_clustered.scene.font_families, txt);
        assert!(aabb.x().get() >= 0.0 && aabb.x().get() + aabb.width().get() <= vp.width().get());
        assert!(aabb.y().get() >= 0.0 && aabb.y().get() + aabb.height().get() <= vp.height().get());
        end_label_aabbs.push(aabb);
    }
    end_label_aabbs.sort_by(|a, b| a.y().get().total_cmp(&b.y().get()));
    for pair in end_label_aabbs.windows(2) {
        let gap = pair[1].y().get() - (pair[0].y().get() + pair[0].height().get());
        assert!(
            gap >= 1.95,
            "expected PAV vertical separation >= 2.0pt, got {gap}pt"
        );
    }

    // Connector lines (`0.6pt` width from `plot_right + 1.5` to `plot_right + 8.0 - 1.5`) must exist for shifted labels.
    let connectors: Vec<_> = out_clustered
        .scene
        .primitives
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                if (stroke.width.get() - 0.6).abs() < 1e-3
                    && (start.x.get() - (plot_right + 1.5)).abs() < 0.05
                    && (end.x.get() - (plot_right + 6.5)).abs() < 0.05
            )
        })
        .collect();
    assert!(
        connectors.len() >= 2,
        "expected >= 2 connector lines for shifted clustered labels, got {}",
        connectors.len()
    );

    // 3. Switching `endLabels: None` activates default `Top` legend with `LegendSwatch::Line { style, marker }`.
    let mut legend_mode_input = clustered_input.clone();
    legend_mode_input.end_labels = EndLabelMode::None;
    let out_legend = render_multi_scenario_lines(&legend_mode_input, vp, &theme, &shaper).unwrap();
    assert!(out_legend.diagnostics.is_empty());
    // Plot area expands rightward because right_pad = 0pt when endLabels == None.
    assert!(
        out_legend.scene.plot_box.width().get() > plot.width().get() + 50.0,
        "endLabels: None must reclaim right_pad"
    );
    // Top legend renders series names and line swatches above plot_box.y().
    for name in ["Bull Case", "Base Case", "Bear Case"] {
        assert!(out_legend.scene.primitives.iter().any(|p| matches!(
            p,
            ChartPrimitive::Text(t) if t.content == name && t.position.y.get() < out_legend.scene.plot_box.y().get()
        )));
    }
    let swatch_lines = out_legend
        .scene
        .primitives
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                if start.y.get() < out_legend.scene.plot_box.y().get()
                    && ((end.x.get() - start.x.get()) - 16.0).abs() < 0.1
                    && (stroke.width.get() - 1.5).abs() < 0.05
            )
        })
        .count();
    assert_eq!(
        swatch_lines, 3,
        "expected 3 LegendSwatch::Line swatches in Top legend"
    );

    // 4. `endLabels: Name` renders name-only endpoint labels; early-ending series label flips below
    // when near plot_top and uses PAV when multiple series terminate at the same early index.
    let early_input = MultiScenarioLinesInput {
        categories: ["FY22", "FY23", "FY24", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Hist A".to_owned(),
                values: vec![Some(80.0), Some(100.0), None, None],
                color: Some(rgb(30, 41, 59)),
                line_style: None,
                marker: SeriesMarker::Circle,
            },
            LineSeriesInput {
                name: "Hist B".to_owned(),
                values: vec![Some(78.0), Some(99.5), None, None],
                color: Some(rgb(100, 116, 139)),
                line_style: None,
                marker: SeriesMarker::Square,
            },
            LineSeriesInput {
                name: "Proj".to_owned(),
                values: vec![None, Some(100.0), Some(100.0), Some(100.0)],
                color: Some(rgb(37, 99, 235)),
                line_style: None,
                marker: SeriesMarker::Diamond,
            },
        ],
        forecast_start: Some(2),
        axis_label: Some("Revenue".to_owned()),
        value_fmt: None,
        y_lim: Some((50.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::Name,
        legend_loc: Some(ChartLegendLoc::Top), // verifies top_pad keeps "Proj" at plot_top below Top legend!
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_early = render_multi_scenario_lines(&early_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_early.diagnostics.is_empty(),
        "early-ending PAV + top_pad right-edge label must produce 0 collisions, got {:?}",
        out_early.diagnostics
    );

    // 5. Severely undersized height where 9 clustered endpoint labels cannot fit emits CHART_LABEL_COLLISION.
    let mut many_series = Vec::new();
    for i in 0..9 {
        many_series.push(LineSeriesInput {
            name: format!("S{i}"),
            values: vec![Some(50.0), Some(50.0 + (i as f64) * 0.1)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
        });
    }
    let short_crowded = MultiScenarioLinesInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: many_series,
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}").unwrap()),
        y_lim: None,
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    // Height 92pt gives plot_box height ~56pt (> min_plot_size 50pt) so NOT CHART_TOO_SMALL,
    // while 9 labels of ~8.5pt height (~76.5pt) cannot fit -> CHART_LABEL_COLLISION!
    let vp_short = ChartViewport::new(pt(360.0), pt(92.0)).unwrap();
    let out_short = render_multi_scenario_lines(&short_crowded, vp_short, &theme, &shaper).unwrap();
    assert!(
        out_short
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error),
        "expected CHART_LABEL_COLLISION when 9 endpoint labels cannot fit in short viewport, got {:?}",
        out_short.diagnostics
    );
}

#[test]
fn s21_scenario_5_mark_auto_domain_extents_reference_line_and_ylim_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    let marks_high = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 300.0,
            label: Some("Target 300".to_owned()),
            color: Some(rgb(220, 38, 38)),
            line_style: Some(StrokeStyle::Dotted),
        }),
        ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 260.0,
            text: "Stretch".to_owned(),
            color: None,
        }),
    ];
    assert_eq!(
        collect_mark_domain_values(&marks_high).unwrap(),
        vec![300.0, 260.0]
    );

    // 1. `timelineBars`: marks exceeding primary bar max (140 -> 300) expand auto-domain cleanly.
    let tb_input = TimelineBarsInput {
        categories: ["FY22", "FY23", "FY24"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 120.0, 140.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: marks_high.clone(),
    };
    let out_tb = render_timeline_bars(&tb_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_tb.diagnostics.is_empty(),
        "expected 0 diagnostics on timelineBars with marks, got {:?}",
        out_tb.diagnostics
    );
    // Tick "300" must appear because auto-domain expanded to enclose referenceLine(300.0)!
    assert!(
        out_tb
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "300" && t.anchor == ChartTextAnchor::End)),
        "expected value tick >= 300 from mark auto-domain extent"
    );
    // Reference line must live inside ClipRect with red Dotted 1.0pt stroke spanning full plot width.
    let tb_plot = out_tb.scene.plot_box;
    let tb_clipped = clipped_children_for_plot(&out_tb.scene.primitives, tb_plot);
    let ref_line = tb_clipped.iter().find(|p| {
        matches!(
            p,
            ChartPrimitive::Line { start, end, stroke }
            if stroke.color == rgb(220, 38, 38)
                && stroke.style == StrokeStyle::Dotted
                && (stroke.width.get() - 1.0).abs() < 1e-3
                && (start.x.get() - tb_plot.x().get()).abs() < 0.05
                && (end.x.get() - (tb_plot.x().get() + tb_plot.width().get())).abs() < 0.05
        )
    });
    assert!(
        ref_line.is_some(),
        "expected clipped Dotted red 1.0pt referenceLine"
    );
    // Because referenceLine is at y = plot_top (value == d_max == 300), its label must flip BELOW the line!
    let ref_lbl = out_tb
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Target 300" => Some(t),
            _ => None,
        })
        .expect("expected Target 300 label");
    assert_eq!(ref_lbl.baseline, ChartTextBaseline::Hanging);
    assert!(ref_lbl.position.y.get() > tb_plot.y().get());

    // 2. `multiScenarioLines`: marks below min (40 vs series 100..130) expand AutoFit domain down to <= 40,
    // and default referenceLine uses Dashed + theme.reference_line_color (`0.75pt` in compact viewport).
    let compact_vp = ChartViewport::new(pt(280.0), pt(175.0)).unwrap();
    let msl_input = MultiScenarioLinesInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Core".to_owned(),
            values: vec![Some(100.0), Some(115.0), Some(130.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        domain_mode: Some(ValueDomainMode::AutoFit),
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 40.0,
            label: Some("Floor".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_msl = render_multi_scenario_lines(&msl_input, compact_vp, &theme, &shaper).unwrap();
    assert!(
        out_msl.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out_msl.diagnostics
    );
    let msl_clipped = clipped_children_for_plot(&out_msl.scene.primitives, out_msl.scene.plot_box);
    assert!(msl_clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Line { stroke, .. }
        if stroke.color == theme.reference_line_color
            && stroke.style == StrokeStyle::Dashed
            && (stroke.width.get() - 0.75).abs() < 1e-3
    )));
    // Minimum Y tick must be <= 40 (and strictly below series min 100) because auto-domain
    // expanded downward to enclose referenceLine(40.0).
    let min_msl_tick = out_msl
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::End && t.tnum => {
                t.content.parse::<f64>().ok()
            }
            _ => None,
        })
        .fold(f64::INFINITY, f64::min);
    assert!(
        min_msl_tick <= 40.0,
        "expected AutoFit domain min tick <= 40.0 from referenceLine extent, got {min_msl_tick}"
    );

    // 3. Under explicit `yLim: (0, 150)`, out-of-range marks (including 1e308 and -1e308) clip away
    // cleanly without error, clipped lines/dots, or disembodied labels.
    let clipped_marks_tb = TimelineBarsInput {
        y_lim: Some((0.0, 150.0)),
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 1e308,
                label: Some("Ghost High".to_owned()),
                color: None,
                line_style: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: -1e308,
                text: "Ghost Low".to_owned(),
                color: None,
            }),
        ],
        ..tb_input
    };
    let out_clipped = render_timeline_bars(&clipped_marks_tb, vp, &theme, &shaper).unwrap();
    assert!(
        out_clipped.diagnostics.is_empty(),
        "out-of-range marks under explicit yLim must clip cleanly, got {:?}",
        out_clipped.diagnostics
    );
    assert!(
        !out_clipped
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Ghost High" || t.content == "Ghost Low")),
        "out-of-range marks must not emit floating labels"
    );
    let out_clipped_plot =
        clipped_children_for_plot(&out_clipped.scene.primitives, out_clipped.scene.plot_box);
    assert!(
        !out_clipped_plot.iter().any(|p| matches!(
            p,
            ChartPrimitive::Line { .. } | ChartPrimitive::Circle { .. }
        )),
        "out-of-range marks must not emit clipped lines or dots"
    );
}

#[test]
fn s21_scenario_6_callout_obstacle_placement_legend_card_ray_clearance_and_collisions() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. Direct unit tests for Liang-Barsky ray-AABB, interior overlap, and segment-segment intersection.
    let box_a = Aabb::from_ltrb(10.0, 10.0, 30.0, 30.0);
    assert!(segment_intersects_aabb(
        Segment2D {
            x1: 0.0,
            y1: 20.0,
            x2: 40.0,
            y2: 20.0
        },
        box_a
    ));
    assert!(!segment_intersects_aabb(
        Segment2D {
            x1: 0.0,
            y1: 0.0,
            x2: 40.0,
            y2: 5.0
        },
        box_a
    ));
    // Boundary-only grazing segment has 0 interior overlap length.
    assert_eq!(
        segment_interior_overlap_length(
            Segment2D {
                x1: 0.0,
                y1: 10.0,
                x2: 40.0,
                y2: 10.0
            },
            box_a
        ),
        0.0
    );
    assert!(
        (segment_interior_overlap_length(
            Segment2D {
                x1: 0.0,
                y1: 20.0,
                x2: 40.0,
                y2: 20.0
            },
            box_a
        ) - 20.0)
            .abs()
            < 1e-9
    );
    assert!(segments_intersect(
        Segment2D {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 10.0
        },
        Segment2D {
            x1: 0.0,
            y1: 10.0,
            x2: 10.0,
            y2: 0.0
        }
    ));
    assert!(!segments_intersect(
        Segment2D {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 0.0
        },
        Segment2D {
            x1: 0.0,
            y1: 5.0,
            x2: 10.0,
            y2: 5.0
        }
    ));
    assert!(segments_intersect(
        Segment2D {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 0.0
        },
        Segment2D {
            x1: 5.0,
            y1: 0.0,
            x2: 15.0,
            y2: 0.0
        }
    ));

    // 2. Corner `legend_card_box` + multiple callouts + polyline/marker obstacles:
    // callouts steer cleanly around legend card, series geometry, and each other with 0 collisions.
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();
    let accent_red = rgb(220, 38, 38);
    let msl_callouts = MultiScenarioLinesInput {
        categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Bull Scenario".to_owned(),
                values: vec![
                    Some(80.0),
                    Some(95.0),
                    Some(120.0),
                    Some(150.0),
                    Some(180.0),
                ],
                color: Some(rgb(16, 185, 129)),
                line_style: None,
                marker: SeriesMarker::Circle,
            },
            LineSeriesInput {
                name: "Bear Scenario".to_owned(),
                values: vec![Some(80.0), Some(75.0), Some(70.0), Some(60.0), Some(50.0)],
                color: Some(rgb(239, 68, 68)),
                line_style: None,
                marker: SeriesMarker::Square,
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: Some((20.0, 220.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::UpperLeft), // corner legend card obstacle!
        legend_ncol: None,
        marks: vec![
            // Anchor right below/near UpperLeft legend card -> must steer around legend_card_box!
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 155.0,
                text: "Guidance".to_owned(),
                color: Some(accent_red),
            }),
            // Second callout near first -> must also steer clear of first callout & lines!
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 120.0,
                text: "Inflection".to_owned(),
                color: None,
            }),
        ],
    };

    let out_ok = render_multi_scenario_lines(&msl_callouts, vp, &theme, &shaper).unwrap();
    assert!(
        out_ok.diagnostics.is_empty(),
        "unobstructed callouts must avoid legend_card_box and series with 0 collisions, got {:?}",
        out_ok.diagnostics
    );

    // Find legend card box and callout card boxes and prove strict non-overlap.
    let legend_card = out_ok
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(f),
                stroke: Some(s),
                ..
            } if *f == theme.legend_card_fill && s.color == theme.legend_card_border => Some(*rect),
            _ => None,
        })
        .expect("expected corner legend card");

    let callout_cards: Vec<Rect> = out_ok
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill: Some(f),
                stroke: Some(s),
            } if *f == theme.callout_fill
                && (*radius == pt(2.0))
                && (s.width.get() - 0.75).abs() < 1e-3 =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        callout_cards.len(),
        2,
        "expected 2 rounded unclipped callout cards"
    );
    let legend_aabb = Aabb::from_rect(legend_card);
    for card in &callout_cards {
        let ca = Aabb::from_rect(*card);
        assert!(
            !ca.overlaps(legend_aabb),
            "callout card {ca:?} must not overlap corner legend card {legend_aabb:?}"
        );
    }
    assert!(
        !Aabb::from_rect(callout_cards[0]).overlaps(Aabb::from_rect(callout_cards[1])),
        "multiple callout cards must not overlap each other"
    );

    // Target dots (`2.5pt` regular + halo) and `0.75pt` leader lines must live inside ClipRect!
    let clipped_ok = clipped_children_for_plot(&out_ok.scene.primitives, out_ok.scene.plot_box);
    let target_dots = clipped_ok
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Circle { radius, stroke: Some(st), .. }
                if (radius.get() - 2.5).abs() < 1e-3 && st.color == theme.marker_halo_color
            )
        })
        .count();
    assert_eq!(target_dots, 2, "expected 2 clipped callout target dots");
    let leaders = clipped_ok
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { stroke, .. } if (stroke.width.get() - 0.75).abs() < 1e-3
            )
        })
        .count();
    assert_eq!(leaders, 2, "expected 2 clipped callout leader lines");

    // 2b. Ray-AABB leader clearance: when a series line runs horizontally right above a callout
    // anchor (`value = 100`, line at `value = 112`) so a Tier 1 `N` card itself has zero overlap
    // with the line while its `N` leader ray WOULD cross the line, the solver must steer away
    // from `N` (e.g. `E`/`W`/`S`) to achieve `leader_crossings == 0`!
    let ray_test_input = MultiScenarioLinesInput {
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Barrier".to_owned(),
            values: vec![Some(112.0), Some(112.0), Some(112.0)],
            color: Some(rgb(37, 99, 235)),
            line_style: None,
            marker: SeriesMarker::None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 200.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 100.0,
            text: "Clear".to_owned(),
            color: Some(accent_red),
        })],
    };
    let out_ray = render_multi_scenario_lines(&ray_test_input, vp, &theme, &shaper).unwrap();
    assert!(out_ray.diagnostics.is_empty());
    let ray_clipped = clipped_children_for_plot(&out_ray.scene.primitives, out_ray.scene.plot_box);
    let (leader_start, leader_end) = ray_clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == accent_red && (stroke.width.get() - 0.75).abs() < 1e-3 =>
            {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");
    let barrier_y = ray_clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => match commands.first() {
                Some(PathCommand::MoveTo(pt)) => Some(pt.y.get()),
                _ => None,
            },
            _ => None,
        })
        .expect("expected barrier polyline");
    // Barrier sits strictly above anchor (`barrier_y < leader_start.y`); leader must NOT cross upward past barrier_y!
    assert!(barrier_y < leader_start.y.get());
    assert!(
        leader_end.y.get() > barrier_y,
        "callout leader ({:?} -> {:?}) must steer around horizontal barrier at y={barrier_y}pt",
        leader_start,
        leader_end
    );

    // 3. Genuinely overcrowded chart with residual overlap > 0 emits CHART_LABEL_COLLISION.
    let tight_vp = ChartViewport::new(pt(210.0), pt(135.0)).unwrap();
    let crowded_callouts = TimelineBarsInput {
        categories: ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![95.0, 95.0, 95.0, 95.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 50.0,
                text: "Long Callout Annotation One".to_owned(),
                color: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 50.0,
                text: "Long Callout Annotation Two".to_owned(),
                color: None,
            }),
        ],
    };
    let out_crowded = render_timeline_bars(&crowded_callouts, tight_vp, &theme, &shaper).unwrap();
    let collision_diags: Vec<_> = out_crowded
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error)
        .collect();
    assert_eq!(
        collision_diags.len(),
        1,
        "overcrowded callouts must emit single CHART_LABEL_COLLISION, got {:?}",
        out_crowded.diagnostics
    );
    assert!(
        collision_diags[0].message.contains("callout"),
        "expected callout detail in collision diagnostic, got `{}`",
        collision_diags[0].message
    );
    assert!(
        collision_diags[0]
            .message
            .starts_with("chart value labels overlap ("),
        "expected S20 value-label prefix when show_values=true, got `{}`",
        collision_diags[0].message
    );

    let crowded_no_values = TimelineBarsInput {
        show_values: false,
        ..crowded_callouts
    };
    let out_crowded_no_vals =
        render_timeline_bars(&crowded_no_values, tight_vp, &theme, &shaper).unwrap();
    let no_val_diags: Vec<_> = out_crowded_no_vals
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error)
        .collect();
    assert_eq!(no_val_diags.len(), 1);
    assert!(
        no_val_diags[0]
            .message
            .starts_with("chart labels overlap (")
            && no_val_diags[0].message.contains("callout"),
        "expected `chart labels overlap (...)` prefix when show_values=false, got `{}`",
        no_val_diags[0].message
    );

    // 4. Deduplicated MISSING_GLYPH across series names, referenceLine label, and callout text.
    let cjk_msl = MultiScenarioLinesInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![LineSeriesInput {
            name: "乐观".to_owned(),
            values: vec![Some(10.0), Some(20.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 15.0,
                label: Some("目标".to_owned()),
                color: None,
                line_style: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 20.0,
                text: "峰值".to_owned(),
                color: None,
            }),
        ],
    };
    let out_cjk = render_multi_scenario_lines(&cjk_msl, vp, &theme, &shaper).unwrap();
    let mg: Vec<_> = out_cjk
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::MissingGlyph && d.severity == Severity::Error)
        .collect();
    assert_eq!(mg.len(), 1);
    assert_eq!(
        mg[0].message, "missing glyphs: U+4E50, U+89C2, U+76EE, U+6807, U+5CF0, U+503C",
        "expected 6 deduplicated CJK glyphs across series/refLine/callout"
    );

    // 5. Programmatic ChartError checks for invalid MultiScenarioLinesInput & ChartMark.
    let mut bad_empty_series = msl_callouts.clone();
    bad_empty_series.series.clear();
    assert!(matches!(
        render_multi_scenario_lines(&bad_empty_series, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let mut bad_all_null = msl_callouts.clone();
    bad_all_null.series[0].values = vec![None; 5];
    assert!(matches!(
        render_multi_scenario_lines(&bad_all_null, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let mut bad_mark_idx = msl_callouts;
    bad_mark_idx.marks = vec![ChartMark::Callout(CalloutMark {
        category_index: 99,
        value: 100.0,
        text: "Bad".to_owned(),
        color: None,
    })];
    assert!(matches!(
        render_multi_scenario_lines(&bad_mark_idx, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
}

#[test]
fn s21_regression_pav_f32_quantization_viewport_bottom_and_bottom_legend_bounds() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);

    // Tall value font (`37.3pt`) vs tiny tick font (`6.0pt`) causes `plot_bottom + bot_offset`
    // to clamp against viewport bottom (`h = 120.0`) and against `Bottom` legend (`h = 140.0`).
    // Feasible PAV placements must NEVER emit spurious `CHART_LABEL_COLLISION` from `f32` rounding.
    let mut theme = sample_theme();
    theme.typography.regular.value_size = pt(37.3);
    theme.typography.compact.value_size = pt(37.3);
    theme.typography.regular.tick_size = pt(6.0);
    theme.typography.compact.tick_size = pt(6.0);
    theme.typography.regular.legend_size = pt(6.0);
    theme.typography.compact.legend_size = pt(6.0);

    let base_low = MultiScenarioLinesInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![LineSeriesInput {
            name: "Low".to_owned(),
            values: vec![Some(50.0), Some(0.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };

    // 1. Viewport-bottom clamping swept across fractional heights around `120.0pt`.
    for step in 0..=10 {
        let h = 118.0 + (step as f32) * 0.5;
        let vp = ChartViewport::new(pt(420.0), pt(h)).unwrap();
        let out = render_multi_scenario_lines(&base_low, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "viewport-bottom PAV clamp at h={h} must emit zero spurious collisions, got {:?}",
            out.diagnostics
        );
    }

    // 2. `Bottom` external legend clamping swept across fractional heights around `140.0pt`.
    let mut bottom_leg_low = base_low;
    bottom_leg_low.legend_loc = Some(ChartLegendLoc::Bottom);
    for step in 0..=10 {
        let h = 138.0 + (step as f32) * 0.5;
        let vp = ChartViewport::new(pt(420.0), pt(h)).unwrap();
        let out = render_multi_scenario_lines(&bottom_leg_low, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "Bottom-legend PAV clamp at h={h} must emit zero spurious collisions, got {:?}",
            out.diagnostics
        );
    }
}

#[test]
fn s21_regression_premeasured_endpoint_missing_glyph_parity_under_chart_too_small() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // CJK `series[0].name` with default `legendLoc: None` (legend suppressed) and `endLabels: NameAndValue`:
    // both readable and `CHART_TOO_SMALL` viewports must emit the exact same `MISSING_GLYPH` diagnostic!
    let cjk_series = MultiScenarioLinesInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![LineSeriesInput {
            name: "乐观预期".to_owned(),
            values: vec![Some(10.0), Some(20.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };

    let readable_vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
    let tiny_vp = ChartViewport::new(pt(95.0), pt(65.0)).unwrap();

    let out_readable =
        render_multi_scenario_lines(&cjk_series, readable_vp, &theme, &shaper).unwrap();
    let out_tiny = render_multi_scenario_lines(&cjk_series, tiny_vp, &theme, &shaper).unwrap();

    let readable_mg = out_readable
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("readable chart must emit MISSING_GLYPH for CJK series name");
    let tiny_mg = out_tiny
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect(
            "CHART_TOO_SMALL chart must also emit MISSING_GLYPH for pre-measured CJK series name",
        );
    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall),
        "expected CHART_TOO_SMALL on tiny viewport"
    );
    assert_eq!(
        tiny_mg.message, readable_mg.message,
        "MISSING_GLYPH message must have exact parity between readable and CHART_TOO_SMALL viewports"
    );
    assert_eq!(
        tiny_mg.message,
        "missing glyphs: U+4E50, U+89C2, U+9884, U+671F"
    );
}

#[test]
fn s21_secondary_paths_ref_line_legend_card_flip_and_zero_anchored_domain_mode() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(240.0)).unwrap();

    // (a) `referenceLine` label strictly below `plot_top` whose `RightAbove` candidate overlaps
    // `UpperRight` `legend_card_box` shifts to open `LeftAbove` (`Start`, `Alphabetic`), and flips
    // to `RightBelow` (`End`, `Hanging`) when `LeftAbove` is also obstructed by series geometry.
    let base_ref_flip = MultiScenarioLinesInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Series Alpha".to_owned(),
            values: vec![Some(20.0), Some(30.0), Some(40.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 83.0,
            label: Some("Threshold".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_flip = render_multi_scenario_lines(&base_ref_flip, vp, &theme, &shaper).unwrap();
    assert!(
        out_flip.diagnostics.is_empty(),
        "shifted referenceLine label avoiding UpperRight legend card must produce 0 collisions, got {:?}",
        out_flip.diagnostics
    );
    let plot_flip = out_flip.scene.plot_box;
    let ref_y = clipped_children_for_plot(&out_flip.scene.primitives, plot_flip)
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. }
                if stroke.color == theme.reference_line_color =>
            {
                Some(start.y.get())
            }
            _ => None,
        })
        .expect("expected clipped referenceLine");
    // Prove the referenceLine is strictly far enough below plot_top that `above` would NOT exceed plot_top!
    assert!(
        ref_y - plot_flip.y().get() > 20.0,
        "referenceLine (y={ref_y}) must sit well below plot_top ({}) so shift is driven strictly by UpperRight legend_card_box",
        plot_flip.y().get()
    );
    let ref_txt = out_flip
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Threshold" => Some(t),
            _ => None,
        })
        .expect("expected Threshold label");
    assert_eq!(
        (ref_txt.anchor, ref_txt.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::Alphabetic),
        "referenceLine label overlapping UpperRight legend card must shift to open LeftAbove"
    );
    assert!(ref_txt.position.y.get() < ref_y);

    // When `LeftAbove` is also obstructed by descending series geometry, falls back to `RightBelow` (`Hanging`)!
    let mut both_top_blocked = base_ref_flip.clone();
    both_top_blocked.categories = ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    both_top_blocked.series = vec![LineSeriesInput {
        name: "Series Alpha".to_owned(),
        values: vec![
            Some(87.0),
            Some(87.0),
            Some(87.0),
            Some(30.0),
            Some(30.0),
            Some(30.0),
        ],
        color: None,
        line_style: None,
        marker: SeriesMarker::Circle,
    }];
    let out_below = render_multi_scenario_lines(&both_top_blocked, vp, &theme, &shaper).unwrap();
    assert!(out_below.diagnostics.is_empty());
    let below_txt = out_below
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Threshold" => Some(t),
            _ => None,
        })
        .expect("expected Threshold label in both-top-blocked case");
    assert_eq!(
        (below_txt.anchor, below_txt.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Hanging),
        "when both RightAbove (legend) and LeftAbove (series) are obstructed, label must flip to RightBelow"
    );
    assert!(below_txt.position.y.get() > ref_y);

    // Control: with `legend_loc: None` at the exact same `value: 83.0`, label stays `RightAbove` (`End`, `Alphabetic`)!
    let mut no_legend_control = base_ref_flip;
    no_legend_control.legend_loc = Some(ChartLegendLoc::None);
    let out_ctrl = render_multi_scenario_lines(&no_legend_control, vp, &theme, &shaper).unwrap();
    assert!(out_ctrl.diagnostics.is_empty());
    let ctrl_txt = out_ctrl
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Threshold" => Some(t),
            _ => None,
        })
        .expect("expected control Threshold label");
    assert_eq!(
        (ctrl_txt.anchor, ctrl_txt.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Alphabetic),
        "without UpperRight legend card, referenceLine at 83.0 must stay RightAbove"
    );

    // (b) `multiScenarioLines` explicit `domain_mode: Some(ValueDomainMode::ZeroAnchored)` vs default `AutoFit`.
    let autofit_spec = MultiScenarioLinesInput {
        categories: ["FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![LineSeriesInput {
            name: "Revenue".to_owned(),
            values: vec![Some(80.0), Some(95.0), Some(110.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        domain_mode: None, // defaults to AutoFit
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let mut zero_anchored_spec = autofit_spec.clone();
    zero_anchored_spec.domain_mode = Some(ValueDomainMode::ZeroAnchored);

    let min_y_tick = |out: &crate::charts::ChartOutput| -> f64 {
        out.scene
            .primitives
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::End && t.tnum => {
                    t.content.parse::<f64>().ok()
                }
                _ => None,
            })
            .fold(f64::INFINITY, f64::min)
    };

    let out_auto = render_multi_scenario_lines(&autofit_spec, vp, &theme, &shaper).unwrap();
    let out_zero = render_multi_scenario_lines(&zero_anchored_spec, vp, &theme, &shaper).unwrap();
    assert!(out_auto.diagnostics.is_empty());
    assert!(out_zero.diagnostics.is_empty());
    assert!(
        min_y_tick(&out_auto) >= 75.0,
        "default AutoFit on [80, 110] must not anchor at 0, got min tick {}",
        min_y_tick(&out_auto)
    );
    assert_eq!(
        min_y_tick(&out_zero),
        0.0,
        "explicit ZeroAnchored on [80, 110] must anchor minimum Y tick at 0"
    );
}

#[test]
fn reference_line_four_slot_auto_scoring_avoids_bars_lines_legends_and_prior_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();

    let find_label =
        |out: &crate::charts::ChartOutput, content: &str| -> crate::charts::ChartText {
            out.scene
                .primitives
                .iter()
                .find_map(|p| match p {
                    ChartPrimitive::Text(t) if t.content == content => Some(t.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("expected label `{content}`"))
        };

    // 1. Ascending timelineBars: right side of y=500 overlaps FY26E/FY27E bars and `$518M` label;
    // left side above FY21..FY24 is open -> chooses LeftAbove with 0 diagnostics.
    let ascending_bars = TimelineBarsInput {
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25E", "FY26E", "FY27E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![148.0, 200.0, 258.0, 334.0, 426.0, 518.0, 635.0],
        forecast_start: Some(4),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_lim: Some((0.0, 740.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 500.0,
            label: Some("$500M Milestone".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_bars = render_timeline_bars(&ascending_bars, vp, &theme, &shaper).unwrap();
    assert!(
        out_bars.diagnostics.is_empty(),
        "expected 0 diagnostics when referenceLine shifts to open LeftAbove, got {:?}",
        out_bars.diagnostics
    );
    let bars_lbl = find_label(&out_bars, "$500M Milestone");
    assert_eq!(bars_lbl.anchor, ChartTextAnchor::Start);
    assert_eq!(bars_lbl.baseline, ChartTextBaseline::Alphabetic);

    // 2. Ascending multiScenarioLines: right side of y=700 crosses Bull/Base polylines;
    // left side is open -> chooses LeftAbove.
    let ascending_lines = MultiScenarioLinesInput {
        categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Bull".to_owned(),
                values: vec![
                    None,
                    None,
                    Some(342.0),
                    Some(462.0),
                    Some(598.0),
                    Some(742.0),
                    Some(865.0),
                ],
                color: None,
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::TriangleUp,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![
                    Some(204.0),
                    Some(266.0),
                    Some(342.0),
                    Some(438.0),
                    Some(536.0),
                    Some(634.0),
                    Some(720.0),
                ],
                color: None,
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("ARR ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_lim: None,
        domain_mode: Some(ValueDomainMode::ZeroAnchored),
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 700.0,
            label: Some("Board FY28 Target".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_lines = render_multi_scenario_lines(&ascending_lines, vp, &theme, &shaper).unwrap();
    assert!(out_lines.diagnostics.is_empty());
    let lines_lbl = find_label(&out_lines, "Board FY28 Target");
    assert_eq!(lines_lbl.anchor, ChartTextAnchor::Start);
    assert_eq!(lines_lbl.baseline, ChartTextBaseline::Alphabetic);

    // 3. Two unobstructed reference lines at the same value: first takes RightAbove,
    // second dodges first placed ref label into LeftAbove with 0 diagnostics.
    let dual_refs = TimelineBarsInput {
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![20.0, 25.0, 22.0, 28.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 75.0,
                label: Some("Cap A".to_owned()),
                color: None,
                line_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 75.0,
                label: Some("Cap B".to_owned()),
                color: None,
                line_style: None,
            }),
        ],
    };
    let out_dual = render_timeline_bars(&dual_refs, vp, &theme, &shaper).unwrap();
    assert!(
        out_dual.diagnostics.is_empty(),
        "second referenceLine label must dodge first without collision, got {:?}",
        out_dual.diagnostics
    );
    let cap_a = find_label(&out_dual, "Cap A");
    let cap_b = find_label(&out_dual, "Cap B");
    assert_eq!(
        (cap_a.anchor, cap_a.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Alphabetic)
    );
    assert_eq!(
        (cap_b.anchor, cap_b.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::Alphabetic)
    );

    // 4. RightAbove blocked by single-row UpperRight legend AND LeftAbove blocked by tall left bar -> RightBelow.
    let right_below_bars = TimelineBarsInput {
        values: vec![95.0, 20.0, 20.0, 20.0],
        forecast_start: Some(2),
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: std::num::NonZeroUsize::new(2),
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 88.0,
            label: Some("Target Threshold".to_owned()),
            color: None,
            line_style: None,
        })],
        ..dual_refs.clone()
    };
    let out_rb = render_timeline_bars(&right_below_bars, vp, &theme, &shaper).unwrap();
    assert!(out_rb.diagnostics.is_empty());
    let rb_lbl = find_label(&out_rb, "Target Threshold");
    assert_eq!(
        (rb_lbl.anchor, rb_lbl.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Hanging)
    );

    // 5. RightAbove + RightBelow blocked by tall right bar AND LeftAbove blocked by single-row UpperLeft legend -> LeftBelow.
    let left_below_bars = TimelineBarsInput {
        values: vec![20.0, 20.0, 20.0, 95.0],
        forecast_start: Some(2),
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: std::num::NonZeroUsize::new(2),
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 88.0,
            label: Some("Floor Threshold".to_owned()),
            color: None,
            line_style: None,
        })],
        ..dual_refs
    };
    let out_lb = render_timeline_bars(&left_below_bars, vp, &theme, &shaper).unwrap();
    assert!(out_lb.diagnostics.is_empty());
    let lb_lbl = find_label(&out_lb, "Floor Threshold");
    assert_eq!(
        (lb_lbl.anchor, lb_lbl.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::Hanging)
    );
}

#[test]
fn callout_leader_avoids_value_label_without_bar_top_graze_penalty() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(405.5), pt(315.0)).unwrap();
    let callout_color = rgb(217, 119, 6);

    // 1. Ascending timelineBars matching showcase Exhibit 1: bar-top callout on FY25E (426)
    // has open space to the West (`y == bar_top` boundary graze on FY25E itself) while
    // upward rays (`N`/`NE`/`NW`) cross the `$426M` value label -> leader must not intersect `$426M`.
    let spec = TimelineBarsInput {
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25E", "FY26E", "FY27E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![148.0, 200.0, 258.0, 334.0, 426.0, 518.0, 635.0],
        forecast_start: Some(4),
        actual_color: None,
        forecast_color: None,
        actual_label: Some("Actual".to_owned()),
        forecast_label: Some("Forecast".to_owned()),
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_lim: Some((0.0, 740.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 4,
            value: 426.0,
            text: "Copilot GA (+28% YoY)".to_owned(),
            color: Some(callout_color),
        })],
    };
    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out.diagnostics
    );
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let (start, end) = clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == callout_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");
    let val_lbl = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$426M" => Some(t),
            _ => None,
        })
        .expect("expected $426M value label");
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        "$426M",
        &TextMeasureStyle {
            families: &families,
            size: val_lbl.size,
            weight: val_lbl.weight,
            italic: val_lbl.italic,
            letter_spacing: Pt::ZERO,
            tnum: val_lbl.tnum,
        },
    );
    let val_rect = chart_text_aabb(
        val_lbl.position,
        val_lbl.anchor,
        val_lbl.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap();
    let leader_seg = crate::charts::marks::Segment2D {
        x1: f64::from(start.x.get()),
        y1: f64::from(start.y.get()),
        x2: f64::from(end.x.get()),
        y2: f64::from(end.y.get()),
    };
    assert!(
        !crate::charts::marks::segment_intersects_aabb(leader_seg, Aabb::from_rect(val_rect)),
        "callout leader ({start:?} -> {end:?}) must not cross `$426M` label ({val_rect:?})"
    );
    assert!(
        end.x.get() < start.x.get() && (end.y.get() - start.y.get()).abs() < 0.05,
        "expected horizontal West leader grazing bar top, got ({start:?} -> {end:?})"
    );
}

#[test]
fn callout_leader_prefers_crossing_series_segment_over_hard_text_label() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(240.0)).unwrap();
    let callout_color = rgb(14, 165, 233);

    // Anchor at (Q2, 50): wide referenceLine label at y=53 sits strictly above y=50 (stays RightAbove
    // with 0 overlap) covering N/NE/NW (`hard = 1, series = 0`), while flat series at y=50 and y=44
    // intersect E/W and S/SE/SW (`hard = 0, series = 1`). Under flat crossing counts, N (`dir_idx = 0`)
    // ties at 1 and cuts through the label; with `(hard, series)` precedence, the leader crosses a
    // series line instead of readable text.
    let spec = MultiScenarioLinesInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![
            LineSeriesInput {
                name: "Mid".to_owned(),
                values: vec![Some(50.0), Some(50.0), Some(50.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
            },
            LineSeriesInput {
                name: "Below".to_owned(),
                values: vec![Some(44.0), Some(44.0), Some(44.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 53.0,
                label: Some("WIDE REFERENCE THRESHOLD ACROSS PLOT CENTER".to_owned()),
                color: None,
                line_style: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 50.0,
                text: "Note".to_owned(),
                color: Some(callout_color),
            }),
        ],
    };
    let out = render_multi_scenario_lines(&spec, vp, &theme, &shaper).unwrap();
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let (start, end) = clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == callout_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");
    let ref_lbl = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "WIDE REFERENCE THRESHOLD ACROSS PLOT CENTER" =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected ref label");
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &ref_lbl.content,
        &TextMeasureStyle {
            families: &families,
            size: ref_lbl.size,
            weight: ref_lbl.weight,
            italic: ref_lbl.italic,
            letter_spacing: Pt::ZERO,
            tnum: ref_lbl.tnum,
        },
    );
    let ref_rect = chart_text_aabb(
        ref_lbl.position,
        ref_lbl.anchor,
        ref_lbl.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap();
    let leader_seg = crate::charts::marks::Segment2D {
        x1: f64::from(start.x.get()),
        y1: f64::from(start.y.get()),
        x2: f64::from(end.x.get()),
        y2: f64::from(end.y.get()),
    };
    assert!(
        !crate::charts::marks::segment_intersects_aabb(leader_seg, Aabb::from_rect(ref_rect)),
        "callout leader ({start:?} -> {end:?}) must avoid crossing referenceLine label ({ref_rect:?})"
    );
}

#[test]
fn reference_line_label_emits_callout_fill_backdrop_only_when_overlapping_series() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // Case A: Mid-height reference line across tall bars (reproduces portrait appendix exhibit).
    let occluded = TimelineBarsInput {
        categories: ["2026E", "2027E", "2028E", "2029E", "2030E", "2031E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![145.0, 218.0, 304.0, 246.0, 358.0, 224.0],
        forecast_start: Some(0),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 165.0,
            label: Some("TLA maturity (2029)".to_owned()),
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        })],
    };
    let vp_wide_short = ChartViewport::new(pt(552.0), pt(120.0)).unwrap();
    let out_occ = render_timeline_bars(&occluded, vp_wide_short, &theme, &shaper).unwrap();
    assert!(
        out_occ.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out_occ.diagnostics
    );
    let label_idx = out_occ
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "TLA maturity (2029)"))
        .expect("expected referenceLine label text");
    let ChartPrimitive::Text(ref_text) = &out_occ.scene.primitives[label_idx] else {
        unreachable!();
    };
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &ref_text.content,
        &TextMeasureStyle {
            families: &families,
            size: ref_text.size,
            weight: ref_text.weight,
            italic: ref_text.italic,
            letter_spacing: Pt::ZERO,
            tnum: ref_text.tnum,
        },
    );
    let text_rect = chart_text_aabb(
        ref_text.position,
        ref_text.anchor,
        ref_text.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap();
    assert!(
        label_idx > 0,
        "expected backdrop Rect immediately before occluded referenceLine label"
    );
    match &out_occ.scene.primitives[label_idx - 1] {
        ChartPrimitive::Rect {
            rect, fill, stroke, ..
        } => {
            assert_eq!(*fill, Some(theme.callout_fill));
            assert_eq!(*stroke, None);
            let pill = Aabb::from_rect(*rect);
            let txt = Aabb::from_rect(text_rect);
            assert!(
                pill.left < txt.left
                    && pill.right > txt.right
                    && pill.top < txt.top
                    && pill.bottom > txt.bottom,
                "expected backdrop pill {pill:?} to strictly enclose label {txt:?}"
            );
        }
        other => panic!(
            "expected callout_fill backdrop Rect before occluded referenceLine label, got {other:?}"
        ),
    }

    // Case B: Open-air reference line label must NOT emit a backdrop Rect.
    let open_air = TimelineBarsInput {
        categories: ["FY22", "FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 120.0, 140.0, 420.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: Some((0.0, 500.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 350.0,
            label: Some("Open target".to_owned()),
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        })],
    };
    let vp_reg = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let out_open = render_timeline_bars(&open_air, vp_reg, &theme, &shaper).unwrap();
    assert!(out_open.diagnostics.is_empty());
    let open_idx = out_open
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Open target"))
        .expect("expected open-air referenceLine label");
    let has_backdrop = open_idx > 0
        && matches!(
            &out_open.scene.primitives[open_idx - 1],
            ChartPrimitive::Rect { fill, stroke: None, .. } if *fill == Some(theme.callout_fill)
        );
    assert!(
        !has_backdrop,
        "open-air referenceLine label must stay unboxed without a backdrop Rect"
    );
}

#[test]
fn reference_line_stroke_breaks_around_intersecting_bar_value_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let ref_color = rgb(192, 57, 43);

    // Reproduces 4:5 revenue chart where y=750 reference line passes directly through `$718`.
    let spec = TimelineBarsInput {
        categories: ["FY23", "FY24", "FY25", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![540.0, 592.0, 646.0, 718.0, 801.0, 892.0],
        forecast_start: Some(3),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: Some((0.0, 1000.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 750.0,
                label: Some("Prior plan".to_owned()),
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 300.0,
                label: None,
                color: Some(rgb(15, 77, 146)),
                line_style: Some(StrokeStyle::Dotted),
            }),
        ],
    };
    let vp = ChartViewport::new(pt(468.0), pt(260.0)).unwrap();
    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out.diagnostics
    );

    let lbl_718 = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$718" => Some(t),
            _ => None,
        })
        .expect("expected `$718` bar value label");
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &lbl_718.content,
        &TextMeasureStyle {
            families: &families,
            size: lbl_718.size,
            weight: lbl_718.weight,
            italic: lbl_718.italic,
            letter_spacing: Pt::ZERO,
            tnum: lbl_718.tnum,
        },
    );
    let aabb_718 = Aabb::from_rect(
        chart_text_aabb(
            lbl_718.position,
            lbl_718.anchor,
            lbl_718.baseline,
            TextBoxMetrics::from_measured(&measured),
        )
        .unwrap(),
    );

    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let broken_segs: Vec<(Point, Point)> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == ref_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    assert!(
        broken_segs.len() >= 2,
        "expected referenceLine at 750 to split around `$718`, got {} segment(s): {broken_segs:?}",
        broken_segs.len()
    );
    for (s, e) in &broken_segs {
        let seg = crate::charts::marks::Segment2D {
            x1: f64::from(s.x.get()),
            y1: f64::from(s.y.get()),
            x2: f64::from(e.x.get()),
            y2: f64::from(e.y.get()),
        };
        assert!(
            !crate::charts::marks::segment_intersects_aabb(seg, aabb_718),
            "referenceLine segment {seg:?} must not intersect `$718` label {aabb_718:?}"
        );
    }

    // Non-intersecting reference line at y=300 stays a single contiguous segment.
    let unbroken_count = clipped
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { stroke, .. } if stroke.color == rgb(15, 77, 146)
            )
        })
        .count();
    assert_eq!(
        unbroken_count, 1,
        "unobstructed referenceLine must stay 1 segment"
    );
}

#[test]
fn early_ending_line_label_avoids_sibling_polylines_and_backs_occluded_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();

    let extract_line_segments =
        |out: &crate::charts::ChartOutput, color: Rgba| -> Vec<crate::charts::marks::Segment2D> {
            let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
            let mut segs = Vec::new();
            for p in clipped {
                if let ChartPrimitive::Path {
                    commands,
                    stroke: Some(stroke),
                    ..
                } = p
                    && stroke.color == color
                {
                    let mut cur: Option<Point> = None;
                    for cmd in commands {
                        match cmd {
                            PathCommand::MoveTo(pt) => cur = Some(*pt),
                            PathCommand::LineTo(pt) => {
                                if let Some(prev) = cur {
                                    segs.push(crate::charts::marks::Segment2D {
                                        x1: f64::from(prev.x.get()),
                                        y1: f64::from(prev.y.get()),
                                        x2: f64::from(pt.x.get()),
                                        y2: f64::from(pt.y.get()),
                                    });
                                }
                                cur = Some(*pt);
                            }
                            PathCommand::QuadTo { to, .. } | PathCommand::CubicTo { to, .. } => {
                                cur = Some(*to);
                            }
                            PathCommand::Close => {}
                        }
                    }
                }
            }
            segs
        };

    let measure_aabb = |t: &crate::charts::ChartText| -> Aabb {
        let m = shaper.measure_text(
            &t.content,
            &TextMeasureStyle {
                families: &families,
                size: t.size,
                weight: t.weight,
                italic: t.italic,
                letter_spacing: Pt::ZERO,
                tnum: t.tnum,
            },
        );
        Aabb::from_rect(
            chart_text_aabb(
                t.position,
                t.anchor,
                t.baseline,
                TextBoxMetrics::from_measured(&m),
            )
            .unwrap(),
        )
    };

    // Case A (reproduces exec summary Exhibit 2): Consensus ends below Base with wide open space beneath.
    let base_color = rgb(41, 132, 209);
    let case_a = MultiScenarioLinesInput {
        categories: ["FY25", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Upside".to_owned(),
                values: vec![Some(115.0), Some(134.0), Some(158.0), Some(184.0)],
                color: Some(rgb(0, 53, 107)),
                line_style: None,
                marker: SeriesMarker::Circle,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![Some(115.0), Some(128.0), Some(144.0), Some(158.0)],
                color: Some(base_color),
                line_style: None,
                marker: SeriesMarker::TriangleUp,
            },
            LineSeriesInput {
                name: "Consensus".to_owned(),
                values: vec![Some(115.0), Some(122.0), Some(131.0), None],
                color: Some(rgb(157, 195, 230)),
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::Square,
            },
            LineSeriesInput {
                name: "Downside".to_owned(),
                values: vec![Some(115.0), Some(108.0), Some(104.0), Some(109.0)],
                color: Some(rgb(31, 122, 112)),
                line_style: None,
                marker: SeriesMarker::Diamond,
            },
        ],
        forecast_start: Some(1),
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_a = render_multi_scenario_lines(
        &case_a,
        ChartViewport::new(pt(340.0), pt(128.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(out_a.diagnostics.is_empty(), "{:?}", out_a.diagnostics);
    let cons_lbl = out_a
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Consensus $131" => Some(t),
            _ => None,
        })
        .expect("expected Consensus early-end label");
    let cons_aabb = measure_aabb(cons_lbl);
    for seg in extract_line_segments(&out_a, base_color) {
        assert!(
            crate::charts::marks::segment_interior_overlap_length(seg, cons_aabb) == 0.0,
            "Consensus label {cons_aabb:?} should avoid crossing Base polyline {seg:?}"
        );
    }

    // Case B (reproduces dark Exhibit 4): Peer Avg ends at FY26E with Accelerated rising sharply to its right.
    let accel_color = rgb(96, 165, 250);
    let case_b = MultiScenarioLinesInput {
        categories: ["FY24", "FY25", "FY26E", "FY27E", "FY28E", "FY29E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Accelerated".to_owned(),
                values: vec![
                    Some(37.8),
                    Some(40.5),
                    Some(44.8),
                    Some(49.5),
                    Some(54.2),
                    Some(58.6),
                ],
                color: Some(accel_color),
                line_style: None,
                marker: SeriesMarker::Circle,
            },
            LineSeriesInput {
                name: "Base Plan".to_owned(),
                values: vec![
                    Some(37.8),
                    Some(40.5),
                    Some(44.0),
                    Some(47.4),
                    Some(50.8),
                    Some(53.4),
                ],
                color: Some(rgb(56, 189, 248)),
                line_style: None,
                marker: SeriesMarker::Square,
            },
            LineSeriesInput {
                name: "Peer Avg".to_owned(),
                values: vec![Some(42.0), Some(44.2), Some(46.0), None, None, None],
                color: Some(rgb(163, 163, 163)),
                line_style: Some(StrokeStyle::Dotted),
                marker: SeriesMarker::None,
            },
        ],
        forecast_start: Some(2),
        axis_label: Some("% of Revenue".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}%").unwrap()),
        y_lim: None,
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_b = render_multi_scenario_lines(
        &case_b,
        ChartViewport::new(pt(430.0), pt(290.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(out_b.diagnostics.is_empty(), "{:?}", out_b.diagnostics);
    let peer_lbl = out_b
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Peer Avg 46.0%" => Some(t),
            _ => None,
        })
        .expect("expected Peer Avg early-end label");
    let peer_aabb = measure_aabb(peer_lbl);
    for seg in extract_line_segments(&out_b, accel_color) {
        assert!(
            crate::charts::marks::segment_interior_overlap_length(seg, peer_aabb) == 0.0,
            "Peer Avg label {peer_aabb:?} should shift left to avoid crossing Accelerated polyline {seg:?}"
        );
    }

    // Case C: Early-ending label boxed in above and below by crossing lines gets a callout_fill backdrop pill.
    let case_c = MultiScenarioLinesInput {
        categories: ["C0", "C1", "C2", "C3"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Top".to_owned(),
                values: vec![Some(53.0), Some(53.0), Some(53.0), Some(53.0)],
                color: Some(rgb(0, 53, 107)),
                line_style: None,
                marker: SeriesMarker::None,
            },
            LineSeriesInput {
                name: "Bot".to_owned(),
                values: vec![Some(47.0), Some(47.0), Some(47.0), Some(47.0)],
                color: Some(rgb(31, 122, 112)),
                line_style: None,
                marker: SeriesMarker::None,
            },
            LineSeriesInput {
                name: "Early".to_owned(),
                values: vec![Some(50.0), Some(50.0), None, None],
                color: Some(rgb(192, 57, 43)),
                line_style: None,
                marker: SeriesMarker::None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::Name,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_c = render_multi_scenario_lines(
        &case_c,
        ChartViewport::new(pt(300.0), pt(120.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let early_idx = out_c
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Early"))
        .expect("expected Early label");
    assert!(
        early_idx > 0
            && matches!(
                &out_c.scene.primitives[early_idx - 1],
                ChartPrimitive::Rect { fill, stroke: None, .. } if *fill == Some(theme.callout_fill)
            ),
        "expected callout_fill backdrop Rect behind trapped early-ending label"
    );
}

#[test]
fn stacked_timeline_bars_scenario_1_positive_stack_colors_separators_legend_and_totals() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let explicit_color = rgb(147, 51, 234);

    let spec = StackedTimelineBarsInput {
        categories: vec!["FY22".to_owned(), "FY23".to_owned(), "FY24".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![40.0, 50.0, 60.0],
                color: Some(explicit_color),
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![20.0, 25.0, 30.0],
                color: None,
            },
            BarSeriesInput {
                name: "Services".to_owned(),
                values: vec![10.0, 15.0, 20.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        show_totals: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    let wrapped = ChartRenderSpec::StackedTimelineBars(spec.clone());
    assert_eq!(wrapped.preset_name(), "stackedTimelineBars");
    let out_direct = render_stacked_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    let out_dispatch = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    assert_eq!(out_direct, out_dispatch);
    assert!(
        out_direct.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out_direct.diagnostics
    );
    assert_eq!(out_direct.scene.clip_state, ChartClipState::Unclipped);

    // 3 columns x (3 segment rects + 2 interior horizontal separators) emitted per column with
    // each column's separators strictly after its segment rects.
    let children =
        clipped_children_for_plot(&out_direct.scene.primitives, out_direct.scene.plot_box);
    assert_eq!(children.len(), 3 * (3 + 2));

    let expected_colors = [explicit_color, theme.series[1], theme.series[2]];
    let plot_bottom =
        out_direct.scene.plot_box.y().get() + out_direct.scene.plot_box.height().get();
    let band_scale = BandScale::new(
        &spec.categories,
        (
            out_direct.scene.plot_box.x(),
            out_direct.scene.plot_box.right().unwrap(),
        ),
        STACKED_TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();

    for col in 0..3 {
        let base = col * 5;
        let mut rects = Vec::new();
        for s in 0..3 {
            let ChartPrimitive::Rect {
                rect,
                radius,
                fill,
                stroke,
            } = &children[base + s]
            else {
                panic!("expected segment Rect at col {col} slot {s}");
            };
            assert_eq!(*radius, Pt::ZERO);
            assert_eq!(*stroke, None);
            assert_eq!(*fill, Some(expected_colors[s]));
            assert!((rect.width().get() - band_scale.band_width().get()).abs() < 1e-3);
            rects.push(*rect);
        }
        // Contiguous upward stacking from 0.0 (plot_bottom).
        assert!((rects[0].bottom().unwrap().get() - plot_bottom).abs() < 0.02);
        assert!((rects[1].bottom().unwrap().get() - rects[0].y().get()).abs() < 0.02);
        assert!((rects[2].bottom().unwrap().get() - rects[1].y().get()).abs() < 0.02);

        // Two interior 0.5pt solid marker_halo_color separators between touching segments.
        for sep_idx in 0..2 {
            let ChartPrimitive::Line { start, end, stroke } = &children[base + 3 + sep_idx] else {
                panic!("expected separator Line after rects at col {col} sep {sep_idx}");
            };
            assert_eq!(stroke.color, theme.marker_halo_color);
            assert!((stroke.width.get() - 0.5).abs() < 1e-4);
            assert_eq!(stroke.style, StrokeStyle::Solid);
            assert!((start.y.get() - end.y.get()).abs() < 1e-4);
            assert!((start.x.get() - rects[0].x().get()).abs() < 1e-3);
            assert!((end.x.get() - rects[0].right().unwrap().get()).abs() < 1e-3);
            let boundary_y = rects[sep_idx].y().get();
            assert!((start.y.get() - boundary_y).abs() < 0.02);
        }
    }

    // Default Top legend lists all 3 series in declaration order with LegendSwatch::Box (8x8pt).
    let plot_top = out_direct.scene.plot_box.y().get();
    let legend_labels: Vec<&str> = out_direct
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.position.y.get() < plot_top
                    && ["Core", "Cloud", "Services"].contains(&t.content.as_str()) =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_labels, vec!["Core", "Cloud", "Services"]);
    let legend_box_swatches: Vec<Rgba> = out_direct
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(c),
                ..
            } if rect.y().get() < plot_top
                && (rect.width().get() - 8.0).abs() < 0.05
                && (rect.height().get() - 8.0).abs() < 0.05 =>
            {
                Some(*c)
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_box_swatches, expected_colors);

    // SemiBold (600) 'tnum' net-total labels above each pos_sums[i] with 3.5pt regular gap.
    let totals: Vec<&_> = out_direct
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.weight == 600 => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(totals.len(), 3);
    let expected_texts = ["$70M", "$90M", "$110M"];
    for (col, (lbl, exp_text)) in totals.iter().zip(expected_texts).enumerate() {
        assert_eq!(lbl.content, exp_text);
        assert!(lbl.tnum);
        assert_eq!(lbl.color, theme.label_color);
        assert_eq!(lbl.anchor, ChartTextAnchor::Middle);
        assert_eq!(lbl.baseline, ChartTextBaseline::Alphabetic);
        let ChartPrimitive::Rect { rect: top_rect, .. } = children[col * 5 + 2] else {
            panic!("expected top segment rect");
        };
        assert!(((top_rect.y().get() - 3.5) - lbl.position.y.get()).abs() < 0.05);
    }

    // 4th series wraps palette modulo `theme.series.len()`.
    let mut four_series = spec;
    four_series.series.push(BarSeriesInput {
        name: "Other".to_owned(),
        values: vec![5.0, 5.0, 5.0],
        color: None,
    });
    let out_four = render_stacked_timeline_bars(&four_series, vp, &theme, &shaper).unwrap();
    let fourth_fill =
        match &clipped_children_for_plot(&out_four.scene.primitives, out_four.scene.plot_box)[3] {
            ChartPrimitive::Rect { fill, .. } => *fill,
            _ => None,
        };
    assert_eq!(fourth_fill, Some(theme.series[0]));
}

#[test]
fn stacked_timeline_bars_scenario_2_diverging_stacks_and_zero_omission() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // Col 0: mixed net-positive [30, -10, 20] -> pos=50, neg=-10, net=40 (Above 50; seps at 0, 30)
    // Col 1: mixed net-negative [10, -40, 0]  -> pos=10, neg=-40, net=-30 (Above 10; sep at 0 only)
    // Col 2: purely negative    [0, -15, -25] -> pos=0, neg=-40, net=-40 (Below -40; sep at -15 only)
    // Col 3: all zero           [0, 0, 0]     -> 0 rects, 0 seps, net=0 (Above 0)
    // Col 4: positive w/ gap 0  [15, 0, 25]   -> 2 rects, 1 sep at 15, net=40 (Above 40)
    let spec = StackedTimelineBarsInput {
        categories: ["C0", "C1", "C2", "C3", "C4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "S0".to_owned(),
                values: vec![30.0, 10.0, 0.0, 0.0, 15.0],
                color: None,
            },
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![-10.0, -40.0, -15.0, 0.0, 0.0],
                color: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![20.0, 0.0, -25.0, 0.0, 25.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-50.0, 60.0)),
        show_totals: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();
    let out = render_stacked_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let children = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let band = BandScale::new(
        &spec.categories,
        (out.scene.plot_box.x(), out.scene.plot_box.right().unwrap()),
        STACKED_TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let y_scale = LinearScale::new(
        (-50.0, 60.0),
        (out.scene.plot_box.bottom().unwrap(), out.scene.plot_box.y()),
    )
    .unwrap();
    let y_of = |v: f64| y_scale.map(v).unwrap().get();

    let col_primitives = |col: usize| -> (Vec<Rect>, Vec<f32>) {
        let sx = band.start(col).unwrap().get();
        let mut rects = Vec::new();
        let mut sep_ys = Vec::new();
        for p in children {
            match p {
                ChartPrimitive::Rect { rect, .. } if (rect.x().get() - sx).abs() < 0.05 => {
                    rects.push(*rect);
                }
                ChartPrimitive::Line { start, .. } if (start.x.get() - sx).abs() < 0.05 => {
                    sep_ys.push(start.y.get());
                }
                _ => {}
            }
        }
        (rects, sep_ys)
    };

    let (r0, s0) = col_primitives(0);
    assert_eq!(r0.len(), 3);
    assert!((r0[0].y().get() - y_of(30.0)).abs() < 0.05);
    assert!((r0[0].bottom().unwrap().get() - y_of(0.0)).abs() < 0.05);
    assert!((r0[1].y().get() - y_of(0.0)).abs() < 0.05);
    assert!((r0[1].bottom().unwrap().get() - y_of(-10.0)).abs() < 0.05);
    assert!((r0[2].y().get() - y_of(50.0)).abs() < 0.05);
    assert!((r0[2].bottom().unwrap().get() - y_of(30.0)).abs() < 0.05);
    assert_eq!(s0.len(), 2);
    assert!((s0[0] - y_of(0.0)).abs() < 0.05);
    assert!((s0[1] - y_of(30.0)).abs() < 0.05);

    let (r1, s1) = col_primitives(1);
    assert_eq!(r1.len(), 2);
    assert!((r1[0].y().get() - y_of(10.0)).abs() < 0.05);
    assert!((r1[0].bottom().unwrap().get() - y_of(0.0)).abs() < 0.05);
    assert!((r1[1].y().get() - y_of(0.0)).abs() < 0.05);
    assert!((r1[1].bottom().unwrap().get() - y_of(-40.0)).abs() < 0.05);
    assert_eq!(s1.len(), 1);
    assert!((s1[0] - y_of(0.0)).abs() < 0.05);

    let (r2, s2) = col_primitives(2);
    assert_eq!(r2.len(), 2);
    // Negative segments stack downward contiguously from 0.0: [0 -> -15], [-15 -> -40].
    assert!((r2[0].y().get() - y_of(0.0)).abs() < 0.05);
    assert!((r2[0].bottom().unwrap().get() - y_of(-15.0)).abs() < 0.05);
    assert!((r2[1].y().get() - y_of(-15.0)).abs() < 0.05);
    assert!((r2[1].bottom().unwrap().get() - y_of(-40.0)).abs() < 0.05);
    assert_eq!(s2.len(), 1);
    assert!((s2[0] - y_of(-15.0)).abs() < 0.05);

    let (r3, s3) = col_primitives(3);
    assert!(r3.is_empty(), "all-zero column must emit zero rects");
    assert!(s3.is_empty(), "all-zero column must emit zero separators");

    let (r4, s4) = col_primitives(4);
    assert_eq!(r4.len(), 2);
    assert_eq!(s4.len(), 1);
    assert!((s4[0] - y_of(15.0)).abs() < 0.05);

    let totals: Vec<&_> = out
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.weight == 600 => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(totals.len(), 5);
    // Col 0: "40" Above 50
    assert_eq!(totals[0].content, "40");
    assert_eq!(totals[0].baseline, ChartTextBaseline::Alphabetic);
    assert!((totals[0].position.y.get() - (y_of(50.0) - 3.5)).abs() < 0.05);
    // Col 1: mixed net-negative "-30" Above pos_sums[1] = 10
    assert_eq!(totals[1].content, "-30");
    assert_eq!(totals[1].baseline, ChartTextBaseline::Alphabetic);
    assert!((totals[1].position.y.get() - (y_of(10.0) - 3.5)).abs() < 0.05);
    // Col 2: purely negative "-40" Below neg_sums[2] = -40 (Hanging)
    assert_eq!(totals[2].content, "-40");
    assert_eq!(totals[2].baseline, ChartTextBaseline::Hanging);
    assert!((totals[2].position.y.get() - (y_of(-40.0) + 3.5)).abs() < 0.05);
    // Col 3: all zero "0" Above 0
    assert_eq!(totals[3].content, "0");
    assert_eq!(totals[3].baseline, ChartTextBaseline::Alphabetic);
    assert!((totals[3].position.y.get() - (y_of(0.0) - 3.5)).abs() < 0.05);
    // Col 4: "40" Above 40
    assert_eq!(totals[4].content, "40");
    assert_eq!(totals[4].baseline, ChartTextBaseline::Alphabetic);
}

#[test]
fn stacked_timeline_bars_scenario_3_forecast_zone_preserves_series_colors_and_legend() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    let spec = StackedTimelineBarsInput {
        categories: ["FY22", "FY23", "FY24E", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "NA".to_owned(),
                values: vec![30.0, 35.0, 42.0, 50.0],
                color: None,
            },
            BarSeriesInput {
                name: "EMEA".to_owned(),
                values: vec![20.0, 22.0, 28.0, 34.0],
                color: None,
            },
        ],
        forecast_start: Some(2),
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();
    let out = render_stacked_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    // Background forecastZoneFill rect covers categories 2..4 (right half of plotBox).
    let zone_rect = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Rect { rect, fill, .. } if *fill == Some(theme.forecast_zone_fill) => {
                Some(*rect)
            }
            _ => None,
        })
        .expect("expected forecastZoneFill rect");
    let plot_mid_x = out.scene.plot_box.x().get() + out.scene.plot_box.width().get() * 0.5;
    assert!((zone_rect.x().get() - plot_mid_x).abs() < 0.2);
    assert!(
        (zone_rect.right().unwrap().get() - out.scene.plot_box.right().unwrap().get()).abs() < 0.2
    );

    // Every column (both actual 0..2 and forecast 2..4) preserves exact series colors.
    let seg_fills: Vec<Rgba> = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box)
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect { fill: Some(c), .. } => Some(*c),
            _ => None,
        })
        .collect();
    assert_eq!(
        seg_fills,
        vec![
            theme.series[0],
            theme.series[1],
            theme.series[0],
            theme.series[1],
            theme.series[0],
            theme.series[1],
            theme.series[0],
            theme.series[1],
        ]
    );
    assert!(!seg_fills.contains(&theme.forecast_color));

    // No auto Actual/Forecast legend entries.
    let all_texts: Vec<&str> = out
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(all_texts.contains(&"NA") && all_texts.contains(&"EMEA"));
    assert!(!all_texts.contains(&"Actual") && !all_texts.contains(&"Forecast"));
}

#[test]
fn stacked_timeline_bars_scenario_4_auto_domain_headroom_and_show_totals_false() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();

    let make = |show_totals: bool| StackedTimelineBarsInput {
        categories: vec!["Pos".to_owned(), "Neg".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![60.0, -40.0],
                color: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![40.0, -60.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_totals,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };

    let out_with = render_stacked_timeline_bars(&make(true), vp, &theme, &shaper).unwrap();
    let out_without = render_stacked_timeline_bars(&make(false), vp, &theme, &shaper).unwrap();

    let total_count = |out: &crate::charts::ChartOutput| {
        out.scene
            .primitives
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Text(t) if t.weight == 600))
            .count()
    };
    assert_eq!(total_count(&out_with), 2);
    assert_eq!(total_count(&out_without), 0);

    // Without headroom, pos_sum=100 & neg_sum=-100 fit inside [-100, 100]; with 12% headroom
    // (124 / -124), ticks strictly expand beyond 100 and -100.
    let tick_values = |out: &crate::charts::ChartOutput| -> Vec<i32> {
        let plot_left = out.scene.plot_box.x().get();
        out.scene
            .primitives
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t) if t.weight == 400 && t.position.x.get() < plot_left => {
                    t.content.parse::<i32>().ok()
                }
                _ => None,
            })
            .collect()
    };
    let ticks_with = tick_values(&out_with);
    let ticks_without = tick_values(&out_without);
    assert_eq!(*ticks_without.iter().max().unwrap(), 100);
    assert_eq!(*ticks_without.iter().min().unwrap(), -100);
    assert!(*ticks_with.iter().max().unwrap() > 100);
    assert!(*ticks_with.iter().min().unwrap() < -100);
}

#[test]
fn stacked_timeline_bars_scenario_5_explicit_ylim_clipping_top_pad_and_missing_glyph_parity() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. Exact boundary equality stays Unclipped.
    let exact = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![20.0],
                color: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![40.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 60.0)),
        show_totals: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_exact = render_stacked_timeline_bars(&exact, vp, &theme, &shaper).unwrap();
    assert_eq!(out_exact.scene.clip_state, ChartClipState::Unclipped);
    assert!(
        out_exact.diagnostics.is_empty(),
        "{:?}",
        out_exact.diagnostics
    );

    // top_pad increases plot_box.y when show_totals=true vs show_totals=false under explicit yLim.
    let mut exact_no_totals = exact.clone();
    exact_no_totals.show_totals = false;
    let out_no_totals =
        render_stacked_timeline_bars(&exact_no_totals, vp, &theme, &shaper).unwrap();
    assert!(out_exact.scene.plot_box.y().get() > out_no_totals.scene.plot_box.y().get() + 4.0);

    // 2. Narrower yLim skips fully out-of-range segment [50..80], clamps [20..50], keeps only sep at 20.
    let narrow = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S0".to_owned(),
                values: vec![20.0],
                color: None,
            },
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![30.0],
                color: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![30.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 40.0)),
        show_totals: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_narrow = render_stacked_timeline_bars(&narrow, vp, &theme, &shaper).unwrap();
    assert_eq!(out_narrow.scene.clip_state, ChartClipState::Clipped);
    let narrow_children =
        clipped_children_for_plot(&out_narrow.scene.primitives, out_narrow.scene.plot_box);
    let rect_count = narrow_children
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Rect { .. }))
        .count();
    let sep_count = narrow_children
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
        .count();
    assert_eq!(rect_count, 2, "segment [50..80] must be skipped");
    assert_eq!(
        sep_count, 1,
        "only interior separator at 20 inside (0, 40) expected"
    );
    let ChartPrimitive::Rect {
        rect: clamped_rect, ..
    } = narrow_children[1]
    else {
        panic!("expected clamped second rect");
    };
    let expected_clamped_top = out_narrow.scene.plot_box.y().get() - 1.0;
    assert!((clamped_rect.y().get() - expected_clamped_top).abs() < 0.05);

    // 3. Truncated non-zero baseline (0.0 < d_min and 0.0 > d_max) sets Clipped.
    let mut trunc_pos = exact.clone();
    trunc_pos.series[0].values = vec![0.0];
    trunc_pos.series[1].values = vec![0.0];
    trunc_pos.y_lim = Some((10.0, 60.0));
    let out_trunc_pos = render_stacked_timeline_bars(&trunc_pos, vp, &theme, &shaper).unwrap();
    assert_eq!(out_trunc_pos.scene.clip_state, ChartClipState::Clipped);

    let mut trunc_neg = trunc_pos;
    trunc_neg.y_lim = Some((-60.0, -10.0));
    let out_trunc_neg = render_stacked_timeline_bars(&trunc_neg, vp, &theme, &shaper).unwrap();
    assert_eq!(out_trunc_neg.scene.clip_state, ChartClipState::Clipped);

    // 4. Mark clipping sets Clipped even when bars fit inside yLim.
    let mut mark_clip = exact.clone();
    mark_clip.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 90.0,
        label: Some("High".to_owned()),
        color: None,
        line_style: None,
    })];
    let out_mark_clip = render_stacked_timeline_bars(&mark_clip, vp, &theme, &shaper).unwrap();
    assert_eq!(out_mark_clip.scene.clip_state, ChartClipState::Clipped);

    // 5. Extreme ±1e308 crossing segments clamp safely without overflow.
    let extreme = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Pos".to_owned(),
                values: vec![1.0e308],
                color: None,
            },
            BarSeriesInput {
                name: "Neg".to_owned(),
                values: vec![-1.0e308],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-50.0, 50.0)),
        show_totals: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_extreme = render_stacked_timeline_bars(&extreme, vp, &theme, &shaper).unwrap();
    assert_eq!(out_extreme.scene.clip_state, ChartClipState::Clipped);
    assert_eq!(
        clipped_children_for_plot(&out_extreme.scene.primitives, out_extreme.scene.plot_box).len(),
        3
    ); // 2 rects + sep at 0.0

    // 6. Unmapped glyphs on both Below and Above total labels preserve column order and surface
    //    identically across readable, auto-domain, and CHART_TOO_SMALL viewports under explicit yLim,
    //    while Below-only columns keep top_pad == 0.
    struct TotalLabelMissingGlyphMeasurer<'a>(&'a dyn FontMeasurer);
    impl FontMeasurer for TotalLabelMissingGlyphMeasurer<'_> {
        fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
            let mut m = self.0.measure_text(text, style);
            if style.weight == 600 {
                let codepoint = match text {
                    "-33" => Some('\u{E001}'),
                    "77" => Some('\u{E002}'),
                    _ => None,
                };
                if let Some(codepoint) = codepoint {
                    m.missing_glyphs.push(MissingGlyph {
                        codepoint,
                        byte_offset: 0,
                        run_index: 0,
                    });
                }
            }
            m
        }
        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            self.0.cap_height_pt(style)
        }
    }
    let wrapped_measurer = TotalLabelMissingGlyphMeasurer(&shaper);
    let mut mg_spec = exact.clone();
    mg_spec.categories = vec!["Q1".to_owned(), "Q2".to_owned()];
    mg_spec.series[0].values = vec![-13.0, 37.0];
    mg_spec.series[1].values = vec![-20.0, 40.0];
    mg_spec.y_lim = Some((-100.0, 100.0));

    let mut mg_auto = mg_spec.clone();
    mg_auto.y_lim = None;

    let out_auto = render_stacked_timeline_bars(&mg_auto, vp, &theme, &wrapped_measurer).unwrap();
    let out_readable =
        render_stacked_timeline_bars(&mg_spec, vp, &theme, &wrapped_measurer).unwrap();
    let tiny_vp = ChartViewport::new(pt(90.0), pt(60.0)).unwrap();
    let out_tiny =
        render_stacked_timeline_bars(&mg_spec, tiny_vp, &theme, &wrapped_measurer).unwrap();

    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let mg_auto_msg = &out_auto
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("auto-domain viewport must emit MISSING_GLYPH")
        .message;
    let mg_readable = out_readable
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("readable viewport must emit MISSING_GLYPH");
    let mg_tiny = out_tiny
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("CHART_TOO_SMALL viewport must forward pre-measured total MISSING_GLYPH");
    assert_eq!(mg_auto_msg, "missing glyphs: U+E001, U+E002");
    assert_eq!(mg_readable.message, *mg_auto_msg);
    assert_eq!(mg_tiny.message, mg_readable.message);

    let mut below_only = exact;
    below_only.series[0].values = vec![-15.0];
    below_only.series[1].values = vec![-25.0];
    below_only.y_lim = Some((-100.0, 0.0));
    let mut below_only_hidden = below_only.clone();
    below_only_hidden.show_totals = false;
    let out_below = render_stacked_timeline_bars(&below_only, vp, &theme, &shaper).unwrap();
    let out_below_hidden =
        render_stacked_timeline_bars(&below_only_hidden, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_below.scene.plot_box.y(),
        out_below_hidden.scene.plot_box.y()
    );
}

#[test]
fn stacked_timeline_bars_scenario_6_marks_domain_expansion_and_collision_prefixes() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(280.0)).unwrap();

    let callout_color = rgb(217, 119, 6);

    // 1. Auto-domain expands for referenceLine beyond stacked pos_sum (90), and callout leader at
    //    (3, 60.0) clears the `"60"` total label AABB (with 6 narrower bars so West clears the bar
    //    and beats tier-1 North, which would cross `"60"` if `label_boxes` were omitted).
    let with_marks = StackedTimelineBarsInput {
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![15.0, 20.0, 25.0, 40.0, 45.0, 55.0],
                color: None,
            },
            BarSeriesInput {
                name: "Add".to_owned(),
                values: vec![5.0, 10.0, 15.0, 20.0, 30.0, 35.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_totals: true,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 200.0,
                label: Some("Plan".to_owned()),
                color: None,
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 3,
                value: 60.0,
                text: "Inflection".to_owned(),
                color: Some(callout_color),
            }),
        ],
    };
    let out_marks = render_stacked_timeline_bars(&with_marks, vp, &theme, &shaper).unwrap();
    assert!(
        out_marks.diagnostics.is_empty(),
        "{:?}",
        out_marks.diagnostics
    );
    let max_tick_of = |out: &crate::charts::ChartOutput| -> i32 {
        let plot_left = out.scene.plot_box.x().get();
        out.scene
            .primitives
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t) if t.weight == 400 && t.position.x.get() < plot_left => {
                    t.content.parse::<i32>().ok()
                }
                _ => None,
            })
            .max()
            .unwrap()
    };
    let max_tick = max_tick_of(&out_marks);
    assert!(
        max_tick >= 200,
        "expected auto-domain expanded to >= 200, got {max_tick}"
    );

    // Callout leader must not intersect the `"60"` total label AABB.
    let (leader_start, leader_end) =
        clipped_children_for_plot(&out_marks.scene.primitives, out_marks.scene.plot_box)
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Line { start, end, stroke } if stroke.color == callout_color => {
                    Some((*start, *end))
                }
                _ => None,
            })
            .expect("expected callout leader line");
    let total_60 = out_marks
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.weight == 600 && t.content == "60" => Some(t),
            _ => None,
        })
        .expect("expected `60` total label");
    let total_60_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        total_60,
    ));
    let leader_seg = Segment2D {
        x1: f64::from(leader_start.x.get()),
        y1: f64::from(leader_start.y.get()),
        x2: f64::from(leader_end.x.get()),
        y2: f64::from(leader_end.y.get()),
    };
    assert!(
        !segment_intersects_aabb(leader_seg, total_60_aabb),
        "callout leader {leader_seg:?} must not intersect `60` total label AABB {total_60_aabb:?}"
    );

    // 1b. Callout alone (no referenceLine) exceeding max(pos_sums) expands auto-domain.
    let mut callout_only_domain = with_marks.clone();
    callout_only_domain.marks = vec![ChartMark::Callout(CalloutMark {
        category_index: 2,
        value: 240.0,
        text: "Stretch".to_owned(),
        color: Some(callout_color),
    })];
    let out_callout_domain =
        render_stacked_timeline_bars(&callout_only_domain, vp, &theme, &shaper).unwrap();
    assert!(
        out_callout_domain.diagnostics.is_empty(),
        "{:?}",
        out_callout_domain.diagnostics
    );
    let callout_max_tick = max_tick_of(&out_callout_domain);
    assert!(
        callout_max_tick >= 240,
        "expected callout auto-domain >= 240, got {callout_max_tick}"
    );

    // 1c. `series_obstacles` wiring: referenceLine intersecting a tall right-hand stacked column
    //     with an empty left-hand column flips its label away from default `RightAbove` (`End`) to
    //     the open left side (`Start`).
    let ref_obstacle_spec = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Base".to_owned(),
                values: vec![0.0, 50.0],
                color: None,
            },
            BarSeriesInput {
                name: "Top".to_owned(),
                values: vec![0.0, 50.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 120.0)),
        show_totals: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: Some("Midpoint Barrier".to_owned()),
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        })],
    };
    let out_ref_obs =
        render_stacked_timeline_bars(&ref_obstacle_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_ref_obs.diagnostics.is_empty(),
        "{:?}",
        out_ref_obs.diagnostics
    );
    let ref_lbl = out_ref_obs
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Midpoint Barrier" => Some(t),
            _ => None,
        })
        .expect("expected Midpoint Barrier reference line label");
    assert_eq!(
        ref_lbl.anchor,
        ChartTextAnchor::Start,
        "expected referenceLine label to flip from default RightAbove (End) to Left (Start) to avoid tall right stacked column"
    );

    // 2. Crowded total labels emit CHART_LABEL_COLLISION with `"chart total labels overlap"`.
    let crowded_totals = StackedTimelineBarsInput {
        categories: ["A", "B", "C", "D", "E", "F", "G", "H"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![100_000.0; 8],
                color: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![23_456.0; 8],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.2f}").unwrap()),
        y_lim: None,
        show_totals: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let narrow_vp = ChartViewport::new(pt(200.0), pt(160.0)).unwrap();
    let out_crowded =
        render_stacked_timeline_bars(&crowded_totals, narrow_vp, &theme, &shaper).unwrap();
    let diag_totals = out_crowded
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION for crowded totals");
    assert!(
        diag_totals
            .message
            .starts_with("chart total labels overlap"),
        "unexpected prefix: {}",
        diag_totals.message
    );

    // 3. When show_totals == false and referenceLine labels overlap, prefix is `"chart labels overlap"`.
    let crowded_marks = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![BarSeriesInput {
            name: "S1".to_owned(),
            values: vec![20.0, 30.0],
            color: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: (0..6)
            .map(|i| {
                ChartMark::ReferenceLine(ReferenceLineMark {
                    value: 50.0 + f64::from(i) * 0.1,
                    label: Some(format!("Very Long Overlapping Target {i}")),
                    color: None,
                    line_style: None,
                })
            })
            .collect(),
    };
    let out_crowded_marks =
        render_stacked_timeline_bars(&crowded_marks, narrow_vp, &theme, &shaper).unwrap();
    let diag_marks = out_crowded_marks
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION for overlapping mark labels");
    assert!(
        diag_marks.message.starts_with("chart labels overlap"),
        "unexpected prefix: {}",
        diag_marks.message
    );

    // 4. Standalone renderer input validation errors.
    let mut empty_series = with_marks.clone();
    empty_series.series.clear();
    assert!(matches!(
        render_stacked_timeline_bars(&empty_series, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let mut bad_overflow = with_marks.clone();
    bad_overflow.series[0].values = vec![1.0e308, 0.0, 0.0, 0.0, 0.0, 0.0];
    bad_overflow.series[1].values = vec![1.0e308, 0.0, 0.0, 0.0, 0.0, 0.0];
    assert!(matches!(
        render_stacked_timeline_bars(&bad_overflow, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    // Headroom & span overflow report `field: "series"` (not `"values"`).
    let headroom_overflow = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![BarSeriesInput {
            name: "Big".to_owned(),
            values: vec![1.7e308],
            color: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    assert!(matches!(
        render_stacked_timeline_bars(&headroom_overflow, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let span_overflow = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Pos".to_owned(),
                values: vec![1.0e308],
                color: None,
            },
            BarSeriesInput {
                name: "Neg".to_owned(),
                values: vec![-1.0e308],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: false,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    assert!(matches!(
        render_stacked_timeline_bars(&span_overflow, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));
}

#[test]
fn stacked_timeline_bars_skips_absorbed_and_quantized_zero_height_segments_without_exterior_separators()
 {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. f64 absorption (`1e20 + 1.0 == 1e20`): middle absorbed segment skipped; touching drawn
    //    segments `1e20` and `5e19` still get a single interior separator at `1e20`.
    let absorbed = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![1.0e20],
                color: None,
            },
            BarSeriesInput {
                name: "Absorbed".to_owned(),
                values: vec![1.0],
                color: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![5.0e19],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 2.0e20)),
        show_totals: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_abs = render_stacked_timeline_bars(&absorbed, vp, &theme, &shaper).unwrap();
    let abs_children = clipped_children_for_plot(&out_abs.scene.primitives, out_abs.scene.plot_box);
    assert_eq!(
        abs_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Rect { .. }))
            .count(),
        2
    );
    assert_eq!(
        abs_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
            .count(),
        1
    );

    // 2. Quantized zero-height outer segment (`1e20 + 1e11 > 1e20` in f64, same Pt in f32):
    //    must emit 1 rect and 0 separators (no dead 0pt rect or exterior edge separator).
    let quant_outer = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![1.0e20],
                color: None,
            },
            BarSeriesInput {
                name: "Tiny".to_owned(),
                values: vec![1.0e11],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 2.0e20)),
        show_totals: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_qo = render_stacked_timeline_bars(&quant_outer, vp, &theme, &shaper).unwrap();
    let qo_children = clipped_children_for_plot(&out_qo.scene.primitives, out_qo.scene.plot_box);
    assert_eq!(
        qo_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Rect { .. }))
            .count(),
        1
    );
    assert_eq!(
        qo_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
            .count(),
        0
    );

    // 3. Quantized zero-height positive sliver opposing a real negative segment (`[1e-10, -100]`
    //    under `(-100, 100)`): must emit 1 rect and 0 separators (no exterior separator at `0.0`).
    let quant_zero = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Sliver".to_owned(),
                values: vec![1.0e-10],
                color: None,
            },
            BarSeriesInput {
                name: "Neg".to_owned(),
                values: vec![-100.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((-100.0, 100.0)),
        show_totals: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_qz = render_stacked_timeline_bars(&quant_zero, vp, &theme, &shaper).unwrap();
    let qz_children = clipped_children_for_plot(&out_qz.scene.primitives, out_qz.scene.plot_box);
    assert_eq!(
        qz_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Rect { .. }))
            .count(),
        1
    );
    assert_eq!(
        qz_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
            .count(),
        0
    );

    // 4. Quantized zero-height middle segment (`[100.0, 1e-10, 50.0]` under `(0, 200)`):
    //    skipped, while visually touching drawn segments `100.0` and `50.0` retain their separator.
    let quant_mid = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![100.0],
                color: None,
            },
            BarSeriesInput {
                name: "Mid".to_owned(),
                values: vec![1.0e-10],
                color: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![50.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 200.0)),
        show_totals: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_qm = render_stacked_timeline_bars(&quant_mid, vp, &theme, &shaper).unwrap();
    let qm_children = clipped_children_for_plot(&out_qm.scene.primitives, out_qm.scene.plot_box);
    assert_eq!(
        qm_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Rect { .. }))
            .count(),
        2
    );
    assert_eq!(
        qm_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
            .count(),
        1
    );

    // 5. Explicit-yLim `Clipped` state is still recorded even when an out-of-range crossing segment
    //    has zero visible height inside `plot_box` (`[100 - 1e-10, 150]` under `(0, 100)`).
    let quant_clip = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![100.0 - 1.0e-10],
                color: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![50.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_qc = render_stacked_timeline_bars(&quant_clip, vp, &theme, &shaper).unwrap();
    assert_eq!(out_qc.scene.clip_state, ChartClipState::Clipped);
    let qc_children = clipped_children_for_plot(&out_qc.scene.primitives, out_qc.scene.plot_box);
    assert_eq!(
        qc_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Rect { .. }))
            .count(),
        1
    );
    assert_eq!(
        qc_children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
            .count(),
        0
    );
}

#[test]
fn grouped_bars_scenario_4_cluster_geometry_palette_cycling_legend_and_k1_symmetry() {
    use crate::charts::scene::pt_non_neg_from_f64;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme(); // 3 palette colors
    let explicit_color = rgb(147, 51, 234);

    // 4 series > theme.series.len() (3) exercises modulo palette cycling + explicit override.
    let spec = GroupedBarsInput {
        categories: vec!["North".to_owned(), "South".to_owned(), "EMEA".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![40.0, 50.0, 60.0],
                color: Some(explicit_color),
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![30.0, 42.0, 55.0],
                color: None,
            },
            BarSeriesInput {
                name: "S3".to_owned(),
                values: vec![20.0, 35.0, 48.0],
                color: None,
            },
            BarSeriesInput {
                name: "S4".to_owned(),
                values: vec![15.0, 28.0, 38.0],
                color: None,
            },
        ],
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let vp = ChartViewport::new(pt(520.0), pt(280.0)).unwrap();

    let wrapped = ChartRenderSpec::GroupedBars(spec.clone());
    assert_eq!(wrapped.preset_name(), "groupedBars");
    let out_direct = render_grouped_bars(&spec, vp, &theme, &shaper).unwrap();
    let out_dispatch = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    assert_eq!(out_direct, out_dispatch);
    assert!(
        out_direct.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out_direct.diagnostics
    );
    assert_eq!(out_direct.scene.clip_state, ChartClipState::Unclipped);

    // 3 categories x 4 series = 12 bar rects in category-major, series-inner order inside ClipRect.
    let children =
        clipped_children_for_plot(&out_direct.scene.primitives, out_direct.scene.plot_box);
    assert_eq!(children.len(), 12);

    let band_scale = BandScale::new(
        &spec.categories,
        (
            out_direct.scene.plot_box.x(),
            out_direct.scene.plot_box.right().unwrap(),
        ),
        GROUPED_BARS_BAND_PADDING,
    )
    .unwrap();
    let band_w_f64 = f64::from(band_scale.band_width().get());
    let expected_bar_w = pt_non_neg_from_f64(
        "bar.width",
        (band_w_f64 / 4.0) * GROUPED_BARS_INNER_FILL_RATIO,
    )
    .unwrap();
    let expected_colors = [
        explicit_color,
        theme.series[1],
        theme.series[2],
        theme.series[0], // s = 3 % 3 == 0
    ];

    for c_idx in 0..3 {
        let band_start = band_scale.start(c_idx).unwrap().get();
        let band_end = band_start + band_scale.band_width().get();
        let mut prev_right: Option<f32> = None;
        for s_idx in 0..4 {
            let ChartPrimitive::Rect {
                rect,
                radius,
                fill,
                stroke,
            } = &children[c_idx * 4 + s_idx]
            else {
                panic!("expected Rect at c={c_idx} s={s_idx}");
            };
            assert_eq!(*radius, Pt::ZERO);
            assert_eq!(*stroke, None);
            assert_eq!(*fill, Some(expected_colors[s_idx]));
            assert_eq!(rect.width(), expected_bar_w);
            assert!(
                rect.x().get() > band_start,
                "bar x ({}) must sit strictly inside band_start ({band_start})",
                rect.x().get()
            );
            let right = rect.x().get() + rect.width().get();
            assert!(
                right < band_end,
                "bar right ({right}) must sit strictly inside band_end ({band_end})"
            );
            if let Some(pr) = prev_right {
                assert!(
                    rect.x().get() > pr,
                    "expected positive gap between sibling bars: prev_right={pr}, next_x={}",
                    rect.x().get()
                );
            }
            prev_right = Some(right);
        }
    }

    // Default legend is Top with LegendSwatch::Box entries in declaration order.
    let legend_swatches: Vec<(f32, Rgba)> = out_direct
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(color),
                stroke: None,
                ..
            } if rect.y().get() < out_direct.scene.plot_box.y().get()
                && expected_colors.contains(color) =>
            {
                Some((rect.x().get(), *color))
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_swatches.len(), 4);
    for (i, &exp_color) in expected_colors.iter().enumerate() {
        assert_eq!(legend_swatches[i].1, exp_color);
        if i > 0 {
            assert!(legend_swatches[i].0 > legend_swatches[i - 1].0);
        }
    }
    let legend_labels: Vec<&str> = out_direct
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.position.y.get() < out_direct.scene.plot_box.y().get()
                    && matches!(t.content.as_str(), "S1" | "S2" | "S3" | "S4") =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_labels, vec!["S1", "S2", "S3", "S4"]);

    // Legend overrides: Bottom, UpperRight (corner card), None.
    let mut bottom_spec = spec.clone();
    bottom_spec.legend_loc = Some(ChartLegendLoc::Bottom);
    let out_bottom = render_grouped_bars(&bottom_spec, vp, &theme, &shaper).unwrap();
    let plot_bottom =
        out_bottom.scene.plot_box.y().get() + out_bottom.scene.plot_box.height().get();
    assert!(out_bottom.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "S1" && t.position.y.get() > plot_bottom
    )));

    let mut corner_spec = spec.clone();
    corner_spec.legend_loc = Some(ChartLegendLoc::UpperRight);
    let out_corner = render_grouped_bars(&corner_spec, vp, &theme, &shaper).unwrap();
    assert!(out_corner.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill: Some(f), stroke: Some(_), .. } if *f == theme.legend_card_fill
    )));

    let mut none_spec = spec.clone();
    none_spec.legend_loc = Some(ChartLegendLoc::None);
    let out_none = render_grouped_bars(&none_spec, vp, &theme, &shaper).unwrap();
    assert!(!out_none.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if matches!(t.content.as_str(), "S1" | "S2" | "S3" | "S4")
    )));
    assert!(out_none.scene.plot_box.y().get() < out_direct.scene.plot_box.y().get());

    // K == 1 symmetry: uniform 0.74 * 0.88 formula (no single-series carve-out) & Top legend default.
    let k1_spec = GroupedBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![BarSeriesInput {
            name: "Only".to_owned(),
            values: vec![25.0, 50.0],
            color: None,
        }],
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_k1 = render_grouped_bars(&k1_spec, vp, &theme, &shaper).unwrap();
    assert!(out_k1.diagnostics.is_empty(), "{:?}", out_k1.diagnostics);
    let k1_band = BandScale::new(
        &k1_spec.categories,
        (
            out_k1.scene.plot_box.x(),
            out_k1.scene.plot_box.right().unwrap(),
        ),
        GROUPED_BARS_BAND_PADDING,
    )
    .unwrap();
    let expected_k1_w = pt_non_neg_from_f64(
        "bar.width",
        f64::from(k1_band.band_width().get()) * GROUPED_BARS_INNER_FILL_RATIO,
    )
    .unwrap();
    let k1_children = clipped_children_for_plot(&out_k1.scene.primitives, out_k1.scene.plot_box);
    assert_eq!(k1_children.len(), 2);
    for child in k1_children {
        let ChartPrimitive::Rect {
            rect, radius, fill, ..
        } = child
        else {
            panic!("expected Rect");
        };
        assert_eq!(*radius, Pt::ZERO);
        assert_eq!(*fill, Some(theme.series[0]));
        assert_eq!(rect.width(), expected_k1_w);
        assert!(
            (f64::from(rect.width().get()) - k1_band.step() * 0.74 * 0.88).abs() < 1e-3,
            "K == 1 bar width must follow 0.74 * 0.88 * step"
        );
    }
    assert!(out_k1.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Text(t)
            if t.content == "Only" && t.position.y.get() < out_k1.scene.plot_box.y().get()
    )));
}

#[test]
fn grouped_bars_scenario_5_negative_mixed_zero_narrow_short_and_quantized_bars() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // 1. Mixed positive, negative, +0.0, and -0.0 entries.
    let mixed = GroupedBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Pos".to_owned(),
                values: vec![40.0, 0.0],
                color: None,
            },
            BarSeriesInput {
                name: "Neg".to_owned(),
                values: vec![-25.0, -0.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-50.0, 50.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_mixed = render_grouped_bars(&mixed, vp, &theme, &shaper).unwrap();
    assert!(
        out_mixed.diagnostics.is_empty(),
        "{:?}",
        out_mixed.diagnostics
    );
    let plot_top = out_mixed.scene.plot_box.y().get();
    let plot_bot = plot_top + out_mixed.scene.plot_box.height().get();
    let y_zero = LinearScale::new((-50.0, 50.0), (pt(plot_bot), pt(plot_top)))
        .unwrap()
        .map(0.0)
        .unwrap()
        .get();

    // Only 2 non-zero bars emitted (40 and -25); 0.0 and -0.0 omitted.
    let mixed_children =
        clipped_children_for_plot(&out_mixed.scene.primitives, out_mixed.scene.plot_box);
    assert_eq!(mixed_children.len(), 2);
    let ChartPrimitive::Rect { rect: pos_rect, .. } = mixed_children[0] else {
        panic!("expected positive Rect");
    };
    assert!(pos_rect.y().get() < y_zero);
    assert!((pos_rect.y().get() + pos_rect.height().get() - y_zero).abs() < 1e-3);

    let ChartPrimitive::Rect { rect: neg_rect, .. } = mixed_children[1] else {
        panic!("expected negative Rect");
    };
    assert!((neg_rect.y().get() - y_zero).abs() < 1e-3);
    assert!(neg_rect.y().get() + neg_rect.height().get() > y_zero);

    // Value labels: "40" Above, "-25" Below (Hanging), two "0" Above y(0) (no "-0").
    let value_labels: Vec<&crate::charts::ChartText> = out_mixed
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.weight == 500 && t.tnum => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(value_labels.len(), 4);
    assert_eq!(value_labels[0].content, "40");
    assert_eq!(value_labels[0].baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(value_labels[1].content, "-25");
    assert_eq!(value_labels[1].baseline, ChartTextBaseline::Hanging);
    assert!(value_labels[1].position.y.get() > neg_rect.y().get() + neg_rect.height().get());
    assert_eq!(value_labels[2].content, "0");
    assert_eq!(value_labels[2].baseline, ChartTextBaseline::Alphabetic);
    assert!((value_labels[2].position.y.get() - (y_zero - 3.5)).abs() < 1e-3);
    assert_eq!(value_labels[3].content, "0");
    assert_eq!(value_labels[3].baseline, ChartTextBaseline::Alphabetic);

    // 2. All-zero dataset emits zero Rects (no ClipRect) and still emits "0" value labels.
    let all_zero = GroupedBarsInput {
        categories: vec!["A".to_owned(), "B".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![0.0, -0.0],
                color: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![0.0, 0.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_zero = render_grouped_bars(&all_zero, vp, &theme, &shaper).unwrap();
    assert!(
        !out_zero
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::ClipRect { .. })),
        "all-zero dataset must emit zero clipped bar Rects"
    );
    let zero_lbls = out_zero
        .scene
        .primitives
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Text(t)
                    if t.weight == 500
                        && t.content == "0"
                        && t.baseline == ChartTextBaseline::Alphabetic
            )
        })
        .count();
    assert_eq!(zero_lbls, 4);

    // 3. Sub-f32 quantized zero-height (1e-12) omitted; sub-1pt (0.1) kept exact (< 1pt, > 0pt).
    let tiny_vs_short = GroupedBarsInput {
        categories: vec!["Tiny".to_owned(), "Short".to_owned()],
        series: vec![BarSeriesInput {
            name: "Val".to_owned(),
            values: vec![1.0e-12, 0.1],
            color: None,
        }],
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_ts = render_grouped_bars(&tiny_vs_short, vp, &theme, &shaper).unwrap();
    let ts_children = clipped_children_for_plot(&out_ts.scene.primitives, out_ts.scene.plot_box);
    assert_eq!(ts_children.len(), 1, "1e-12 quantized bar must be omitted");
    let ChartPrimitive::Rect {
        rect: short_rect, ..
    } = ts_children[0]
    else {
        panic!("expected short Rect");
    };
    let expected_short_h = out_ts.scene.plot_box.height().get() * (0.1 / 100.0);
    assert!(short_rect.height().get() > 0.0 && short_rect.height().get() < 1.0);
    assert!(
        (short_rect.height().get() - expected_short_h).abs() < 1e-4,
        "sub-1pt bar height must not be clamped to 1pt: got {}, expected {expected_short_h}",
        short_rect.height().get()
    );

    // 4. Dense cluster where (band_w / K) * 0.88 < 2.0pt keeps exact un-clamped width (< 2pt).
    let dense_cats: Vec<String> = (0..10).map(|i| format!("C{i}")).collect();
    let dense_series: Vec<BarSeriesInput> = (0..10)
        .map(|s| BarSeriesInput {
            name: format!("S{s}"),
            values: vec![50.0; 10],
            color: None,
        })
        .collect();
    let dense = GroupedBarsInput {
        categories: dense_cats,
        series: dense_series,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let narrow_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();
    let out_dense = render_grouped_bars(&dense, narrow_vp, &theme, &shaper).unwrap();
    let dense_children =
        clipped_children_for_plot(&out_dense.scene.primitives, out_dense.scene.plot_box);
    assert_eq!(dense_children.len(), 100);
    let ChartPrimitive::Rect {
        rect: first_dense, ..
    } = dense_children[0]
    else {
        panic!("expected Rect");
    };
    assert!(
        first_dense.width().get() > 0.0 && first_dense.width().get() < 2.0,
        "dense bar width must stay un-clamped < 2pt, got {}",
        first_dense.width().get()
    );
    for child in dense_children {
        let ChartPrimitive::Rect { rect, .. } = child else {
            panic!("expected Rect");
        };
        assert_eq!(rect.width(), first_dense.width());
    }
}

#[test]
fn grouped_bars_scenario_6_auto_domain_headroom_and_show_values_toggle() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    let make = |show_values: bool| GroupedBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Up".to_owned(),
                values: vec![100.0, 60.0],
                color: None,
            },
            BarSeriesInput {
                name: "Down".to_owned(),
                values: vec![-100.0, -40.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_values,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
    };

    // Regular viewport: 12% headroom pushes [-100, 100] -> [-124, 124], expanding ticks beyond ±100.
    let reg_vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();
    let out_shown = render_grouped_bars(&make(true), reg_vp, &theme, &shaper).unwrap();
    let out_hidden = render_grouped_bars(&make(false), reg_vp, &theme, &shaper).unwrap();
    assert!(
        out_shown.diagnostics.is_empty(),
        "{:?}",
        out_shown.diagnostics
    );
    assert!(
        out_hidden.diagnostics.is_empty(),
        "{:?}",
        out_hidden.diagnostics
    );

    let tick_extents = |scene: &crate::charts::ChartScene| -> (i64, i64) {
        let nums: Vec<i64> = scene
            .primitives
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.anchor == ChartTextAnchor::End
                        && t.position.x.get() < scene.plot_box.x().get() =>
                {
                    t.content.parse::<i64>().ok()
                }
                _ => None,
            })
            .collect();
        (*nums.iter().min().unwrap(), *nums.iter().max().unwrap())
    };
    let (shown_min, shown_max) = tick_extents(&out_shown.scene);
    let (hidden_min, hidden_max) = tick_extents(&out_hidden.scene);
    assert_eq!((hidden_min, hidden_max), (-100, 100));
    assert!(
        shown_max > 100 && shown_min < -100,
        "expected 12% auto-domain headroom beyond [-100, 100], got ({shown_min}, {shown_max})"
    );

    // Regular value-label styling and 3.5pt vertical gap.
    let shown_labels: Vec<&crate::charts::ChartText> = out_shown
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.weight == 500 && t.tnum => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(shown_labels.len(), 4);
    for lbl in &shown_labels {
        assert_eq!(lbl.size, theme.typography.regular.value_size);
        assert_eq!(lbl.weight, 500);
        assert!(!lbl.italic);
        assert!(lbl.tnum);
        assert_eq!(lbl.color, theme.label_color);
        assert_eq!(lbl.anchor, ChartTextAnchor::Middle);
    }
    let reg_children =
        clipped_children_for_plot(&out_shown.scene.primitives, out_shown.scene.plot_box);
    let ChartPrimitive::Rect { rect: up_rect, .. } = reg_children[0] else {
        panic!("expected Rect");
    };
    let ChartPrimitive::Rect {
        rect: down_rect, ..
    } = reg_children[1]
    else {
        panic!("expected Rect");
    };
    assert!((up_rect.y().get() - shown_labels[0].position.y.get() - 3.5).abs() < 1e-3);
    assert!(
        (shown_labels[1].position.y.get() - (down_rect.y().get() + down_rect.height().get()) - 3.5)
            .abs()
            < 1e-3
    );

    // `show_values: false` emits zero value-label Text primitives.
    let hidden_value_labels = out_hidden
        .scene
        .primitives
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Text(t) if t.weight == 500 && t.tnum))
        .count();
    assert_eq!(hidden_value_labels, 0);

    // Compact viewport uses exact `typography.compact.value_size` and 2.5pt gap.
    let compact_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();
    let out_compact = render_grouped_bars(&make(true), compact_vp, &theme, &shaper).unwrap();
    let compact_labels: Vec<&crate::charts::ChartText> = out_compact
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.weight == 500 && t.tnum => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(compact_labels.len(), 4);
    assert_eq!(compact_labels[0].size, theme.typography.compact.value_size);
    let compact_children =
        clipped_children_for_plot(&out_compact.scene.primitives, out_compact.scene.plot_box);
    let ChartPrimitive::Rect {
        rect: c_up_rect, ..
    } = compact_children[0]
    else {
        panic!("expected Rect");
    };
    let ChartPrimitive::Rect {
        rect: c_down_rect, ..
    } = compact_children[1]
    else {
        panic!("expected Rect");
    };
    assert!((c_up_rect.y().get() - compact_labels[0].position.y.get() - 2.5).abs() < 1e-3);
    assert!(
        (compact_labels[1].position.y.get()
            - (c_down_rect.y().get() + c_down_rect.height().get())
            - 2.5)
            .abs()
            < 1e-3
    );
}

#[test]
fn grouped_bars_scenario_7_explicit_ylim_clipping_top_pad_missing_glyph_parity_and_errors() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // 1. Positive shifted yLim [50, 100]: baseline 0.0 < d_min -> Clipped;
    //    0.0, 30.0 (bar_hi < d_min), and 50.0 (bar_hi == d_min) emit NO Rect;
    //    75.0 and 120.0 emit clamped Rects within [plot_top - clip_pad, plot_bottom + clip_pad].
    let pos_shift = GroupedBarsInput {
        categories: vec!["C1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Zero".to_owned(),
                values: vec![0.0],
                color: None,
            },
            BarSeriesInput {
                name: "Below".to_owned(),
                values: vec![30.0],
                color: None,
            },
            BarSeriesInput {
                name: "Edge".to_owned(),
                values: vec![50.0],
                color: None,
            },
            BarSeriesInput {
                name: "Mid".to_owned(),
                values: vec![75.0],
                color: None,
            },
            BarSeriesInput {
                name: "Over".to_owned(),
                values: vec![120.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((50.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_ps = render_grouped_bars(&pos_shift, vp, &theme, &shaper).unwrap();
    assert_eq!(out_ps.scene.clip_state, ChartClipState::Clipped);
    let ps_children = clipped_children_for_plot(&out_ps.scene.primitives, out_ps.scene.plot_box);
    assert_eq!(ps_children.len(), 2, "only 75 and 120 should draw Rects");
    let plot_top = f64::from(out_ps.scene.plot_box.y().get());
    let plot_h = f64::from(out_ps.scene.plot_box.height().get());
    let plot_bot = plot_top + plot_h;
    let clip_pad = plot_h.min(1.0);
    for child in ps_children {
        let ChartPrimitive::Rect { rect, .. } = child else {
            panic!("expected Rect");
        };
        let top = f64::from(rect.y().get());
        let bot = top + f64::from(rect.height().get());
        assert!(top >= plot_top - clip_pad - 1e-3);
        assert!(bot <= plot_bot + clip_pad + 1e-3);
    }
    // Over (120) hits top clamp plot_top - clip_pad.
    let ChartPrimitive::Rect {
        rect: over_rect, ..
    } = ps_children[1]
    else {
        panic!("expected Rect");
    };
    assert!((f64::from(over_rect.y().get()) - (plot_top - clip_pad)).abs() < 1e-3);
    // All 5 value labels are still emitted when show_values == true.
    let ps_labels: Vec<&crate::charts::ChartText> = out_ps
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.weight == 500 && t.tnum => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(ps_labels.len(), 5);
    assert_eq!(ps_labels[0].baseline, ChartTextBaseline::Hanging); // 0 < baseline(50)
    assert_eq!(ps_labels[1].baseline, ChartTextBaseline::Hanging); // 30 < baseline(50)
    assert_eq!(ps_labels[2].baseline, ChartTextBaseline::Alphabetic); // 50 == baseline(50) && >= 0
    assert_eq!(ps_labels[3].baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(ps_labels[4].baseline, ChartTextBaseline::Alphabetic);

    // 2. Explicit yLim top_pad: Above label adds label_gap + max_above_ascent; Below-only keeps 0.
    let mut pos_shift_hidden = pos_shift.clone();
    pos_shift_hidden.show_values = false;
    let out_ps_hidden = render_grouped_bars(&pos_shift_hidden, vp, &theme, &shaper).unwrap();
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let label_style = TextMeasureStyle {
        families: &family_refs,
        size: theme.typography.regular.value_size,
        weight: 500,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let expected_max_asc = ["50", "75", "120"]
        .into_iter()
        .map(|s| {
            let m = shaper.measure_text(s, &label_style);
            f64::from(m.ascent.get()).max(f64::from(m.cap_height.get()))
        })
        .fold(0.0_f64, f64::max);
    let expected_top_pad =
        crate::charts::scene::pt_non_neg_from_f64("top_pad", 3.5 + expected_max_asc).unwrap();
    let expected_solved = solve_plot_box(
        &CartesianFrameSpec {
            orientation: ChartOrientation::Vertical,
            categories: pos_shift.categories.clone(),
            domain_values: vec![0.0, 30.0, 50.0, 75.0, 120.0],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::ZeroAnchored,
            explicit_lim: pos_shift.y_lim,
            band_padding: GROUPED_BARS_BAND_PADDING,
            axis_label: None,
            value_fmt: pos_shift.value_fmt.clone(),
            forecast_start: None,
            legend_entries: Vec::new(),
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            top_pad: expected_top_pad,
            right_pad: Pt::ZERO,
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out_ps.scene.plot_box.y(), expected_solved.plot_box.y());
    assert!(out_ps.scene.plot_box.y() > out_ps_hidden.scene.plot_box.y());

    // 3. Negative shifted yLim [-100, -50]: baseline 0.0 > d_max -> Clipped;
    //    -50.0 (boundary) and 20.0 (bar_lo > d_max) emit NO Rect; -75.0 draws clamped Rect.
    let neg_shift = GroupedBarsInput {
        categories: vec!["C1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Edge".to_owned(),
                values: vec![-50.0],
                color: None,
            },
            BarSeriesInput {
                name: "Mid".to_owned(),
                values: vec![-75.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-100.0, -50.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let mut neg_shift_hidden = neg_shift.clone();
    neg_shift_hidden.show_values = false;
    let out_ns = render_grouped_bars(&neg_shift, vp, &theme, &shaper).unwrap();
    let out_ns_hidden = render_grouped_bars(&neg_shift_hidden, vp, &theme, &shaper).unwrap();
    assert_eq!(out_ns.scene.clip_state, ChartClipState::Clipped);
    assert_eq!(
        clipped_children_for_plot(&out_ns.scene.primitives, out_ns.scene.plot_box).len(),
        1
    );
    // All labels are Below (-50 == baseline(-50) && -50 < 0, -75 < -50), so top_pad == 0.
    assert_eq!(out_ns.scene.plot_box.y(), out_ns_hidden.scene.plot_box.y());

    // Wholly out-of-range tiny negative under [0, 100] still sets Clipped despite omitted Rect.
    let oob_tiny = GroupedBarsInput {
        categories: vec!["C1".to_owned()],
        series: vec![BarSeriesInput {
            name: "TinyNeg".to_owned(),
            values: vec![-1.0e-12],
            color: None,
        }],
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_oob_tiny = render_grouped_bars(&oob_tiny, vp, &theme, &shaper).unwrap();
    assert_eq!(out_oob_tiny.scene.clip_state, ChartClipState::Clipped);
    assert!(
        !out_oob_tiny
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
    );

    // 4. CHART_TOO_SMALL MISSING_GLYPH parity in category-major, series-inner order + dedup.
    struct ValueLabelMissingGlyphMeasurer<'a>(&'a dyn FontMeasurer);
    impl FontMeasurer for ValueLabelMissingGlyphMeasurer<'_> {
        fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
            let mut m = self.0.measure_text(text, style);
            if style.weight == 500 {
                let codepoint = match text {
                    "11#" => Some('\u{E011}'),  // c0, s0
                    "-22#" => Some('\u{E012}'), // c0, s1
                    "33#" => Some('\u{E011}'),  // c1, s0 (duplicate of c0, s0)
                    "44#" => Some('\u{E014}'),  // c1, s1
                    _ => None,
                };
                if let Some(codepoint) = codepoint {
                    m.missing_glyphs.push(MissingGlyph {
                        codepoint,
                        byte_offset: 0,
                        run_index: 0,
                    });
                }
            }
            m
        }
        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            self.0.cap_height_pt(style)
        }
    }
    let wrapped_measurer = ValueLabelMissingGlyphMeasurer(&shaper);
    let mg_spec = GroupedBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S0".to_owned(),
                values: vec![11.0, 33.0],
                color: None,
            },
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![-22.0, 44.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}#").unwrap()),
        y_lim: Some((-50.0, 50.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let mut mg_auto = mg_spec.clone();
    mg_auto.y_lim = None;

    let out_auto = render_grouped_bars(&mg_auto, vp, &theme, &wrapped_measurer).unwrap();
    let out_readable = render_grouped_bars(&mg_spec, vp, &theme, &wrapped_measurer).unwrap();
    let tiny_vp = ChartViewport::new(pt(90.0), pt(60.0)).unwrap();
    let out_tiny = render_grouped_bars(&mg_spec, tiny_vp, &theme, &wrapped_measurer).unwrap();

    assert_eq!(out_tiny.scene.clip_state, ChartClipState::Unclipped);
    assert_eq!(
        out_tiny.scene.compact_mode,
        crate::charts::ChartCompactMode::NarrowAndShort
    );
    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let find_mg = |out: &crate::charts::ChartOutput| -> String {
        out.diagnostics
            .iter()
            .find(|d| d.code == DiagnosticCode::MissingGlyph)
            .expect("expected MISSING_GLYPH")
            .message
            .clone()
    };
    assert_eq!(find_mg(&out_auto), "missing glyphs: U+E011, U+E012, U+E014");
    assert_eq!(find_mg(&out_readable), find_mg(&out_auto));
    assert_eq!(find_mg(&out_tiny), find_mg(&out_readable));

    // 5. Direct programmatic errors return Err(ChartError::InvalidInput { .. }) / InvalidTheme.
    let valid_base = GroupedBarsInput {
        categories: vec!["Q1".to_owned()],
        series: vec![BarSeriesInput {
            name: "A".to_owned(),
            values: vec![10.0],
            color: None,
        }],
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let invalid_cases: Vec<(&str, GroupedBarsInput)> = vec![
        (
            "categories",
            GroupedBarsInput {
                categories: Vec::new(),
                ..valid_base.clone()
            },
        ),
        (
            "categories",
            GroupedBarsInput {
                categories: vec!["  ".to_owned()],
                ..valid_base.clone()
            },
        ),
        (
            "series",
            GroupedBarsInput {
                series: Vec::new(),
                ..valid_base.clone()
            },
        ),
        (
            "series",
            GroupedBarsInput {
                series: vec![BarSeriesInput {
                    name: " ".to_owned(),
                    values: vec![10.0],
                    color: None,
                }],
                ..valid_base.clone()
            },
        ),
        (
            "series",
            GroupedBarsInput {
                series: vec![BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![10.0, 20.0],
                    color: None,
                }],
                ..valid_base.clone()
            },
        ),
        (
            "series",
            GroupedBarsInput {
                series: vec![BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![f64::NAN],
                    color: None,
                }],
                ..valid_base.clone()
            },
        ),
        (
            "series",
            GroupedBarsInput {
                series: vec![BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![1.7e308],
                    color: None,
                }],
                show_values: true,
                ..valid_base.clone()
            },
        ),
        (
            "explicit_lim",
            GroupedBarsInput {
                y_lim: Some((100.0, 50.0)),
                ..valid_base.clone()
            },
        ),
        (
            "marks",
            GroupedBarsInput {
                marks: vec![ChartMark::Callout(CalloutMark {
                    category_index: 5,
                    value: 10.0,
                    text: "OOB".to_owned(),
                    color: None,
                })],
                ..valid_base.clone()
            },
        ),
    ];
    for (expected_field, bad) in invalid_cases {
        let err = render_grouped_bars(&bad, vp, &theme, &shaper).unwrap_err();
        assert!(
            matches!(err, ChartError::InvalidInput { field, .. } if field == expected_field),
            "expected InvalidInput for field `{expected_field}`, got {err:?}"
        );
    }

    let mut bad_theme = theme;
    bad_theme.series.clear();
    assert!(matches!(
        render_grouped_bars(&valid_base, vp, &bad_theme, &shaper).unwrap_err(),
        ChartError::InvalidTheme { .. }
    ));
}

#[test]
fn grouped_bars_scenario_8_overlay_marks_and_cluster_label_collisions() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(280.0)).unwrap();

    // 1. Auto-domain expands to cover referenceLine & callout marks.
    let mark_domain = GroupedBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![20.0, 30.0],
                color: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![15.0, 25.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 120.0,
                label: Some("Target".to_owned()),
                color: None,
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 180.0,
                text: "Stretch".to_owned(),
                color: None,
            }),
        ],
    };
    let out_md = render_grouped_bars(&mark_domain, vp, &theme, &shaper).unwrap();
    let max_tick = out_md
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.anchor == ChartTextAnchor::End
                    && t.position.x.get() < out_md.scene.plot_box.x().get() =>
            {
                t.content.parse::<i64>().ok()
            }
            _ => None,
        })
        .max()
        .unwrap();
    assert!(
        max_tick >= 180,
        "expected auto-domain to cover callout at 180, got {max_tick}"
    );

    // 2. Out-of-range mark under explicit yLim clips and sets ChartClipState::Clipped.
    let mut clipped_mark = mark_domain;
    clipped_mark.y_lim = Some((0.0, 50.0));
    let out_cm = render_grouped_bars(&clipped_mark, vp, &theme, &shaper).unwrap();
    assert_eq!(out_cm.scene.clip_state, ChartClipState::Clipped);

    // 3. Horizontal referenceLine breaks into >= 2 segments around bar value label.
    let ref_color = rgb(220, 38, 38);
    let make_ref_break = |show_values: bool| GroupedBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![50.0, 20.0],
                color: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![20.0, 20.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_values,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 53.0,
            label: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        })],
    };
    let count_ref_segments = |out: &crate::charts::ChartOutput| -> usize {
        clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box)
            .iter()
            .filter(|p| {
                matches!(
                    p,
                    ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color
                )
            })
            .count()
    };
    let out_rb_shown = render_grouped_bars(&make_ref_break(true), vp, &theme, &shaper).unwrap();
    let out_rb_hidden = render_grouped_bars(&make_ref_break(false), vp, &theme, &shaper).unwrap();
    assert_eq!(count_ref_segments(&out_rb_hidden), 1);
    assert!(
        count_ref_segments(&out_rb_shown) >= 2,
        "expected referenceLine to break around bar value label"
    );

    // 4. `series_obstacles` wiring: referenceLine label avoids tall right-hand bars,
    //    and callout routes away from tall visible bars.
    let obstacle_spec = GroupedBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![0.0, 95.0],
                color: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![0.0, 95.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 120.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("Midpoint Barrier".to_owned()),
                color: None,
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 80.0,
                text: "Peak Callout".to_owned(),
                color: Some(rgb(217, 119, 6)),
            }),
        ],
    };
    let out_obs = render_grouped_bars(&obstacle_spec, vp, &theme, &shaper).unwrap();
    assert!(out_obs.diagnostics.is_empty(), "{:?}", out_obs.diagnostics);
    let ref_lbl = out_obs
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Midpoint Barrier" => Some(t),
            _ => None,
        })
        .expect("expected Midpoint Barrier label");
    assert_eq!(ref_lbl.anchor, ChartTextAnchor::Start);
    assert!(out_obs.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "Peak Callout"
    )));

    // 5. Intra-cluster overlap emits `"chart value labels overlap"` when show_values == true,
    //    clears when false, and uses `"chart labels overlap"` when only marks collide.
    let crowded_cluster = GroupedBarsInput {
        categories: vec!["North".to_owned(), "South".to_owned(), "EMEA".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![12345.0, 12345.0, 12345.0],
                color: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![12345.0, 12345.0, 12345.0],
                color: None,
            },
            BarSeriesInput {
                name: "S3".to_owned(),
                values: vec![12345.0, 12345.0, 12345.0],
                color: None,
            },
            BarSeriesInput {
                name: "S4".to_owned(),
                values: vec![12345.0, 12345.0, 12345.0],
                color: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let narrow_vp = ChartViewport::new(pt(240.0), pt(180.0)).unwrap();
    let out_crowd_on = render_grouped_bars(&crowded_cluster, narrow_vp, &theme, &shaper).unwrap();
    let crowd_diag = out_crowd_on
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected intra-cluster CHART_LABEL_COLLISION");
    assert!(
        crowd_diag.message.starts_with("chart value labels overlap"),
        "unexpected prefix: {}",
        crowd_diag.message
    );

    let mut crowded_off = crowded_cluster;
    crowded_off.show_values = false;
    let out_crowd_off = render_grouped_bars(&crowded_off, narrow_vp, &theme, &shaper).unwrap();
    assert!(
        !out_crowd_off
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision)
    );

    crowded_off.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 5000.0,
            label: Some("Line Alpha Long Label".to_owned()),
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 5000.0,
            label: Some("Line Beta Long Label".to_owned()),
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 5000.0,
            label: Some("Line Gamma Long Label".to_owned()),
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 5000.0,
            label: Some("Line Delta Long Label".to_owned()),
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 5000.0,
            label: Some("Line Epsilon Long Label".to_owned()),
            color: None,
            line_style: None,
        }),
    ];
    let out_marks_only = render_grouped_bars(&crowded_off, narrow_vp, &theme, &shaper).unwrap();
    let marks_diag = out_marks_only
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected mark-only CHART_LABEL_COLLISION");
    assert!(
        marks_diag.message.starts_with("chart labels overlap"),
        "unexpected mark-only prefix: {}",
        marks_diag.message
    );

    // 6. Inter-cluster overlap (K == 1, many narrow categories) also emits `"chart value labels overlap"`.
    let inter_cluster = GroupedBarsInput {
        categories: ["C0", "C1", "C2", "C3", "C4", "C5", "C6", "C7"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![BarSeriesInput {
            name: "Only".to_owned(),
            values: vec![987_654.0; 8],
            color: None,
        }],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_inter = render_grouped_bars(&inter_cluster, narrow_vp, &theme, &shaper).unwrap();
    let inter_diag = out_inter
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected inter-cluster CHART_LABEL_COLLISION");
    assert!(
        inter_diag.message.starts_with("chart value labels overlap"),
        "unexpected inter-cluster prefix: {}",
        inter_diag.message
    );
}
