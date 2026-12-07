use super::{
    bundled_latin_fonts, clipped_children_for_plot, measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::marks::{Aabb, Segment2D, segment_intersects_aabb};
use crate::charts::{
    BandScale, BarSeriesInput, CalloutMark, ChartClipState, ChartError, ChartLegendLoc, ChartMark,
    ChartPrimitive, ChartRenderSpec, ChartTextAnchor, ChartTextBaseline, ChartViewport,
    LinearScale, ReferenceLineMark, STACKED_TIMELINE_BARS_BAND_PADDING, StackedTimelineBarsInput,
    render_chart, render_stacked_timeline_bars,
};
use crate::diagnostic::DiagnosticCode;
use crate::format::ValueFormatSpec;
use crate::geometry::{Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, TextShaper};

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
        label_placement: None,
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
                label_placement: None,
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

    // Callout leader (unclipped) must not intersect the `"60"` total label AABB.
    let (leader_start, leader_end) = out_marks
        .scene
        .primitives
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
            label_placement: None,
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
                    label_placement: None,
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
fn polish_scenario_2_stacked_timeline_bars_zero_boundary_and_normal_parity() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    let all_neg = StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![-60.0, -30.0, 0.0],
                color: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![-40.0, -20.0, 0.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_neg = render_stacked_timeline_bars(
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
        "all-non-positive stackedTimelineBars collided: {:?}",
        out_neg.diagnostics
    );

    // Normal positive auto-domain preserves exact plot_box parity (top_pad = bottom_pad = 0pt).
    let pos = StackedTimelineBarsInput {
        series: vec![BarSeriesInput {
            name: "A".to_owned(),
            values: vec![30.0, 60.0, 90.0],
            color: None,
        }],
        ..all_neg
    };
    let pos_hidden = StackedTimelineBarsInput {
        show_totals: false,
        ..pos.clone()
    };
    let vp_std = ChartViewport::new(pt(400.0), pt(240.0)).unwrap();
    assert_eq!(
        render_stacked_timeline_bars(&pos, vp_std, &theme, &shaper)
            .unwrap()
            .scene
            .plot_box,
        render_stacked_timeline_bars(&pos_hidden, vp_std, &theme, &shaper)
            .unwrap()
            .scene
            .plot_box
    );
}
