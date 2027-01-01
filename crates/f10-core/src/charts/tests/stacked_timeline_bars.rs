use super::{
    bundled_latin_fonts, clipped_children_for_plot, iter_unclipped_leaves, measure_chart_text_aabb,
    pt, rgb, sample_theme,
};
use crate::charts::marks::{Aabb, Segment2D, segment_intersects_aabb};
use crate::charts::{
    BandScale, BarSeriesInput, CalloutMark, ChartClipState, ChartError, ChartLegendLoc, ChartMark,
    ChartMarkerShape, ChartPrimitive, ChartRenderSpec, ChartTextAnchor, ChartTextBaseline,
    ChartViewport, LineOverlayAxis, LineOverlayMark, LinearScale, PointMarkerMark,
    ReferenceLineMark, STACKED_TIMELINE_BARS_BAND_PADDING, SegmentLabelMode, SeriesMarker,
    StackedTimelineBarsInput, render_chart, render_stacked_timeline_bars,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["FY22".to_owned(), "FY23".to_owned(), "FY24".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![40.0, 50.0, 60.0],
                color: Some(explicit_color),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![20.0, 25.0, 30.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Services".to_owned(),
                values: vec![10.0, 15.0, 20.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        .iter_leaves()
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
    let legend_box_swatches: Vec<Rgba> = iter_unclipped_leaves(&out_direct.scene.primitives)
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
        .iter_leaves()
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
        value_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["C0", "C1", "C2", "C3", "C4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "S0".to_owned(),
                values: vec![30.0, 10.0, 0.0, 0.0, 15.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![-10.0, -40.0, -15.0, 0.0, 0.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![20.0, 0.0, -25.0, 0.0, 25.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-50.0, 60.0)),
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        for &p in &children {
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
        .iter_leaves()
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["FY22", "FY23", "FY24E", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "NA".to_owned(),
                values: vec![30.0, 35.0, 42.0, 50.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "EMEA".to_owned(),
                values: vec![20.0, 22.0, 28.0, 34.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: Some(2),
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();
    let out = render_stacked_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    // Background forecastZoneFill rect covers categories 2..4 (right half of plotBox).
    let zone_rect = iter_unclipped_leaves(&out.scene.primitives)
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
        .iter_leaves()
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Pos".to_owned(), "Neg".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![60.0, -40.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![40.0, -60.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_totals,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };

    let out_with = render_stacked_timeline_bars(&make(true), vp, &theme, &shaper).unwrap();
    let out_without = render_stacked_timeline_bars(&make(false), vp, &theme, &shaper).unwrap();

    let total_count = |out: &crate::charts::ChartOutput| {
        out.scene
            .iter_leaves()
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
            .iter_leaves()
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![20.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![40.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 60.0)),
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S0".to_owned(),
                values: vec![20.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![30.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![30.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 40.0)),
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Pos".to_owned(),
                values: vec![1.0e308],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Neg".to_owned(),
                values: vec![-1.0e308],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-50.0, 50.0)),
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![15.0, 20.0, 25.0, 40.0, 45.0, 55.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Add".to_owned(),
                values: vec![5.0, 10.0, 15.0, 20.0, 30.0, 35.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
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
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
            .iter_leaves()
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
    let (leader_start, leader_end) = iter_unclipped_leaves(&out_marks.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == callout_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");
    let total_60 = out_marks
        .scene
        .iter_leaves()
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
        style: crate::spec::CalloutStyle::Card,
        leader_style: crate::spec::CalloutLeaderStyle::Straight,
        pointer: crate::spec::CalloutPointer::None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Base".to_owned(),
                values: vec![0.0, 50.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Top".to_owned(),
                values: vec![0.0, 50.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 120.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: Some("Midpoint Barrier".to_owned()),
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        .iter_leaves()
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["A", "B", "C", "D", "E", "F", "G", "H"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![100_000.0; 8],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![23_456.0; 8],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.2f}").unwrap()),
        y_lim: None,
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![BarSeriesInput {
            name: "S1".to_owned(),
            values: vec![20.0, 30.0],
            color: None,
            value_labels: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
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
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![BarSeriesInput {
            name: "Big".to_owned(),
            values: vec![1.7e308],
            color: None,
            value_labels: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    assert!(matches!(
        render_stacked_timeline_bars(&headroom_overflow, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let span_overflow = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Pos".to_owned(),
                values: vec![1.0e308],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Neg".to_owned(),
                values: vec![-1.0e308],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![1.0e20],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Absorbed".to_owned(),
                values: vec![1.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![5.0e19],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 2.0e20)),
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![1.0e20],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Tiny".to_owned(),
                values: vec![1.0e11],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 2.0e20)),
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Sliver".to_owned(),
                values: vec![1.0e-10],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Neg".to_owned(),
                values: vec![-100.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((-100.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![100.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Mid".to_owned(),
                values: vec![1.0e-10],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![50.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 200.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![100.0 - 1.0e-10],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![50.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![-60.0, -30.0, 0.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![-40.0, -20.0, 0.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: true,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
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
            value_labels: None,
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

#[test]
fn stacked_timeline_bars_scenario_8_segment_labels_fit_line_overlay_callout_and_totals() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let dark_fill = rgb(30, 58, 138);
    let light_fill = rgb(250, 204, 21);

    // 1. Wide segments (dark & light), narrow sliver, zero, dense-column (`1.5pt <= margin_x < 2.5pt`),
    //    and `lineOverlay` with:
    //    - polyline-only crossing over wide segment (cat 0, bot=50 -> center 25) and dense-column segment
    //    - marker landing directly on wide segment's center (cat 1, bot=50 -> center 25)
    //    - marker sitting `0.1..0.75pt` vertically from a segment label with a sloped polyline crossing (cat 2)
    let vp_wide = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let base_fit = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![50.0, 50.0, 50.0],
                color: Some(dark_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![40.0, 4.0, 40.0], // Q2 Cloud=4 is narrow sliver -> omitted
                color: Some(light_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Zero".to_owned(),
                values: vec![0.0, 0.0, 0.0],
                color: Some(rgb(16, 185, 129)),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_plain = render_stacked_timeline_bars(&base_fit, vp_wide, &theme, &shaper).unwrap();
    assert!(
        out_plain.diagnostics.is_empty(),
        "{:?}",
        out_plain.diagnostics
    );

    // Extract emitted segment texts (excluding axis ticks which sit outside plot_box).
    let plot_plain = out_plain.scene.plot_box;
    let plain_seg_texts: Vec<_> = out_plain
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.anchor == ChartTextAnchor::Middle
                    && t.baseline == ChartTextBaseline::CapCenter
                    && t.weight == 500
                    && t.tnum
                    && t.position.y.get() > plot_plain.y().get()
                    && t.position.y.get() < plot_plain.bottom().unwrap().get() =>
            {
                Some(t)
            }
            _ => None,
        })
        .collect();
    // 5 wide segments emit labels (Q1: 50, 40; Q2: 50; Q3: 50, 40); Q2's sliver "4" and all zeros omit.
    assert_eq!(plain_seg_texts.len(), 5);
    assert!(
        plain_seg_texts
            .iter()
            .all(|t| t.content != "4" && t.content != "0")
    );
    // Dark fill uses light halo text; light fill uses dark ink text.
    for txt in &plain_seg_texts {
        if txt.content == "50" {
            assert_eq!(txt.color, theme.marker_halo_color);
        } else if txt.content == "40" {
            assert_eq!(txt.color, theme.label_color);
        }
    }

    // Compute exact vertical geometry of Q3's bottom segment label ("50") so we can place a
    // `lineOverlay` marker `0.4pt` vertically above that label's top edge (strictly inside
    // `0.1..0.75pt`, so unpadded marker misses the text AABB while `pad_y = 0.75pt` catches it!).
    let y_scale =
        LinearScale::new((0.0, 100.0), (plot_plain.bottom().unwrap(), plot_plain.y())).unwrap();
    let q3_seg_txt = plain_seg_texts
        .iter()
        .find(|t| {
            t.content == "50"
                && t.position.x.get() > plot_plain.x().get() + plot_plain.width().get() * 0.65
        })
        .expect("expected Q3 50 label");
    let q3_label_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        q3_seg_txt,
    ));
    let marker_r = crate::charts::multi_scenario_lines::series::marker_obstacle_extent(
        ChartMarkerShape::Circle,
        crate::charts::multi_scenario_lines::series::line_marker_radius_pt(false),
    );
    // Desired marker center y: marker bottom edge sits 0.4pt above `q3_label_aabb.top` ->
    // `cy = q3_label_aabb.top - 0.4 - marker_r`. Convert `cy` back to data value in `[0, 100]`.
    let desired_cy = q3_label_aabb.top - 0.4 - marker_r;
    let plot_top_f = f64::from(plot_plain.y().get());
    let plot_bot_f = f64::from(plot_plain.bottom().unwrap().get());
    let near_marker_val = 100.0 * (plot_bot_f - desired_cy) / (plot_bot_f - plot_top_f);
    let actual_cy = f64::from(y_scale.map(near_marker_val).unwrap().get());
    let gap_to_label = q3_label_aabb.top - (actual_cy + marker_r);
    assert!(
        gap_to_label > 0.1 && gap_to_label < 0.75,
        "expected marker-to-label gap in (0.1, 0.75)pt, got {gap_to_label}"
    );

    // 2. Combined `lineOverlay` test:
    //    - cat 0: no marker (None -> polyline spans cat 1..cat 2? Better: 4 categories so cat 1 has
    //      polyline-only crossing without a marker, cat 0 & cat 2 have markers!)
    let with_overlay = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec![
            "Q1".to_owned(),
            "Q2".to_owned(),
            "Q3".to_owned(),
            "Q4".to_owned(),
        ],
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![50.0, 50.0, 50.0, 50.0],
                color: Some(dark_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![40.0, 40.0, 40.0, 40.0],
                color: Some(light_fill),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            // Overlay 0 (with markers):
            // - Q1: marker right on Core center (25.0) -> omits Q1 "50".
            // - Q2: None (no marker on Q2 Core).
            // - Q3: marker sitting ~0.4pt above Core label top edge with sloped polyline down to Q4 (10.0) -> omits Q3 "50" via pad_y expansion!
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(25.0), None, Some(near_marker_val), Some(10.0)],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: Some(rgb(220, 38, 38)),
                line_style: None,
                marker: SeriesMarker::Circle,
                show_values: false,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
            // Overlay 1 (polyline-only, marker: None): crosses Q2 Core center (25.0) -> emits Q2 "50"
            // WITH `calloutFill` backdrop + contrast re-gating!
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![None, Some(25.0), Some(80.0), None],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: Some(rgb(16, 185, 129)),
                line_style: None,
                marker: SeriesMarker::None,
                show_values: false,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_ov = render_stacked_timeline_bars(&with_overlay, vp_wide, &theme, &shaper).unwrap();
    assert!(
        out_ov.diagnostics.is_empty(),
        "marker-occluded and pad_y-occluded segment labels must omit cleanly without collision: {:?}",
        out_ov.diagnostics
    );
    let band_ov = BandScale::new(
        &with_overlay.categories,
        (
            out_ov.scene.plot_box.x(),
            out_ov.scene.plot_box.right().unwrap(),
        ),
        STACKED_TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let core_labels_by_cat: Vec<usize> = out_ov
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "50"
                    && t.anchor == ChartTextAnchor::Middle
                    && t.baseline == ChartTextBaseline::CapCenter
                    && t.weight == 500 =>
            {
                (0..4)
                    .find(|&c| (t.position.x.get() - band_ov.center(c).unwrap().get()).abs() < 1.0)
            }
            _ => None,
        })
        .collect();
    assert!(
        !core_labels_by_cat.contains(&0),
        "Q1 center-of-segment marker must omit Q1 '50'"
    );
    assert!(
        core_labels_by_cat.contains(&1),
        "Q2 polyline-only crossing must retain Q2 '50' with backdrop"
    );
    assert!(
        !core_labels_by_cat.contains(&2),
        "Q3 marker within 0.1..0.75pt vertically must omit Q3 '50' via pad_y expansion"
    );
    // Q2 "50" was originally white on dark navy; polyline crossing adds `calloutFill` backdrop
    // and contrast re-gates text to dark `theme.label_color`.
    let q2_cx = band_ov.center(1).unwrap().get();
    let q2_core_txt = out_ov
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "50"
                    && t.weight == 500
                    && (t.position.x.get() - q2_cx).abs() < 1.0 =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected Q2 '50' label");
    assert_eq!(q2_core_txt.color, theme.label_color);
    let q2_backdrop = iter_unclipped_leaves(&out_ov.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(fill),
                stroke: None,
                ..
            } if *fill == theme.callout_fill
                && rect.x().get() < q2_cx
                && rect.right().unwrap().get() > q2_cx =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .expect("expected calloutFill backdrop pill behind polyline-crossed Q2 '50'");
    let q2_bar_l = band_ov.start(1).unwrap().get();
    let q2_bar_r = q2_bar_l + band_ov.band_width().get();
    assert!(
        q2_backdrop.x().get() >= q2_bar_l - 1e-4
            && q2_backdrop.right().unwrap().get() <= q2_bar_r + 1e-4,
        "backdrop [{}, {}] must stay within bar [{q2_bar_l}, {q2_bar_r}]",
        q2_backdrop.x().get(),
        q2_backdrop.right().unwrap().get()
    );

    // 3. Dense/narrow-column test (`1.5pt <= margin_x < 2.5pt`): `lineOverlay` polyline crossing
    //    clamps `calloutFill` backdrop horizontally inside `[seg.left, seg.right]` (zero bar-edge overhang).
    let dense_cats: Vec<String> = (1..=12).map(|i| format!("C{i}")).collect();
    let dense_ov_vals = vec![Some(25.0); 12];
    let dense_spec = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: dense_cats,
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![50.0; 12],
                color: Some(dark_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![50.0; 12],
                color: Some(light_fill),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}%").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: dense_ov_vals,
            axis: LineOverlayAxis::Primary,
            label: None,
            color: Some(rgb(220, 38, 38)),
            line_style: None,
            marker: SeriesMarker::None,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    // Tune viewport width so bar_width yields `1.5pt <= margin_x < 2.5pt` for "50%".
    let text_50_w = {
        let style = TextMeasureStyle {
            families: &["Instrument Sans"],
            size: theme.typography.regular.value_size,
            weight: 500,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        f64::from(shaper.measure_text("50%", &style).width.get())
    };
    let target_bar_w = text_50_w + 3.8; // margin_x ≈ 1.9pt in `[1.5, 2.5)`
    // With band_padding=0.34, plot_w ≈ (12 + 0.34) * (target_bar_w / 0.66) + ~40pt left/right chrome.
    let target_vp_w = ((12.34 * target_bar_w / 0.66) + 38.0).max(305.0) as f32;
    let vp_dense = ChartViewport::new(pt(target_vp_w), pt(220.0)).unwrap();
    let out_dense = render_stacked_timeline_bars(&dense_spec, vp_dense, &theme, &shaper).unwrap();
    assert!(
        out_dense.diagnostics.is_empty(),
        "{:?}",
        out_dense.diagnostics
    );
    let band_dense = BandScale::new(
        &dense_spec.categories,
        (
            out_dense.scene.plot_box.x(),
            out_dense.scene.plot_box.right().unwrap(),
        ),
        STACKED_TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let dense_bar_w = f64::from(band_dense.band_width().get());
    let dense_margin_x = 0.5 * (dense_bar_w - text_50_w);
    assert!(
        (1.5..2.5).contains(&dense_margin_x),
        "expected dense margin_x in [1.5, 2.5), got {dense_margin_x} (bar_w={dense_bar_w}, text_w={text_50_w})"
    );
    let dense_backdrops: Vec<Rect> = iter_unclipped_leaves(&out_dense.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(fill),
                stroke: None,
                ..
            } if *fill == theme.callout_fill => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(dense_backdrops.len(), 12);
    for (c_idx, rect) in dense_backdrops.iter().enumerate() {
        let seg_l = f64::from(band_dense.start(c_idx).unwrap().get());
        let seg_r = seg_l + dense_bar_w;
        let b_l = f64::from(rect.x().get());
        let b_r = b_l + f64::from(rect.width().get());
        assert!(
            b_l >= seg_l - 1e-4 && b_r <= seg_r + 1e-4,
            "dense col {c_idx}: backdrop [{b_l}, {b_r}] overhung bar [{seg_l}, {seg_r}]"
        );
    }

    // 4. Tight top-segment endpoint `callout` (`showTotals: false`, `inset_y < dot_r`):
    //    Top segment height ~13.6pt fits text with `1.5pt <= top_margin < 2.875pt (dot_r)`,
    //    so the callout dot at the top edge omits that top segment's `"fit"` label cleanly
    //    without `CHART_LABEL_COLLISION`.
    let tight_top_spec = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Base".to_owned(),
                values: vec![50.0, 50.0, 50.0],
                color: Some(dark_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Top".to_owned(),
                values: vec![8.5, 8.5, 8.5], // at plot_h ≈ 160pt, 8.5% ≈ 13.6pt -> 1.5pt <= top_margin < 2.875pt
                color: Some(light_fill),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let vp_tight = ChartViewport::new(pt(360.0), pt(195.0)).unwrap();
    let out_tight_plain =
        render_stacked_timeline_bars(&tight_top_spec, vp_tight, &theme, &shaper).unwrap();
    assert!(out_tight_plain.diagnostics.is_empty());
    let top_labels_plain: Vec<_> = out_tight_plain
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "8.5" && t.weight == 500 => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(
        top_labels_plain.len(),
        3,
        "without callout, all 3 tight ~13.6pt top segments must fit their '8.5' label"
    );
    let y_scale_tight = LinearScale::new(
        (0.0, 100.0),
        (
            out_tight_plain.scene.plot_box.bottom().unwrap(),
            out_tight_plain.scene.plot_box.y(),
        ),
    )
    .unwrap();
    let seg_top_y = f64::from(y_scale_tight.map(58.5).unwrap().get());
    let q2_tight_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        top_labels_plain[1],
    ));
    let top_margin = q2_tight_aabb.top - seg_top_y;
    assert!(
        (1.5..crate::charts::marks::callout_dot_outer_radius_pt(false)).contains(&top_margin),
        "expected tight top segment margin in [1.5, dot_r=2.875), got {top_margin}"
    );

    let mut tight_with_callout = tight_top_spec.clone();
    tight_with_callout
        .marks
        .push(ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 58.5,
            text: "Cap".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }));
    let out_tight_callout =
        render_stacked_timeline_bars(&tight_with_callout, vp_tight, &theme, &shaper).unwrap();
    assert!(
        out_tight_callout.diagnostics.is_empty(),
        "tight top-segment endpoint callout must omit occluded '8.5' without collision: {:?}",
        out_tight_callout.diagnostics
    );
    let top_labels_after = out_tight_callout
        .scene
        .iter_leaves()
        .filter(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "8.5" && t.weight == 500))
        .count();
    assert_eq!(
        top_labels_after, 2,
        "only Q2's tight top segment occluded by callout dot should omit; Q1 and Q3 remain"
    );

    // 5. Marker-hit total label above an ALREADY-LABELED outermost segment stays OUTSIDE
    //    (Candidate B outward shift) rather than crown-relocating inside that segment!
    let marker_hit_total_spec = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Base".to_owned(),
                values: vec![20.0, 20.0, 20.0],
                color: Some(dark_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Top".to_owned(),
                values: vec![40.0, 40.0, 40.0], // tall outermost segment -> emits inside "40"
                color: Some(light_fill),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_totals: true,
        segment_labels: SegmentLabelMode::Fit,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            // Q2 total = 60 sits just above y=60; place marker at 65 to directly hit Q2's total "60".
            values: vec![Some(85.0), Some(65.0), Some(85.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: Some(rgb(220, 38, 38)),
            line_style: None,
            marker: SeriesMarker::Circle,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_mht =
        render_stacked_timeline_bars(&marker_hit_total_spec, vp_wide, &theme, &shaper).unwrap();
    assert!(
        out_mht.diagnostics.is_empty(),
        "marker-hit total over labeled outermost segment should shift outward cleanly: {:?}",
        out_mht.diagnostics
    );
    let band_mht = BandScale::new(
        &marker_hit_total_spec.categories,
        (
            out_mht.scene.plot_box.x(),
            out_mht.scene.plot_box.right().unwrap(),
        ),
        STACKED_TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let y_scale_mht = LinearScale::new(
        (0.0, 100.0),
        (
            out_mht.scene.plot_box.bottom().unwrap(),
            out_mht.scene.plot_box.y(),
        ),
    )
    .unwrap();
    let q2_top_y = y_scale_mht.map(60.0).unwrap().get();
    let q2_cx_mht = band_mht.center(1).unwrap().get();
    let q2_total_txt = out_mht
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "60"
                    && t.weight == 600
                    && (t.position.x.get() - q2_cx_mht).abs() < 1.0 =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected Q2 total '60'");
    let q2_total_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        q2_total_txt,
    ));
    assert!(
        q2_total_aabb.bottom < f64::from(q2_top_y),
        "marker-hit total above labeled outermost segment must shift outward above bar top ({q2_top_y}), not crown inside; got aabb={q2_total_aabb:?}"
    );
    // And confirm Q2's inside "40" label remained present!
    assert!(out_mht.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t)
            if t.content == "40" && t.weight == 500 && (t.position.x.get() - q2_cx_mht).abs() < 1.0
    )));

    // 6. MISSING_GLYPH parity under CHART_TOO_SMALL (and omitted slivers) when segment_labels == Fit.
    let unmapped_spec = StackedTimelineBarsInput {
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}★").unwrap()),
        show_totals: false,
        ..base_fit
    };
    let out_small = render_stacked_timeline_bars(
        &unmapped_spec,
        ChartViewport::new(pt(40.0), pt(30.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        out_small
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert!(
        out_small
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph && d.message.contains("U+2605")),
        "expected MISSING_GLYPH for unmapped '★' even under CHART_TOO_SMALL: {:?}",
        out_small.diagnostics
    );
}

#[test]
fn stacked_timeline_bars_line_overlay_backdrop_pads_callout_and_point_marker_occluders() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let dark_fill = rgb(30, 58, 138);
    let light_fill = rgb(250, 204, 21);

    // 1. Endpoint `callout` on a medium-tight top segment (`show_totals: false`) where the raw
    //    inside label clears `callout_dot_outer_radius_pt` (`2.875pt`) by `0.1..0.75pt`:
    //    - Without `lineOverlay`, Q2's "10.3" label fits and renders cleanly.
    //    - With a markerless `lineOverlay` crossing the segment center, `protect_primary_labels_over_overlays`
    //      would expand `hard_obstacles` vertically by `pad_y = 0.75pt` into the callout dot unless
    //      `collect_fixed_mark_marker_obstacles` applies `pad_y` to callout dots whenever a `lineOverlay` exists.
    let vp = ChartViewport::new(pt(360.0), pt(200.0)).unwrap();
    let base_callout = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![50.0, 50.0, 50.0],
                color: Some(dark_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Top".to_owned(),
                values: vec![10.5, 10.5, 10.5],
                color: Some(light_fill),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 60.5,
            text: "Peak".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };

    let out_no_overlay = render_stacked_timeline_bars(&base_callout, vp, &theme, &shaper).unwrap();
    assert!(
        out_no_overlay.diagnostics.is_empty(),
        "without lineOverlay, Q2 inside label clears callout dot cleanly: {:?}",
        out_no_overlay.diagnostics
    );
    let top_labels_no_overlay: Vec<_> = out_no_overlay
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "10.5" && t.weight == 500 => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(
        top_labels_no_overlay.len(),
        3,
        "without lineOverlay, all 3 top segments must emit '10.5'"
    );
    let y_scale = LinearScale::new(
        (0.0, 100.0),
        (
            out_no_overlay.scene.plot_box.bottom().unwrap(),
            out_no_overlay.scene.plot_box.y(),
        ),
    )
    .unwrap();
    let dot_r = crate::charts::marks::callout_dot_outer_radius_pt(false);
    let dot_bottom = f64::from(y_scale.map(60.5).unwrap().get()) + dot_r;
    let q2_top_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        top_labels_no_overlay[1],
    ));
    let clearance = q2_top_aabb.top - dot_bottom;
    assert!(
        clearance > 0.0 && clearance < 0.75,
        "expected raw text clearance above callout dot in (0, 0.75)pt, got {clearance}"
    );

    let mut with_overlay = base_callout;
    with_overlay.marks.insert(
        0,
        ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(55.25), Some(55.25), Some(55.25)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: Some(rgb(220, 38, 38)),
            line_style: None,
            marker: SeriesMarker::None,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }),
    );
    let out_with_overlay =
        render_stacked_timeline_bars(&with_overlay, vp, &theme, &shaper).unwrap();
    assert!(
        out_with_overlay.diagnostics.is_empty(),
        "lineOverlay + callout dot within pad_y must omit Q2's inside label instead of colliding: {:?}",
        out_with_overlay.diagnostics
    );
    let top_labels_with_overlay = out_with_overlay
        .scene
        .iter_leaves()
        .filter(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "10.5" && t.weight == 500))
        .count();
    assert_eq!(
        top_labels_with_overlay, 2,
        "only Q2's inside label (within pad_y of callout dot) should omit; Q1 and Q3 remain"
    );

    // 2. `pointMarker` sitting `0.4pt` vertically above a wide segment's inside label + markerless
    //    `lineOverlay` crossing that segment omits Q2's inside label so no `calloutFill` backdrop
    //    paints over the `pointMarker`.
    let vp_wide = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let pm_base = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![50.0, 50.0, 50.0],
                color: Some(dark_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![40.0, 40.0, 40.0],
                color: Some(light_fill),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_pm_probe = render_stacked_timeline_bars(&pm_base, vp_wide, &theme, &shaper).unwrap();
    let band_pm = BandScale::new(
        &pm_base.categories,
        (
            out_pm_probe.scene.plot_box.x(),
            out_pm_probe.scene.plot_box.right().unwrap(),
        ),
        STACKED_TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let q2_cx = band_pm.center(1).unwrap().get();
    let q2_core_txt = out_pm_probe
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "50"
                    && t.weight == 500
                    && (t.position.x.get() - q2_cx).abs() < 1.0 =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected Q2 '50' inside label");
    let q2_core_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        q2_core_txt,
    ));
    let pm_r = crate::charts::scene::marker_optical_half_extent(
        ChartMarkerShape::Diamond,
        crate::charts::marks::POINT_MARKER_RADIUS_REGULAR_PT,
    ) + 0.5 * crate::charts::marks::POINT_MARKER_HALO_STROKE_PT;
    let desired_pm_cy = q2_core_aabb.top - 0.4 - pm_r;
    let plot_top = f64::from(out_pm_probe.scene.plot_box.y().get());
    let plot_bot = f64::from(out_pm_probe.scene.plot_box.bottom().unwrap().get());
    let pm_val = 100.0 * (plot_bot - desired_pm_cy) / (plot_bot - plot_top);

    // Without lineOverlay, Q2's "50" clears the pointMarker by 0.4pt and remains emitted.
    let mut pm_only = pm_base.clone();
    pm_only.marks.push(ChartMark::PointMarker(PointMarkerMark {
        category_index: 1,
        value: pm_val,
        shape: Some(ChartMarkerShape::Diamond),
        label: None,
        label_placement: None,
        color: None,
    }));
    let out_pm_only = render_stacked_timeline_bars(&pm_only, vp_wide, &theme, &shaper).unwrap();
    assert!(out_pm_only.diagnostics.is_empty());
    let q2_50_without_overlay = out_pm_only.scene.iter_leaves().any(|p| {
        matches!(
            p,
            ChartPrimitive::Text(t)
                if t.content == "50" && t.weight == 500 && (t.position.x.get() - q2_cx).abs() < 1.0
        )
    });
    assert!(
        q2_50_without_overlay,
        "without lineOverlay, pointMarker 0.4pt above Q2 '50' must not omit Q2 '50'"
    );

    // With markerless lineOverlay crossing y=25, Q2's "50" omits so its backdrop never paints over pointMarker.
    let mut pm_with_overlay = pm_only;
    pm_with_overlay
        .marks
        .push(ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(25.0), Some(25.0), Some(25.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: Some(rgb(220, 38, 38)),
            line_style: None,
            marker: SeriesMarker::None,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }));
    let out_pm_ov =
        render_stacked_timeline_bars(&pm_with_overlay, vp_wide, &theme, &shaper).unwrap();
    assert!(
        out_pm_ov.diagnostics.is_empty(),
        "{:?}",
        out_pm_ov.diagnostics
    );
    let q2_50_with_overlay = out_pm_ov.scene.iter_leaves().any(|p| {
        matches!(
            p,
            ChartPrimitive::Text(t)
                if t.content == "50" && t.weight == 500 && (t.position.x.get() - q2_cx).abs() < 1.0
        )
    });
    assert!(
        !q2_50_with_overlay,
        "with lineOverlay present, pointMarker 0.4pt above Q2 '50' must omit Q2 '50' to avoid backdrop overlap"
    );
}

#[test]
fn stacked_timeline_bars_records_segment_label_stats_across_fit_omission_zero_clip_and_too_small() {
    use crate::charts::{ChartAxisBounds, ChartResolvedDomains, ChartSegmentLabelStats};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();

    let make_spec = |series: Vec<BarSeriesInput>,
                     y_lim: Option<(f64, f64)>,
                     segment_labels: SegmentLabelMode,
                     marks: Vec<ChartMark>| StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series,
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim,
        show_totals: false,
        segment_labels,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };

    // 1. SegmentLabelMode::None -> segment_labels is None.
    let none_out = render_stacked_timeline_bars(
        &make_spec(
            vec![
                BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![50.0, 50.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "B".to_owned(),
                    values: vec![50.0, 50.0],
                    color: None,
                    value_labels: None,
                },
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

    // 2. Full fit: 4 drawn segments, all 4 fit (4/4).
    let full_out = render_stacked_timeline_bars(
        &make_spec(
            vec![
                BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![50.0, 60.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "B".to_owned(),
                    values: vec![50.0, 40.0],
                    color: None,
                    value_labels: None,
                },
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

    // 3. Partial omission: sliver (value 1) fails height fit + pointMarker occludes Q2's Core center -> 2/4.
    let partial_out = render_stacked_timeline_bars(
        &make_spec(
            vec![
                BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![50.0, 50.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "B".to_owned(),
                    values: vec![1.0, 40.0],
                    color: None,
                    value_labels: None,
                },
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
    let mixed_zero_out = render_stacked_timeline_bars(
        &make_spec(
            vec![
                BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![50.0, 0.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "B".to_owned(),
                    values: vec![-0.0, 50.0],
                    color: None,
                    value_labels: None,
                },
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

    let all_zero_out = render_stacked_timeline_bars(
        &make_spec(
            vec![BarSeriesInput {
                name: "A".to_owned(),
                values: vec![0.0, -0.0],
                color: None,
                value_labels: None,
            }],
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

    // 5. Explicit yLim clipping: partial clip excludes wholly clipped top segments (2/2),
    //    and wholly out-of-range yLim yields 0/0 with Clipped.
    let partial_clip_out = render_stacked_timeline_bars(
        &make_spec(
            vec![
                BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![60.0, 60.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "B".to_owned(),
                    values: vec![40.0, 40.0],
                    color: None,
                    value_labels: None,
                },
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

    let full_clip_out = render_stacked_timeline_bars(
        &make_spec(
            vec![BarSeriesInput {
                name: "A".to_owned(),
                values: vec![20.0, 30.0],
                color: None,
                value_labels: None,
            }],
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
    let small_out = render_stacked_timeline_bars(
        &make_spec(
            vec![BarSeriesInput {
                name: "A".to_owned(),
                values: vec![50.0, 50.0],
                color: None,
                value_labels: None,
            }],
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
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(0.0, 100.0).unwrap(),
            y2: None,
        })
    );
}

#[test]
fn scenario_1_compensated_stacking_prevents_unit_drift_in_stacked_timeline_bars() {
    use crate::charts::{ChartAxisBounds, ChartResolvedDomains};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();

    let base_spec = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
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
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        y_lim: None,
        show_totals: false,
        segment_labels: SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };

    let out_auto = render_stacked_timeline_bars(&base_spec, vp, &theme, &shaper).unwrap();
    assert!(out_auto.diagnostics.is_empty());
    assert_eq!(
        out_auto.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(0.0, 1.0).unwrap(),
            y2: None,
        })
    );

    let out_explicit = render_stacked_timeline_bars(
        &StackedTimelineBarsInput {
            y_lim: Some((0.0, 1.0)),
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
        let spec = StackedTimelineBarsInput {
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
        let out = render_stacked_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
        assert_eq!(
            out.scene.domains,
            Some(ChartResolvedDomains::Vertical {
                y: ChartAxisBounds::new(0.0, 1.0).unwrap(),
                y2: None,
            })
        );
        let out_lim = render_stacked_timeline_bars(
            &StackedTimelineBarsInput {
                y_lim: Some((0.0, 1.0)),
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
    let overflow_spec = StackedTimelineBarsInput {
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
    let out_ov = render_stacked_timeline_bars(&overflow_spec, vp, &theme, &shaper).unwrap();
    let Some(ChartResolvedDomains::Vertical { y, .. }) = out_ov.scene.domains else {
        panic!("expected vertical domain");
    };
    assert!(y.max() > 1.0);
    let out_ov_clip = render_stacked_timeline_bars(
        &StackedTimelineBarsInput {
            y_lim: Some((0.0, 1.0)),
            ..overflow_spec
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out_ov_clip.scene.clip_state, ChartClipState::Clipped);
}

#[test]
fn phase2_scenario_7_stacked_timeline_bars_clipped_and_sliver_end_labels() {
    use serde_json::json;

    use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
    use crate::compiler::{TargetNodeDetail, compile};
    use crate::images::ImageAssets;
    use crate::spec::EndLabelMode;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    fn end_label_texts(
        primitives: &[ChartPrimitive],
        category_index: usize,
        series_index: usize,
    ) -> Vec<&crate::charts::ChartText> {
        let target = ChartTarget::StackedSegment {
            category_index,
            series_index,
        };
        let mut out = Vec::new();
        for prim in primitives {
            match prim {
                ChartPrimitive::Tagged { tag, children } => {
                    if matches!(
                        tag,
                        ChartTag::Target { target: t, part: ChartPart::Label, .. } if *t == target
                    ) {
                        for child in children {
                            if let ChartPrimitive::Text(txt) = child {
                                out.push(txt);
                            }
                        }
                    }
                    out.extend(end_label_texts(children, category_index, series_index));
                }
                ChartPrimitive::ClipRect { children, .. } => {
                    out.extend(end_label_texts(children, category_index, series_index));
                }
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. }
                | ChartPrimitive::Text(_) => {}
            }
        }
        out
    }

    let make_spec = |series: Vec<BarSeriesInput>,
                     y_lim: Option<(f64, f64)>,
                     end_labels: EndLabelMode| StackedTimelineBarsInput {
        categories: vec!["Q1".to_owned()],
        series,
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim,
        show_totals: false,
        total_labels: None,
        segment_labels: SegmentLabelMode::None,
        end_labels,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: crate::charts::CartesianChrome::default(),
        marks: Vec::new(),
    };

    // 1. S0: [60] (partially clipped to [0, 50]) + S1: [40] (completely clipped [60, 100])
    //    across both EndLabelMode::Name and EndLabelMode::NameAndValue.
    for mode in [EndLabelMode::Name, EndLabelMode::NameAndValue] {
        let spec = make_spec(
            vec![
                BarSeriesInput {
                    name: "S0".to_owned(),
                    values: vec![60.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "S1".to_owned(),
                    values: vec![40.0],
                    color: None,
                    value_labels: None,
                },
            ],
            Some((0.0, 50.0)),
            mode,
        );
        let out = render_stacked_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "{mode:?}: {:?}",
            out.diagnostics
        );
        assert_eq!(out.scene.clip_state, ChartClipState::Clipped);
        assert_eq!(out.scene.end_labels.map(|s| s.total()), Some(1));
        // Default legend stays visible because S1 is completely clipped at last category.
        assert!(out.scene.legend.is_some());
        assert!(
            end_label_texts(&out.scene.primitives, 0, 1).is_empty(),
            "completely clipped S1 must emit no end label"
        );
        let s0_lbls = end_label_texts(&out.scene.primitives, 0, 0);
        assert_eq!(s0_lbls.len(), 1);
        let pb = out.scene.plot_box;
        let expected_mid_y = pb.y().get() + 0.5 * pb.height().get();
        assert!(
            (s0_lbls[0].position.y.get() - expected_mid_y).abs() < 0.25,
            "S0 end label must anchor at visible drawn_rect midpoint {expected_mid_y}, got {}",
            s0_lbls[0].position.y.get()
        );
    }

    // 2. Diverging 4-series partially clipped stack: all 4 visible -> 4 end labels, default legend
    //    suppressed, and physical order PosHi < PosLo < NegHi < NegLo.
    let div4 = make_spec(
        vec![
            BarSeriesInput {
                name: "PosLo".to_owned(),
                values: vec![10.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "PosHi".to_owned(),
                values: vec![10.0], // [10, 20] -> visible [10, 15]
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "NegHi".to_owned(),
                values: vec![-3.0], // [-3, 0] -> visible [-3, 0]
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "NegLo".to_owned(),
                values: vec![-10.0], // [-13, -3] -> visible [-5, -3]
                color: None,
                value_labels: None,
            },
        ],
        Some((-5.0, 15.0)),
        EndLabelMode::Name,
    );
    let div4_out = render_stacked_timeline_bars(&div4, vp, &theme, &shaper).unwrap();
    assert!(
        div4_out.diagnostics.is_empty(),
        "{:?}",
        div4_out.diagnostics
    );
    assert_eq!(div4_out.scene.end_labels.map(|s| s.total()), Some(4));
    assert!(
        div4_out.scene.legend.is_none(),
        "default legend suppressed when all 4 series have visible end labels"
    );
    let y_of = |s_idx: usize| {
        end_label_texts(&div4_out.scene.primitives, 0, s_idx)[0]
            .position
            .y
            .get()
    };
    assert!(y_of(1) < y_of(0) && y_of(0) < y_of(2) && y_of(2) < y_of(3));

    // 3. Lower-clipped earlier series offsetting later visible series under y_lim: (10, 50).
    let lower_clip = make_spec(
        vec![
            BarSeriesInput {
                name: "ClippedLow".to_owned(),
                values: vec![5.0], // [0, 5] <= 10 -> completely clipped
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Mid".to_owned(),
                values: vec![20.0], // [5, 25] -> visible [10, 25], midpoint 17.5
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Top".to_owned(),
                values: vec![30.0], // [25, 55] -> visible [25, 50], midpoint 37.5
                color: None,
                value_labels: None,
            },
        ],
        Some((10.0, 50.0)),
        EndLabelMode::Name,
    );
    let lc_out = render_stacked_timeline_bars(&lower_clip, vp, &theme, &shaper).unwrap();
    assert!(lc_out.diagnostics.is_empty(), "{:?}", lc_out.diagnostics);
    assert_eq!(lc_out.scene.end_labels.map(|s| s.total()), Some(2));
    assert!(lc_out.scene.legend.is_some());
    assert!(end_label_texts(&lc_out.scene.primitives, 0, 0).is_empty());
    let lc_scale = LinearScale::new(
        (10.0, 50.0),
        (
            lc_out.scene.plot_box.bottom().unwrap(),
            lc_out.scene.plot_box.y(),
        ),
    )
    .unwrap();
    let mid_y = end_label_texts(&lc_out.scene.primitives, 0, 1)[0]
        .position
        .y
        .get();
    let top_y = end_label_texts(&lc_out.scene.primitives, 0, 2)[0]
        .position
        .y
        .get();
    assert!((mid_y - lc_scale.map(17.5).unwrap().get()).abs() < 0.25);
    assert!((top_y - lc_scale.map(37.5).unwrap().get()).abs() < 0.25);

    // 4. All-clipped last category: end_labels is None and zero unused right_pad is reserved.
    let all_clipped_series = vec![
        BarSeriesInput {
            name: "VeryLongSeriesNameForRightPadCheck".to_owned(),
            values: vec![20.0],
            color: None,
            value_labels: None,
        },
        BarSeriesInput {
            name: "AnotherLongSeriesName".to_owned(),
            values: vec![30.0],
            color: None,
            value_labels: None,
        },
    ];
    let all_clip_on = make_spec(
        all_clipped_series.clone(),
        Some((100.0, 200.0)),
        EndLabelMode::Name,
    );
    let all_clip_off = make_spec(all_clipped_series, Some((100.0, 200.0)), EndLabelMode::None);
    let out_on = render_stacked_timeline_bars(&all_clip_on, vp, &theme, &shaper).unwrap();
    let out_off = render_stacked_timeline_bars(&all_clip_off, vp, &theme, &shaper).unwrap();
    assert_eq!(out_on.scene.end_labels, None);
    assert!(out_on.scene.legend.is_some());
    assert_eq!(
        out_on.scene.plot_box.right().unwrap(),
        out_off.scene.plot_box.right().unwrap(),
        "all-clipped last category must not reserve unused right_pad"
    );

    // 5. Quantized zero-height sliver segment (`1e-4` on `[0, 1e10]`) emits no orphaned end label;
    //    absorbed f64 segment (`1.0` atop `1e20`) also omits end label and retains default legend.
    let sliver = make_spec(
        vec![
            BarSeriesInput {
                name: "Huge".to_owned(),
                values: vec![5e9],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Sliver".to_owned(),
                values: vec![1e-4],
                color: None,
                value_labels: None,
            },
        ],
        Some((0.0, 1e10)),
        EndLabelMode::Name,
    );
    let sliver_out = render_stacked_timeline_bars(&sliver, vp, &theme, &shaper).unwrap();
    assert!(
        sliver_out.diagnostics.is_empty(),
        "{:?}",
        sliver_out.diagnostics
    );
    assert_eq!(sliver_out.scene.end_labels.map(|s| s.total()), Some(1));
    assert!(end_label_texts(&sliver_out.scene.primitives, 0, 1).is_empty());

    let absorbed = make_spec(
        vec![
            BarSeriesInput {
                name: "Giant".to_owned(),
                values: vec![1e20],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Absorbed".to_owned(),
                values: vec![1.0],
                color: None,
                value_labels: None,
            },
        ],
        None,
        EndLabelMode::Name,
    );
    let abs_out = render_stacked_timeline_bars(&absorbed, vp, &theme, &shaper).unwrap();
    assert!(abs_out.diagnostics.is_empty(), "{:?}", abs_out.diagnostics);
    assert_eq!(abs_out.scene.end_labels.map(|s| s.total()), Some(1));
    assert!(abs_out.scene.legend.is_some());
    assert!(end_label_texts(&abs_out.scene.primitives, 0, 1).is_empty());

    // 6. E2E `compile()` + `targets()` confirms completely clipped S1 produces no StackedSegment target.
    let doc_json = json!({
        "defaultPageSize": { "width": 480.0, "height": 260.0 },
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
                    "type": "stackedTimelineBars",
                    "categories": ["Q1"],
                    "series": [
                        { "name": "S0", "values": [60.0] },
                        { "name": "S1", "values": [40.0] }
                    ],
                    "yLim": [0.0, 50.0],
                    "showTotals": false,
                    "endLabels": "nameAndValue"
                }
            }
        }]
    })
    .to_string();
    let compiled = compile(&doc_json, &fonts, &ImageAssets::new()).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let targets = compiled.targets();
    let ch = targets.pages[0]
        .nodes
        .iter()
        .find_map(|n| match &n.detail {
            Some(TargetNodeDetail::Chart(c)) => Some(c),
            _ => None,
        })
        .expect("expected chart targets");
    assert!(ch.targets.iter().any(|e| {
        e.target
            == ChartTarget::StackedSegment {
                category_index: 0,
                series_index: 0,
            }
            && e.has_shape
            && e.has_label
    }));
    let s1_entry = ch
        .targets
        .iter()
        .find(|e| {
            e.target
                == ChartTarget::StackedSegment {
                    category_index: 0,
                    series_index: 1,
                }
        })
        .expect("expected logical inventory entry for S1");
    assert!(!s1_entry.has_shape && !s1_entry.has_label && s1_entry.rect.is_none());
}
