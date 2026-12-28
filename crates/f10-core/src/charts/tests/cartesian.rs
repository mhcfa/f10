use std::num::NonZeroUsize;

use super::{
    RecordingMeasurer, base_vertical_spec, bundled_latin_fonts, iter_unclipped_leaves, pt, rgb,
    sample_theme,
};
use crate::charts::{
    BandScale, CartesianFrameSpec, ChartDiagnostic, ChartError, ChartLegendLoc, ChartMarkerShape,
    ChartOrientation, ChartPrimitive, ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport,
    LegendEntry, LegendSwatch, ValueDomainMode, render_cartesian_frame,
    render_cartesian_frame_with, solve_plot_box, solve_value_domain,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect};
use crate::spec::StrokeStyle;
use crate::text::{
    FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, TextShaper,
    format_missing_glyphs_message,
};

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
    match iter_unclipped_leaves(&out_a.scene.primitives).next() {
        Some(ChartPrimitive::Rect { rect, fill, .. }) => {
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
        ChartPrimitive::iter_leaves(&out_a.scene.primitives[clip_idx + 2..])
            .any(|p| matches!(p, ChartPrimitive::Rect { rect, .. } if *rect == card)),
        "expected corner legend card rendered after plot primitives"
    );
    // Numeric tick ChartText primitives outside ClipRect have tnum == true.
    let tick_texts: Vec<_> = ChartPrimitive::iter_leaves(&out_a.scene.primitives[..clip_idx])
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
        secondary_axis: None,
        forecast_start: Some(2),
        forecast_tick_color: None,
        category_tick_step: None,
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
                    stroke: crate::charts::LegendLineStroke::Emphasis(
                        crate::spec::SeriesEmphasis::Secondary,
                    ),
                },
            },
        ],
        legend_loc: Some(ChartLegendLoc::Bottom),
        legend_ncol: Some(NonZeroUsize::new(2).unwrap()),
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: pt(12.0),
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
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
    match iter_unclipped_leaves(&horiz_out.scene.primitives).next() {
        Some(ChartPrimitive::Rect { rect, fill, .. }) => {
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
        // Zero-crossing domain emits two solid axis-colored lines (bottom spine + zero baseline)
        // plus one dashed forecast boundary divider when `forecast_start > 0`.
        let solid_axis_line_count = iter_unclipped_leaves(&out.scene.primitives)
            .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == theme.axis_color && stroke.style == StrokeStyle::Solid))
            .count();
        assert_eq!(solid_axis_line_count, 2);
        let dashed_divider_count = iter_unclipped_leaves(&out.scene.primitives)
            .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == theme.axis_color && stroke.style == StrokeStyle::Dashed))
            .count();
        assert_eq!(dashed_divider_count, 1);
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
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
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
    for prim in out.scene.iter_leaves() {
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

#[test]
fn c03_scenario_1_left_pad_and_horizontal_margin_right_max() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let viewport = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();
    let pad_outer = 6.0_f64;
    let tick_gap = 6.0_f64;
    let families = ["Instrument Sans"];

    let base_horiz = CartesianFrameSpec {
        orientation: ChartOrientation::Horizontal,
        categories: vec!["North America".to_owned(), "Europe".to_owned()],
        domain_values: vec![-50.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: None,
        band_padding: 0.34,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.2f}M").unwrap()),
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };

    let solved_zero = solve_plot_box(&base_horiz, viewport, &theme, &shaper).unwrap();
    let tick_size = solved_zero.resolved_viewport.typography.tick_size;
    let cat_style = TextMeasureStyle {
        families: &families,
        size: tick_size,
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let val_style = TextMeasureStyle {
        tnum: true,
        ..cat_style
    };
    let max_cat_w = base_horiz
        .categories
        .iter()
        .map(|c| f64::from(shaper.measure_text(c, &cat_style).width.get()))
        .fold(0.0_f64, f64::max);
    let first_tick_w = f64::from(
        shaper
            .measure_text(&solved_zero.formatted_ticks[0], &val_style)
            .width
            .get(),
    );
    let last_tick_w = f64::from(
        shaper
            .measure_text(solved_zero.formatted_ticks.last().unwrap(), &val_style)
            .width
            .get(),
    );

    // 1. Positive left_pad shifts plot_box.x and keeps category labels at plot_box.x - left_pad - tick_gap.
    //    Small right_pad (< 0.5 * last_value_tick_w) does NOT shrink width further (`.max()`, not additive).
    let small_right = (0.25 * last_tick_w) as f32;
    let mut padded_small = base_horiz.clone();
    padded_small.left_pad = pt(28.0);
    padded_small.right_pad = pt(small_right);
    let solved_small = solve_plot_box(&padded_small, viewport, &theme, &shaper).unwrap();
    let expected_left = pad_outer + (max_cat_w + tick_gap + 28.0).max(0.5 * first_tick_w);
    let expected_right_small = pad_outer + (0.5 * last_tick_w).max(f64::from(small_right));
    let expected_width_small =
        f64::from(viewport.width().get()) - expected_left - expected_right_small;
    assert!(
        (f64::from(solved_small.plot_box.x().get()) - expected_left).abs() < 1e-3,
        "plot_box.x {} != expected {expected_left}",
        solved_small.plot_box.x().get()
    );
    assert!(
        (f64::from(solved_small.plot_box.width().get()) - expected_width_small).abs() < 1e-3,
        "plot_box.width {} != expected {expected_width_small} (margin_right must use .max, not additive)",
        solved_small.plot_box.width().get()
    );
    let out_small = render_cartesian_frame(&padded_small, viewport, &theme, &shaper).unwrap();
    let cat_positions: Vec<f64> = out_small
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if !t.tnum => Some(f64::from(t.position.x.get())),
            _ => None,
        })
        .collect();
    assert_eq!(cat_positions.len(), 2);
    let expected_cat_x = f64::from(solved_small.plot_box.x().get()) - 28.0 - tick_gap;
    for cx in cat_positions {
        assert!((cx - expected_cat_x).abs() < 1e-3);
    }

    // 2. Large right_pad (> 0.5 * last_value_tick_w) dominates margin_right via `.max()`.
    let large_right = (last_tick_w + 24.0) as f32;
    let mut padded_large = padded_small.clone();
    padded_large.right_pad = pt(large_right);
    let solved_large = solve_plot_box(&padded_large, viewport, &theme, &shaper).unwrap();
    let expected_right_large = pad_outer + f64::from(large_right);
    let expected_width_large =
        f64::from(viewport.width().get()) - expected_left - expected_right_large;
    assert!(
        (f64::from(solved_large.plot_box.width().get()) - expected_width_large).abs() < 1e-3,
        "plot_box.width {} != expected {expected_width_large}",
        solved_large.plot_box.width().get()
    );

    // 3. When 0.5 * first_value_tick_w exceeds max_cat_w + tick_gap + left_pad, plot_box.x uses the max
    //    while category labels still anchor at plot_box.x - left_pad - tick_gap.
    let mut wide_tick_horiz = base_horiz.clone();
    wide_tick_horiz.categories = vec!["A".to_owned(), "B".to_owned()];
    wide_tick_horiz.domain_values = vec![-1_234_567.0, 1_234_567.0];
    wide_tick_horiz.left_pad = pt(4.0);
    let solved_wide = solve_plot_box(&wide_tick_horiz, viewport, &theme, &shaper).unwrap();
    let wide_first_tick_w = f64::from(
        shaper
            .measure_text(&solved_wide.formatted_ticks[0], &val_style)
            .width
            .get(),
    );
    let wide_cat_w = f64::from(shaper.measure_text("A", &cat_style).width.get());
    assert!(0.5 * wide_first_tick_w > wide_cat_w + tick_gap + 4.0);
    assert!(
        (f64::from(solved_wide.plot_box.x().get()) - (pad_outer + 0.5 * wide_first_tick_w)).abs()
            < 1e-3
    );
    let out_wide = render_cartesian_frame(&wide_tick_horiz, viewport, &theme, &shaper).unwrap();
    let wide_cat_xs: Vec<f64> = out_wide
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if !t.tnum => Some(f64::from(t.position.x.get())),
            _ => None,
        })
        .collect();
    assert_eq!(wide_cat_xs.len(), 2);
    let expected_wide_cat_x = f64::from(solved_wide.plot_box.x().get()) - 4.0 - tick_gap;
    for cx in wide_cat_xs {
        assert!(
            (cx - expected_wide_cat_x).abs() < 1e-3,
            "wide-tick category x {cx} != expected {expected_wide_cat_x}"
        );
    }

    // 4. Vertical orientation: left_pad shifts plot_box.x and tick_x identically; left_pad == 0 is unchanged.
    let vert_zero = base_vertical_spec();
    let mut vert_padded = vert_zero.clone();
    vert_padded.left_pad = pt(18.0);
    let solved_vz = solve_plot_box(&vert_zero, viewport, &theme, &shaper).unwrap();
    let solved_vp = solve_plot_box(&vert_padded, viewport, &theme, &shaper).unwrap();
    assert!(
        (f64::from(solved_vp.plot_box.x().get())
            - (f64::from(solved_vz.plot_box.x().get()) + 18.0))
            .abs()
            < 1e-3
    );
    assert!(
        (f64::from(solved_vp.plot_box.width().get())
            - (f64::from(solved_vz.plot_box.width().get()) - 18.0))
            .abs()
            < 1e-3
    );
    let out_vp = render_cartesian_frame(&vert_padded, viewport, &theme, &shaper).unwrap();
    let expected_tick_x = f64::from(solved_vp.plot_box.x().get()) - 18.0 - tick_gap;
    for prim in out_vp.scene.iter_leaves() {
        if let ChartPrimitive::Text(t) = prim
            && t.tnum
        {
            assert!((f64::from(t.position.x.get()) - expected_tick_x).abs() < 1e-3);
        }
    }

    // 5. Negative left_pad fails with ChartError::Geometry { field: "left_pad", kind: Negative }.
    let mut bad_left = base_horiz;
    bad_left.left_pad = pt(-2.0);
    assert!(matches!(
        solve_plot_box(&bad_left, viewport, &theme, &shaper),
        Err(ChartError::Geometry(GeometryError {
            field: "left_pad",
            kind: GeometryErrorKind::Negative,
            ..
        }))
    ));
}

