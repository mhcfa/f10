use super::{
    RecordingMeasurer, bundled_latin_fonts, clipped_children_for_plot, extract_clipped_bar_rects,
    iter_unclipped_leaves, pt, rgb, sample_theme,
};
use crate::charts::{
    BandScale, BarSeriesInput, CalloutMark, ChartClipState, ChartError, ChartLegendLoc, ChartMark,
    ChartPrimitive, ChartRenderSpec, ChartTextAnchor, ChartTextBaseline, ChartViewport,
    GROUPED_HORIZONTAL_BARS_BAND_PADDING, GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO,
    GroupedHorizontalBarsInput, ReferenceLineMark, render_chart, render_grouped_horizontal_bars,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::text::TextShaper;

fn series(name: &str, values: Vec<f64>, color: Option<crate::spec::Rgba>) -> BarSeriesInput {
    BarSeriesInput {
        name: name.to_owned(),
        values,
        color,
        value_labels: None,
    }
}

fn base_grouped_horizontal(
    categories: &[&str],
    entries: Vec<BarSeriesInput>,
) -> GroupedHorizontalBarsInput {
    GroupedHorizontalBarsInput {
        categories: categories.iter().map(|s| (*s).to_owned()).collect(),
        series: entries,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    }
}

#[test]
fn c03_scenario_6_grouped_horizontal_bars_clustering_palette_legend_k1_and_collision() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(300.0)).unwrap();

    // 1. N = 4 > theme.series.len() (3) with 1 explicit override -> modulo cycling, category-major
    //    top-to-bottom series-inner emission, uniform un-clamped bar_h, declaration-order Top legend.
    let override_color = rgb(168, 85, 247);
    let spec = base_grouped_horizontal(
        &["Americas", "EMEA"],
        vec![
            series("S0", vec![80.0, 60.0], None),
            series("S1", vec![50.0, 40.0], Some(override_color)),
            series("S2", vec![30.0, 20.0], None),
            series("S3", vec![100.0, 70.0], None),
        ],
    );
    let wrapped = ChartRenderSpec::GroupedHorizontalBars(spec.clone());
    assert_eq!(wrapped.preset_name(), "groupedHorizontalBars");
    let out_a = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    let out_b = render_grouped_horizontal_bars(&spec, vp, &theme, &shaper).unwrap();
    assert_eq!(out_a, out_b);
    assert!(out_a.diagnostics.is_empty(), "{:?}", out_a.diagnostics);

    let plot = out_a.scene.plot_box;
    let band = BandScale::new(
        &spec.categories,
        (plot.y(), plot.bottom().unwrap()),
        GROUPED_HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let slot_h = f64::from(band.band_width().get()) / 4.0;
    let expected_bar_h = (slot_h * GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO) as f32;
    let inset = 0.5 * slot_h * (1.0 - GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO);

    let bars = extract_clipped_bar_rects(&out_a.scene.primitives, plot);
    assert_eq!(bars.len(), 8);
    let expected_colors = [
        theme.series[0],
        override_color,
        theme.series[2],
        theme.series[0], // 3 % 3 == 0
    ];
    for c_idx in 0..2 {
        let band_start = f64::from(band.start(c_idx).unwrap().get());
        for s_idx in 0..4 {
            let (rect, fill) = bars[c_idx * 4 + s_idx];
            assert_eq!(fill, Some(expected_colors[s_idx]));
            assert!((rect.height().get() - expected_bar_h).abs() < 1e-4);
            let exp_y = band_start + (s_idx as f64) * slot_h + inset;
            assert!((f64::from(rect.y().get()) - exp_y).abs() < 1e-2);
        }
    }

    // Declaration-order box legend defaults to Top.
    let legend_names: Vec<_> = out_a
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if matches!(t.content.as_str(), "S0" | "S1" | "S2" | "S3") => {
                assert!(t.position.y < plot.y());
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_names, vec!["S0", "S1", "S2", "S3"]);

    // 2. k = 1 symmetry: single series uses band_padding = 0.26, inner_fill_ratio = 0.88, Top legend.
    let single =
        base_grouped_horizontal(&["Q1", "Q2"], vec![series("Only", vec![50.0, 90.0], None)]);
    let out_k1 = render_grouped_horizontal_bars(&single, vp, &theme, &shaper).unwrap();
    assert!(out_k1.diagnostics.is_empty());
    let k1_plot = out_k1.scene.plot_box;
    let k1_band = BandScale::new(
        &single.categories,
        (k1_plot.y(), k1_plot.bottom().unwrap()),
        GROUPED_HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let k1_bars = extract_clipped_bar_rects(&out_k1.scene.primitives, k1_plot);
    assert_eq!(k1_bars.len(), 2);
    let exp_k1_h =
        (f64::from(k1_band.band_width().get()) * GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO) as f32;
    assert!((k1_bars[0].0.height().get() - exp_k1_h).abs() < 1e-4);
    assert!(out_k1.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "Only" && t.position.y < k1_plot.y()
    )));

    // 3. Un-clamped bar_h (no minimum 2pt/1pt clamp) with many series and showValues: false.
    let many_series: Vec<_> = (0..100)
        .map(|i| series(&format!("S{i}"), vec![10.0, 20.0], None))
        .collect();
    let mut dense = base_grouped_horizontal(&["R1", "R2"], many_series);
    dense.value_label_mode = crate::charts::ValueLabelMode::None;
    dense.legend_loc = Some(ChartLegendLoc::None);
    let out_dense = render_grouped_horizontal_bars(&dense, vp, &theme, &shaper).unwrap();
    assert!(
        out_dense.diagnostics.is_empty(),
        "{:?}",
        out_dense.diagnostics
    );
    let dense_bars =
        extract_clipped_bar_rects(&out_dense.scene.primitives, out_dense.scene.plot_box);
    assert_eq!(dense_bars.len(), 200);
    assert!(
        dense_bars[0].0.height().get() < 1.0,
        "bar_h must not be clamped to >= 1pt (got {})",
        dense_bars[0].0.height().get()
    );

    // 4. Tight vertical spacing triggers CHART_LABEL_COLLISION with "chart value labels overlap".
    let short_vp = ChartViewport::new(pt(420.0), pt(120.0)).unwrap();
    let cramped = base_grouped_horizontal(
        &["R1", "R2", "R3"],
        vec![
            series("A", vec![40.0, 50.0, 60.0], None),
            series("B", vec![41.0, 51.0, 61.0], None),
            series("C", vec![42.0, 52.0, 62.0], None),
        ],
    );
    let out_cramped = render_grouped_horizontal_bars(&cramped, short_vp, &theme, &shaper).unwrap();
    assert!(
        out_cramped.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::ChartLabelCollision
                && d.message.starts_with("chart value labels overlap")
        }),
        "expected value-label collision on tight rows, got {:?}",
        out_cramped.diagnostics
    );
}

