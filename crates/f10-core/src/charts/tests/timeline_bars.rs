use super::{
    base_timeline_bars_input, base_vertical_spec, bundled_latin_fonts, extract_clipped_bar_rects,
    iter_unclipped_leaves, measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::{
    BandMark, BandScale, BandSpan, BarStyle, CalloutMark, CategoryLineMark, CategoryLinePosition,
    ChartClipState, ChartError, ChartLegendLoc, ChartMark, ChartPrimitive, ChartRenderSpec,
    ChartTextAnchor, ChartTextBaseline, ChartViewport, ChartVisibility, FootballFieldInput,
    FootballFieldMode, FootballFieldRangeInput, FootballFieldStyle, GrowthArrowMark,
    LineInterpolation, LineOverlayAxis, LineOverlayMark, LinearScale, PointMarkerMark,
    ReferenceLineMark, SeriesEmphasis, SeriesMarker, TIMELINE_BARS_BAND_PADDING, TimelineBarsInput,
    ValueDomainMode, ValueLabelMode, render_cartesian_frame_with, render_chart,
    render_football_field, render_timeline_bars, solve_value_domain,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Pt, Rect};
use crate::text::{FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, TextShaper};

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
    assert!(
        iter_unclipped_leaves(&out_a.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill: Some(c), .. } if *c == theme.forecast_zone_fill
        ))
    );
    // Auto legend must contain "Actual" and "Forecast" with box swatches.
    assert!(out_a.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "Actual"
    )));
    assert!(out_a.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "Forecast"
    )));
    // Value labels must exist with `tnum: true`, `weight: 500`, `size: regular.value_size`, `color: label_color`.
    for expected_text in ["$120M", "$145M", "$180M", "$215M"] {
        let found = out_a.scene.iter_leaves().find_map(|p| match p {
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_b = render_timeline_bars(&input_b, vp, &theme, &shaper).unwrap();
    assert!(out_b.diagnostics.is_empty());
    let plot_b = out_b.scene.plot_box;
    let bars_b = extract_clipped_bar_rects(&out_b.scene.primitives, plot_b);
    // Q3 (0.0) omits Rect emission; Q1 (45), Q2 (-30), and Q4 (-55) draw bars.
    assert_eq!(bars_b.len(), 3);
    // Zero baseline line sits strictly inside plot_box vertically.
    let zero_y = bars_b[0].0.y().get() + bars_b[0].0.height().get();
    assert!(zero_y > plot_b.y().get() && zero_y < plot_b.y().get() + plot_b.height().get());
    // Positive bar sits above zero_y; negative bars start at zero_y and go downward.
    assert!(bars_b[0].0.y().get() < zero_y);
    assert!((bars_b[1].0.y().get() - zero_y).abs() < 1e-3);
    assert!(bars_b[1].0.height().get() > 10.0);
    assert!((bars_b[2].0.y().get() - zero_y).abs() < 1e-3);
    // Positive / zero labels anchor Alphabetic above; negative labels anchor Hanging below.
    let pos_lbl = out_b
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "45" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    let zero_lbl = out_b
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "0" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    let neg_lbl = out_b
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "-55" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(pos_lbl.baseline, ChartTextBaseline::Alphabetic);
    assert!(pos_lbl.position.y.get() < bars_b[0].0.y().get());
    assert_eq!(zero_lbl.baseline, ChartTextBaseline::Alphabetic);
    assert!(zero_lbl.position.y.get() < zero_y);
    assert_eq!(neg_lbl.baseline, ChartTextBaseline::Hanging);
    assert!(neg_lbl.position.y.get() > bars_b[2].0.y().get() + bars_b[2].0.height().get());

    // (c) `showValues: true` auto-domain headroom vs `showValues: false`.
    let mut input_c_no_vals = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_no_vals = render_timeline_bars(&input_c_no_vals, vp, &theme, &shaper).unwrap();
    input_c_no_vals.value_label_mode = crate::charts::ValueLabelMode::Outside;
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
        !out_no_vals.scene.iter_leaves().any(|p| matches!(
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
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Reported"))
    );
    assert!(
        out_d
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Guidance"))
    );

    let input_d_none = TimelineBarsInput {
        legend_loc: Some(ChartLegendLoc::None),
        ..input_d
    };
    let out_d_none = render_timeline_bars(&input_d_none, vp, &theme, &shaper).unwrap();
    assert!(out_d_none.diagnostics.is_empty());
    assert!(!out_d_none.scene.iter_leaves().any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Reported" || t.content == "Guidance")));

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
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Actual"))
    );
    assert!(
        out_all_forecast
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Forecast"))
    );

    // (e) Explicit `yLim` clips taller bars inside `ClipRect { rect: plot_box }` and clamps label anchors.
    let input_e = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_e = render_timeline_bars(&input_e, vp, &theme, &shaper).unwrap();
    assert!(out_e.diagnostics.is_empty());
    assert_eq!(out_e.scene.clip_state, ChartClipState::Clipped);
    let plot_e = out_e.scene.plot_box;
    let bars_e = extract_clipped_bar_rects(&out_e.scene.primitives, plot_e);
    assert_eq!(bars_e.len(), 3);
    // Bar for value 250 spans `[0, 250]` under `yLim: [20, 150]`: both endpoints clip symmetrically
    // past `plot_e` by `clip_pad` inside `ClipRect { rect: plot_e }`.
    let clip_pad_e = plot_e.height().get().min(1.0);
    assert!(
        ((bars_e[2].0.y().get()) - (plot_e.y().get() - clip_pad_e)).abs() < 1e-3,
        "bar exceeding yLim.max must clamp to plot_e.y() - clip_pad inside ClipRect"
    );
    assert!(
        ((bars_e[2].0.y().get() + bars_e[2].0.height().get())
            - (plot_e.y().get() + plot_e.height().get() + clip_pad_e))
            .abs()
            < 1e-3,
        "bar baseline below yLim.min must clamp to plot_e.bottom() + clip_pad inside ClipRect"
    );
    // Value label "250" is emitted outside ClipRect, anchored right above plot_e.y().
    let lbl_250 = out_e
        .scene
        .iter_leaves()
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
fn s20_regression_bottom_clamped_value_label_clears_category_axis_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(260.0)).unwrap();

    // Negative bar clipped at `yLim.min` reserves symmetric `bottom_pad`, shifting X-axis category
    // labels clear below the downward value label with zero collisions.
    let neg_clipped = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_neg = render_timeline_bars(&neg_clipped, vp, &theme, &shaper).unwrap();
    assert!(
        out_neg.diagnostics.is_empty(),
        "expected bottom_pad to clear bottom-clamped negative bar label, got {:?}",
        out_neg.diagnostics
    );
    let val_neg = out_neg
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "-150" => Some(t),
            _ => None,
        })
        .expect("expected -150 value label");
    let cat_fy22 = out_neg
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "FY22" => Some(t),
            _ => None,
        })
        .expect("expected FY22 category label");
    let val_neg_box = super::measure_chart_text_aabb(&shaper, &theme.font_families, val_neg);
    let cat_fy22_box = super::measure_chart_text_aabb(&shaper, &theme.font_families, cat_fy22);
    assert!(
        val_neg_box.bottom().unwrap() < cat_fy22_box.y(),
        "expected -150 bottom ({}) above FY22 top ({})",
        val_neg_box.bottom().unwrap().get(),
        cat_fy22_box.y().get()
    );

    // Same spec with `show_values: false` emits zero diagnostics and taller plot_box (no bottom_pad).
    let mut neg_hidden = neg_clipped.clone();
    neg_hidden.value_label_mode = crate::charts::ValueLabelMode::None;
    let out_hidden = render_timeline_bars(&neg_hidden, vp, &theme, &shaper).unwrap();
    assert!(
        out_hidden.diagnostics.is_empty(),
        "expected 0 diagnostics with show_values: false, got {:?}",
        out_hidden.diagnostics
    );
    assert!(out_neg.scene.plot_box.height() < out_hidden.scene.plot_box.height());

    // Bar below a positive `yLim.min` (`50 < 100`) also clears the category label via `bottom_pad`.
    let below_pos_ylim = TimelineBarsInput {
        values: vec![50.0, 150.0],
        y_lim: Some((100.0, 200.0)),
        ..neg_clipped
    };
    let out_below = render_timeline_bars(&below_pos_ylim, vp, &theme, &shaper).unwrap();
    assert!(
        out_below.diagnostics.is_empty(),
        "expected bottom_pad to clear below-yLim.min label, got {:?}",
        out_below.diagnostics
    );

    // Extreme out-of-range value overflowing `f32` in `LinearScale::map` (e.g. `1e308` under `yLim: [0, 1]`)
    // must still clip cleanly without triggering `Err(_)` fallback paths.
    let extreme_ylim = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_extreme = render_timeline_bars(&extreme_ylim, vp, &theme, &shaper).unwrap();
    assert!(out_extreme.diagnostics.is_empty());
    assert_eq!(out_extreme.scene.clip_state, ChartClipState::Clipped);
    let extreme_bars =
        extract_clipped_bar_rects(&out_extreme.scene.primitives, out_extreme.scene.plot_box);
    // Under yLim: [0, 1], `-1e308` (`[-1e308, 0]`) lies wholly outside the visible plot and is omitted.
    assert_eq!(extreme_bars.len(), 1);
    assert!(extreme_bars[0].0.y().get() < out_extreme.scene.plot_box.y().get());

    // Under yLim: [-1, 1], both extreme endpoints cross the visible plot and clamp cleanly beyond plot bounds.
    let extreme_crossing = TimelineBarsInput {
        y_lim: Some((-1.0, 1.0)),
        ..extreme_ylim
    };
    let out_cross = render_timeline_bars(&extreme_crossing, vp, &theme, &shaper).unwrap();
    assert!(out_cross.diagnostics.is_empty());
    assert_eq!(out_cross.scene.clip_state, ChartClipState::Clipped);
    let cross_bars =
        extract_clipped_bar_rects(&out_cross.scene.primitives, out_cross.scene.plot_box);
    assert_eq!(cross_bars.len(), 2);
    assert!(cross_bars[0].0.y().get() < out_cross.scene.plot_box.y().get());
    assert!(
        cross_bars[1].0.y().get() + cross_bars[1].0.height().get()
            > out_cross.scene.plot_box.y().get() + out_cross.scene.plot_box.height().get()
    );
}