#[test]
fn c04_legend_swatch_marker_renders_with_box_width_radius_stroke_and_external_bounds() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let viewport = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let stroke_color = rgb(0, 53, 107);
    let fill_color = rgb(255, 255, 255);
    let circle_fill = rgb(22, 101, 52);

    let mut box_spec = base_vertical_spec();
    box_spec.legend_entries = vec![LegendEntry {
        label: "Midpoint".to_owned(),
        color: stroke_color,
        swatch: LegendSwatch::Box,
    }];
    box_spec.legend_loc = Some(ChartLegendLoc::UpperRight);

    let mut marker_spec = box_spec.clone();
    marker_spec.legend_entries = vec![LegendEntry {
        label: "Midpoint".to_owned(),
        color: fill_color,
        swatch: LegendSwatch::Marker {
            shape: ChartMarkerShape::Diamond,
            stroke: Some(stroke_color),
        },
    }];

    // Swatch width matches LegendSwatch::Box (8.0pt) exactly, yielding identical corner card width.
    let box_solved = solve_plot_box(&box_spec, viewport, &theme, &shaper).unwrap();
    let marker_solved = solve_plot_box(&marker_spec, viewport, &theme, &shaper).unwrap();
    assert_eq!(marker_solved.legend_card_box, box_solved.legend_card_box);

    // Top external legend emits stroked Diamond (radius 3.0pt, stroke 0.75pt) and unstroked Circle
    // with exact 8.0pt swatch column + 5.0pt label gap and accurate external_legend_boxes.
    marker_spec.legend_loc = Some(ChartLegendLoc::Top);
    marker_spec.legend_entries.push(LegendEntry {
        label: "Point".to_owned(),
        color: circle_fill,
        swatch: LegendSwatch::Marker {
            shape: ChartMarkerShape::Circle,
            stroke: None,
        },
    });
    let mut ext_boxes = Vec::new();
    let out = render_cartesian_frame_with(&marker_spec, viewport, &theme, &shaper, |ctx| {
        ext_boxes.extend_from_slice(ctx.external_legend_boxes);
        Ok(())
    })
    .unwrap();
    assert!(out.diagnostics.is_empty());
    assert_eq!(ext_boxes.len(), 2);

    let diamond = iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } if points.len() == 4 => Some((points, *fill, *stroke)),
            _ => None,
        })
        .expect("expected 4-point Diamond Polygon legend swatch");
    assert_eq!(diamond.1, Some(fill_color));
    let d_stroke = diamond.2.expect("expected 0.75pt solid stroke on diamond");
    assert_eq!(d_stroke.color, stroke_color);
    assert_eq!(d_stroke.width, pt(0.75));
    assert_eq!(d_stroke.style, StrokeStyle::Solid);
    let cx = f64::from(diamond.0[0].x.get());
    let cy = f64::from(diamond.0[1].y.get());
    let diamond_ext = 3.0 * 1.15;
    assert!((f64::from(diamond.0[1].x.get()) - (cx + diamond_ext)).abs() < 1e-3);
    assert!((f64::from(diamond.0[3].x.get()) - (cx - diamond_ext)).abs() < 1e-3);
    assert!((f64::from(diamond.0[0].y.get()) - (cy - diamond_ext)).abs() < 1e-3);
    assert!((f64::from(diamond.0[2].y.get()) - (cy + diamond_ext)).abs() < 1e-3);
    let entry_x = f64::from(ext_boxes[0].rect.x().get());
    assert!((cx - (entry_x + 4.0)).abs() < 1e-3);

    let mid_label = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Midpoint" => Some(t),
            _ => None,
        })
        .expect("expected Midpoint legend label");
    assert!((f64::from(mid_label.position.x.get()) - (entry_x + 8.0 + 5.0)).abs() < 1e-3);
    assert!(f64::from(ext_boxes[0].rect.y().get()) <= cy - 3.375 + 1e-3);
    assert!(
        f64::from(ext_boxes[0].rect.y().get()) + f64::from(ext_boxes[0].rect.height().get())
            >= cy + 3.375 - 1e-3
    );

    let circle = iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Circle {
                center,
                radius,
                fill,
                stroke,
            } => Some((*center, *radius, *fill, *stroke)),
            _ => None,
        })
        .expect("expected Circle legend swatch");
    assert_eq!(circle.1, pt(3.0));
    assert_eq!(circle.2, Some(circle_fill));
    assert_eq!(circle.3, None);
    assert!(
        (f64::from(circle.0.x.get()) - (f64::from(ext_boxes[1].rect.x().get()) + 4.0)).abs() < 1e-3
    );
}