#[test]
fn c03_scenario_5_and_7_grouped_horizontal_bars_pads_clipping_glyphs_and_errors() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(280.0)).unwrap();

    // 1. Diverging [-40, 100] with wide labels: zero 12% headroom, measured once with tnum=true,
    //    negative labels clear Y categories, 0.0 bar omitted while label emitted.
    let mut div = base_grouped_horizontal(
        &["Region A", "Region B"],
        vec![
            series("FY25", vec![-40.0, 0.0], None),
            series("FY26", vec![100.0, 47.0], None),
        ],
    );
    div.value_fmt = Some(ValueFormatSpec::parse("${:,.1f}M").unwrap());
    let rec = RecordingMeasurer::new(&shaper);
    let out_div = render_grouped_horizontal_bars(&div, vp, &theme, &rec).unwrap();
    assert!(out_div.diagnostics.is_empty(), "{:?}", out_div.diagnostics);
    assert!(
        !out_div
            .scene.iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "$120.0M" && t.anchor == ChartTextAnchor::Middle)),
        "groupedHorizontalBars must not add 12% headroom"
    );
    let q47: Vec<_> = rec
        .queries
        .borrow()
        .iter()
        .filter(|(txt, _)| txt == "$47.0M")
        .cloned()
        .collect();
    assert_eq!(q47, vec![("$47.0M".to_owned(), true)]);
    assert_eq!(
        extract_clipped_bar_rects(&out_div.scene.primitives, out_div.scene.plot_box).len(),
        3,
        "zero bar must be omitted"
    );
    assert!(out_div.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t)
            if t.content == "$0.0M"
                && t.anchor == ChartTextAnchor::Start
                && t.baseline == ChartTextBaseline::CapCenter
    )));

    // 2. Explicit xLim clipping & exact-boundary Unclipped.
    let mut clipped = base_grouped_horizontal(
        &["R1", "R2"],
        vec![
            series("A", vec![-30.0, 50.0], None),
            series("B", vec![120.0, 80.0], None),
        ],
    );
    clipped.x_lim = Some((0.0, 100.0));
    let out_clip = render_grouped_horizontal_bars(&clipped, vp, &theme, &shaper).unwrap();
    assert!(
        out_clip.diagnostics.is_empty(),
        "{:?}",
        out_clip.diagnostics
    );
    assert_eq!(out_clip.scene.clip_state, ChartClipState::Clipped);
    assert_eq!(
        extract_clipped_bar_rects(&out_clip.scene.primitives, out_clip.scene.plot_box).len(),
        3,
        "wholly out-of-range -30 bar must be omitted"
    );

    let mut exact = base_grouped_horizontal(
        &["R1"],
        vec![series("A", vec![0.0], None), series("B", vec![100.0], None)],
    );
    exact.x_lim = Some((0.0, 100.0));
    let out_exact = render_grouped_horizontal_bars(&exact, vp, &theme, &shaper).unwrap();
    assert_eq!(out_exact.scene.clip_state, ChartClipState::Unclipped);

    // 2b. Isolated 0.0-baseline-only clipping: every bar lies strictly inside x_lim and marks is empty.
    let mut pos_base = base_grouped_horizontal(
        &["R1", "R2"],
        vec![
            series("A", vec![40.0, 55.0], None),
            series("B", vec![60.0, 80.0], None),
        ],
    );
    pos_base.x_lim = Some((20.0, 100.0));
    let out_pos_base = render_grouped_horizontal_bars(&pos_base, vp, &theme, &shaper).unwrap();
    assert!(
        out_pos_base.diagnostics.is_empty(),
        "{:?}",
        out_pos_base.diagnostics
    );
    assert_eq!(out_pos_base.scene.clip_state, ChartClipState::Clipped);

    let mut neg_base = base_grouped_horizontal(
        &["R1", "R2"],
        vec![
            series("A", vec![-80.0, -60.0], None),
            series("B", vec![-55.0, -40.0], None),
        ],
    );
    neg_base.x_lim = Some((-100.0, -20.0));
    let out_neg_base = render_grouped_horizontal_bars(&neg_base, vp, &theme, &shaper).unwrap();
    assert!(
        out_neg_base.diagnostics.is_empty(),
        "{:?}",
        out_neg_base.diagnostics
    );
    assert_eq!(out_neg_base.scene.clip_state, ChartClipState::Clipped);

    // 2c. Overlay marks on groupedHorizontalBars:
    //     (a) in-range referenceLine + callout expand auto-domain past max series value (60 -> 120).
    let ref_color = rgb(220, 38, 38);
    let co_color = rgb(16, 185, 129);
    let mut with_marks = base_grouped_horizontal(
        &["R1", "R2"],
        vec![
            series("A", vec![30.0, 45.0], None),
            series("B", vec![50.0, 60.0], None),
        ],
    );
    with_marks.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 120.0,
            label: Some("Goal".to_owned()),
            label_placement: None,
            color: Some(ref_color),
            line_style: None,
        }),
        ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 60.0,
            text: "TopRow".to_owned(),
            color: Some(co_color),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }),
    ];
    let out_marks = render_grouped_horizontal_bars(&with_marks, vp, &theme, &shaper).unwrap();
    assert!(
        out_marks.diagnostics.is_empty(),
        "{:?}",
        out_marks.diagnostics
    );
    assert_eq!(out_marks.scene.clip_state, ChartClipState::Unclipped);
    assert!(
        out_marks.scene.iter_leaves().any(|p| matches!(
            p,
            ChartPrimitive::Text(t) if t.content == "125" && t.anchor == ChartTextAnchor::Middle
        )),
        "expected auto-domain X tick expanded past 120 (snapped to 125) by referenceLine mark"
    );
    let m_clipped =
        clipped_children_for_plot(&out_marks.scene.primitives, out_marks.scene.plot_box);
    assert!(m_clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Line { start, end, stroke }
            if stroke.color == ref_color && (start.x.get() - end.x.get()).abs() < 1e-3
    )));
    assert!(
        iter_unclipped_leaves(&out_marks.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Circle { fill, .. } if *fill == Some(co_color)
        ))
    );
    assert!(
        out_marks
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Goal"))
    );
    assert!(
        out_marks
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "TopRow"))
    );

    //     (b) out-of-range mark with all series strictly inside explicit xLim containing 0.0 -> Clipped + omitted.
    let mut mark_only_clip = base_grouped_horizontal(
        &["R1", "R2"],
        vec![
            series("A", vec![20.0, 40.0], None),
            series("B", vec![30.0, 50.0], None),
        ],
    );
    mark_only_clip.x_lim = Some((0.0, 100.0));
    mark_only_clip.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 150.0,
            label: Some("OorRef".to_owned()),
            label_placement: None,
            color: Some(ref_color),
            line_style: None,
        }),
        ChartMark::Callout(CalloutMark {
            category_index: 0,
            value: -15.0,
            text: "OorCallout".to_owned(),
            color: Some(co_color),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }),
    ];
    let out_mclip = render_grouped_horizontal_bars(&mark_only_clip, vp, &theme, &shaper).unwrap();
    assert!(
        out_mclip.diagnostics.is_empty(),
        "{:?}",
        out_mclip.diagnostics
    );
    assert_eq!(out_mclip.scene.clip_state, ChartClipState::Clipped);
    assert!(
        !out_mclip
            .scene.iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "OorRef" || t.content == "OorCallout"))
    );

    //     (c) out-of-bounds callout category_index -> Err(ChartError::InvalidInput { field: "marks", .. }).
    let mut bad_mark = base_grouped_horizontal(&["R1"], vec![series("A", vec![10.0], None)]);
    bad_mark.marks = vec![ChartMark::Callout(CalloutMark {
        category_index: 1,
        value: 10.0,
        text: "BadIdx".to_owned(),
        color: None,
        style: crate::spec::CalloutStyle::Card,
        leader_style: crate::spec::CalloutLeaderStyle::Straight,
        pointer: crate::spec::CalloutPointer::None,
    })];
    assert!(matches!(
        render_grouped_horizontal_bars(&bad_mark, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));

    // 3. CHART_TOO_SMALL forwards deduplicated pre-measured value-label MISSING_GLYPH in
    //    category-major / series-inner emission order under both auto-domain and explicit xLim.
    struct GroupedValueMissingMeasurer<'a>(&'a dyn crate::text::FontMeasurer);
    impl crate::text::FontMeasurer for GroupedValueMissingMeasurer<'_> {
        fn measure_text(
            &self,
            text: &str,
            style: &crate::text::TextMeasureStyle<'_>,
        ) -> crate::text::MeasuredText {
            let mut m = self.0.measure_text(text, style);
            if style.weight == 500 && style.tnum {
                let cp = match text {
                    "11" => Some('\u{E011}'), // (c=0, s=0)
                    "22" => Some('\u{E012}'), // (c=0, s=1)
                    "33" => Some('\u{E013}'), // (c=1, s=0)
                    "44" => Some('\u{E011}'), // duplicate of (c=0, s=0)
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
        fn cap_height_pt(&self, style: &crate::text::TextMeasureStyle<'_>) -> crate::geometry::Pt {
            self.0.cap_height_pt(style)
        }
    }
    let tiny_vp = ChartViewport::new(pt(90.0), pt(60.0)).unwrap();
    let measurer = GroupedValueMissingMeasurer(&shaper);
    for x_lim in [None, Some((0.0, 40.0))] {
        let mut unmapped = base_grouped_horizontal(
            &["A", "B"],
            vec![
                series("S1", vec![11.0, 33.0], None),
                series("S2", vec![22.0, 44.0], None),
            ],
        );
        unmapped.x_lim = x_lim;
        let out_tiny =
            render_grouped_horizontal_bars(&unmapped, tiny_vp, &theme, &measurer).unwrap();
        assert!(out_tiny.scene.primitives.is_empty());
        assert_eq!(out_tiny.scene.clip_state, ChartClipState::Unclipped);
        assert!(
            out_tiny
                .diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::ChartTooSmall && d.severity == Severity::Error)
        );
        let mg = out_tiny
            .diagnostics
            .iter()
            .find(|d| d.code == DiagnosticCode::MissingGlyph)
            .expect("expected pre-measured value-label MISSING_GLYPH under CHART_TOO_SMALL");
        let p1 = mg.message.find("U+E011").expect("U+E011");
        let p2 = mg.message.find("U+E012").expect("U+E012");
        let p3 = mg.message.find("U+E013").expect("U+E013");
        assert!(
            p1 < p2 && p2 < p3,
            "expected category-major emission order (c0s0, c0s1, c1s0) in `{}`",
            mg.message
        );
        assert_eq!(mg.message.matches("U+E011").count(), 1);
    }

    // 4. Direct Rust errors.
    let empty_series = base_grouped_horizontal(&["A"], Vec::new());
    assert!(matches!(
        render_grouped_horizontal_bars(&empty_series, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let bad_len = base_grouped_horizontal(&["A", "B"], vec![series("S", vec![1.0], None)]);
    assert!(matches!(
        render_grouped_horizontal_bars(&bad_len, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let bad_xlim = GroupedHorizontalBarsInput {
        x_lim: Some((50.0, 10.0)),
        ..base_grouped_horizontal(&["A"], vec![series("S", vec![1.0], None)])
    };
    assert!(matches!(
        render_grouped_horizontal_bars(&bad_xlim, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "explicit_lim",
            ..
        })
    ));
}
