use super::{
    bundled_latin_fonts, clipped_children_for_plot, iter_unclipped_leaves, pt, rgb, sample_theme,
};
use crate::charts::{
    BandScale, BarSeriesInput, CalloutMark, CartesianFrameSpec, ChartClipState, ChartError,
    ChartLegendLoc, ChartMark, ChartOrientation, ChartPrimitive, ChartRenderSpec, ChartTextAnchor,
    ChartTextBaseline, ChartViewport, GROUPED_BARS_BAND_PADDING, GROUPED_BARS_INNER_FILL_RATIO,
    GroupedBarsInput, LinearScale, ReferenceLineMark, ValueDomainMode, render_chart,
    render_grouped_bars, solve_plot_box,
};
use crate::diagnostic::DiagnosticCode;
use crate::format::ValueFormatSpec;
use crate::geometry::Pt;
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, TextShaper};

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
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![30.0, 42.0, 55.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S3".to_owned(),
                values: vec![20.0, 35.0, 48.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S4".to_owned(),
                values: vec![15.0, 28.0, 38.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
    let legend_swatches: Vec<(f32, Rgba)> = iter_unclipped_leaves(&out_direct.scene.primitives)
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
        .iter_leaves()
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
    assert!(out_bottom.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "S1" && t.position.y.get() > plot_bottom
    )));

    let mut corner_spec = spec.clone();
    corner_spec.legend_loc = Some(ChartLegendLoc::UpperRight);
    let out_corner = render_grouped_bars(&corner_spec, vp, &theme, &shaper).unwrap();
    assert!(iter_unclipped_leaves(&out_corner.scene.primitives).any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill: Some(f), stroke: Some(_), .. } if *f == theme.legend_card_fill
    )));

    let mut none_spec = spec.clone();
    none_spec.legend_loc = Some(ChartLegendLoc::None);
    let out_none = render_grouped_bars(&none_spec, vp, &theme, &shaper).unwrap();
    assert!(!out_none.scene.iter_leaves().any(|p| matches!(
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
            value_labels: None,
        }],
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
    assert!(out_k1.scene.iter_leaves().any(|p| matches!(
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "Neg".to_owned(),
                values: vec![-25.0, -0.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-50.0, 50.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
        .iter_leaves()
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![0.0, 0.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
        .iter_leaves()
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
            value_labels: None,
        }],
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
            value_labels: None,
        })
        .collect();
    let dense = GroupedBarsInput {
        categories: dense_cats,
        series: dense_series,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "Down".to_owned(),
                values: vec![-100.0, -40.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: if show_values {
            crate::charts::ValueLabelMode::Outside
        } else {
            crate::charts::ValueLabelMode::None
        },
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
            .iter_leaves()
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
        .iter_leaves()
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
        .iter_leaves()
        .filter(|p| matches!(p, ChartPrimitive::Text(t) if t.weight == 500 && t.tnum))
        .count();
    assert_eq!(hidden_value_labels, 0);

    // Compact viewport uses exact `typography.compact.value_size` and 2.5pt gap.
    let compact_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();
    let out_compact = render_grouped_bars(&make(true), compact_vp, &theme, &shaper).unwrap();
    let compact_labels: Vec<&crate::charts::ChartText> = out_compact
        .scene
        .iter_leaves()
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "Below".to_owned(),
                values: vec![30.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Edge".to_owned(),
                values: vec![50.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Mid".to_owned(),
                values: vec![75.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Over".to_owned(),
                values: vec![120.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((50.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ps = render_grouped_bars(&pos_shift, vp, &theme, &shaper).unwrap();
    assert_eq!(out_ps.scene.clip_state, ChartClipState::Clipped);
    let ps_children = clipped_children_for_plot(&out_ps.scene.primitives, out_ps.scene.plot_box);
    assert_eq!(ps_children.len(), 2, "only 75 and 120 should draw Rects");
    let plot_top = f64::from(out_ps.scene.plot_box.y().get());
    let plot_h = f64::from(out_ps.scene.plot_box.height().get());
    let plot_bot = plot_top + plot_h;
    let clip_pad = plot_h.min(1.0);
    for &child in &ps_children {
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
        .iter_leaves()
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
    pos_shift_hidden.value_label_mode = crate::charts::ValueLabelMode::None;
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
            secondary_axis: None,
            forecast_start: None,
            forecast_tick_color: None,
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            top_pad: expected_top_pad,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
            chrome: crate::charts::CartesianChrome::default(),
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "Mid".to_owned(),
                values: vec![-75.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-100.0, -50.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let mut neg_shift_hidden = neg_shift.clone();
    neg_shift_hidden.value_label_mode = crate::charts::ValueLabelMode::None;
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
            value_labels: None,
        }],
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![-22.0, 44.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}#").unwrap()),
        y_lim: Some((-50.0, 50.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
            value_labels: None,
        }],
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
                    value_labels: None,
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
                    value_labels: None,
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
                    value_labels: None,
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
                    value_labels: None,
                }],
                value_label_mode: crate::charts::ValueLabelMode::Outside,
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
                    style: crate::spec::CalloutStyle::Card,
                    leader_style: crate::spec::CalloutLeaderStyle::Straight,
                    pointer: crate::spec::CalloutPointer::None,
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![15.0, 25.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 120.0,
                label: Some("Target".to_owned()),
                label_placement: None,
                color: None,
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 180.0,
                text: "Stretch".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_md = render_grouped_bars(&mark_domain, vp, &theme, &shaper).unwrap();
    let max_tick = out_md
        .scene
        .iter_leaves()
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![20.0, 20.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: if show_values {
            crate::charts::ValueLabelMode::Outside
        } else {
            crate::charts::ValueLabelMode::None
        },
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 53.0,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![0.0, 95.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 120.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("Midpoint Barrier".to_owned()),
                label_placement: None,
                color: None,
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 80.0,
                text: "Peak Callout".to_owned(),
                color: Some(rgb(217, 119, 6)),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_obs = render_grouped_bars(&obstacle_spec, vp, &theme, &shaper).unwrap();
    assert!(out_obs.diagnostics.is_empty(), "{:?}", out_obs.diagnostics);
    let ref_lbl = out_obs
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Midpoint Barrier" => Some(t),
            _ => None,
        })
        .expect("expected Midpoint Barrier label");
    assert_eq!(ref_lbl.anchor, ChartTextAnchor::Start);
    assert!(out_obs.scene.iter_leaves().any(|p| matches!(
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
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![12345.0, 12345.0, 12345.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S3".to_owned(),
                values: vec![12345.0, 12345.0, 12345.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S4".to_owned(),
                values: vec![12345.0, 12345.0, 12345.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
    crowded_off.value_label_mode = crate::charts::ValueLabelMode::None;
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
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 5000.0,
            label: Some("Line Beta Long Label".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 5000.0,
            label: Some("Line Gamma Long Label".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 5000.0,
            label: Some("Line Delta Long Label".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 5000.0,
            label: Some("Line Epsilon Long Label".to_owned()),
            label_placement: None,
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
            value_labels: None,
        }],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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

#[test]
fn polish_scenario_2_grouped_bars_zero_boundary_and_normal_parity() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    let all_neg = GroupedBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![-100.0, -50.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![-80.0, 0.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_neg = render_grouped_bars(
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
        "all-non-positive groupedBars collided: {:?}",
        out_neg.diagnostics
    );

    // Normal positive auto-domain preserves exact plot_box parity (top_pad = bottom_pad = 0pt).
    let pos = GroupedBarsInput {
        series: vec![BarSeriesInput {
            name: "S1".to_owned(),
            values: vec![25.0, 75.0],
            color: None,
            value_labels: None,
        }],
        ..all_neg
    };
    let pos_hidden = GroupedBarsInput {
        value_label_mode: crate::charts::ValueLabelMode::None,
        ..pos.clone()
    };
    let vp_std = ChartViewport::new(pt(400.0), pt(240.0)).unwrap();
    let out_pos = render_grouped_bars(&pos, vp_std, &theme, &shaper).unwrap();
    let out_pos_hidden = render_grouped_bars(&pos_hidden, vp_std, &theme, &shaper).unwrap();
    assert_eq!(
        out_pos.scene.plot_box.y(),
        out_pos_hidden.scene.plot_box.y()
    );
    assert_eq!(
        out_pos.scene.plot_box.height(),
        out_pos_hidden.scene.plot_box.height()
    );
}

#[test]
fn grouped_bars_value_labels_overlapping_adjacent_taller_bars_emit_collision() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(255.0), pt(185.0)).unwrap();

    // Narrow 2-column A4 slot (~255pt wide): 4-digit comma-formatted value labels ("1,094",
    // "1,181", ...) centered above shorter grouped bars clear adjacent labels vertically
    // (0 label-vs-label pairs) yet physically overlap the adjacent taller bars.
    let overlapping = GroupedBarsInput {
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Series A".to_owned(),
                values: vec![980.0, 1094.0, 1181.0, 1320.0, 1450.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Series B".to_owned(),
                values: vec![1850.0, 2150.0, 2480.0, 2790.0, 3100.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:,.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out = render_grouped_bars(&overlapping, vp, &theme, &shaper).unwrap();
    let diag = out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION when value labels overlap adjacent taller bars");
    assert_eq!(
        diag.message,
        "chart value labels overlap (4 labels overlapping bars [\"1,094\", \"1,181\", \"1,320\", +1 more])"
    );

    // Same data in a wide slot clears adjacent bars with zero diagnostics.
    let wide_vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
    let out_wide = render_grouped_bars(&overlapping, wide_vp, &theme, &shaper).unwrap();
    assert!(
        out_wide.diagnostics.is_empty(),
        "expected wide slot to clear adjacent bars cleanly, got {:?}",
        out_wide.diagnostics
    );

    // Disabling `show_values` clears the diagnostic on the narrow slot.
    let hidden = GroupedBarsInput {
        value_label_mode: crate::charts::ValueLabelMode::None,
        ..overlapping.clone()
    };
    let out_hidden = render_grouped_bars(&hidden, vp, &theme, &shaper).unwrap();
    assert!(
        out_hidden.diagnostics.is_empty(),
        "expected show_values=false to clear bar-overlap collision, got {:?}",
        out_hidden.diagnostics
    );

    // 3-series sandwich (shorter middle bar flanked by two taller bars): each middle label
    // overlaps BOTH left and right bars, yet counts once per colliding label (4 labels, not 8).
    let sandwich = GroupedBarsInput {
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Series A".to_owned(),
                values: vec![2850.0, 3100.0, 2940.0, 3250.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Series B".to_owned(),
                values: vec![1094.0, 1181.0, 1220.0, 1150.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Series C".to_owned(),
                values: vec![2400.0, 2650.0, 2780.0, 2900.0],
                color: None,
                value_labels: None,
            },
        ],
        ..overlapping.clone()
    };
    let out_sandwich = render_grouped_bars(&sandwich, vp, &theme, &shaper).unwrap();
    let sandwich_diag = out_sandwich
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on 3-series sandwich");
    assert_eq!(
        sandwich_diag.message,
        "chart value labels overlap (4 labels overlapping bars [\"1,094\", \"1,181\", \"1,220\", +1 more])"
    );

    // Negative shorter bar (`Below` label) next to deeper negative bar also triggers collision.
    let neg_overlap = GroupedBarsInput {
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Series A".to_owned(),
                values: vec![-980.0, -1094.0, -1181.0, -1320.0, -1450.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Series B".to_owned(),
                values: vec![-1850.0, -2150.0, -2480.0, -2790.0, -3100.0],
                color: None,
                value_labels: None,
            },
        ],
        ..overlapping
    };
    let out_neg = render_grouped_bars(&neg_overlap, vp, &theme, &shaper).unwrap();
    let neg_diag = out_neg
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on negative shorter-vs-deeper grouped bars");
    assert!(
        neg_diag.message.contains("labels overlapping bars"),
        "expected bar-overlap reason on negative grouped bars, got `{}`",
        neg_diag.message
    );

    // Zero-value bar (omitted rect, empty own_rects) with formatted label overlapping adjacent
    // positive bar also triggers `overlapping bars`.
    let zero_vs_tall = GroupedBarsInput {
        categories: ["A", "B", "C", "D", "E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Zero".to_owned(),
                values: vec![0.0; 5],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Tall".to_owned(),
                values: vec![2000.0; 5],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.2f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_zero_tall = render_grouped_bars(&zero_vs_tall, vp, &theme, &shaper).unwrap();
    let zt_diag = out_zero_tall
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION when $0.00 label overlaps adjacent tall bar");
    assert!(
        zt_diag.message.contains("labels overlapping bars"),
        "expected bar-overlap reason for zero-bar label, got `{}`",
        zt_diag.message
    );
}