#[test]
fn s20_regression_top_clamped_clearance_external_legend_and_viewport_bounds_collisions() {
    use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let base_theme = sample_theme();

    // Helper: compute exact AABB of a rendered value label `ChartText`.
    let value_label_aabb = |scene: &crate::charts::ChartScene, content: &str| -> Rect {
        let txt = scene
            .iter_leaves()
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
    let max_legend_swatch_bottom = iter_unclipped_leaves(&out_top_leg.scene.primitives)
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
            assert!(b.rect.width().get() > 0.0 && b.rect.height().get() > 0.0);
            if loc == ChartLegendLoc::Top {
                assert!(b.rect.y().get() + b.rect.height().get() <= vp_reg.height().get());
            } else if loc == ChartLegendLoc::Bottom {
                assert!(b.rect.y().get() > 0.0);
            }
        }
    }

    // 7. Bottom external legend clears bottom-clamped negative value label via symmetric `bottom_pad`.
    let bottom_leg_overlap = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Bottom),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let vp_bottom = ChartViewport::new(pt(240.0), pt(140.0)).unwrap();
    let out_bottom =
        render_timeline_bars(&bottom_leg_overlap, vp_bottom, &huge_val_theme, &shaper).unwrap();
    assert!(
        out_bottom.diagnostics.is_empty(),
        "expected bottom_pad to clear bottom legend on clamped negative bar, got {:?}",
        out_bottom.diagnostics
    );
}

#[test]
fn timeline_bars_omits_zero_wholly_out_of_range_and_quantized_zero_height_bars() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. Zero and sub-f32 quantized zero-height bars omit Rect emission while keeping value labels.
    let zero_and_tiny = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Zero", "Tiny", "Normal"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![0.0, 1e-12, 100.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_zt = render_timeline_bars(&zero_and_tiny, vp, &theme, &shaper).unwrap();
    assert!(out_zt.diagnostics.is_empty());
    let bars_zt = extract_clipped_bar_rects(&out_zt.scene.primitives, out_zt.scene.plot_box);
    assert_eq!(
        bars_zt.len(),
        1,
        "only non-zero visible bar should emit Rect"
    );
    let value_labels: Vec<&str> = out_zt
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.weight == 500 => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(value_labels, vec!["0", "0", "100"]);

    // 2. Under explicit yLim = (50, 150): 0.0, 30.0 (bar_hi < d_min), and 50.0 (bar_hi == d_min)
    //    omit Rect emission while marking clip_state Clipped.
    let off_range = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Zero", "Below", "Edge", "In", "Above"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![0.0, 30.0, 50.0, 100.0, 200.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((50.0, 150.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_or = render_timeline_bars(&off_range, vp, &theme, &shaper).unwrap();
    assert!(out_or.diagnostics.is_empty());
    assert_eq!(out_or.scene.clip_state, ChartClipState::Clipped);
    let bars_or = extract_clipped_bar_rects(&out_or.scene.primitives, out_or.scene.plot_box);
    assert_eq!(
        bars_or.len(),
        2,
        "only In (100) and Above (200) cross into (50, 150)"
    );
}

#[test]
fn timeline_bars_explicit_ylim_missing_glyph_parity_under_chart_too_small() {
    struct ValueLabelMissingGlyphMeasurer<'a>(&'a dyn FontMeasurer);
    impl FontMeasurer for ValueLabelMissingGlyphMeasurer<'_> {
        fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
            let mut m = self.0.measure_text(text, style);
            if style.weight == 500 {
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

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let wrapped = ValueLabelMissingGlyphMeasurer(&shaper);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let tiny_vp = ChartViewport::new(pt(90.0), pt(60.0)).unwrap();

    let spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        values: vec![-33.0, 77.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-100.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let mut auto_spec = spec.clone();
    auto_spec.y_lim = None;

    let out_auto = render_timeline_bars(&auto_spec, vp, &theme, &wrapped).unwrap();
    let out_readable = render_timeline_bars(&spec, vp, &theme, &wrapped).unwrap();
    let out_tiny = render_timeline_bars(&spec, tiny_vp, &theme, &wrapped).unwrap();

    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let msg_auto = &out_auto
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("auto-domain viewport must emit MISSING_GLYPH")
        .message;
    let msg_readable = &out_readable
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("readable explicit-yLim viewport must emit MISSING_GLYPH")
        .message;
    let msg_tiny = &out_tiny
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("CHART_TOO_SMALL viewport must forward pre-measured value MISSING_GLYPH")
        .message;
    assert_eq!(msg_auto, "missing glyphs: U+E001, U+E002");
    assert_eq!(msg_readable, msg_auto);
    assert_eq!(msg_tiny, msg_readable);

    // Below-only explicit-yLim bars keep top_pad == 0.
    let below_only = TimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        values: vec![-40.0],
        y_lim: Some((-100.0, 0.0)),
        ..spec
    };
    let mut below_hidden = below_only.clone();
    below_hidden.value_label_mode = crate::charts::ValueLabelMode::None;
    let out_below = render_timeline_bars(&below_only, vp, &theme, &shaper).unwrap();
    let out_below_hidden = render_timeline_bars(&below_hidden, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_below.scene.plot_box.y(),
        out_below_hidden.scene.plot_box.y()
    );
}

