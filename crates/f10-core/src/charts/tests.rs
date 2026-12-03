//! Integration unit tests for `f10_core::charts` covering Scenarios 4–7 against real bundled
//! `Instrument Sans` (`f10-fonts` + `TextShaper`) and mock `FontMeasurer`s.

use std::cell::RefCell;
use std::num::NonZeroUsize;

use f10_fonts::DEFAULT_LATIN_FONTS;

use crate::charts::theme::{ChartCompactThresholds, ChartMinPlotSize};
use crate::charts::{
    BandScale, CartesianFrameSpec, ChartDiagnostic, ChartError, ChartLegendLoc, ChartMarkerShape,
    ChartOrientation, ChartPrimitive, ChartRenderSpec, ChartTextAnchor, ChartTextBaseline,
    ChartTheme, ChartTypography, ChartTypographyScale, ChartViewport, LegendEntry, LegendSwatch,
    LinearScale, TIMELINE_BARS_BAND_PADDING, TimelineBarsInput, ValueDomainMode,
    render_cartesian_frame, render_cartesian_frame_with, render_chart, render_timeline_bars,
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
