use super::{
    bundled_latin_fonts, clipped_children_for_plot, extract_clipped_bar_rects,
    iter_unclipped_leaves, measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::marks::{Aabb, Segment2D, segment_intersects_aabb};
use crate::charts::{
    BandMark, BandScale, BandSpan, BarSeriesInput, CalloutMark, ChartClipState, ChartError,
    ChartLegendLoc, ChartMark, ChartMarkerShape, ChartPrimitive, ChartRenderSpec, ChartTextAnchor,
    ChartTextBaseline, ChartViewport, GrowthArrowMark, LineOverlayAxis, LineOverlayMark,
    LinearScale, PointMarkerMark, ReferenceLineMark, STACKED_HORIZONTAL_BARS_BAND_PADDING,
    SegmentLabelMode, SeriesMarker, StackedHorizontalBarsInput, render_chart,
    render_stacked_horizontal_bars,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::spec::{Rgba, StrokeStyle};
use crate::text::TextShaper;

fn series(name: &str, values: Vec<f64>, color: Option<Rgba>) -> BarSeriesInput {
    BarSeriesInput {
        name: name.to_owned(),
        values,
        color,
        value_labels: None,
    }
}

#[test]
fn stacked_horizontal_bars_scenario_5_diverging_geometry_separators_totals_and_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();
    let override_color = rgb(147, 51, 234);

    // 1. Positive, negative, zero, and mixed-sign rows under auto-domain with 4 series (modulo palette + override).
    let spec = StackedHorizontalBarsInput {
        categories: vec![
            "AllPos".to_owned(),
            "AllNeg".to_owned(),
            "Mixed".to_owned(),
            "AllZero".to_owned(),
        ],
        series: vec![
            series("S0", vec![40.0, -30.0, 50.0, 0.0], None),
            series("S1", vec![35.0, -25.0, -20.0, 0.0], Some(override_color)),
            series("S2", vec![25.0, 0.0, 30.0, 0.0], None),
            series("S3", vec![0.0, -15.0, -10.0, 0.0], None),
        ],
        axis_label: Some("Net ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: None,
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let wrapped = ChartRenderSpec::StackedHorizontalBars(spec.clone());
    assert_eq!(wrapped.preset_name(), "stackedHorizontalBars");
    let out_direct = render_stacked_horizontal_bars(&spec, vp, &theme, &shaper).unwrap();
    let out_dispatch = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    assert_eq!(out_direct, out_dispatch);
    assert!(
        out_direct.diagnostics.is_empty(),
        "{:?}",
        out_direct.diagnostics
    );
    assert_eq!(out_direct.scene.clip_state, ChartClipState::Unclipped);

    let plot = out_direct.scene.plot_box;
    let band = BandScale::new(
        &spec.categories,
        (plot.y(), plot.bottom().unwrap()),
        STACKED_HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let bars = extract_clipped_bar_rects(&out_direct.scene.primitives, plot);
    // Drawn segments: AllPos (3), AllNeg (3), Mixed (4), AllZero (0) = 10 rects.
    assert_eq!(bars.len(), 10);
    // Palette modulo cycling & override: S0=series[0], S1=override, S2=series[2], S3=series[0].
    assert_eq!(bars[0].1, Some(theme.series[0]));
    assert_eq!(bars[1].1, Some(override_color));
    assert_eq!(bars[2].1, Some(theme.series[2]));
    assert_eq!(bars[5].1, Some(theme.series[0])); // S3 in AllNeg

    // Verify positive stacks rightward and negative leftward from 0.0.
    // AllPos: bars[0] right == bars[1] left, bars[1] right == bars[2] left.
    assert!((bars[0].0.right().unwrap().get() - bars[1].0.x().get()).abs() < 1e-3);
    assert!((bars[1].0.right().unwrap().get() - bars[2].0.x().get()).abs() < 1e-3);
    // AllNeg: bars[3] (-30..0), bars[4] (-55..-30), bars[5] (-70..-55) stack leftward.
    assert!((bars[4].0.right().unwrap().get() - bars[3].0.x().get()).abs() < 1e-3);
    assert!((bars[5].0.right().unwrap().get() - bars[4].0.x().get()).abs() < 1e-3);
    // Mixed: S0 (+50), S1 (-20), S2 (+30 on top of +50), S3 (-10 on top of -20).
    let zero_x = bars[0].0.x().get();
    assert!((bars[6].0.x().get() - zero_x).abs() < 1e-3); // Mixed S0 starts at 0
    assert!((bars[7].0.right().unwrap().get() - zero_x).abs() < 1e-3); // Mixed S1 ends at 0
    assert!((bars[8].0.x().get() - bars[6].0.right().unwrap().get()).abs() < 1e-3); // Mixed S2 continues pos
    assert!((bars[9].0.right().unwrap().get() - bars[7].0.x().get()).abs() < 1e-3); // Mixed S3 continues neg

    // Verify `0.5pt` vertical `markerHaloColor` separators inside `ClipRect` after rects:
    // AllPos: 2 separators (at 40, 75)
    // AllNeg: 2 separators (at -30, -55)
    // Mixed: 3 separators (at -20, 0.0, +50)
    // AllZero: 0 separators -> total 7 vertical separators!
    let clipped = clipped_children_for_plot(&out_direct.scene.primitives, plot);
    let separators: Vec<_> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == theme.marker_halo_color
                    && (stroke.width.get() - 0.5).abs() < 1e-4
                    && stroke.style == StrokeStyle::Solid
                    && (start.x.get() - end.x.get()).abs() < 1e-4 =>
            {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    assert_eq!(separators.len(), 7);
    // Mixed row has a separator right at `zero_x`.
    let mixed_y = band.start(2).unwrap().get();
    let mixed_bot = mixed_y + band.band_width().get();
    assert!(
        separators.iter().any(|(s, e)| {
            (s.x.get() - zero_x).abs() < 1e-3
                && (s.y.get() - mixed_y).abs() < 1e-3
                && (e.y.get() - mixed_bot).abs() < 1e-3
        }),
        "expected vertical separator at 0.0 on mixed-sign row"
    );

    // Verify totals: SemiBold (600), 'tnum', AllNeg ("-70") anchored End (Left of neg_sum),
    // AllPos ("100"), Mixed ("50"), AllZero ("0") anchored Start (Right of pos_sum).
    let totals: Vec<_> = out_direct
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.weight == 600 && t.tnum => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(totals.len(), 4);
    assert_eq!(totals[0].content, "100");
    assert_eq!(totals[0].anchor, ChartTextAnchor::Start);
    assert_eq!(totals[1].content, "-70");
    assert_eq!(totals[1].anchor, ChartTextAnchor::End);
    assert_eq!(totals[2].content, "50");
    assert_eq!(totals[2].anchor, ChartTextAnchor::Start);
    assert_eq!(totals[3].content, "0");
    assert_eq!(totals[3].anchor, ChartTextAnchor::Start);

    // 2. `showTotals: false` removes totals and recovers left_pad/right_pad (wider plot_box) while
    //    auto-domain tick labels stay identical (ValueLabelHeadroom::Disabled -> no 12% domain inflation).
    let mut no_totals = spec.clone();
    no_totals.show_totals = false;
    let out_no_totals = render_stacked_horizontal_bars(&no_totals, vp, &theme, &shaper).unwrap();
    assert!(out_no_totals.diagnostics.is_empty());
    assert!(
        out_no_totals.scene.plot_box.width().get() > out_direct.scene.plot_box.width().get() + 10.0,
        "showTotals: true must reserve left_pad/right_pad vs showTotals: false"
    );
    let tick_texts = |scene: &crate::charts::ChartScene| -> Vec<String> {
        let p = scene.plot_box;
        scene
            .iter_leaves()
            .filter_map(|pr| match pr {
                ChartPrimitive::Text(t)
                    if t.anchor == ChartTextAnchor::Middle
                        && t.position.y.get() > p.bottom().unwrap().get() =>
                {
                    Some(t.content.clone())
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(
        tick_texts(&out_direct.scene),
        tick_texts(&out_no_totals.scene),
        "horizontal totals must reserve pads without inflating ValueDomainMode::ZeroAnchored ticks"
    );

    // 3. Explicit clipping `xLim`: out-of-range segment, out-of-range 0.0 baseline, and zero-visible-width
    //    clamped endpoint all set `ChartClipState::Clipped`; separators strictly inside `(d_min, d_max)`.
    let mut clipped_spec = spec.clone();
    clipped_spec.x_lim = Some((-30.0, 60.0));
    let out_clipped = render_stacked_horizontal_bars(&clipped_spec, vp, &theme, &shaper).unwrap();
    assert_eq!(out_clipped.scene.clip_state, ChartClipState::Clipped);
    // Boundary at -30.0 equals d_min, so separator at -30.0 is NOT emitted!
    let clipped_seps =
        clipped_children_for_plot(&out_clipped.scene.primitives, out_clipped.scene.plot_box)
            .iter()
            .filter(|p| {
                matches!(
                    p,
                    ChartPrimitive::Line { stroke, .. }
                        if stroke.color == theme.marker_halo_color && (stroke.width.get() - 0.5).abs() < 1e-4
                )
            })
            .count();
    // AllPos: 1 sep (40; 75 is >= d_max=60). AllNeg: 0 seps (-30 == d_min). Mixed: 2 seps (-20, 0, +50 -> 3!).
    // Wait: Mixed has -20 (in (-30, 60)), 0 (in (-30, 60)), +50 (in (-30, 60)) -> 3 seps. Total = 1 + 0 + 3 = 4!
    assert_eq!(clipped_seps, 4);

    // Out-of-range baseline (0.0 < d_min = 10.0) sets Clipped even when segment is in [10, 40].
    let shifted_base = StackedHorizontalBarsInput {
        categories: vec!["A".to_owned()],
        series: vec![series("S0", vec![20.0], None)],
        axis_label: None,
        value_fmt: None,
        x_lim: Some((10.0, 50.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_shifted = render_stacked_horizontal_bars(&shifted_base, vp, &theme, &shaper).unwrap();
    assert_eq!(out_shifted.scene.clip_state, ChartClipState::Clipped);

    // Zero-visible-width out-of-range segment + f64-absorbed zero-delta step emit no rect or separator.
    let absorbed = StackedHorizontalBarsInput {
        categories: vec!["Big".to_owned()],
        series: vec![
            series("Huge", vec![1.0e20], None),
            series("TinyAbsorbed", vec![1.0], None),
        ],
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 2.0e20)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_abs = render_stacked_horizontal_bars(&absorbed, vp, &theme, &shaper).unwrap();
    assert_eq!(
        extract_clipped_bar_rects(&out_abs.scene.primitives, out_abs.scene.plot_box).len(),
        1
    );
    assert_eq!(out_abs.scene.clip_state, ChartClipState::Unclipped);

    // 4. Direct renderer validation guards (lineOverlay, growthArrow series index, invalid xLim).
    let mut bad_lo = spec.clone();
    bad_lo.marks.push(ChartMark::LineOverlay(LineOverlayMark {
        interpolation: crate::spec::LineInterpolation::Linear,
        values: vec![Some(10.0), Some(20.0), Some(30.0), Some(40.0)],
        axis: LineOverlayAxis::Primary,
        label: None,
        color: None,
        line_style: None,
        marker: SeriesMarker::Auto,
        show_values: false,
        emphasis: crate::spec::SeriesEmphasis::Secondary,
        marker_placement: None,
    }));
    assert!(matches!(
        render_stacked_horizontal_bars(&bad_lo, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));

    let mut bad_ga = spec.clone();
    bad_ga.marks.push(ChartMark::GrowthArrow(GrowthArrowMark {
        start_index: 0,
        end_index: 1,
        start_series_index: Some(0),
        end_series_index: None,
        start_value: 10.0,
        end_value: 20.0,
        label: "+10".to_owned(),
        color: None,
        style: crate::spec::GrowthArrowStyle::Pill,
    }));
    assert!(matches!(
        render_stacked_horizontal_bars(&bad_ga, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));

    let mut bad_xlim = spec;
    bad_xlim.segment_labels = SegmentLabelMode::Fit;
    bad_xlim.x_lim = Some((50.0, 10.0));
    assert!(matches!(
        render_stacked_horizontal_bars(&bad_xlim, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "explicit_lim",
            ..
        })
    ));
}

#[test]
fn stacked_horizontal_bars_scenario_6_inside_segment_labels_fit_occluders_and_missing_glyph() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();
    let dark_navy = rgb(30, 58, 138);
    let bright_yellow = rgb(250, 204, 21);
    let teal = rgb(13, 148, 136);

    // Fixed-envelope 100% budget split: wide dark & light segments, narrow sliver (2%), zero (0%),
    // and row 2 clipped at xLim=[0, 1.0] (sum=1.2 -> last segment clipped to [0.6, 1.0]).
    let base = StackedHorizontalBarsInput {
        categories: vec![
            "Engineering".to_owned(),
            "Go-to-Market".to_owned(),
            "Operations".to_owned(),
        ],
        series: vec![
            series("Core", vec![0.58, 0.45, 0.60], Some(dark_navy)),
            series("Growth", vec![0.40, 0.55, 0.60], Some(bright_yellow)),
            series("Sliver", vec![0.02, 0.0, 0.0], Some(teal)),
        ],
        axis_label: Some("Budget Share".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        x_lim: Some((0.0, 1.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };

    for show_totals in [false, true] {
        let spec = StackedHorizontalBarsInput {
            show_totals,
            ..base.clone()
        };
        let out = render_stacked_horizontal_bars(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "show_totals={show_totals} emitted diagnostics: {:?}",
            out.diagnostics
        );
        assert_eq!(out.scene.clip_state, ChartClipState::Clipped);

        let seg_texts: Vec<_> = out
            .scene
            .iter_leaves()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.anchor == ChartTextAnchor::Middle
                        && t.baseline == ChartTextBaseline::CapCenter
                        && t.weight == 500
                        && t.tnum =>
                {
                    Some(t)
                }
                _ => None,
            })
            .collect();
        // 6 wide segments emit labels ("58%", "40%", "45%", "55%", "60%", "60%"); "2%" sliver & "0%" omit.
        assert_eq!(seg_texts.len(), 6);
        assert!(
            seg_texts
                .iter()
                .all(|t| t.content != "2%" && t.content != "0%")
        );

        // Dark fill chooses light halo text; bright yellow chooses dark ink text.
        assert_eq!(seg_texts[0].content, "58%");
        assert_eq!(seg_texts[0].color, theme.marker_halo_color);
        assert_eq!(seg_texts[1].content, "40%");
        assert_eq!(seg_texts[1].color, theme.label_color);

        // Clipped segment on Operations (series[1], raw 0.60, visible [0.6, 1.0]) centers inside its
        // VISIBLE clipped rect (x = map(0.8)), not its unclipped [0.6, 1.2] rect!
        let x_scale = LinearScale::new(
            (0.0, 1.0),
            (out.scene.plot_box.x(), out.scene.plot_box.right().unwrap()),
        )
        .unwrap();
        let expected_vis_cx = x_scale.map(0.8).unwrap().get();
        assert_eq!(seg_texts[5].content, "60%");
        assert!(
            (seg_texts[5].position.x.get() - expected_vis_cx).abs() < 0.5,
            "clipped segment label should center in visible rect ({expected_vis_cx}), got {}",
            seg_texts[5].position.x.get()
        );
    }

    // Corner legend (`legend_ncol: Some(1)` tall card in `UpperRight` with wide series names)
    // overlapping top-right wide segment ("40%" on Engineering) omits it cleanly with zero collisions.
    let corner_legend = StackedHorizontalBarsInput {
        series: vec![
            series(
                "Core Platform Infrastructure",
                vec![0.58, 0.45, 0.60],
                Some(dark_navy),
            ),
            series(
                "Growth Market Expansion",
                vec![0.40, 0.55, 0.60],
                Some(bright_yellow),
            ),
            series("Contingency Reserve", vec![0.02, 0.0, 0.0], Some(teal)),
        ],
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: Some(std::num::NonZeroUsize::new(1).unwrap()),
        ..base.clone()
    };
    let out_corner = render_stacked_horizontal_bars(&corner_legend, vp, &theme, &shaper).unwrap();
    assert!(
        out_corner.diagnostics.is_empty(),
        "corner legend occluding segment label must omit without collision: {:?}",
        out_corner.diagnostics
    );
    let corner_seg_count = out_corner
        .scene
        .iter_leaves()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Text(t)
                    if t.anchor == ChartTextAnchor::Middle
                        && t.baseline == ChartTextBaseline::CapCenter
                        && t.weight == 500
                        && t.tnum
            )
        })
        .count();
    assert!(
        corner_seg_count < 6,
        "expected corner legend to occlude at least one wide segment label (got {corner_seg_count})"
    );

    // `pointMarker` centered on Go-to-Market Core (cat 1, val 0.225 -> center of [0, 0.45]) omits "45%".
    let with_pm = StackedHorizontalBarsInput {
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 1,
            value: 0.225,
            shape: Some(ChartMarkerShape::Diamond),
            label: None,
            label_placement: None,
            color: None,
        })],
        ..base.clone()
    };
    let out_pm = render_stacked_horizontal_bars(&with_pm, vp, &theme, &shaper).unwrap();
    assert!(
        out_pm.diagnostics.is_empty(),
        "pointMarker-occluded segment label must omit cleanly: {:?}",
        out_pm.diagnostics
    );
    assert!(
        !out_pm
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "45%" && t.weight == 500)),
        "pointMarker at center of 45% segment must omit '45%'"
    );

    // Unmapped glyph in `valueFmt` emits `MISSING_GLYPH` even when ALL segments are too narrow to fit
    // AND under `CHART_TOO_SMALL`.
    let narrow_unmapped = StackedHorizontalBarsInput {
        categories: vec!["A".to_owned()],
        series: vec![
            series("S0", vec![0.01], Some(dark_navy)),
            series("S1", vec![0.01], Some(bright_yellow)),
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}★").unwrap()),
        x_lim: Some((0.0, 1.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_omitted =
        render_stacked_horizontal_bars(&narrow_unmapped, vp, &theme, &shaper).unwrap();
    assert!(
        out_omitted
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph && d.message.contains("U+2605")),
        "expected MISSING_GLYPH even when all segments omit their inside label: {:?}",
        out_omitted.diagnostics
    );

    let out_tiny = render_stacked_horizontal_bars(
        &narrow_unmapped,
        ChartViewport::new(pt(40.0), pt(30.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph && d.message.contains("U+2605")),
        "expected MISSING_GLYPH under CHART_TOO_SMALL: {:?}",
        out_tiny.diagnostics
    );

    // Verify collision prefix for `(show_totals: false, Fit)` -> `"chart value labels overlap"`.
    let colliding_marks = StackedHorizontalBarsInput {
        categories: vec!["A".to_owned()],
        series: vec![series("S0", vec![50.0], Some(dark_navy))],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("Very Long Reference Label One".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.5,
                label: Some("Very Long Reference Label Two".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_coll = render_stacked_horizontal_bars(
        &colliding_marks,
        ChartViewport::new(pt(180.0), pt(120.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let diag = out_coll
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION");
    assert_eq!(diag.severity, Severity::Error);
    assert!(
        diag.message.starts_with("chart value labels overlap"),
        "unexpected prefix: {}",
        diag.message
    );
}

#[test]
fn stacked_horizontal_bars_scenario_7_overlay_marks_and_labeled_segment_total_protection() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(520.0), pt(300.0)).unwrap();
    let dark_navy = rgb(30, 58, 138);
    let teal = rgb(13, 148, 136);
    let amber = rgb(217, 119, 6);

    // 1. Vertical `referenceLine` crossing BOTH an inside-segment label (row 2 Core center=50)
    //    AND row 0's outside total (row 0 total=47 -> bar right at 47, total label "47" spans across x=50):
    //    - Vertical referenceLine breaks stroke around inside-segment labels and outside total.
    //    - Row 0's outermost segment IS labeled -> total MUST STAY OUTSIDE (never crown-relocate inside).
    let ref_spec = StackedHorizontalBarsInput {
        categories: vec!["Row0".to_owned(), "Row1".to_owned(), "Row2".to_owned()],
        series: vec![
            series("Core", vec![22.0, 50.0, 100.0], Some(dark_navy)),
            series("Add", vec![25.0, 30.0, 0.0], Some(teal)),
        ],
        axis_label: Some("Units".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 110.0)),
        show_totals: true,
        segment_labels: SegmentLabelMode::Fit,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 70.0,
                    end: 90.0,
                },
                label: Some("Target".to_owned()),
                label_placement: None,
                color: None,
                opacity: None,
                edge_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("Mid".to_owned()),
                label_placement: None,
                color: Some(rgb(220, 38, 38)),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 65.0, // center of Row1 Add [50..80] -> omits Row1 "30"
                shape: Some(ChartMarkerShape::Diamond),
                label: None,
                label_placement: None,
                color: None,
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 2,
                start_series_index: None,
                end_series_index: None,
                start_value: 47.0,
                end_value: 100.0,
                label: "+53".to_owned(),
                color: None,
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_ref = render_stacked_horizontal_bars(&ref_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_ref.diagnostics.is_empty(),
        "expected clean render with all horizontal marks: {:?}",
        out_ref.diagnostics
    );
    let x_scale_ref = LinearScale::new(
        (0.0, 110.0),
        (
            out_ref.scene.plot_box.x(),
            out_ref.scene.plot_box.right().unwrap(),
        ),
    )
    .unwrap();
    let row0_bar_right = x_scale_ref.map(47.0).unwrap().get();
    let row0_total = out_ref
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "47" && t.weight == 600 => Some(t),
            _ => None,
        })
        .expect("expected Row0 total '47'");
    assert!(
        row0_total.position.x.get() > row0_bar_right,
        "Row0 total must stay outside labeled outermost segment (bar_right={row0_bar_right}), got x={}",
        row0_total.position.x.get()
    );
    assert_eq!(row0_total.anchor, ChartTextAnchor::Start);
    // Confirm Row0's outside total "47" actually spans across x=50 (so it WOULD have tried crown
    // relocation if not protected by `BarHostRect::Occupied`).
    let row0_total_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        row0_total,
    ));
    let ref_x = x_scale_ref.map(50.0).unwrap().get();
    assert!(
        row0_total_aabb.left < f64::from(ref_x) && row0_total_aabb.right > f64::from(ref_x),
        "expected Row0 total '47' {row0_total_aabb:?} to straddle vertical referenceLine x={ref_x}"
    );
    // Reference line at x=50 must be split into >= 3 gap-broken segments (breaking around Row0 total
    // AND Row2 inside '100').
    let ref_segments: Vec<_> =
        clipped_children_for_plot(&out_ref.scene.primitives, out_ref.scene.plot_box)
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == rgb(220, 38, 38)
                        && (start.x.get() - ref_x).abs() < 0.5
                        && (end.x.get() - ref_x).abs() < 0.5 =>
                {
                    Some((start.y.get(), end.y.get()))
                }
                _ => None,
            })
            .collect();
    assert!(
        ref_segments.len() >= 3,
        "expected vertical referenceLine at 50 to break around Row0 total AND Row2 inside '100', got {} segments",
        ref_segments.len()
    );

    // Confirm no referenceLine segment intersects Row2's inside "100" label AABB.
    let row2_inside_100 = out_ref
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "100" && t.weight == 500 => Some(t),
            _ => None,
        })
        .expect("expected Row2 inside '100' label");
    let row2_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        row2_inside_100,
    ));
    for &(y0, y1) in &ref_segments {
        let seg = Segment2D {
            x1: f64::from(ref_x),
            y1: f64::from(y0),
            x2: f64::from(ref_x),
            y2: f64::from(y1),
        };
        assert!(
            !segment_intersects_aabb(seg, row2_aabb),
            "referenceLine segment intersected Row2 inside '100' label"
        );
    }

    // 2. Callouts test:
    //    - Row 0 (Core=45, Add=45 -> total 90): endpoint callout at 90.0 -> total "90" stays outside
    //      (never crown-relocated into labeled "45" segment).
    //    - Row 1 (Core=40, Add=40 -> total 80): slice-centered mid-bar callout at 60.0 (center of Add [40..80])
    //      -> omits Row 1's "40" Add label cleanly without CHART_LABEL_COLLISION.
    //    - Row 2 (Core=30, Add=50 -> total 80): off-center mid-bar callout anchored 3pt inside right
    //      edge of labeled Add segment (`value ≈ 79.1`, within `max_near=8pt` of outside total "80"
    //      yet clear of centered "50" label) -> `BarHostRect::Occupied` preserves `host_is_on_endpoint_side`
    //      gating so this callout keeps its anchor dot inside the segment rather than detaching into
    //      a Stage 2 dotless lifted stem!
    let callout_base = StackedHorizontalBarsInput {
        categories: vec!["Row0".to_owned(), "Row1".to_owned(), "Row2".to_owned()],
        series: vec![
            series("Core", vec![45.0, 40.0, 30.0], Some(dark_navy)),
            series("Add", vec![45.0, 40.0, 50.0], Some(amber)),
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        show_totals: true,
        segment_labels: SegmentLabelMode::Fit,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    // Probe plot_box to compute the exact data value corresponding to `bar.right - 3.0pt` on Row 2.
    let probe = render_stacked_horizontal_bars(&callout_base, vp, &theme, &shaper).unwrap();
    let plot_w = f64::from(probe.scene.plot_box.width().get());
    let off_center_val = 80.0 - 3.0 * (100.0 / plot_w);
    let callout_accent = rgb(190, 24, 93);

    let callout_spec = StackedHorizontalBarsInput {
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 0,
                value: 90.0,
                text: "Cap".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 60.0,
                text: "MidSlice".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: off_center_val,
                text: "NearEdge".to_owned(),
                color: Some(callout_accent),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        ..callout_base
    };
    let out_co = render_stacked_horizontal_bars(&callout_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_co.diagnostics.is_empty(),
        "callouts on stackedHorizontalBars must resolve with zero diagnostics: {:?}",
        out_co.diagnostics
    );

    let x_scale_co = LinearScale::new(
        (0.0, 100.0),
        (
            out_co.scene.plot_box.x(),
            out_co.scene.plot_box.right().unwrap(),
        ),
    )
    .unwrap();
    let band_co = BandScale::new(
        &callout_spec.categories,
        (
            out_co.scene.plot_box.y(),
            out_co.scene.plot_box.bottom().unwrap(),
        ),
        STACKED_HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();

    // Row 0 total "90" must stay outside bar_right (never crown-relocated into labeled "45" segment).
    let row0_right = x_scale_co.map(90.0).unwrap().get();
    let row0_tot = out_co
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "90" && t.weight == 600 => Some(t),
            _ => None,
        })
        .expect("expected Row0 total '90'");
    assert!(row0_tot.position.x.get() > row0_right);

    // Row 1 Add segment [40..80] had slice-centered callout at 60 -> only ONE "40" label on Row 1 (Core),
    // Add's "40" omitted cleanly.
    let row1_cy = band_co.center(1).unwrap().get();
    let row1_seg_labels: Vec<_> = out_co
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "40"
                    && t.weight == 500
                    && (t.position.y.get() - row1_cy).abs() < 1.0 =>
            {
                Some(t)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        row1_seg_labels.len(),
        1,
        "slice-centered callout on Row1 Add must omit Add's '40' while keeping Core's '40'"
    );
    assert!(row1_seg_labels[0].position.x.get() < x_scale_co.map(40.0).unwrap().get());

    // Row 2 off-center mid-bar callout MUST keep its anchor dot (`Circle` with `callout_accent`
    // at `(map(off_center_val), row2_cy)`), proving `BarHostRect::Occupied` preserved
    // `host_is_on_endpoint_side` gating and did NOT detach into a Stage 2 dotless lifted stem!
    let expected_dot_x = x_scale_co.map(off_center_val).unwrap().get();
    let expected_dot_y = band_co.center(2).unwrap().get();
    let has_anchored_dot = iter_unclipped_leaves(&out_co.scene.primitives).any(|p| {
        matches!(
            p,
            ChartPrimitive::Circle {
                center,
                fill: Some(fill),
                ..
            } if *fill == callout_accent
                && (center.x.get() - expected_dot_x).abs() < 0.5
                && (center.y.get() - expected_dot_y).abs() < 0.5
        )
    });
    assert!(
        has_anchored_dot,
        "off-center mid-bar callout must stay anchored with its dot at ({expected_dot_x}, {expected_dot_y})"
    );
    // And Row 2's inside "50" label remained present!
    assert!(out_co.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t)
            if t.content == "50" && t.weight == 500 && (t.position.y.get() - expected_dot_y).abs() < 1.0
    )));

    // Verify every emitted callout card rect is disjoint from every emitted inside-segment label.
    let inside_aabbs: Vec<Aabb> = out_co
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.anchor == ChartTextAnchor::Middle
                    && t.baseline == ChartTextBaseline::CapCenter
                    && t.weight == 500
                    && t.tnum =>
            {
                Some(Aabb::from_rect(measure_chart_text_aabb(
                    &shaper,
                    &theme.font_families,
                    t,
                )))
            }
            _ => None,
        })
        .collect();
    let callout_cards: Vec<Aabb> = iter_unclipped_leaves(&out_co.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(fill),
                stroke: Some(_),
                ..
            } if *fill == theme.callout_fill => Some(Aabb::from_rect(*rect)),
            _ => None,
        })
        .collect();
    assert_eq!(callout_cards.len(), 3);
    for card in &callout_cards {
        for lbl in &inside_aabbs {
            assert!(
                !card.overlaps(*lbl),
                "callout card {card:?} overlapped inside-segment label {lbl:?}"
            );
        }
    }
}