#[test]
fn polish_scenario_2_timeline_bars_zero_boundary_and_explicit_ylim_clearance() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    let all_neg = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        values: vec![-100.0, -50.0, 0.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_neg = render_timeline_bars(
        &all_neg,
        ChartViewport::new(pt(240.0), pt(150.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        out_neg
            .diagnostics
            .iter()
            .all(|d| d.code != DiagnosticCode::ChartLabelCollision),
        "all-non-positive timelineBars collided: {:?}",
        out_neg.diagnostics
    );
    let neg_y_ticks: Vec<f64> = out_neg
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.anchor == ChartTextAnchor::End
                    && t.baseline == ChartTextBaseline::CapCenter
                    && t.tnum =>
            {
                t.content.replace(',', "").parse::<f64>().ok()
            }
            _ => None,
        })
        .collect();
    assert!(
        !neg_y_ticks.is_empty(),
        "expected Y ticks on [-100, -50, 0]"
    );
    assert!(
        neg_y_ticks.iter().all(|&v| v <= 0.0),
        "all-non-positive timelineBars fabricated positive Y tick: {neg_y_ticks:?}"
    );

    let explicit_mixed = TimelineBarsInput {
        categories: vec!["Low".to_owned(), "High".to_owned()],
        values: vec![-100.0, 50.0],
        y_lim: Some((-100.0, 100.0)),
        ..all_neg.clone()
    };
    let out_explicit = render_timeline_bars(
        &explicit_mixed,
        ChartViewport::new(pt(400.0), pt(250.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        out_explicit
            .diagnostics
            .iter()
            .all(|d| d.code != DiagnosticCode::ChartLabelCollision),
        "explicit-yLim timelineBars bottom label collided: {:?}",
        out_explicit.diagnostics
    );

    // Normal positive and mixed-sign auto-domain charts keep top_pad = bottom_pad = 0pt.
    for values in [vec![10.0, 50.0, 80.0], vec![-40.0, 50.0, 80.0]] {
        let shown = TimelineBarsInput {
            values,
            y_lim: None,
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            ..all_neg.clone()
        };
        let hidden = TimelineBarsInput {
            value_label_mode: crate::charts::ValueLabelMode::None,
            ..shown.clone()
        };
        let vp_std = ChartViewport::new(pt(400.0), pt(240.0)).unwrap();
        let out_shown = render_timeline_bars(&shown, vp_std, &theme, &shaper).unwrap();
        let out_hidden = render_timeline_bars(&hidden, vp_std, &theme, &shaper).unwrap();
        assert_eq!(out_shown.scene.plot_box.y(), out_hidden.scene.plot_box.y());
        assert_eq!(
            out_shown.scene.plot_box.height(),
            out_hidden.scene.plot_box.height()
        );
    }

    // Auto-domain zero-boundary preserves exact MISSING_GLYPH parity under CHART_TOO_SMALL.
    struct ZeroBoundaryMissing<'a>(&'a dyn FontMeasurer);
    impl FontMeasurer for ZeroBoundaryMissing<'_> {
        fn measure_text(
            &self,
            text: &str,
            style: &crate::text::TextMeasureStyle<'_>,
        ) -> crate::text::MeasuredText {
            let mut m = self.0.measure_text(text, style);
            if style.weight == 500 && style.tnum {
                let cp = match text {
                    "-100" => Some('\u{E021}'),
                    "0" => Some('\u{E022}'),
                    _ => None,
                };
                if let Some(codepoint) = cp {
                    m.missing_glyphs.push(crate::text::MissingGlyph {
                        run_index: 0,
                        byte_offset: 0,
                        codepoint,
                    });
                }
            }
            m
        }
        fn cap_height_pt(&self, style: &crate::text::TextMeasureStyle<'_>) -> Pt {
            self.0.cap_height_pt(style)
        }
    }
    let spy = ZeroBoundaryMissing(&shaper);
    let mg_neg = TimelineBarsInput {
        categories: vec!["A".to_owned(), "B".to_owned()],
        values: vec![-100.0, 0.0],
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        ..all_neg
    };
    let out_read = render_timeline_bars(
        &mg_neg,
        ChartViewport::new(pt(360.0), pt(200.0)).unwrap(),
        &theme,
        &spy,
    )
    .unwrap();
    let out_tiny = render_timeline_bars(
        &mg_neg,
        ChartViewport::new(pt(80.0), pt(50.0)).unwrap(),
        &theme,
        &spy,
    )
    .unwrap();
    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let mg_msg = |out: &crate::charts::ChartOutput| {
        out.diagnostics
            .iter()
            .find(|d| d.code == DiagnosticCode::MissingGlyph)
            .expect("expected MISSING_GLYPH")
            .message
            .clone()
    };
    assert_eq!(mg_msg(&out_read), "missing glyphs: U+E021, U+E022");
    assert_eq!(mg_msg(&out_tiny), mg_msg(&out_read));
}

#[test]
fn polish_scenario_5_timeline_bars_forecast_label_tint_and_fallback() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(380.0), pt(220.0)).unwrap();

    let legible_teal = rgb(13, 115, 119);
    let input = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["FY23".to_owned(), "FY24E".to_owned()],
        values: vec![100.0, 125.0],
        forecast_start: Some(1),
        actual_color: None,
        forecast_color: Some(legible_teal),
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_legible = render_timeline_bars(&input, vp, &theme, &shaper).unwrap();
    let actual_lbl = out_legible
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "100" && t.weight == 500 => Some(t),
            _ => None,
        })
        .expect("expected actual label");
    let forecast_lbl = out_legible
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "125" && t.weight == 500 => Some(t),
            _ => None,
        })
        .expect("expected forecast label");
    assert_eq!(actual_lbl.color, theme.label_color);
    assert_eq!(forecast_lbl.color, legible_teal);
    let actual_tick = out_legible
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "FY23" => Some(t),
            _ => None,
        })
        .expect("expected FY23 category tick");
    let forecast_tick = out_legible
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "FY24E" => Some(t),
            _ => None,
        })
        .expect("expected FY24E category tick");
    assert_eq!(actual_tick.weight, 400);
    assert_eq!(actual_tick.color, theme.label_color);
    assert_eq!(forecast_tick.weight, 500);
    assert_eq!(forecast_tick.color, legible_teal);

    // Per-chart `forecast_color` overrides even a legible `theme.forecast_color` on forecast ticks.
    let mut legible_theme = theme.clone();
    legible_theme.forecast_color = legible_teal;
    let crimson = rgb(160, 28, 28);
    let out_override = render_timeline_bars(
        &TimelineBarsInput {
            forecast_color: Some(crimson),
            ..input.clone()
        },
        vp,
        &legible_theme,
        &shaper,
    )
    .unwrap();
    let override_tick = out_override
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "FY24E" => Some(t),
            _ => None,
        })
        .expect("expected overridden FY24E category tick");
    assert_eq!(override_tick.color, crimson);

    // Low-contrast `#EEEEEE` on `#FFFFFF` falls back to `theme.label_color` on both label and tick.
    let faint = TimelineBarsInput {
        forecast_color: Some(rgb(0xEE, 0xEE, 0xEE)),
        ..input
    };
    let out_faint = render_timeline_bars(&faint, vp, &legible_theme, &shaper).unwrap();
    let faint_lbl = out_faint
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "125" && t.weight == 500 => Some(t),
            _ => None,
        })
        .expect("expected faint forecast label");
    let faint_tick = out_faint
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "FY24E" => Some(t),
            _ => None,
        })
        .expect("expected faint FY24E category tick");
    assert_eq!(faint_lbl.color, legible_theme.label_color);
    assert_eq!(faint_tick.color, legible_theme.label_color);
}