#[test]
fn polish_scenario_3_all_negative_zero_baseline_emphasis() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();

    for orientation in [ChartOrientation::Vertical, ChartOrientation::Horizontal] {
        let mut spec = base_vertical_spec();
        spec.orientation = orientation;
        spec.categories = vec!["A".to_owned(), "B".to_owned()];
        spec.domain_values = vec![-30.0, -10.0];
        spec.explicit_lim = Some((-30.0, 0.0));
        spec.forecast_start = None;
        spec.legend_entries.clear();
        spec.axis_label = None;
        spec.value_fmt = None;

        let out = render_cartesian_frame(&spec, vp, &theme, &shaper).unwrap();
        let pb = out.scene.plot_box;
        let zero_lines: Vec<_> = iter_unclipped_leaves(&out.scene.primitives)
            .filter_map(|p| match p {
                ChartPrimitive::Line { start, end, stroke } => {
                    let on_zero = match orientation {
                        ChartOrientation::Vertical => {
                            start.y == pb.y() && end.y == pb.y() && start.x != end.x
                        }
                        ChartOrientation::Horizontal => {
                            let right = pb.right().unwrap();
                            start.x == right && end.x == right && start.y != end.y
                        }
                    };
                    on_zero.then_some(*stroke)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            zero_lines.len(),
            1,
            "{orientation:?} expected single zero baseline, got {zero_lines:?}"
        );
        assert_eq!(zero_lines[0].color, theme.axis_color);
        assert_eq!(zero_lines[0].width, pt(0.75));
        assert_eq!(zero_lines[0].style, StrokeStyle::Solid);
    }
}

#[test]
fn polish_scenario_4_forecast_divider_and_tinted_weight_500_ticks() {
    use std::cell::RefCell;

    struct RecordingMeasurer<'a> {
        inner: &'a dyn FontMeasurer,
        calls: RefCell<Vec<(String, u16)>>,
    }
    impl FontMeasurer for RecordingMeasurer<'_> {
        fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
            self.calls
                .borrow_mut()
                .push((text.to_owned(), style.weight));
            self.inner.measure_text(text, style)
        }
        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            self.inner.cap_height_pt(style)
        }
    }

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let legible_teal = rgb(13, 115, 119);
    let mut theme = sample_theme();
    theme.forecast_color = legible_teal;
    let vp = ChartViewport::new(pt(400.0), pt(240.0)).unwrap();

    for orientation in [ChartOrientation::Vertical, ChartOrientation::Horizontal] {
        let mut spec = base_vertical_spec();
        spec.orientation = orientation;
        spec.categories = vec![
            "FY22".to_owned(),
            "FY23".to_owned(),
            "FY24E".to_owned(),
            "FY25E".to_owned(),
        ];
        spec.domain_values = vec![0.0, 100.0];
        spec.explicit_lim = Some((0.0, 100.0));
        spec.forecast_start = Some(2);
        spec.legend_entries.clear();
        spec.axis_label = None;

        let spy = RecordingMeasurer {
            inner: &shaper,
            calls: RefCell::new(Vec::new()),
        };
        let _ = solve_plot_box(&spec, vp, &theme, &spy).unwrap();
        let calls = spy.calls.borrow();
        assert!(calls.contains(&("FY22".to_owned(), 400)));
        assert!(calls.contains(&("FY23".to_owned(), 400)));
        assert!(calls.contains(&("FY24E".to_owned(), 500)));
        assert!(calls.contains(&("FY25E".to_owned(), 500)));
        drop(calls);

        let out = render_cartesian_frame(&spec, vp, &theme, &shaper).unwrap();
        let pb = out.scene.plot_box;
        let band_range = match orientation {
            ChartOrientation::Vertical => (pb.x(), pb.right().unwrap()),
            ChartOrientation::Horizontal => (pb.y(), pb.bottom().unwrap()),
        };
        let expected_slot =
            crate::charts::BandScale::new(&spec.categories, band_range, spec.band_padding)
                .unwrap()
                .slot_start(2)
                .unwrap();
        let leaves: Vec<_> = iter_unclipped_leaves(&out.scene.primitives).collect();
        let zone_idx = leaves
            .iter()
            .position(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if *c == theme.forecast_zone_fill))
            .expect("expected forecast zone rect");
        let div_idx = leaves
            .iter()
            .position(|p| {
                matches!(
                    p,
                    ChartPrimitive::Line { stroke, .. }
                        if stroke.color == theme.axis_color
                            && stroke.width == pt(0.75)
                            && stroke.style == StrokeStyle::Dashed
                )
            })
            .expect("expected 0.75pt dashed forecast divider");
        let first_grid_idx = leaves
            .iter()
            .position(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == theme.grid_color))
            .expect("expected gridline");
        assert!(
            zone_idx < div_idx && div_idx < first_grid_idx,
            "{orientation:?} divider must lie after forecast zone ({zone_idx}) and before gridlines ({first_grid_idx}), got {div_idx}"
        );
        match leaves[div_idx] {
            ChartPrimitive::Line { start, end, .. } => match orientation {
                ChartOrientation::Vertical => {
                    assert_eq!(start.x, expected_slot);
                    assert_eq!(end.x, expected_slot);
                    assert_eq!(start.y, pb.y());
                    assert_eq!(end.y, pb.bottom().unwrap());
                }
                ChartOrientation::Horizontal => {
                    assert_eq!(start.y, expected_slot);
                    assert_eq!(end.y, expected_slot);
                    assert_eq!(start.x, pb.x());
                    assert_eq!(end.x, pb.right().unwrap());
                }
            },
            _ => unreachable!(),
        }

        for (cat, exp_weight, exp_color) in [
            ("FY22", 400, theme.label_color),
            ("FY24E", 500, legible_teal),
            ("FY25E", 500, legible_teal),
        ] {
            let txt = out
                .scene
                .iter_leaves()
                .find_map(|p| match p {
                    ChartPrimitive::Text(t) if t.content == cat => Some(t),
                    _ => None,
                })
                .expect("expected category tick");
            assert_eq!(txt.weight, exp_weight, "{orientation:?} `{cat}` weight");
            assert_eq!(txt.color, exp_color, "{orientation:?} `{cat}` color");
        }

        // forecast_start == Some(0) omits dashed divider while tinting all ticks at weight 500.
        spec.forecast_start = Some(0);
        let out_zero = render_cartesian_frame(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            !iter_unclipped_leaves(&out_zero.scene.primitives).any(|p| matches!(
                p,
                ChartPrimitive::Line { stroke, .. }
                    if stroke.color == theme.axis_color && stroke.style == StrokeStyle::Dashed
            )),
            "{orientation:?} forecast_start=Some(0) must omit dashed divider"
        );
        for cat in ["FY22", "FY23", "FY24E", "FY25E"] {
            let txt = out_zero
                .scene
                .iter_leaves()
                .find_map(|p| match p {
                    ChartPrimitive::Text(t) if t.content == cat => Some(t),
                    _ => None,
                })
                .expect("expected category tick for forecast_start=Some(0)");
            assert_eq!(
                txt.weight, 500,
                "{orientation:?} forecast_start=Some(0) `{cat}` weight"
            );
            assert_eq!(
                txt.color, legible_teal,
                "{orientation:?} forecast_start=Some(0) `{cat}` color"
            );
        }
    }

    // Low-contrast forecast_color falls back to theme.label_color on forecast ticks.
    let mut low_theme = theme;
    low_theme.forecast_color = rgb(0xEE, 0xEE, 0xEE);
    let mut spec = base_vertical_spec();
    spec.categories = vec!["A".to_owned(), "B".to_owned(), "C".to_owned()];
    spec.forecast_start = Some(2);
    spec.legend_entries.clear();
    let out_low = render_cartesian_frame(&spec, vp, &low_theme, &shaper).unwrap();
    let tick_c = out_low
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "C" => Some(t),
            _ => None,
        })
        .expect("expected C tick");
    assert_eq!(tick_c.weight, 500);
    assert_eq!(tick_c.color, low_theme.label_color);
}

#[test]
fn polish_scenario_8_band_legend_swatch_rendering() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(380.0), pt(220.0)).unwrap();
    let base = rgb(16, 120, 180);
    let boosted = crate::spec::Rgba {
        r: 16,
        g: 120,
        b: 180,
        a: 77,
    };
    let clear = crate::spec::Rgba {
        r: 16,
        g: 120,
        b: 180,
        a: 0,
    };

    let mut spec = base_vertical_spec();
    spec.legend_loc = Some(ChartLegendLoc::Top);
    spec.legend_entries = vec![
        LegendEntry {
            label: "Filled Band".to_owned(),
            color: boosted,
            swatch: LegendSwatch::Band { stroke: Some(base) },
        },
        LegendEntry {
            label: "Transparent Band".to_owned(),
            color: clear,
            swatch: LegendSwatch::Band { stroke: Some(base) },
        },
        LegendEntry {
            label: "Unstroked Band".to_owned(),
            color: boosted,
            swatch: LegendSwatch::Band { stroke: None },
        },
    ];
    let mut ext_boxes = Vec::new();
    let out = render_cartesian_frame_with(&spec, vp, &theme, &shaper, |ctx| {
        ext_boxes.extend_from_slice(ctx.external_legend_boxes);
        Ok(())
    })
    .unwrap();
    let band_rects: Vec<_> = iter_unclipped_leaves(&out.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill,
                stroke: Some(s),
                radius,
            } if s.color == base => Some((*rect, *fill, *s, *radius)),
            _ => None,
        })
        .collect();
    let unstroked_rect = iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(c),
                stroke: None,
                ..
            } if *c == boosted => Some(*rect),
            _ => None,
        })
        .expect("expected unstroked band swatch");
    assert_eq!(band_rects.len(), 2);
    assert_eq!(band_rects[0].1, Some(boosted));
    assert_eq!(band_rects[0].2.width, pt(0.7));
    assert_eq!(band_rects[0].2.style, StrokeStyle::Solid);
    assert_eq!(band_rects[0].3, pt(1.0));
    assert_eq!(band_rects[1].1, None);
    assert_eq!(band_rects[1].2.width, pt(0.7));
    assert_eq!(band_rects[1].3, pt(1.0));
    assert_eq!(ext_boxes.len(), 3);
    assert!(
        (f64::from(ext_boxes[0].rect.x().get()) - (f64::from(band_rects[0].0.x().get()) - 0.35))
            .abs()
            < 1e-3,
        "stroked Band external legend box left must include 0.35pt half-stroke"
    );
    assert!(
        (f64::from(ext_boxes[2].rect.x().get()) - f64::from(unstroked_rect.x().get())).abs() < 1e-3,
        "unstroked Band external legend box left must match swatch x"
    );
}