#[test]
fn stacked_horizontal_bars_records_segment_label_stats_across_fit_omission_zero_clip_and_too_small()
{
    use crate::charts::{ChartAxisBounds, ChartResolvedDomains, ChartSegmentLabelStats};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();

    let make_spec = |series_list: Vec<BarSeriesInput>,
                     x_lim: Option<(f64, f64)>,
                     segment_labels: SegmentLabelMode,
                     marks: Vec<ChartMark>| StackedHorizontalBarsInput {
        categories: vec!["North".to_owned(), "South".to_owned()],
        series: series_list,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim,
        show_totals: false,
        segment_labels,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };

    // 1. SegmentLabelMode::None -> None.
    let none_out = render_stacked_horizontal_bars(
        &make_spec(
            vec![
                series("A", vec![50.0, 50.0], None),
                series("B", vec![50.0, 50.0], None),
            ],
            Some((0.0, 100.0)),
            SegmentLabelMode::None,
            Vec::new(),
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(none_out.scene.segment_labels, None);

    // 2. Full fit: 4/4.
    let full_out = render_stacked_horizontal_bars(
        &make_spec(
            vec![
                series("A", vec![50.0, 60.0], None),
                series("B", vec![50.0, 40.0], None),
            ],
            Some((0.0, 100.0)),
            SegmentLabelMode::Fit,
            Vec::new(),
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        full_out.diagnostics.is_empty(),
        "{:?}",
        full_out.diagnostics
    );
    assert_eq!(
        full_out.scene.segment_labels,
        Some(ChartSegmentLabelStats::new(4, 4).unwrap())
    );

    // 3. Partial omission: sliver (1) fails width fit + pointMarker occludes South's A center -> 2/4.
    let partial_out = render_stacked_horizontal_bars(
        &make_spec(
            vec![
                series("A", vec![50.0, 50.0], None),
                series("B", vec![1.0, 40.0], None),
            ],
            Some((0.0, 100.0)),
            SegmentLabelMode::Fit,
            vec![ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 25.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: None,
                label_placement: None,
                color: None,
            })],
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        partial_out.diagnostics.is_empty(),
        "{:?}",
        partial_out.diagnostics
    );
    assert_eq!(
        partial_out.scene.segment_labels,
        Some(ChartSegmentLabelStats::new(2, 4).unwrap())
    );

    // 4. Zero-value entries excluded from `drawn` (mixed -> 2/2, all-zero -> 0/0).
    let mixed_zero_out = render_stacked_horizontal_bars(
        &make_spec(
            vec![
                series("A", vec![50.0, 0.0], None),
                series("B", vec![-0.0, 50.0], None),
            ],
            Some((0.0, 100.0)),
            SegmentLabelMode::Fit,
            Vec::new(),
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(
        mixed_zero_out.scene.segment_labels,
        Some(ChartSegmentLabelStats::new(2, 2).unwrap())
    );

    let all_zero_out = render_stacked_horizontal_bars(
        &make_spec(
            vec![series("A", vec![0.0, -0.0], None)],
            Some((0.0, 100.0)),
            SegmentLabelMode::Fit,
            Vec::new(),
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(
        all_zero_out.scene.segment_labels,
        Some(ChartSegmentLabelStats::ZERO)
    );

    // 5. Explicit xLim clipping: partial clip -> 2/2 Clipped; wholly clipped -> 0/0 Clipped.
    let partial_clip_out = render_stacked_horizontal_bars(
        &make_spec(
            vec![
                series("A", vec![60.0, 60.0], None),
                series("B", vec![40.0, 40.0], None),
            ],
            Some((0.0, 50.0)),
            SegmentLabelMode::Fit,
            Vec::new(),
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(partial_clip_out.scene.clip_state, ChartClipState::Clipped);
    assert_eq!(
        partial_clip_out.scene.segment_labels,
        Some(ChartSegmentLabelStats::new(2, 2).unwrap())
    );

    let full_clip_out = render_stacked_horizontal_bars(
        &make_spec(
            vec![series("A", vec![20.0, 30.0], None)],
            Some((50.0, 100.0)),
            SegmentLabelMode::Fit,
            Vec::new(),
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(full_clip_out.scene.clip_state, ChartClipState::Clipped);
    assert_eq!(
        full_clip_out.scene.segment_labels,
        Some(ChartSegmentLabelStats::ZERO)
    );

    // 6. CHART_TOO_SMALL skips plot callback -> segment_labels is None while domains remain populated.
    let small_out = render_stacked_horizontal_bars(
        &make_spec(
            vec![series("A", vec![50.0, 50.0], None)],
            Some((0.0, 100.0)),
            SegmentLabelMode::Fit,
            Vec::new(),
        ),
        tiny_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        small_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert_eq!(small_out.scene.segment_labels, None);
    assert_eq!(
        small_out.scene.domains,
        Some(ChartResolvedDomains::Horizontal {
            x: ChartAxisBounds::new(0.0, 100.0).unwrap(),
        })
    );
}

#[test]
fn scenario_1_compensated_stacking_prevents_unit_drift_in_stacked_horizontal_bars() {
    use crate::charts::{ChartAxisBounds, ChartResolvedDomains};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();

    let base_spec = StackedHorizontalBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![0.33, 0.33],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![0.56, 0.56],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "C".to_owned(),
                values: vec![0.11, 0.11],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        x_lim: None,
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };

    let out_auto = render_stacked_horizontal_bars(&base_spec, vp, &theme, &shaper).unwrap();
    assert!(out_auto.diagnostics.is_empty());
    assert_eq!(
        out_auto.scene.domains,
        Some(ChartResolvedDomains::Horizontal {
            x: ChartAxisBounds::new(0.0, 1.0).unwrap(),
        })
    );

    let out_explicit = render_stacked_horizontal_bars(
        &StackedHorizontalBarsInput {
            x_lim: Some((0.0, 1.0)),
            ..base_spec.clone()
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(out_explicit.diagnostics.is_empty());
    assert_eq!(out_explicit.scene.clip_state, ChartClipState::Unclipped);

    // Also verify `[41, 23, 17, 13, 4, 3]/101` and `[5, 2, 2, 1, 0, 3]/13` exact unit stacking.
    for shares in [
        [41.0, 23.0, 17.0, 13.0, 4.0, 3.0]
            .into_iter()
            .map(|v| v / 101.0)
            .collect::<Vec<_>>(),
        [5.0, 2.0, 2.0, 1.0, 0.0, 3.0]
            .into_iter()
            .map(|v| v / 13.0)
            .collect::<Vec<_>>(),
    ] {
        let spec = StackedHorizontalBarsInput {
            series: shares
                .iter()
                .enumerate()
                .map(|(i, &v)| BarSeriesInput {
                    name: format!("S{i}"),
                    values: vec![v, v],
                    color: None,
                    value_labels: None,
                })
                .collect(),
            ..base_spec.clone()
        };
        let out = render_stacked_horizontal_bars(&spec, vp, &theme, &shaper).unwrap();
        assert_eq!(
            out.scene.domains,
            Some(ChartResolvedDomains::Horizontal {
                x: ChartAxisBounds::new(0.0, 1.0).unwrap(),
            })
        );
        let out_lim = render_stacked_horizontal_bars(
            &StackedHorizontalBarsInput {
                x_lim: Some((0.0, 1.0)),
                ..spec
            },
            vp,
            &theme,
            &shaper,
        )
        .unwrap();
        assert_eq!(out_lim.scene.clip_state, ChartClipState::Unclipped);
    }

    // Genuine overflow (1.001) still expands auto-domain and clips under [0, 1].
    let overflow_spec = StackedHorizontalBarsInput {
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![0.50, 0.50],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![0.501, 0.50],
                color: None,
                value_labels: None,
            },
        ],
        ..base_spec
    };
    let out_ov = render_stacked_horizontal_bars(&overflow_spec, vp, &theme, &shaper).unwrap();
    let Some(ChartResolvedDomains::Horizontal { x }) = out_ov.scene.domains else {
        panic!("expected horizontal domain");
    };
    assert!(x.max() > 1.0);
    let out_ov_clip = render_stacked_horizontal_bars(
        &StackedHorizontalBarsInput {
            x_lim: Some((0.0, 1.0)),
            ..overflow_spec
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out_ov_clip.scene.clip_state, ChartClipState::Clipped);
}