#[test]
fn editorial_tier_1a_scenario_4_vertical_below_bar_labels_clear_bottom_tick_marks() {
    use crate::charts::{CartesianChrome, ChartVisibility};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    // JetBrains Mono has significant (ascent - cap_height) above cap height, testing tall-ascender clearance.
    theme.font_families = vec!["JetBrains Mono".to_owned()];

    let chrome_tm = CartesianChrome {
        tick_marks: ChartVisibility::Visible,
        ..CartesianChrome::default()
    };

    // (a) Negative bar anchored at d_min under explicit yLim, regular and compact viewports.
    // (b) Negative bar just above d_min (-98 in [-100, 0]) whose raw Below label crosses plot_bottom.
    // (c) Ultra-compact auto-domain negative bar (lo < 0.0) where raw Below label spills past plot_bottom.
    for (case_name, values, y_lim, vp, expected_tm_len) in [
        (
            "d_min_regular",
            vec![-100.0, -40.0, 0.0],
            Some((-100.0, 0.0)),
            ChartViewport::new(pt(380.0), pt(220.0)).unwrap(),
            3.5_f64,
        ),
        (
            "d_min_compact",
            vec![-100.0, -40.0, 0.0],
            Some((-100.0, 0.0)),
            ChartViewport::new(pt(240.0), pt(160.0)).unwrap(),
            2.5_f64,
        ),
        (
            "explicit_crossing_regular",
            vec![-98.0, -50.0, -10.0],
            Some((-100.0, 0.0)),
            ChartViewport::new(pt(380.0), pt(220.0)).unwrap(),
            3.5_f64,
        ),
        (
            "ultra_compact_auto_lo_neg",
            vec![-100.0, -50.0, 10.0],
            None,
            ChartViewport::new(pt(240.0), pt(120.0)).unwrap(),
            2.5_f64,
        ),
    ] {
        let spec = TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
            values,
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            highlights: Vec::new(),
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
            y_lim,
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            chrome: chrome_tm,
            marks: Vec::new(),
        };
        let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "{case_name}: expected zero collisions, got {:?}",
            out.diagnostics
        );
        let plot_bot = f64::from(out.scene.plot_box.bottom().unwrap().get());
        let label_gap = if expected_tm_len < 3.0 { 2.5 } else { 3.5 };
        // Every Below bar label whose bottom extends past plot_bottom must have aabb.top >= plot_bottom + tm_len + label_gap.
        for prim in out.scene.iter_leaves() {
            if let ChartPrimitive::Text(t) = prim
                && t.weight == 500
                && t.baseline == ChartTextBaseline::Hanging
            {
                let aabb = measure_chart_text_aabb(&shaper, &theme.font_families, t);
                let top = f64::from(aabb.y().get());
                let bot = f64::from(aabb.bottom().unwrap().get());
                if bot > plot_bot + 1e-3 {
                    assert!(
                        top >= plot_bot + expected_tm_len + label_gap - 0.05,
                        "{case_name}: Below bar label `{}` top ({top}) must clear tick-mark tip + gap ({})",
                        t.content,
                        plot_bot + expected_tm_len + label_gap
                    );
                }
            }
        }
        // Category tick labels must stay strictly below every Below bar label.
        let max_below_bot = out
            .scene
            .iter_leaves()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.weight == 500 && t.baseline == ChartTextBaseline::Hanging =>
                {
                    Some(
                        measure_chart_text_aabb(&shaper, &theme.font_families, t)
                            .bottom()
                            .unwrap()
                            .get(),
                    )
                }
                _ => None,
            })
            .fold(0.0_f32, f32::max);
        let cat_a = out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "A" => Some(t),
                _ => None,
            })
            .expect("expected category A");
        let cat_a_top = measure_chart_text_aabb(&shaper, &theme.font_families, cat_a)
            .y()
            .get();
        assert!(
            cat_a_top >= max_below_bot - 1e-2,
            "{case_name}: category tick top ({cat_a_top}) must clear Below bar label bottom ({max_below_bot})"
        );
    }
}

#[test]
fn editorial_tier_1a_scenario_8_timeline_bars_highlights_weight_tinting_legends_and_validation() {
    use crate::charts::{BarHighlightInput, CartesianChrome};
    use std::cell::RefCell;

    struct WeightSpy<'a> {
        inner: &'a dyn FontMeasurer,
        calls: RefCell<Vec<(String, u16)>>,
    }
    impl FontMeasurer for WeightSpy<'_> {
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
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    let crimson = rgb(160, 28, 28); // legible on white
    let pale = rgb(0xEE, 0xEE, 0xEE); // low-contrast on white -> falls back to theme.label_color

    // 1. Highlighting bar 1 (actual) with crimson and bar 2 (inside forecast) with pale:
    //    - bar fills match highlight colors while non-highlighted actual (0) & forecast (3) stay unmuted
    //    - highlighted value labels premeasure AND render at weight 600, tinted contrast-safely
    //    - forecast category ticks and forecast zone shading stay governed solely by forecastStart
    //    - labeled highlight groups append in declaration order without dedup before marks.
    let spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY22", "FY23", "FY24E", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 140.0, 120.0, 180.0],
        forecast_start: Some(2),
        actual_color: None,
        forecast_color: Some(rgb(13, 115, 119)),
        actual_label: None,
        forecast_label: None,
        highlights: vec![
            BarHighlightInput {
                indices: vec![1],
                color: crimson,
                label: Some("Shock".to_owned()),
            },
            BarHighlightInput {
                indices: vec![2],
                color: pale,
                label: Some("Shock".to_owned()), // duplicate label preserved without dedup
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: Vec::new(),
    };
    let spy = WeightSpy {
        inner: &shaper,
        calls: RefCell::new(Vec::new()),
    };
    let out = render_timeline_bars(&spec, vp, &theme, &spy).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    // Premeasurement measured "140" and "120" at weight 600, "100" and "180" at weight 500.
    let calls = spy.calls.borrow();
    assert!(calls.contains(&("140".to_owned(), 600)));
    assert!(calls.contains(&("120".to_owned(), 600)));
    assert!(calls.contains(&("100".to_owned(), 500)));
    assert!(calls.contains(&("180".to_owned(), 500)));
    drop(calls);

    let bars = extract_clipped_bar_rects(&out.scene.primitives, out.scene.plot_box);
    assert_eq!(bars.len(), 4);
    assert_eq!(bars[0].1, Some(theme.actual_color));
    assert_eq!(bars[1].1, Some(crimson));
    assert_eq!(bars[2].1, Some(pale));
    assert_eq!(bars[3].1, Some(rgb(13, 115, 119)));

    let find_val = |txt: &str, w: u16| {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == txt && t.weight == w => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing `{txt}` (w={w})"))
    };
    assert_eq!(find_val("140", 600).color, crimson);
    assert_eq!(find_val("120", 600).color, theme.label_color); // pale falls back to label_color
    assert_eq!(find_val("100", 500).color, theme.label_color);
    assert_eq!(find_val("180", 500).color, rgb(13, 115, 119));

    // FY24E category tick stays forecast-styled (weight 500) despite bar 2 being highlighted.
    let fy24_tick = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "FY24E" => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(fy24_tick.weight, 500);
    assert_eq!(fy24_tick.color, rgb(13, 115, 119));

    // Legend entries: Actual, Forecast, Shock, Shock (no dedup).
    let legend_texts: Vec<&str> = out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.position.y.get() < out.scene.plot_box.y().get() => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_texts, vec!["Actual", "Forecast", "Shock", "Shock"]);

    // 2. Legend suppression when ALL actual bars are highlighted without explicit actual_label;
    //    kept when actual_label IS explicitly set.
    let all_act_hl = TimelineBarsInput {
        highlights: vec![BarHighlightInput {
            indices: vec![0, 1],
            color: crimson,
            label: Some("AllActual".to_owned()),
        }],
        ..spec.clone()
    };
    let out_sup = render_timeline_bars(&all_act_hl, vp, &theme, &shaper).unwrap();
    let leg_sup: Vec<&str> = out_sup
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.position.y.get() < out_sup.scene.plot_box.y().get() => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(leg_sup, vec!["Forecast", "AllActual"]);

    let all_act_explicit = TimelineBarsInput {
        actual_label: Some("Base Actual".to_owned()),
        ..all_act_hl
    };
    let out_kept = render_timeline_bars(&all_act_explicit, vp, &theme, &shaper).unwrap();
    let leg_kept: Vec<&str> = out_kept
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.position.y.get() < out_kept.scene.plot_box.y().get() => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(leg_kept, vec!["Base Actual", "Forecast", "AllActual"]);

    // 3. Pass 3 validation errors on highlights.
    for bad_hl in [
        vec![BarHighlightInput {
            indices: vec![],
            color: crimson,
            label: None,
        }],
        vec![BarHighlightInput {
            indices: vec![4],
            color: crimson,
            label: None,
        }],
        vec![BarHighlightInput {
            indices: vec![1, 1],
            color: crimson,
            label: None,
        }],
        vec![
            BarHighlightInput {
                indices: vec![0],
                color: crimson,
                label: None,
            },
            BarHighlightInput {
                indices: vec![0],
                color: pale,
                label: None,
            },
        ],
        vec![BarHighlightInput {
            indices: vec![0],
            color: crimson,
            label: Some("   ".to_owned()),
        }],
    ] {
        let bad = TimelineBarsInput {
            highlights: bad_hl,
            ..spec.clone()
        };
        assert!(matches!(
            render_timeline_bars(&bad, vp, &theme, &shaper),
            Err(ChartError::InvalidInput {
                field: "highlights",
                ..
            })
        ));
    }
}