#[test]
fn polish_scenario_2_bottom_pad_validation_and_horizontal_offset() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // Negative bottom_pad returns GeometryError { field: "bottom_pad", kind: Negative, .. }.
    let mut bad = base_vertical_spec();
    bad.bottom_pad = pt(-2.5);
    let err = solve_plot_box(&bad, vp, &theme, &shaper).unwrap_err();
    assert!(
        matches!(
            err,
            ChartError::Geometry(crate::geometry::GeometryError {
                field: "bottom_pad",
                kind: crate::geometry::GeometryErrorKind::Negative,
                ..
            })
        ),
        "expected negative bottom_pad GeometryError, got {err:?}"
    );

    // Positive bottom_pad on Horizontal orientation shifts X ticks & X axis label downward by bottom_pad
    // relative to `plot_box.bottom()`, shrinking `plot_box.height()` by `bottom_pad`.
    let mut h_zero = base_vertical_spec();
    h_zero.orientation = ChartOrientation::Horizontal;
    h_zero.categories = vec!["A".to_owned(), "B".to_owned()];
    h_zero.domain_values = vec![0.0, 100.0];
    h_zero.explicit_lim = Some((0.0, 100.0));
    h_zero.forecast_start = None;
    h_zero.legend_entries.clear();
    h_zero.axis_label = Some("Revenue ($M)".to_owned());
    h_zero.bottom_pad = Pt::ZERO;

    let pad = 18.0_f32;
    let mut h_padded = h_zero.clone();
    h_padded.bottom_pad = pt(pad);

    let out_zero = render_cartesian_frame(&h_zero, vp, &theme, &shaper).unwrap();
    let out_padded = render_cartesian_frame(&h_padded, vp, &theme, &shaper).unwrap();
    let pb0 = out_zero.scene.plot_box;
    let pb1 = out_padded.scene.plot_box;
    assert!((pb0.height().get() - pb1.height().get() - pad).abs() < 1e-3);

    let find_x_tick_y = |out: &crate::charts::ChartOutput| -> f32 {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.tnum && t.anchor == crate::charts::ChartTextAnchor::Middle =>
                {
                    Some(t.position.y.get())
                }
                _ => None,
            })
            .expect("expected horizontal X value tick")
    };
    let find_axis_y = |out: &crate::charts::ChartOutput| -> f32 {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "Revenue ($M)" => Some(t.position.y.get()),
                _ => None,
            })
            .expect("expected horizontal X axis label")
    };
    let tick_gap_0 = find_x_tick_y(&out_zero) - pb0.bottom().unwrap().get();
    let tick_gap_1 = find_x_tick_y(&out_padded) - pb1.bottom().unwrap().get();
    assert!(
        (tick_gap_1 - tick_gap_0 - pad).abs() < 1e-3,
        "expected X tick offset by +{pad}pt (got {tick_gap_0} -> {tick_gap_1})"
    );
    let axis_gap_0 = find_axis_y(&out_zero) - pb0.bottom().unwrap().get();
    let axis_gap_1 = find_axis_y(&out_padded) - pb1.bottom().unwrap().get();
    assert!(
        (axis_gap_1 - axis_gap_0 - pad).abs() < 1e-3,
        "expected X axis label offset by +{pad}pt (got {axis_gap_0} -> {axis_gap_1})"
    );
}

#[test]
fn c07_scenarios_4_5_and_9_secondary_right_axis_geometry_tinting_guard_and_diagnostics() {
    use crate::charts::marks::{
        AxisLimitKind, SeriesObstacles, finalize_overlay_marks_and_collisions,
    };
    use crate::charts::theme::resolve_legible_label_color;
    use crate::charts::{ChartTextAnchor, ChartTextBaseline, SecondaryValueAxisSpec};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // Scenario 4a: Secondary right-axis geometry, spineless styling, zero secondary gridlines,
    // and contrast-gated tinting (high-contrast vs low-contrast < 3.0 custom colors).
    let base = base_vertical_spec();
    let solved_base = solve_plot_box(&base, vp, &theme, &shaper).unwrap();
    assert_eq!(solved_base.secondary_domain, None);
    assert_eq!(solved_base.secondary_formatted_ticks, None);
    let out_base = render_cartesian_frame(&base, vp, &theme, &shaper).unwrap();
    let base_line_count = iter_unclipped_leaves(&out_base.scene.primitives)
        .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
        .count();

    let high_contrast = rgb(180, 30, 30);
    let low_contrast = rgb(235, 235, 235);
    assert_eq!(
        resolve_legible_label_color(high_contrast, theme.marker_halo_color, theme.label_color),
        high_contrast
    );
    assert_eq!(
        resolve_legible_label_color(low_contrast, theme.marker_halo_color, theme.label_color),
        theme.label_color
    );

    for color in [high_contrast, low_contrast] {
        let mut spec = base.clone();
        spec.secondary_axis = Some(SecondaryValueAxisSpec {
            domain_values: vec![-0.1, 0.35],
            domain_mode: ValueDomainMode::AutoFit,
            explicit_lim: None,
            axis_label: Some("EBITDA Margin (%)".to_owned()),
            value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
            color,
        });
        let solved = solve_plot_box(&spec, vp, &theme, &shaper).unwrap();
        let sec_domain = solved
            .secondary_domain
            .as_ref()
            .expect("expected secondary_domain");
        let sec_ticks = solved
            .secondary_formatted_ticks
            .as_ref()
            .expect("expected secondary_formatted_ticks");
        assert_eq!(sec_domain.ticks.len(), sec_ticks.len());
        assert!(sec_domain.ticks.len() >= 2);

        let families = ["Instrument Sans"];
        let tick_style = TextMeasureStyle {
            families: &families,
            size: solved.resolved_viewport.typography.tick_size,
            weight: 400,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let max_sec_tick_w = sec_ticks
            .iter()
            .map(|t| f64::from(shaper.measure_text(t, &tick_style).width.get()))
            .fold(0.0_f64, f64::max);
        let expected_right = 6.0 + 0.0 + 6.0 + max_sec_tick_w;
        let actual_right = 420.0 - f64::from(solved.plot_box.right().unwrap().get());
        assert!(
            (actual_right - expected_right).abs() < 1e-3,
            "margin_right mismatch: got {actual_right}, expected {expected_right}"
        );

        let out = render_cartesian_frame(&spec, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

        // Zero extra Line primitives: no secondary gridlines, no secondary elevated zero line,
        // and no right vertical spine.
        let line_count = iter_unclipped_leaves(&out.scene.primitives)
            .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
            .count();
        assert_eq!(line_count, base_line_count);

        let expected_color =
            resolve_legible_label_color(color, theme.marker_halo_color, theme.label_color);
        let expected_tick_x = f64::from(out.scene.plot_box.right().unwrap().get()) + 6.0;
        let right_ticks: Vec<_> = out
            .scene
            .iter_leaves()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.anchor == ChartTextAnchor::Start
                        && t.baseline == ChartTextBaseline::CapCenter
                        && t.tnum
                        && t.weight == 400 =>
                {
                    Some(t)
                }
                _ => None,
            })
            .collect();
        assert_eq!(right_ticks.len(), sec_ticks.len());
        for (tick_prim, expected_txt) in right_ticks.iter().zip(sec_ticks.iter()) {
            assert_eq!(&tick_prim.content, expected_txt);
            assert_eq!(tick_prim.color, expected_color);
            assert!((f64::from(tick_prim.position.x.get()) - expected_tick_x).abs() < 1e-3);
        }

        // Non-zero right_pad increases margin_right by +12.0pt and offsets secondary right ticks
        // by +12.0pt from plot_box.right() (px + pw + right_pad + tick_gap).
        let mut padded_spec = spec.clone();
        padded_spec.right_pad = pt(12.0);
        let padded_solved = solve_plot_box(&padded_spec, vp, &theme, &shaper).unwrap();
        let padded_right = 420.0 - f64::from(padded_solved.plot_box.right().unwrap().get());
        assert!(
            ((padded_right - actual_right) - 12.0).abs() < 1e-3,
            "margin_right must grow by +12.0pt with right_pad: base={actual_right}, padded={padded_right}"
        );
        let padded_out = render_cartesian_frame(&padded_spec, vp, &theme, &shaper).unwrap();
        assert!(
            padded_out.diagnostics.is_empty(),
            "{:?}",
            padded_out.diagnostics
        );
        let padded_plot_right = f64::from(padded_out.scene.plot_box.right().unwrap().get());
        let expected_padded_tick_x = padded_plot_right + 12.0 + 6.0;
        let padded_right_ticks: Vec<_> = padded_out
            .scene
            .iter_leaves()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.anchor == ChartTextAnchor::Start
                        && t.baseline == ChartTextBaseline::CapCenter
                        && t.tnum
                        && t.weight == 400 =>
                {
                    Some(t)
                }
                _ => None,
            })
            .collect();
        assert_eq!(padded_right_ticks.len(), sec_ticks.len());
        for tick_prim in padded_right_ticks {
            let tick_x = f64::from(tick_prim.position.x.get());
            assert!(
                (tick_x - expected_padded_tick_x).abs() < 1e-3,
                "secondary right tick x must sit at plot_box.right() + right_pad + tick_gap: got {tick_x}, expected {expected_padded_tick_x}"
            );
            assert!(
                ((tick_x - padded_plot_right) - (6.0 + 12.0)).abs() < 1e-3,
                "secondary right tick offset from plot_box.right() must shift by +12.0pt"
            );
        }

        let primary_lbl = out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "Revenue ($M)" => Some(t),
                _ => None,
            })
            .expect("expected primary axis label");
        let sec_lbl = out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "EBITDA Margin (%)" => Some(t),
                _ => None,
            })
            .expect("expected secondary axis label");
        assert_eq!(sec_lbl.anchor, ChartTextAnchor::End);
        assert_eq!(sec_lbl.baseline, ChartTextBaseline::Hanging);
        assert_eq!(sec_lbl.weight, 500);
        assert!(!sec_lbl.tnum);
        assert_eq!(sec_lbl.color, expected_color);
        assert_eq!(sec_lbl.position.x, out.scene.plot_box.right().unwrap());
        assert_eq!(sec_lbl.position.y, primary_lbl.position.y);
    }

    // Scenario 4b: When primary axis_label is None and only secondary axis_label is set,
    // `axis_label_band` is still reserved identically to having a primary axis_label.
    let mut no_lbl = base.clone();
    no_lbl.axis_label = None;
    let solved_no_lbl = solve_plot_box(&no_lbl, vp, &theme, &shaper).unwrap();
    let mut sec_only_lbl = no_lbl.clone();
    sec_only_lbl.secondary_axis = Some(SecondaryValueAxisSpec {
        domain_values: vec![0.1, 0.3],
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: None,
        axis_label: Some("Margin (%)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        color: high_contrast,
    });
    let solved_sec_only = solve_plot_box(&sec_only_lbl, vp, &theme, &shaper).unwrap();
    assert!(
        solved_sec_only.plot_box.y() > solved_no_lbl.plot_box.y(),
        "secondary-only axisLabel must reserve axis_label_band"
    );
    assert!(
        (solved_sec_only.plot_box.y().get() - solved_base.plot_box.y().get()).abs() < 1e-3,
        "secondary-only axisLabel top must match primary axisLabel top"
    );

    // Scenario 5 (frame guard): Horizontal orientation rejects `secondary_axis: Some(...)`.
    let mut bad_horiz = base.clone();
    bad_horiz.orientation = ChartOrientation::Horizontal;
    bad_horiz.secondary_axis = sec_only_lbl.secondary_axis.clone();
    assert!(matches!(
        solve_plot_box(&bad_horiz, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "secondary_axis",
            ..
        })
    ));

    // Scenario 9(a): Viewport becomes `CHART_TOO_SMALL` once secondary right-axis ticks reserve
    // margin, while still emitting `MISSING_GLYPH` for unmapped codepoints in secondary axisLabel,
    // secondary valueFmt, and legend label.
    let mut no_sec_narrow = base.clone();
    no_sec_narrow.axis_label = None;
    no_sec_narrow.legend_entries = vec![LegendEntry {
        label: "率".to_owned(),
        color: high_contrast,
        swatch: LegendSwatch::Line {
            style: StrokeStyle::Solid,
            marker: Some(ChartMarkerShape::Circle),
            stroke: crate::charts::LegendLineStroke::Emphasis(
                crate::spec::SeriesEmphasis::Secondary,
            ),
        },
    }];
    let with_sec_narrow_spec = {
        let mut s = no_sec_narrow.clone();
        s.secondary_axis = Some(SecondaryValueAxisSpec {
            domain_values: vec![100.0, 200.0],
            domain_mode: ValueDomainMode::AutoFit,
            explicit_lim: Some((100.0, 200.0)),
            axis_label: Some("軸".to_owned()),
            value_fmt: Some(ValueFormatSpec::parse("値{:.0f}").unwrap()),
            color: high_contrast,
        });
        s
    };
    let compact_probe_vp = ChartViewport::new(pt(240.0), pt(220.0)).unwrap();
    let probe_without = solve_plot_box(&no_sec_narrow, compact_probe_vp, &theme, &shaper).unwrap();
    let probe_with =
        solve_plot_box(&with_sec_narrow_spec, compact_probe_vp, &theme, &shaper).unwrap();
    assert!(probe_without.resolved_viewport.is_compact);
    let sec_margin_added = probe_without.raw_plot_width - probe_with.raw_plot_width;
    assert!(sec_margin_added > 10.0);
    let tight_w = 240.0 - probe_without.raw_plot_width
        + f64::from(theme.min_plot_size.width.get())
        + 0.5 * sec_margin_added;
    let tight_vp = ChartViewport::new(pt(tight_w as f32), pt(220.0)).unwrap();
    assert!(
        !solve_plot_box(&no_sec_narrow, tight_vp, &theme, &shaper)
            .unwrap()
            .too_small
    );
    let out_small =
        render_cartesian_frame(&with_sec_narrow_spec, tight_vp, &theme, &shaper).unwrap();
    assert!(
        out_small
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall),
        "expected CHART_TOO_SMALL, got {:?}",
        out_small.diagnostics
    );
    let mg = out_small
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("expected MISSING_GLYPH under CHART_TOO_SMALL");
    for codepoint in ["U+5024", "U+8EF8", "U+7387"] {
        assert!(
            mg.message.contains(codepoint),
            "expected {codepoint} in MISSING_GLYPH message: {}",
            mg.message
        );
    }

    // Scenario 9(b): Primary and secondary axis labels overlap on a narrow readable viewport ->
    // `CHART_LABEL_COLLISION` mentioning "primary and secondary axis labels overlap".
    let mut overlap_spec = base.clone();
    overlap_spec.legend_entries.clear();
    overlap_spec.axis_label = Some("Total Consolidated Revenue ($ Millions)".to_owned());
    overlap_spec.secondary_axis = Some(SecondaryValueAxisSpec {
        domain_values: vec![0.1, 0.4],
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: Some((0.0, 0.5)),
        axis_label: Some("Adjusted EBITDA Operating Margin (%)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        color: high_contrast,
    });
    let narrow_readable = ChartViewport::new(pt(210.0), pt(200.0)).unwrap();
    let out_overlap =
        render_cartesian_frame_with(&overlap_spec, narrow_readable, &theme, &shaper, |ctx| {
            assert!(ctx.primary_axis_label_box.is_some());
            assert!(ctx.secondary_axis_label_box.is_some());
            finalize_overlay_marks_and_collisions(
                ctx,
                &[],
                AxisLimitKind::Auto,
                "chart labels overlap",
                &mut [],
                &SeriesObstacles::default(),
                crate::charts::marks::PrimaryOverlayContext::default(),
            )
        })
        .unwrap();
    let coll = out_overlap
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION for overlapping primary/secondary axis labels");
    assert_eq!(coll.severity, Severity::Error);
    assert_eq!(
        coll.message,
        "chart labels overlap (primary and secondary axis labels overlap)"
    );
    assert!(
        !coll
            .message
            .contains("primary and secondary axis labels overlap ["),
        "boolean axis-label clause must not append culprit bracket suffix: {}",
        coll.message
    );
}