#[test]
fn lollipop_scenario_2_timeline_bars_stems_dots_z_order_clipping_legends_marks_and_pads() {
    use crate::charts::bars::{
        DOT_RADIUS_REGULAR_PT, DOT_STROKE_WIDTH_PT, STEM_WIDTH_REGULAR,
        max_stem_dot_outer_radius_pt,
    };
    use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
    use crate::charts::timeline_bars::BarHighlightInput;
    use crate::spec::{
        CalloutLeaderStyle, CalloutPointer, CalloutStyle, GrowthArrowStyle, StrokeStyle,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(500.0), pt(260.0)).unwrap();

    // 1. Pass 3 defensive rejection of `BarStyle::Lollipop` with `InsideCenter` / `InsideEnd`.
    for bad_mode in [ValueLabelMode::InsideCenter, ValueLabelMode::InsideEnd] {
        let mut bad = base_timeline_bars_input();
        bad.style = BarStyle::Lollipop;
        bad.value_label_mode = bad_mode;
        assert!(matches!(
            render_timeline_bars(&bad, vp, &theme, &shaper),
            Err(ChartError::InvalidInput {
                field: "value_label_mode",
                ..
            })
        ));
    }

    // 2. Full-featured vertical lollipop: positive, negative, zero (`0.0`), degenerate tiny value
    //    (`1e-12`), `forecastStart`, `highlights`, multi-line `valueLabels`, `tickMarks: Visible`,
    //    and all overlay marks (`band`, `lineOverlay`, `referenceLine`, `categoryLine`,
    //    `pointMarker`, `callout`, `growthArrow`).
    let hl_color = rgb(180, 30, 30);
    let full = TimelineBarsInput {
        style: BarStyle::Lollipop,
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![80.0, -35.0, 0.0, 1e-12, 110.0, 145.0],
        forecast_start: Some(4),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: ValueLabelMode::Outside,
        value_labels: Some(vec![
            Some("80\n(+5%)".to_owned()),
            None,
            Some("Flat".to_owned()),
            None,
            None,
            Some("145\nPeak".to_owned()),
        ]),
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 20.0,
                    end: 60.0,
                },
                label: Some("Target Band".to_owned()),
                label_placement: None,
                color: None,
                opacity: None,
                edge_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::LineOverlay(LineOverlayMark {
                values: vec![
                    Some(70.0),
                    Some(25.0),
                    Some(40.0),
                    Some(65.0),
                    Some(95.0),
                    Some(125.0),
                ],
                axis: LineOverlayAxis::Primary,
                label: Some("Trend".to_owned()),
                color: Some(rgb(30, 64, 175)),
                line_style: Some(StrokeStyle::Solid),
                interpolation: LineInterpolation::Linear,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Primary,
                marker_placement: None,
                show_values: false,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 100.0,
                label: Some("Plan".to_owned()),
                label_placement: None,
                color: None,
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 4,
                position: CategoryLinePosition::Start,
                label: Some("Split".to_owned()),
                label_placement: None,
                color: None,
                line_style: Some(StrokeStyle::Dotted),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: 80.0,
                shape: None,
                label: None,
                label_placement: None,
                color: Some(rgb(15, 118, 110)),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 5,
                value: 145.0,
                text: "Record".to_owned(),
                color: None,
                style: CalloutStyle::Card,
                leader_style: CalloutLeaderStyle::Straight,
                pointer: CalloutPointer::None,
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 5,
                start_series_index: None,
                end_series_index: None,
                start_value: 80.0,
                end_value: 145.0,
                label: "+81%".to_owned(),
                color: None,
                style: GrowthArrowStyle::Pill,
            }),
        ],
        chrome: crate::charts::CartesianChrome {
            tick_marks: ChartVisibility::Visible,
            ..crate::charts::CartesianChrome::default()
        },
        highlights: vec![BarHighlightInput {
            indices: vec![1],
            color: hl_color,
            label: Some("Dip".to_owned()),
        }],
    };
    let out = render_timeline_bars(&full, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics on full vertical lollipop, got {:?}",
        out.diagnostics
    );

    // Verify exact top-level layered z-order:
    //   ClipRect[0] (band fill/edges + stems)
    //   < series_unclipped_primitives (6 lollipop dots)
    //   < ClipRect[1] (lineOverlay, referenceLine, categoryLine, pointMarker)
    //   < unclipped labels, growthArrow, callout
    let clip_indices: Vec<usize> = out
        .scene
        .primitives
        .iter()
        .enumerate()
        .filter_map(|(i, p)| matches!(p, ChartPrimitive::ClipRect { .. }).then_some(i))
        .collect();
    assert_eq!(
        clip_indices.len(),
        2,
        "expected exactly 2 ClipRect layers (bands+stems, overlays) for lollipop with overlays"
    );
    let (series_clip_idx, overlay_clip_idx) = (clip_indices[0], clip_indices[1]);
    assert!(series_clip_idx < overlay_clip_idx);

    let ChartPrimitive::ClipRect {
        children: ref series_clip_children,
        ..
    } = out.scene.primitives[series_clip_idx]
    else {
        unreachable!();
    };
    let ChartPrimitive::ClipRect {
        children: ref overlay_clip_children,
        ..
    } = out.scene.primitives[overlay_clip_idx]
    else {
        unreachable!();
    };

    // Inside ClipRect[0]: Band mark (mark_index 0) and 4 nonzero stems (indices 0, 1, 4, 5).
    // Indices 2 (val == 0.0) and 3 (degenerate 1e-12) MUST omit stem emission!
    assert!(series_clip_children.iter().any(|p| matches!(
        p,
        ChartPrimitive::Tagged {
            tag: ChartTag::Target {
                target: ChartTarget::Mark { mark_index: 0 },
                ..
            },
            ..
        }
    )));
    let mut stem_indices = Vec::new();
    for prim in series_clip_children {
        if let ChartPrimitive::Tagged {
            tag:
                ChartTag::Target {
                    target: ChartTarget::Bar { category_index },
                    part: ChartPart::Shape,
                    anchor: Some(ChartGeometryAnchor::BaselineY(_)),
                },
            children,
        } = prim
        {
            assert_eq!(children.len(), 1);
            let ChartPrimitive::Line { start, end, stroke } = &children[0] else {
                panic!("lollipop stem must be ChartPrimitive::Line");
            };
            assert_eq!(stroke.width, STEM_WIDTH_REGULAR);
            assert_ne!(start.y, end.y, "emitted stem must be non-degenerate");
            let expected_color = match *category_index {
                0 => theme.actual_color,
                1 => hl_color,
                4 | 5 => theme.forecast_color,
                other => panic!("unexpected stem emitted for index {other}"),
            };
            assert_eq!(stroke.color, expected_color);
            stem_indices.push(*category_index);
        }
    }
    assert_eq!(
        stem_indices,
        vec![0, 1, 4, 5],
        "val == 0.0 and degenerate 1e-12 must omit stems"
    );

    // Strictly between ClipRect[0] and ClipRect[1]: all 6 unclipped lollipop dots (including 0.0 and 1e-12).
    let between_clips = &out.scene.primitives[(series_clip_idx + 1)..overlay_clip_idx];
    let mut dot_centers = Vec::new();
    for prim in between_clips {
        let ChartPrimitive::Tagged {
            tag:
                ChartTag::Target {
                    target: ChartTarget::Bar { category_index },
                    part: ChartPart::Marker,
                    anchor: Some(ChartGeometryAnchor::Center(anchor_pt)),
                },
            children,
        } = prim
        else {
            panic!("unexpected primitive between ClipRect layers: {prim:?}");
        };
        assert_eq!(children.len(), 1);
        let ChartPrimitive::Circle {
            center,
            radius,
            fill,
            stroke,
        } = &children[0]
        else {
            panic!("lollipop dot must be ChartPrimitive::Circle");
        };
        assert_eq!(*center, *anchor_pt);
        assert!((f64::from(radius.get()) - DOT_RADIUS_REGULAR_PT).abs() < 1e-3);
        let dot_stroke = stroke.expect("lollipop dot must have halo stroke");
        assert_eq!(dot_stroke.color, theme.marker_halo_color);
        assert!((f64::from(dot_stroke.width.get()) - DOT_STROKE_WIDTH_PT).abs() < 1e-3);
        let expected_fill = match *category_index {
            0 | 2 | 3 => theme.actual_color,
            1 => hl_color,
            4 | 5 => theme.forecast_color,
            other => panic!("unexpected dot index {other}"),
        };
        assert_eq!(*fill, Some(expected_fill));
        dot_centers.push((*category_index, *center));
    }
    assert_eq!(dot_centers.len(), 6, "all 6 in-domain bars must emit dots");
    // Indices 2 (0.0) and 3 (1e-12) sit at the exact zero baseline.
    assert!((dot_centers[2].1.y.get() - dot_centers[3].1.y.get()).abs() < 1e-3);

    // Inside ClipRect[1]: lineOverlay (1), referenceLine (2), categoryLine (3), pointMarker (4).
    for expected_mark in [1_usize, 2, 3, 4] {
        assert!(
            overlay_clip_children.iter().any(|p| matches!(
                p,
                ChartPrimitive::Tagged {
                    tag: ChartTag::Target {
                        target: ChartTarget::Mark { mark_index },
                        ..
                    },
                    ..
                } if *mark_index == expected_mark
            )),
            "expected mark {expected_mark} inside overlay ClipRect[1]"
        );
    }

    // After ClipRect[1]: unclipped value labels, callout (5), growthArrow (6).
    let after_overlay = &out.scene.primitives[(overlay_clip_idx + 1)..];
    assert!(after_overlay.iter().any(|p| matches!(
        p,
        ChartPrimitive::Tagged {
            tag: ChartTag::Target {
                target: ChartTarget::Bar { category_index: 5 },
                part: ChartPart::Label,
                ..
            },
            ..
        }
    )));
    for expected_mark in [5_usize, 6] {
        assert!(
            after_overlay.iter().any(|p| matches!(
                p,
                ChartPrimitive::Tagged {
                    tag: ChartTag::Target {
                        target: ChartTarget::Mark { mark_index },
                        ..
                    },
                    ..
                } if *mark_index == expected_mark
            )),
            "expected mark {expected_mark} in unclipped layer after ClipRect[1]"
        );
    }

    // Legend swatches for Actual, Forecast, Dip use Circle markers with marker_halo_color stroke.
    let legend_circles: Vec<_> = iter_unclipped_leaves(&out.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Circle {
                center,
                fill: Some(c),
                stroke: Some(s),
                ..
            } if center.y < out.scene.plot_box.y() && s.color == theme.marker_halo_color => {
                Some(*c)
            }
            _ => None,
        })
        .collect();
    assert!(legend_circles.contains(&theme.actual_color));
    assert!(legend_circles.contains(&theme.forecast_color));
    assert!(legend_circles.contains(&hl_color));

    // Verify outside labels clear dot outer radius + label gap (never relocated inside bar).
    let dot_outer = max_stem_dot_outer_radius_pt(false);
    for (idx, center) in &dot_centers {
        let lbls: Vec<_> = after_overlay
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Tagged {
                    tag:
                        ChartTag::Target {
                            target: ChartTarget::Bar { category_index },
                            part: ChartPart::Label,
                            ..
                        },
                    children,
                } if category_index == idx => Some(children),
                _ => None,
            })
            .flatten()
            .filter_map(|c| match c {
                ChartPrimitive::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        assert!(!lbls.is_empty(), "missing label for bar {idx}");
        let val = full.values[*idx];
        for t in lbls {
            if val >= 0.0 {
                assert!(
                    f64::from(t.position.y.get()) <= f64::from(center.y.get()) - dot_outer,
                    "positive/zero label {idx} must clear top of dot"
                );
            } else {
                assert!(
                    f64::from(t.position.y.get()) >= f64::from(center.y.get()) + dot_outer,
                    "negative label {idx} must clear bottom of dot"
                );
            }
        }
    }

    // Default `style: BarStyle::Bar` emits a single `ClipRect` (bit-for-bit unchanged path).
    let bar_out = render_timeline_bars(&base_timeline_bars_input(), vp, &theme, &shaper).unwrap();
    let bar_clips = bar_out
        .scene
        .primitives
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .count();
    assert_eq!(bar_clips, 1);

    // 3. Explicit `yLim` clipping: clamped stem, omitted dot, un-offset clamped label, boundary zero dot.
    let clipped_input = TimelineBarsInput {
        style: BarStyle::Lollipop,
        categories: ["In", "ClipHi", "Zero", "ClipLo"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![50.0, 150.0, 0.0, -25.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let clipped_out = render_timeline_bars(&clipped_input, vp, &theme, &shaper).unwrap();
    assert!(clipped_out.diagnostics.is_empty());
    assert!(clipped_out.scene.clip_state == ChartClipState::Clipped);

    let mut clipped_stems = Vec::new();
    let mut clipped_dots = Vec::new();
    let mut clipped_labels = std::collections::BTreeMap::new();
    for prim in &clipped_out.scene.primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                for c in children {
                    if let ChartPrimitive::Tagged {
                        tag:
                            ChartTag::Target {
                                target: ChartTarget::Bar { category_index },
                                part: ChartPart::Shape,
                                ..
                            },
                        children: lines,
                    } = c
                        && let Some(ChartPrimitive::Line { start, end, .. }) = lines.first()
                    {
                        clipped_stems.push((*category_index, start.y.get(), end.y.get()));
                    }
                }
            }
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => {
                if let Some(ChartPrimitive::Circle { center, .. }) = children.first() {
                    clipped_dots.push((*category_index, center.y.get()));
                }
            }
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index },
                        part: ChartPart::Label,
                        ..
                    },
                children,
            } => {
                if let Some(ChartPrimitive::Text(t)) = children.first() {
                    clipped_labels.insert(*category_index, t.position.y.get());
                }
            }
            _ => {}
        }
    }
    // Stems: 0 (in-range) and 1 (clamped to plot_box.y()); 2 (0.0) and 3 (-25.0 below 0) omitted.
    assert_eq!(
        clipped_stems.iter().map(|s| s.0).collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert!(
        (clipped_stems[1].2 - clipped_out.scene.plot_box.y().get()).abs() < 1e-2,
        "clipped high stem must terminate at plot_box.y()"
    );
    // Dots: ONLY 0 (in-range) and 2 (boundary val == 0.0); 1 and 3 omitted!
    assert_eq!(
        clipped_dots.iter().map(|d| d.0).collect::<Vec<_>>(),
        vec![0, 2]
    );
    assert!(
        (clipped_dots[1].1 - clipped_out.scene.plot_box.bottom().unwrap().get()).abs() < 1e-2,
        "boundary val == 0.0 dot must sit unclipped on plot_box.bottom()"
    );
    // Clipped bar 1 label is un-offset (`plot_box.y() - label_gap`), NOT shifted by `dot_outer_r` (4.375pt)!
    let gap_above_plot = f64::from(clipped_out.scene.plot_box.y().get() - clipped_labels[&1]);
    assert!(
        gap_above_plot < dot_outer,
        "clipped bar label must NOT include dot_outer_r offset; got gap={gap_above_plot}"
    );

    // 4. Auto-domain 12% headroom even with `value_label_mode == ValueLabelMode::None`:
    //    `values: [100.0]` must leave dot strictly inside `plot_box`.
    let no_vals_lolli = TimelineBarsInput {
        style: BarStyle::Lollipop,
        categories: vec!["Peak".to_owned()],
        values: vec![100.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let no_vals_out = render_timeline_bars(&no_vals_lolli, vp, &theme, &shaper).unwrap();
    let peak_dot_y = no_vals_out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index: 0 },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => match children.first() {
                Some(ChartPrimitive::Circle { center, .. }) => Some(center.y.get()),
                _ => None,
            },
            _ => None,
        })
        .expect("expected peak lollipop dot");
    assert!(
        f64::from(peak_dot_y) - dot_outer > f64::from(no_vals_out.scene.plot_box.y().get()),
        "12% auto-domain headroom must keep max dot strictly inside plot_box even when showValues=false"
    );

    // 5. Short viewport auto-domain deficit padding: zero collisions & in-bounds labels.
    let short_vp = ChartViewport::new(pt(420.0), pt(130.0)).unwrap();
    let short_input = TimelineBarsInput {
        style: BarStyle::Lollipop,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, -90.0, 50.0, 0.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: ValueLabelMode::Outside,
        value_labels: Some(vec![
            Some("100\nHigh".to_owned()),
            Some("-90\nLow".to_owned()),
            None,
            None,
        ]),
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome {
            tick_marks: ChartVisibility::Visible,
            ..crate::charts::CartesianChrome::default()
        },
        highlights: Vec::new(),
    };
    let short_out = render_timeline_bars(&short_input, short_vp, &theme, &shaper).unwrap();
    assert!(
        short_out.diagnostics.is_empty(),
        "short viewport lollipop must reserve auto-domain deficit padding with 0 collisions, got {:?}",
        short_out.diagnostics
    );

    // 6. Compact `Below` + `tickMarks: Visible` bottom pad guard with synthetic small-ascent font
    //    (verifying `.max(dot_pad + label_gap + below_h)` prevents under-reservation).
    struct SmallAscentMeasurer;
    impl FontMeasurer for SmallAscentMeasurer {
        fn measure_text(&self, text: &str, _style: &TextMeasureStyle) -> MeasuredText {
            MeasuredText {
                width: pt((text.chars().count().max(1) as f32) * 4.5),
                ascent: pt(1.5),
                descent: pt(6.5),
                cap_height: pt(1.5),
                missing_glyphs: Vec::new(),
            }
        }

        fn cap_height_pt(&self, _style: &TextMeasureStyle) -> Pt {
            pt(1.5)
        }
    }
    let compact_vp = ChartViewport::new(pt(240.0), pt(135.0)).unwrap();
    let compact_below_input = TimelineBarsInput {
        style: BarStyle::Lollipop,
        categories: ["A", "B"].into_iter().map(str::to_owned).collect(),
        values: vec![-100.0, 20.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-100.0, 50.0)),
        value_label_mode: ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome {
            tick_marks: ChartVisibility::Visible,
            ..crate::charts::CartesianChrome::default()
        },
        highlights: Vec::new(),
    };
    let small_ascent_out = render_timeline_bars(
        &compact_below_input,
        compact_vp,
        &theme,
        &SmallAscentMeasurer,
    )
    .unwrap();
    assert!(
        small_ascent_out.diagnostics.is_empty(),
        "compact Below + tickMarks bottom pad guard must produce 0 collisions even with small ascent, got {:?}",
        small_ascent_out.diagnostics
    );
    let neg_lbl = small_ascent_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "-100" && t.weight == 500 => Some(t),
            _ => None,
        })
        .expect("expected -100 value label");
    let cat_a_lbl = small_ascent_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "A" => Some(t),
            _ => None,
        })
        .expect("expected category A tick label");
    assert!(
        neg_lbl.position.y.get() + 8.0 <= cat_a_lbl.position.y.get(),
        "negative boundary label bottom ({}) must clear category tick label ({})",
        neg_lbl.position.y.get() + 8.0,
        cat_a_lbl.position.y.get()
    );
}

#[test]
fn lollipop_scenario_4_compact_sizing_narrow_band_capping_diagonal_callout_and_football_field_parity()
 {
    use crate::charts::bars::{
        DOT_MAX_BAND_RATIO, DOT_RADIUS_COMPACT_PT, DOT_RADIUS_REGULAR_PT, DOT_STROKE_WIDTH_PT,
        STEM_WIDTH_COMPACT, STEM_WIDTH_REGULAR,
    };
    use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
    use crate::spec::{CalloutLeaderStyle, CalloutPointer, CalloutStyle};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. Compact viewport sizing (`1.25pt` stem, `3.25pt` dot radius) + compact diagonal callout
    //    clearance (`5.2pt` clearing `3.625 * sqrt(2) = 5.1265pt`).
    let compact_vp = ChartViewport::new(pt(220.0), pt(130.0)).unwrap();
    let compact_input = TimelineBarsInput {
        style: BarStyle::Lollipop,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![40.0, 95.0, 65.0, 55.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 95.0,
            text: "Peak".to_owned(),
            color: None,
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let compact_out = render_timeline_bars(&compact_input, compact_vp, &theme, &shaper).unwrap();
    assert!(
        compact_out.diagnostics.is_empty(),
        "compact lollipop + diagonal callout must have 0 diagnostics, got {:?}",
        compact_out.diagnostics
    );

    let mut compact_stem_w = None;
    let mut dot1_center = None;
    let mut callout_leader_end = None;
    for prim in &compact_out.scene.primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                for c in children {
                    if let ChartPrimitive::Tagged {
                        tag:
                            ChartTag::Target {
                                target: ChartTarget::Bar { category_index: 1 },
                                part: ChartPart::Shape,
                                ..
                            },
                        children: lines,
                    } = c
                        && let Some(ChartPrimitive::Line { stroke, .. }) = lines.first()
                    {
                        compact_stem_w = Some(stroke.width);
                    }
                }
            }
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index: 1 },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => {
                if let Some(ChartPrimitive::Circle { center, radius, .. }) = children.first() {
                    assert!(
                        (f64::from(radius.get()) - DOT_RADIUS_COMPACT_PT).abs() < 1e-3,
                        "compact dot radius must be {DOT_RADIUS_COMPACT_PT}, got {}",
                        radius.get()
                    );
                    dot1_center = Some(*center);
                }
            }
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Mark { mark_index: 0 },
                        part: ChartPart::Leader,
                        ..
                    },
                children,
            } => {
                if let Some(ChartPrimitive::Line { end, .. }) = children.first() {
                    callout_leader_end = Some(*end);
                }
            }
            _ => {}
        }
    }
    assert_eq!(
        compact_stem_w.expect("expected compact stem"),
        STEM_WIDTH_COMPACT,
        "compact stem width must be {STEM_WIDTH_COMPACT:?}"
    );
    let dc = dot1_center.expect("expected dot 1 center");
    let le = callout_leader_end.expect("expected compact callout leader");
    let dist = f64::from(le.x.get() - dc.x.get()).hypot(f64::from(le.y.get() - dc.y.get()));
    let compact_diag =
        (DOT_RADIUS_COMPACT_PT + 0.5 * DOT_STROKE_WIDTH_PT) * std::f64::consts::SQRT_2;
    assert!(
        dist >= compact_diag,
        "compact callout leader endpoint distance ({dist:.3}pt) must clear compact dot corner diagonal ({compact_diag:.4}pt)"
    );

    // 2. Dense categories narrow-band dot radius capping: `0.45 * band_width - 0.375pt`.
    let dense_vp = ChartViewport::new(pt(320.0), pt(200.0)).unwrap();
    let n_dense = 36_usize;
    let dense_input = TimelineBarsInput {
        style: BarStyle::Lollipop,
        categories: (0..n_dense).map(|i| format!("{i}")).collect(),
        values: (0..n_dense).map(|i| 20.0 + (i as f64) * 2.0).collect(),
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: ValueLabelMode::None,
        value_labels: None,
        category_tick_step: Some(std::num::NonZeroUsize::new(6).unwrap()),
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let dense_out = render_timeline_bars(&dense_input, dense_vp, &theme, &shaper).unwrap();
    assert!(dense_out.diagnostics.is_empty());
    let dense_band = BandScale::new(
        &dense_input.categories,
        (
            dense_out.scene.plot_box.x(),
            dense_out.scene.plot_box.right().unwrap(),
        ),
        TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let bw = f64::from(dense_band.band_width().get());
    assert!(
        DOT_MAX_BAND_RATIO * bw < DOT_RADIUS_REGULAR_PT + 0.5 * DOT_STROKE_WIDTH_PT,
        "test setup must trigger narrow-band dot capping (band_width={bw})"
    );
    let expected_capped_r = (DOT_MAX_BAND_RATIO * bw - 0.5 * DOT_STROKE_WIDTH_PT).max(0.0);
    let dense_dots: Vec<(f32, f32)> = dense_out
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { .. },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => match children.first() {
                Some(ChartPrimitive::Circle { center, radius, .. }) => {
                    Some((center.x.get(), radius.get()))
                }
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(dense_dots.len(), n_dense);
    let half_stroke = 0.5 * DOT_STROKE_WIDTH_PT;
    for &(_, r) in &dense_dots {
        assert!(
            (f64::from(r) - expected_capped_r).abs() < 1e-2,
            "dense dot radius {r} must equal capped {expected_capped_r}"
        );
    }
    for pair in dense_dots.windows(2) {
        let right_edge_0 = f64::from(pair[0].0 + pair[0].1) + half_stroke;
        let left_edge_1 = f64::from(pair[1].0 - pair[1].1) - half_stroke;
        assert!(
            right_edge_0 < left_edge_1,
            "adjacent dense lollipop dots must never touch: {right_edge_0} vs {left_edge_1}"
        );
    }

    // 3. `footballField` dumbbell parity check: regular (`1.5pt`/`4.0pt`) and compact (`1.25pt`/`3.25pt`) unchanged.
    let ff_input = FootballFieldInput {
        style: FootballFieldStyle::Dumbbell,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 100.0,
                    high: 160.0,
                    midpoint: Some(130.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Comps".to_owned(),
                    low: 110.0,
                    high: 145.0,
                    midpoint: None,
                    color: None,
                },
            ],
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}").unwrap()),
        x_lim: None,
        domain_mode: Some(ValueDomainMode::AutoFit),
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    for (vp_ff, exp_stem, exp_dot) in [
        (
            ChartViewport::new(pt(420.0), pt(220.0)).unwrap(),
            STEM_WIDTH_REGULAR,
            DOT_RADIUS_REGULAR_PT,
        ),
        (compact_vp, STEM_WIDTH_COMPACT, DOT_RADIUS_COMPACT_PT),
    ] {
        let ff_out = render_football_field(&ff_input, vp_ff, &theme, &shaper).unwrap();
        assert!(ff_out.diagnostics.is_empty(), "{:?}", ff_out.diagnostics);
        let stem_w = ff_out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Line { stroke, .. } if stroke.width == exp_stem => {
                    Some(stroke.width)
                }
                _ => None,
            })
            .expect("expected footballField dumbbell stem");
        assert_eq!(stem_w, exp_stem);
        let dot_r = ff_out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Circle { radius, .. }
                    if (f64::from(radius.get()) - exp_dot).abs() < 1e-3 =>
                {
                    Some(f64::from(radius.get()))
                }
                _ => None,
            })
            .expect("expected footballField dumbbell endpoint dot");
        assert!((dot_r - exp_dot).abs() < 1e-3);
    }
}