#[test]
fn cartesian_frame_populates_resolved_domains_across_orientations_secondary_and_too_small() {
    use crate::charts::SecondaryValueAxisSpec;
    use crate::charts::scene::{ChartAxisBounds, ChartResolvedDomains};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();

    // Vertical without secondary axis.
    let vert_spec = base_vertical_spec();
    let vert_solved = solve_plot_box(&vert_spec, vp, &theme, &shaper).unwrap();
    let vert_out = render_cartesian_frame(&vert_spec, vp, &theme, &shaper).unwrap();
    assert_eq!(
        vert_out.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(vert_solved.domain.min, vert_solved.domain.max).unwrap(),
            y2: None,
        })
    );
    assert_eq!(vert_out.scene.segment_labels, None);
    assert_eq!(vert_out.scene.polar, None);

    // Vertical with secondary axis (readable and CHART_TOO_SMALL).
    let mut sec_spec = vert_spec.clone();
    sec_spec.secondary_axis = Some(SecondaryValueAxisSpec {
        domain_values: vec![0.12, 0.34],
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: Some((0.0, 0.5)),
        axis_label: Some("Margin".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        color: rgb(30, 58, 138),
    });
    let sec_solved = solve_plot_box(&sec_spec, vp, &theme, &shaper).unwrap();
    let sec_out = render_cartesian_frame(&sec_spec, vp, &theme, &shaper).unwrap();
    assert_eq!(
        sec_out.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(sec_solved.domain.min, sec_solved.domain.max).unwrap(),
            y2: Some(ChartAxisBounds::new(0.0, 0.5).unwrap()),
        })
    );
    assert_eq!(sec_out.scene.segment_labels, None);
    assert_eq!(sec_out.scene.polar, None);

    let sec_small_solved = solve_plot_box(&sec_spec, tiny_vp, &theme, &shaper).unwrap();
    let sec_small_out = render_cartesian_frame(&sec_spec, tiny_vp, &theme, &shaper).unwrap();
    assert!(
        sec_small_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert_eq!(
        sec_small_out.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(sec_small_solved.domain.min, sec_small_solved.domain.max)
                .unwrap(),
            y2: Some(ChartAxisBounds::new(0.0, 0.5).unwrap()),
        })
    );
    assert_eq!(sec_small_out.scene.segment_labels, None);
    assert_eq!(sec_small_out.scene.polar, None);

    // Horizontal (readable and CHART_TOO_SMALL).
    let mut horiz_spec = vert_spec;
    horiz_spec.orientation = ChartOrientation::Horizontal;
    horiz_spec.explicit_lim = Some((-20.0, 80.0));
    let horiz_out = render_cartesian_frame(&horiz_spec, vp, &theme, &shaper).unwrap();
    assert_eq!(
        horiz_out.scene.domains,
        Some(ChartResolvedDomains::Horizontal {
            x: ChartAxisBounds::new(-20.0, 80.0).unwrap(),
        })
    );
    assert_eq!(horiz_out.scene.segment_labels, None);
    assert_eq!(horiz_out.scene.polar, None);

    let horiz_small = render_cartesian_frame(&horiz_spec, tiny_vp, &theme, &shaper).unwrap();
    assert!(
        horiz_small
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert_eq!(
        horiz_small.scene.domains,
        Some(ChartResolvedDomains::Horizontal {
            x: ChartAxisBounds::new(-20.0, 80.0).unwrap(),
        })
    );
    assert_eq!(horiz_small.scene.segment_labels, None);
    assert_eq!(horiz_small.scene.polar, None);
}