#[test]
fn phase2_scenario_4_timeline_bars_sub_threshold_linear_ticks_compact_scientific() {
    use serde_json::json;

    use crate::compiler::compile;
    use crate::images::ImageAssets;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(500.0), pt(300.0)).unwrap();

    // 1. Exact Scenario 4 case: `[1e-105, 2e-105]` with `show_values: false` produces exact
    //    distinct compact ticks `["0", "5e-106", "1e-105", "1.5e-105", "2e-105", "2.5e-105"]`
    //    without `CHART_TOO_SMALL`.
    let spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["A".to_owned(), "B".to_owned()],
        values: vec![1e-105, 2e-105],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        highlights: Vec::new(),
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        chrome: crate::charts::CartesianChrome::default(),
        marks: Vec::new(),
    };
    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics on [1e-105, 2e-105], got {:?}",
        out.diagnostics
    );
    let plot_left = out.scene.plot_box.x().get();
    let mut y_ticks: Vec<(f32, &str)> = out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.tnum && t.position.x.get() < plot_left => {
                Some((t.position.y.get(), t.content.as_str()))
            }
            _ => None,
        })
        .collect();
    // Sort bottom-to-top (largest y to smallest y).
    y_ticks.sort_by(|a, b| b.0.total_cmp(&a.0));
    let labels: Vec<&str> = y_ticks.into_iter().map(|(_, s)| s).collect();
    assert_eq!(
        labels,
        vec!["0", "5e-106", "1e-105", "1.5e-105", "2e-105", "2.5e-105"]
    );

    // 2. Additional extreme sub-threshold ranges: `[1e-100, 5e-100]`, `[1e-307, 2e-307]`,
    //    symmetric `[-2.5e-105, 2.5e-105]`, and explicit fallback `[1.12345e-105, 1.12346e-105]`.
    for (vals, y_lim) in [
        (vec![1e-100, 5e-100], None),
        (vec![1e-307, 2e-307], None),
        (vec![-2.5e-105, 2.5e-105], None),
        (
            vec![1.12345e-105, 1.12346e-105],
            Some((1.12345e-105, 1.12346e-105)),
        ),
    ] {
        let out_case = render_timeline_bars(
            &TimelineBarsInput {
                values: vals.clone(),
                y_lim,
                ..spec.clone()
            },
            vp,
            &theme,
            &shaper,
        )
        .unwrap();
        assert!(
            out_case.diagnostics.is_empty(),
            "extreme timelineBars {vals:?} failed: {:?}",
            out_case.diagnostics
        );
    }

    // 3. Full E2E `compile()` on `500x300pt` page with `[1e-105, 2e-105]`.
    let doc_json = json!({
        "defaultPageSize": { "width": 500.0, "height": 300.0 },
        "defaultTheme": "light",
        "themes": {
            "light": {
                "colors": { "canvas": "#FFFFFF", "ink": "#0F172A", "accent": "#2563EB" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 1.3, "color": "ink" }
                },
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent", "#10B981"],
                    "actualColor": "#1E3A8A",
                    "forecastColor": "#93C5FD",
                    "positiveColor": "#166534",
                    "negativeColor": "#991B1B",
                    "mutedBarColor": "#A1A1A1",
                    "axisColor": "#64748B",
                    "gridColor": "#E2E8F0",
                    "labelColor": "ink",
                    "mutedLabelColor": "#475569",
                    "forecastZoneFill": "#F1F5F9B4",
                    "legendCardFill": "#FFFFFFEB",
                    "legendCardBorder": "#CBD5E1",
                    "calloutFill": "#FFFFFF",
                    "referenceLineColor": "#64748B",
                    "markerHaloColor": "#FFFFFF",
                    "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
                    "minPlotSize": { "width": 80.0, "height": 50.0 },
                    "typography": {
                        "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                        "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                    }
                }
            }
        },
        "pages": [{
            "type": "page",
            "id": "p1",
            "fill": { "type": "solid", "color": "canvas" },
            "root": {
                "type": "chart",
                "id": "ch1",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["A", "B"],
                    "values": [1e-105, 2e-105],
                    "showValues": false
                }
            }
        }]
    })
    .to_string();
    let compiled = compile(&doc_json, &fonts, &ImageAssets::new()).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "E2E compile diagnostics: {:?}",
        compiled.diagnostics()
    );
}