#[test]
fn category_tick_step_rejects_horizontal_filters_rendering_skips_missing_glyphs_and_reports_stats()
{
    use std::num::NonZeroUsize;

    use crate::charts::scene::ChartCategoryTickStats;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();

    // 1. Horizontal CartesianFrameSpec rejects `category_tick_step: Some(...)`.
    let mut horiz = base_vertical_spec();
    horiz.orientation = ChartOrientation::Horizontal;
    horiz.category_tick_step = NonZeroUsize::new(2);
    assert!(matches!(
        solve_plot_box(&horiz, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "category_tick_step",
            ..
        })
    ));
    assert!(matches!(
        render_cartesian_frame(&horiz, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "category_tick_step",
            ..
        })
    ));

    // 2. Vertical step = 3 on 6 categories renders only indices 0, 3; skips measurement & MISSING_GLYPH on skipped indices.
    let mut stepped = base_vertical_spec();
    stepped.categories = vec![
        "M0".to_owned(),
        "M1\u{4E2D}".to_owned(), // skipped: missing CJK glyph must NOT be measured or diagnosed
        "M2\u{4E2D}".to_owned(), // skipped
        "M3".to_owned(),
        "M4\u{4E2D}".to_owned(), // skipped
        "M5\u{4E2D}".to_owned(), // skipped
    ];
    stepped.category_tick_step = NonZeroUsize::new(3);
    let recorder = RecordingMeasurer::new(&shaper);
    let mut captured_tick_texts = Vec::new();
    let out = render_cartesian_frame_with(&stepped, vp, &theme, &recorder, |ctx| {
        captured_tick_texts = ctx
            .category_tick_boxes
            .iter()
            .map(|entry| entry.text.clone())
            .collect();
        Ok(())
    })
    .unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "skipped ticks with missing glyphs must not emit diagnostics, got {:?}",
        out.diagnostics
    );
    assert_eq!(captured_tick_texts, vec!["M0", "M3"]);
    assert_eq!(
        out.scene.category_ticks,
        Some(ChartCategoryTickStats::new(2, 6).unwrap())
    );
    let measured: Vec<String> = recorder
        .queries
        .borrow()
        .iter()
        .map(|(text, _)| text.clone())
        .collect();
    assert!(measured.iter().any(|s| s == "M0"));
    assert!(measured.iter().any(|s| s == "M3"));
    assert!(
        !measured.iter().any(|s| s.contains('\u{4E2D}')),
        "skipped category ticks must not call fonts.measure_text: {measured:?}"
    );
    let plot_bottom = out.scene.plot_box.bottom().unwrap().get();
    let rendered_cat_texts: Vec<&str> = out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if !t.tnum && t.position.y.get() > plot_bottom => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(rendered_cat_texts, vec!["M0", "M3"]);

    // 3. A rendered tick (idx 3) with a missing glyph DOES still emit MISSING_GLYPH.
    let mut rendered_missing = stepped.clone();
    rendered_missing.categories[3] = "M3\u{4E2D}".to_owned();
    let out_missing = render_cartesian_frame(&rendered_missing, vp, &theme, &shaper).unwrap();
    assert!(
        out_missing
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph),
        "rendered tick with missing glyph must still emit MISSING_GLYPH"
    );

    // 4. step > categories.len() renders only index 0 -> Some(1/6).
    let mut huge_step = stepped.clone();
    huge_step.categories = ["A", "B", "C", "D", "E", "F"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    huge_step.category_tick_step = NonZeroUsize::new(99);
    let out_huge = render_cartesian_frame(&huge_step, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_huge.scene.category_ticks,
        Some(ChartCategoryTickStats::new(1, 6).unwrap())
    );
    let huge_plot_bottom = out_huge.scene.plot_box.bottom().unwrap().get();
    let huge_cat_texts: Vec<&str> = out_huge
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if !t.tnum && t.position.y.get() > huge_plot_bottom => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(huge_cat_texts, vec!["A"]);

    // 5. Omission invariants:
    //    - step == 1 -> category_ticks: None
    let mut step_one = huge_step.clone();
    step_one.category_tick_step = NonZeroUsize::new(1);
    let out_one = render_cartesian_frame(&step_one, vp, &theme, &shaper).unwrap();
    assert_eq!(out_one.scene.category_ticks, None);

    //    - 1-category chart with step > 1 -> rendered == total == 1 -> category_ticks: None
    let mut single_cat = huge_step.clone();
    single_cat.categories = vec!["Only".to_owned()];
    single_cat.forecast_start = None;
    single_cat.category_tick_step = NonZeroUsize::new(3);
    let out_single = render_cartesian_frame(&single_cat, vp, &theme, &shaper).unwrap();
    assert_eq!(out_single.scene.category_ticks, None);

    //    - CHART_TOO_SMALL -> category_ticks: None (even when step < total)
    let out_small = render_cartesian_frame(&huge_step, tiny_vp, &theme, &shaper).unwrap();
    assert!(
        out_small
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert_eq!(out_small.scene.category_ticks, None);
}

#[test]
fn editorial_tier_1a_scenario_2_cartesian_value_axis_hiding_margin_reclamation_and_no_phantom_missing_glyph()
 {
    use crate::charts::{CartesianChrome, ChartVisibility, SecondaryValueAxisSpec, XAxisPosition};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. Vertical valueAxis: Hidden with unmapped glyph in valueFmt -> zero primary Y ticks,
    //    zero phantom MISSING_GLYPH, plot_box.x shifts to pad_outer + left_pad, axisLabel tracks plot_box.x.
    let mut vert = base_vertical_spec();
    vert.forecast_start = None;
    vert.legend_entries.clear();
    vert.legend_loc = Some(ChartLegendLoc::None);
    vert.axis_label = Some("$ millions".to_owned());
    vert.value_fmt = Some(ValueFormatSpec::parse("\u{4E00}{:.0f}").unwrap());
    vert.left_pad = pt(10.0);
    vert.chrome = CartesianChrome {
        value_axis: ChartVisibility::Hidden,
        ..CartesianChrome::default()
    };
    let out_v = render_cartesian_frame(&vert, vp, &theme, &shaper).unwrap();
    assert!(
        out_v.diagnostics.is_empty(),
        "hidden primary valueAxis must not emit phantom MISSING_GLYPH: {:?}",
        out_v.diagnostics
    );
    assert!(
        (f64::from(out_v.scene.plot_box.x().get()) - (6.0 + 10.0)).abs() < 1e-3,
        "vertical hidden valueAxis plot_box.x must reclaim to pad_outer + left_pad (got {})",
        out_v.scene.plot_box.x().get()
    );
    let primary_y_ticks: Vec<_> = out_v
        .scene
        .iter_leaves()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Text(t)
                    if t.anchor == ChartTextAnchor::End && t.baseline == ChartTextBaseline::CapCenter
            )
        })
        .collect();
    assert!(primary_y_ticks.is_empty());
    let axis_lbl = out_v
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$ millions" => Some(t),
            _ => None,
        })
        .expect("expected preserved vertical axisLabel");
    assert!(
        (axis_lbl.position.x.get() - out_v.scene.plot_box.x().get()).abs() < 1e-3,
        "vertical axisLabel must align with reclaimed plot_box.x"
    );

    // 2. Vertical valueAxis: Hidden with secondary_axis preserves right-hand secondary ticks & top_overhang.
    let mut vert_sec = vert.clone();
    vert_sec.left_pad = Pt::ZERO;
    vert_sec.axis_label = None;
    vert_sec.secondary_axis = Some(SecondaryValueAxisSpec {
        domain_values: vec![0.1, 0.4],
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: Some((0.0, 0.5)),
        axis_label: Some("Margin".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        color: theme.actual_color,
    });
    let out_vs = render_cartesian_frame(&vert_sec, vp, &theme, &shaper).unwrap();
    assert!(out_vs.diagnostics.is_empty(), "{:?}", out_vs.diagnostics);
    assert!((f64::from(out_vs.scene.plot_box.x().get()) - 6.0).abs() < 1e-3);
    let sec_ticks: Vec<&str> = out_vs
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.anchor == ChartTextAnchor::Start
                    && t.baseline == ChartTextBaseline::CapCenter
                    && t.tnum =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert!(!sec_ticks.is_empty(), "secondary ticks must stay rendered");
    assert!(
        out_vs.scene.plot_box.y().get() > 14.0,
        "secondary tick top_overhang must still reserve space under secondary axisLabel"
    );

    // 3. Horizontal valueAxis: Hidden drops first/last tick overhang and uses axis_label_gap only
    //    on both bottom and top xAxisPosition without phantom MISSING_GLYPH.
    let horiz_vis = CartesianFrameSpec {
        orientation: ChartOrientation::Horizontal,
        categories: vec!["A".to_owned(), "B".to_owned()],
        domain_values: vec![-1_000_000.0, 1_000_000.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: None,
        band_padding: 0.34,
        axis_label: Some("Share".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: CartesianChrome::default(),
    };
    let mut horiz_hid = horiz_vis.clone();
    horiz_hid.value_fmt = Some(ValueFormatSpec::parse("\u{4E00}{:,.0f}").unwrap());
    horiz_hid.chrome.value_axis = ChartVisibility::Hidden;

    let out_hv = render_cartesian_frame(&horiz_vis, vp, &theme, &shaper).unwrap();
    let out_hh = render_cartesian_frame(&horiz_hid, vp, &theme, &shaper).unwrap();
    assert!(out_hh.diagnostics.is_empty(), "{:?}", out_hh.diagnostics);
    assert!(
        out_hh.scene.plot_box.x().get() < out_hv.scene.plot_box.x().get(),
        "horizontal hidden valueAxis must drop 0.5*first_tick_w left overhang"
    );
    assert!(
        out_hh.scene.plot_box.right().unwrap().get() > out_hv.scene.plot_box.right().unwrap().get(),
        "horizontal hidden valueAxis must drop 0.5*last_tick_w right overhang"
    );
    assert!(
        out_hh.scene.plot_box.height().get() > out_hv.scene.plot_box.height().get(),
        "horizontal hidden valueAxis must reclaim X tick height"
    );
    let share_bot = out_hh
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Share" => Some(t),
            _ => None,
        })
        .expect("expected preserved bottom Share axisLabel");
    assert!(
        (share_bot.position.y.get() - (out_hh.scene.plot_box.bottom().unwrap().get() + 6.0)).abs()
            < 1e-3,
        "hidden bottom horizontal axisLabel must sit at plot_bottom + axis_label_gap (6pt)"
    );

    let mut horiz_hid_top = horiz_hid;
    horiz_hid_top.chrome.x_axis_position = XAxisPosition::Top;
    let out_hht = render_cartesian_frame(&horiz_hid_top, vp, &theme, &shaper).unwrap();
    assert!(out_hht.diagnostics.is_empty(), "{:?}", out_hht.diagnostics);
    let share_top = out_hht
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Share" => Some(t),
            _ => None,
        })
        .expect("expected preserved top Share axisLabel");
    assert!(
        (share_top.position.y.get() - 6.0).abs() < 1e-3,
        "hidden top horizontal axisLabel must sit at pad_outer (6pt)"
    );
}

#[test]
fn editorial_tier_1a_scenario_3_cartesian_gridlines_spines_zero_baseline_dedup_and_scene_anchor() {
    use crate::charts::{CartesianChrome, ChartVisibility};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(400.0), pt(220.0)).unwrap();

    for orientation in [ChartOrientation::Vertical, ChartOrientation::Horizontal] {
        for (domain_name, lim) in [("zero_anchored", (0.0, 100.0)), ("signed", (-40.0, 60.0))] {
            for axis_spine in [ChartVisibility::Visible, ChartVisibility::Hidden] {
                for zero_baseline in [ChartVisibility::Visible, ChartVisibility::Hidden] {
                    for gridlines in [ChartVisibility::Visible, ChartVisibility::Hidden] {
                        let mut spec = base_vertical_spec();
                        spec.orientation = orientation;
                        spec.categories = vec!["A".to_owned(), "B".to_owned()];
                        spec.domain_values = vec![lim.0, lim.1];
                        spec.explicit_lim = Some(lim);
                        spec.forecast_start = None;
                        spec.legend_entries.clear();
                        spec.legend_loc = Some(ChartLegendLoc::None);
                        spec.axis_label = None;
                        spec.value_fmt = None;
                        spec.chrome = CartesianChrome {
                            axis_spine,
                            zero_baseline,
                            gridlines,
                            ..CartesianChrome::default()
                        };

                        let out = render_cartesian_frame(&spec, vp, &theme, &shaper).unwrap();
                        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

                        // ChartScene.zero_baseline animation anchor is always populated on [min <= 0 <= max].
                        assert!(
                            out.scene.zero_baseline.is_some(),
                            "{orientation:?}/{domain_name}: zero_baseline metadata must persist even when hidden"
                        );

                        let axis_lines = iter_unclipped_leaves(&out.scene.primitives)
                            .filter(|p| {
                                matches!(
                                    p,
                                    ChartPrimitive::Line { stroke, .. }
                                        if stroke.color == theme.axis_color
                                            && stroke.style == StrokeStyle::Solid
                                )
                            })
                            .count();
                        let grid_lines = iter_unclipped_leaves(&out.scene.primitives)
                            .filter(|p| {
                                matches!(
                                    p,
                                    ChartPrimitive::Line { stroke, .. }
                                        if stroke.color == theme.grid_color
                                )
                            })
                            .count();

                        let expected_axis_lines = match (domain_name, axis_spine, zero_baseline) {
                            // On [0, 100], spine and zero baseline coincide at 0.0 -> deduped to 1 when either visible.
                            ("zero_anchored", ChartVisibility::Visible, _)
                            | ("zero_anchored", _, ChartVisibility::Visible) => 1,
                            ("zero_anchored", ChartVisibility::Hidden, ChartVisibility::Hidden) => {
                                0
                            }
                            // On [-40, 60], spine is at -40 and zero baseline is at 0 -> independent lines.
                            ("signed", ChartVisibility::Visible, ChartVisibility::Visible) => 2,
                            ("signed", ChartVisibility::Visible, ChartVisibility::Hidden)
                            | ("signed", ChartVisibility::Hidden, ChartVisibility::Visible) => 1,
                            ("signed", ChartVisibility::Hidden, ChartVisibility::Hidden) => 0,
                            _ => unreachable!(),
                        };
                        assert_eq!(
                            axis_lines, expected_axis_lines,
                            "{orientation:?}/{domain_name}/spine={axis_spine:?}/zero={zero_baseline:?}"
                        );

                        if gridlines == ChartVisibility::Hidden {
                            assert_eq!(grid_lines, 0);
                        } else {
                            let solved = solve_plot_box(&spec, vp, &theme, &shaper).unwrap();
                            let skipped = solved
                                .domain
                                .ticks
                                .iter()
                                .filter(|&&t| {
                                    let on_spine = axis_spine == ChartVisibility::Visible
                                        && (t - solved.domain.min).abs() < 1e-9;
                                    let on_zero =
                                        zero_baseline == ChartVisibility::Visible && t.abs() < 1e-9;
                                    on_spine || on_zero
                                })
                                .count();
                            assert_eq!(
                                grid_lines,
                                solved.domain.ticks.len() - skipped,
                                "{orientation:?}/{domain_name}/spine={axis_spine:?}/zero={zero_baseline:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn editorial_tier_1a_scenario_4_5_6_tick_marks_top_x_axis_tick_units_and_pass3_validation() {
    use crate::charts::{
        BarColorMode, BarSeriesInput, CartesianChrome, ChartVisibility, FootballFieldInput,
        FootballFieldMode, FootballFieldRangeInput, GroupedHorizontalBarsInput,
        HorizontalBarsInput, SecondaryValueAxisSpec, SegmentLabelMode, StackedHorizontalBarsInput,
        TickUnitMode, XAxisPosition, render_football_field, render_grouped_horizontal_bars,
        render_horizontal_bars, render_stacked_horizontal_bars,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let reg_vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();
    let cmp_vp = ChartViewport::new(pt(260.0), pt(170.0)).unwrap();

    // 1. Vertical density-scaled tick marks (3.5pt regular / 2.5pt compact) respecting categoryTickStep.
    for (vp, expected_len) in [(reg_vp, 3.5_f32), (cmp_vp, 2.5_f32)] {
        let mut spec = base_vertical_spec();
        spec.categories = ["C0", "C1", "C2", "C3", "C4", "C5"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        spec.domain_values = vec![0.0, 100.0];
        spec.explicit_lim = Some((0.0, 100.0));
        spec.forecast_start = None;
        spec.legend_entries.clear();
        spec.legend_loc = Some(ChartLegendLoc::None);
        spec.axis_label = None;
        spec.category_tick_step = NonZeroUsize::new(2);
        spec.chrome = CartesianChrome {
            tick_marks: ChartVisibility::Visible,
            ..CartesianChrome::default()
        };
        let out = render_cartesian_frame(&spec, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let plot_bot = out.scene.plot_box.bottom().unwrap().get();
        let ticks: Vec<_> = iter_unclipped_leaves(&out.scene.primitives)
            .filter_map(|p| match p {
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (start.x.get() - end.x.get()).abs() < 1e-4
                        && (start.y.get() - plot_bot).abs() < 1e-3 =>
                {
                    Some(end.y.get() - start.y.get())
                }
                _ => None,
            })
            .collect();
        assert_eq!(ticks.len(), 3, "step=2 across 6 categories -> 3 tick marks");
        for len in ticks {
            assert!(
                (len - expected_len).abs() < 1e-3,
                "expected tick mark length {expected_len}, got {len}"
            );
        }
    }

    // 2. Pass 3 validate_frame_spec rejects vertical xAxisPosition::Top and horizontal hidden+tickMarks.
    let mut bad_vert_top = base_vertical_spec();
    bad_vert_top.chrome.x_axis_position = XAxisPosition::Top;
    assert!(matches!(
        solve_plot_box(&bad_vert_top, reg_vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "chrome.x_axis_position",
            ..
        })
    ));

    let mut bad_horiz_tm = base_vertical_spec();
    bad_horiz_tm.orientation = ChartOrientation::Horizontal;
    bad_horiz_tm.chrome.value_axis = ChartVisibility::Hidden;
    bad_horiz_tm.chrome.tick_marks = ChartVisibility::Visible;
    assert!(matches!(
        solve_plot_box(&bad_horiz_tm, reg_vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "chrome.tick_marks",
            ..
        })
    ));

    // 3. Scenario 5: Horizontal top X-axis + tick marks + top legend + axisLabel across all 4 horizontal presets.
    let top_chrome = CartesianChrome {
        x_axis_position: XAxisPosition::Top,
        tick_marks: ChartVisibility::Visible,
        tick_units: TickUnitMode::TopOnly,
        ..CartesianChrome::default()
    };
    let hb_out = render_horizontal_bars(
        &HorizontalBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Alpha".to_owned(), "Beta".to_owned()],
            values: vec![40.0, 90.0],
            color_mode: BarColorMode::Uniform,
            highlight_index: None,
            bar_color: None,
            positive_color: None,
            negative_color: None,
            highlight_color: None,
            bar_label: Some("Series".to_owned()),
            positive_label: None,
            negative_label: None,
            highlight_label: None,
            axis_label: Some("Revenue ($M)".to_owned()),
            value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
            x_lim: Some((0.0, 100.0)),
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            legend_loc: Some(ChartLegendLoc::Top),
            legend_ncol: None,
            chrome: top_chrome,
            marks: Vec::new(),
        },
        reg_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(hb_out.diagnostics.is_empty(), "{:?}", hb_out.diagnostics);
    let pb = hb_out.scene.plot_box;
    let legend_y = hb_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Series" => Some(t.position.y.get()),
            _ => None,
        })
        .unwrap();
    let axis_y = hb_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Revenue ($M)" => Some(t.position.y.get()),
            _ => None,
        })
        .unwrap();
    let x_ticks: Vec<&ChartText> = hb_out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.tnum && t.anchor == ChartTextAnchor::Middle && t.weight == 400 =>
            {
                Some(t)
            }
            _ => None,
        })
        .collect();
    assert!(x_ticks.len() >= 2);
    // Top-to-bottom ordering: legend < axisLabel < top X ticks < plot_box.top.
    assert!(legend_y < axis_y && axis_y < x_ticks[0].position.y.get());
    assert!(x_ticks[0].position.y.get() < pb.y().get());
    assert_eq!(x_ticks[0].baseline, ChartTextBaseline::Alphabetic);
    // Tick units TopOnly: only rightmost X tick carries `$` and `M`.
    for (idx, t) in x_ticks.iter().enumerate() {
        if idx + 1 == x_ticks.len() {
            assert!(t.content.starts_with('$') && t.content.ends_with('M'));
        } else {
            assert!(
                !t.content.contains('$') && !t.content.contains('M'),
                "earlier tick `{}` must be bare",
                t.content
            );
        }
    }
    // Upward tick marks along plot_top (`3.5pt`).
    let top_tick_marks = iter_unclipped_leaves(&hb_out.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (start.x.get() - end.x.get()).abs() < 1e-4
                        && (start.y.get() - pb.y().get()).abs() < 1e-3
                        && ((start.y.get() - end.y.get()) - 3.5).abs() < 1e-3
            )
        })
        .count();
    assert_eq!(top_tick_marks, x_ticks.len());
    // Bottom margin reclaimed to pad_outer (6pt).
    assert!((240.0 - pb.bottom().unwrap().get() - 6.0).abs() < 1e-2);

    // Remaining 3 horizontal presets render cleanly with xAxisPosition: Top.
    let ghb_out = render_grouped_horizontal_bars(
        &GroupedHorizontalBarsInput {
            categories: vec!["A".to_owned(), "B".to_owned()],
            series: vec![
                BarSeriesInput {
                    name: "S1".to_owned(),
                    values: vec![30.0, 60.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "S2".to_owned(),
                    values: vec![45.0, 75.0],
                    color: None,
                    value_labels: None,
                },
            ],
            axis_label: Some("Score".to_owned()),
            value_fmt: Some(ValueFormatSpec::parse("{:.0f}%").unwrap()),
            x_lim: Some((0.0, 100.0)),
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            legend_loc: Some(ChartLegendLoc::Top),
            legend_ncol: None,
            chrome: top_chrome,
            marks: Vec::new(),
        },
        reg_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(ghb_out.diagnostics.is_empty(), "{:?}", ghb_out.diagnostics);

    let shb_out = render_stacked_horizontal_bars(
        &StackedHorizontalBarsInput {
            categories: vec!["A".to_owned(), "B".to_owned()],
            series: vec![
                BarSeriesInput {
                    name: "Core".to_owned(),
                    values: vec![40.0, 50.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "Cloud".to_owned(),
                    values: vec![30.0, 25.0],
                    color: None,
                    value_labels: None,
                },
            ],
            axis_label: Some("Mix".to_owned()),
            value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
            x_lim: Some((0.0, 100.0)),
            show_totals: true,
            segment_labels: SegmentLabelMode::Fit,
            legend_loc: Some(ChartLegendLoc::Top),
            legend_ncol: None,
            chrome: top_chrome,
            marks: Vec::new(),
            total_labels: None,
        },
        reg_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(shb_out.diagnostics.is_empty(), "{:?}", shb_out.diagnostics);

    let ff_out = render_football_field(
        &FootballFieldInput {
            style: crate::spec::FootballFieldStyle::Bar,
            mode: FootballFieldMode::Uniform {
                ranges: vec![
                    FootballFieldRangeInput {
                        label: "DCF".to_owned(),
                        low: 90.0,
                        high: 140.0,
                        midpoint: Some(115.0),
                        color: None,
                    },
                    FootballFieldRangeInput {
                        label: "Comps".to_owned(),
                        low: 100.0,
                        high: 155.0,
                        midpoint: Some(128.0),
                        color: None,
                    },
                ],
                bar_color: None,
                range_label: Some("Range".to_owned()),
            },
            midpoint_color: None,
            midpoint_label: Some("Mid".to_owned()),
            axis_label: Some("Implied Price".to_owned()),
            value_fmt: Some(ValueFormatSpec::parse("${:.0f}").unwrap()),
            x_lim: Some((80.0, 180.0)),
            domain_mode: None,
            show_values: true,
            legend_loc: Some(ChartLegendLoc::Top),
            legend_ncol: None,
            chrome: top_chrome,
            marks: Vec::new(),
        },
        reg_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(ff_out.diagnostics.is_empty(), "{:?}", ff_out.diagnostics);

    // 4. Scenario 6: Vertical tickUnits: TopOnly applies to BOTH primary and secondary Y axes.
    let mut vert_top_only = base_vertical_spec();
    vert_top_only.forecast_start = None;
    vert_top_only.legend_entries.clear();
    vert_top_only.legend_loc = Some(ChartLegendLoc::None);
    vert_top_only.explicit_lim = Some((0.0, 100.0));
    vert_top_only.value_fmt = Some(ValueFormatSpec::parse("${:.0f}M").unwrap());
    vert_top_only.secondary_axis = Some(SecondaryValueAxisSpec {
        domain_values: vec![0.0, 0.5],
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: Some((0.0, 0.5)),
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        color: theme.actual_color,
    });
    vert_top_only.chrome.tick_units = TickUnitMode::TopOnly;
    let out_vto = render_cartesian_frame(&vert_top_only, reg_vp, &theme, &shaper).unwrap();
    assert!(out_vto.diagnostics.is_empty(), "{:?}", out_vto.diagnostics);
    let prim_ticks: Vec<&str> = out_vto
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.tnum
                    && t.anchor == ChartTextAnchor::End
                    && t.baseline == ChartTextBaseline::CapCenter =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    let sec_ticks: Vec<&str> = out_vto
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.tnum
                    && t.anchor == ChartTextAnchor::Start
                    && t.baseline == ChartTextBaseline::CapCenter =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(prim_ticks.last().copied(), Some("$100M"));
    assert!(
        prim_ticks[..prim_ticks.len() - 1]
            .iter()
            .all(|s| !s.contains('$') && !s.contains('M'))
    );
    assert_eq!(sec_ticks.last().copied(), Some("50%"));
    assert!(
        sec_ticks[..sec_ticks.len() - 1]
            .iter()
            .all(|s| !s.contains('%'))
    );
}
