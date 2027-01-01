//! Unit tests for dual-linear XY Cartesian frame, `scatter`, and `bubble` presets (Scenarios 2–7, 9).

use std::num::NonZeroUsize;

use super::{
    RecordingMeasurer, bundled_latin_fonts, clipped_children_for_plot, iter_unclipped_leaves,
    measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, SeriesObstacles, XyAxisLimitKinds,
    finalize_xy_overlay_marks_and_collisions, scale_rgba_alpha,
};
use crate::charts::scene::LabeledRect;
use crate::charts::xy::bubble::{
    BUBBLE_MAX_RADIUS_COMPACT_PT, BUBBLE_MAX_RADIUS_REGULAR_PT, BUBBLE_MIN_RADIUS_COMPACT_PT,
    BUBBLE_MIN_RADIUS_REGULAR_PT, bubble_radius, compute_bubble_size_legend_samples,
};
use crate::charts::{
    BubbleInput, BubblePointInput, BubbleSeriesInput, BubbleSizeLegendLoc, BubbleSizeLegendSample,
    BubbleSizeLegendSpec, ChartClipState, ChartCornerLegendLoc, ChartError, ChartLegendLoc,
    ChartLegendStats, ChartMarkerShape, ChartPrimitive, ChartRenderSpec, ChartTextAnchor,
    ChartTextBaseline, ChartViewport, DEFAULT_BUBBLE_FILL_OPACITY, ScatterInput, ScatterPointInput,
    ScatterSeriesInput, ValueDomainMode, XyCartesianFrameSpec, render_bubble, render_chart,
    render_scatter, render_xy_cartesian_frame, render_xy_cartesian_frame_with, solve_xy_plot_box,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::Pt;
use crate::spec::{MARKER_SHAPE_CYCLE, Rgba};
use crate::text::TextShaper;

fn base_xy_frame_spec() -> XyCartesianFrameSpec {
    XyCartesianFrameSpec {
        x_domain_values: vec![-40.0, 60.0],
        x_extra_domain_values: Vec::new(),
        x_scale: crate::spec::NumericScaleKind::Linear,
        x_domain_mode: ValueDomainMode::AutoFit,
        x_explicit_lim: Some((-40.0, 60.0)),
        x_axis_label: Some("Risk (%)".to_owned()),
        x_value_fmt: Some(ValueFormatSpec::parse("{:.0f}%").unwrap()),
        y_domain_values: vec![-20.0, 80.0],
        y_extra_domain_values: Vec::new(),
        y_scale: crate::spec::NumericScaleKind::Linear,
        y_domain_mode: ValueDomainMode::AutoFit,
        y_explicit_lim: Some((-20.0, 80.0)),
        y_axis_label: Some("Return (%)".to_owned()),
        y_value_fmt: Some(ValueFormatSpec::parse("{:.0f}%").unwrap()),
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        size_legend: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::XyChrome::default(),
    }
}

#[test]
fn c08_scenario_2_xy_frame_geometry_ticks_gridlines_and_elevated_zeros() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let spec = base_xy_frame_spec();

    // Regular viewport: up to 6 ticks on both axes.
    let reg_vp = ChartViewport::new(pt(420.0), pt(260.0)).unwrap();
    let recorder = RecordingMeasurer::new(&shaper);
    let solved_reg = solve_xy_plot_box(&spec, reg_vp, &theme, &recorder).unwrap();
    assert!(!solved_reg.too_small);
    assert!(solved_reg.x_domain.ticks().len() <= 6 && solved_reg.x_domain.ticks().len() >= 2);
    assert!(solved_reg.y_domain.ticks().len() <= 6 && solved_reg.y_domain.ticks().len() >= 2);

    // Every tick measurement used tnum: true; axis labels used tnum: false.
    let queries = recorder.queries.borrow();
    for tick in solved_reg
        .x_formatted_ticks
        .iter()
        .chain(solved_reg.y_formatted_ticks.iter())
    {
        assert!(
            queries.iter().any(|(txt, tnum)| txt == tick && *tnum),
            "expected tnum: true measurement for tick {tick}"
        );
    }
    assert!(
        queries
            .iter()
            .any(|(txt, tnum)| txt == "Risk (%)" && !*tnum)
    );
    assert!(
        queries
            .iter()
            .any(|(txt, tnum)| txt == "Return (%)" && !*tnum)
    );
    drop(queries);

    let out = render_xy_cartesian_frame(&spec, reg_vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let pb = out.scene.plot_box;
    let px = pb.x().get();
    let py = pb.y().get();
    let pr = pb.right().unwrap().get();
    let pbot = pb.bottom().unwrap().get();

    // Separate gridlines (0.5pt, grid_color) and spines/zero baselines (0.75pt, axis_color).
    let mut h_grid = 0_usize;
    let mut v_grid = 0_usize;
    let mut bottom_spine = false;
    let mut left_spine = false;
    let mut y_zero = false;
    let mut x_zero = false;
    let mut last_grid_idx = None;
    let mut first_axis_idx = None;

    for (idx, prim) in iter_unclipped_leaves(&out.scene.primitives).enumerate() {
        if let ChartPrimitive::Line { start, end, stroke } = prim {
            if stroke.color == theme.grid_color {
                assert!((stroke.width.get() - 0.5).abs() < 1e-5);
                last_grid_idx = Some(idx);
                if (start.y.get() - end.y.get()).abs() < 1e-4 {
                    assert!(
                        (start.y.get() - pbot).abs() > 1e-2,
                        "horizontal gridline must skip bottom spine"
                    );
                    h_grid += 1;
                } else if (start.x.get() - end.x.get()).abs() < 1e-4 {
                    assert!(
                        (start.x.get() - px).abs() > 1e-2,
                        "vertical gridline must skip left spine"
                    );
                    v_grid += 1;
                }
            } else if stroke.color == theme.axis_color {
                assert!((stroke.width.get() - 0.75).abs() < 1e-5);
                if first_axis_idx.is_none() {
                    first_axis_idx = Some(idx);
                }
                if (start.y.get() - end.y.get()).abs() < 1e-4 {
                    if (start.y.get() - pbot).abs() < 1e-3 {
                        bottom_spine = true;
                    } else {
                        // Elevated Y=0 line at (0 - (-20)) / 100 = 0.2 from bottom.
                        let expected_y = pbot - 0.2 * (pbot - py);
                        assert!((start.y.get() - expected_y).abs() < 0.05);
                        y_zero = true;
                    }
                } else if (start.x.get() - end.x.get()).abs() < 1e-4 {
                    if (start.x.get() - px).abs() < 1e-3 {
                        left_spine = true;
                    } else {
                        // Elevated X=0 line at (0 - (-40)) / 100 = 0.4 from left.
                        let expected_x = px + 0.4 * (pr - px);
                        assert!((start.x.get() - expected_x).abs() < 0.05);
                        x_zero = true;
                    }
                }
            }
        }
    }

    let expected_h_grid = solved_reg
        .y_domain
        .ticks()
        .iter()
        .filter(|&&t| t != solved_reg.y_domain.min() && t != 0.0)
        .count();
    let expected_v_grid = solved_reg
        .x_domain
        .ticks()
        .iter()
        .filter(|&&t| t != solved_reg.x_domain.min() && t != 0.0)
        .count();
    assert_eq!(h_grid, expected_h_grid);
    assert_eq!(v_grid, expected_v_grid);
    assert!(bottom_spine && left_spine && x_zero && y_zero);
    assert!(last_grid_idx < first_axis_idx);

    // Axis label alignment & tick tnum assertions.
    let y_label = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Return (%)" => Some(t),
            _ => None,
        })
        .expect("missing yAxisLabel");
    assert_eq!(y_label.anchor, ChartTextAnchor::Start);
    assert_eq!(y_label.baseline, ChartTextBaseline::Hanging);
    assert_eq!(y_label.position.x, pb.x());

    let x_label = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Risk (%)" => Some(t),
            _ => None,
        })
        .expect("missing xAxisLabel");
    assert_eq!(x_label.anchor, ChartTextAnchor::Middle);
    assert_eq!(x_label.baseline, ChartTextBaseline::Hanging);
    assert!((x_label.position.x.get() - (px + 0.5 * pb.width().get())).abs() < 0.05);

    // Compact thresholds: narrow limits X ticks to <= 5, short limits Y ticks to <= 5.
    let wide_fmt_spec = XyCartesianFrameSpec {
        x_domain_values: vec![0.0, 5.0],
        x_explicit_lim: Some((0.0, 5.0)),
        y_domain_values: vec![0.0, 5.0],
        y_explicit_lim: Some((0.0, 5.0)),
        x_value_fmt: None,
        y_value_fmt: None,
        ..base_xy_frame_spec()
    };
    let s_reg = solve_xy_plot_box(
        &wide_fmt_spec,
        ChartViewport::new(pt(420.0), pt(260.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let s_narrow = solve_xy_plot_box(
        &wide_fmt_spec,
        ChartViewport::new(pt(240.0), pt(260.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let s_short = solve_xy_plot_box(
        &wide_fmt_spec,
        ChartViewport::new(pt(420.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(s_reg.x_domain.ticks().len(), 6);
    assert_eq!(s_reg.y_domain.ticks().len(), 6);
    assert!(s_narrow.x_domain.ticks().len() <= 5);
    assert_eq!(s_narrow.y_domain.ticks().len(), 6);
    assert_eq!(s_short.x_domain.ticks().len(), 6);
    assert!(s_short.y_domain.ticks().len() <= 5);

    // Extreme X tick half-widths are reserved in left & right margins so ticks stay inside viewport.
    let extreme_x = XyCartesianFrameSpec {
        x_domain_values: vec![1_000_000.0, 2_000_000.0],
        x_explicit_lim: Some((1_000_000.0, 2_000_000.0)),
        x_value_fmt: Some(ValueFormatSpec::parse("${:,.0f} USD").unwrap()),
        y_domain_values: vec![0.0, 1.0],
        y_explicit_lim: Some((0.0, 1.0)),
        y_value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        ..base_xy_frame_spec()
    };
    let ext_out = render_xy_cartesian_frame(&extreme_x, reg_vp, &theme, &shaper).unwrap();
    let vp_aabb = Aabb::from_viewport(reg_vp);
    for prim in ext_out.scene.iter_leaves() {
        if let ChartPrimitive::Text(txt) = prim {
            let box_rect = measure_chart_text_aabb(&shaper, &ext_out.scene.font_families, txt);
            let aabb = Aabb::from_rect(box_rect);
            assert!(
                !aabb.exceeds(vp_aabb),
                "tick/label `{}` ({aabb:?}) exceeded viewport ({vp_aabb:?})",
                txt.content
            );
        }
    }
}

fn marker_kind_tag(prim: &ChartPrimitive) -> &'static str {
    match prim {
        ChartPrimitive::Circle { .. } => "circle",
        ChartPrimitive::Rect { .. } => "square",
        ChartPrimitive::Polygon { points, .. } => match points.len() {
            4 => "diamond",
            12 => "plus",
            3 => {
                if points[0].y < points[1].y {
                    "triangleUp"
                } else {
                    "triangleDown"
                }
            }
            _ => "other",
        },
        _ => "non_marker",
    }
}

fn shape_tag(shape: ChartMarkerShape) -> &'static str {
    match shape {
        ChartMarkerShape::Circle => "circle",
        ChartMarkerShape::TriangleUp => "triangleUp",
        ChartMarkerShape::Square => "square",
        ChartMarkerShape::Diamond => "diamond",
        ChartMarkerShape::TriangleDown => "triangleDown",
        ChartMarkerShape::Plus => "plus",
    }
}

#[test]
fn c08_scenario_3_multi_series_scatter_shape_cycling_palette_and_legend() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    let series: Vec<ScatterSeriesInput> = (0..7)
        .map(|idx| ScatterSeriesInput {
            name: format!("S{idx}"),
            points: vec![ScatterPointInput {
                x: (idx as f64) * 10.0,
                y: (idx as f64) * 5.0,
                label: None,
            }],
            color: None,
            shape: if idx == 1 {
                Some(ChartMarkerShape::Diamond)
            } else {
                None
            },
        })
        .collect();

    let input = ScatterInput {
        series,
        x_axis_label: Some("X".to_owned()),
        y_axis_label: Some("Y".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 60.0)),
        y_lim: Some((0.0, 30.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };

    let wrapped = ChartRenderSpec::Scatter(input.clone());
    assert_eq!(wrapped.preset_name(), "scatter");
    let out = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    assert_eq!(out, render_scatter(&input, vp, &theme, &shaper).unwrap());
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    assert_eq!(clipped.len(), 7);

    let expected_shapes = [
        MARKER_SHAPE_CYCLE[0],
        ChartMarkerShape::Diamond,
        MARKER_SHAPE_CYCLE[2],
        MARKER_SHAPE_CYCLE[3],
        MARKER_SHAPE_CYCLE[4],
        MARKER_SHAPE_CYCLE[5],
        MARKER_SHAPE_CYCLE[0],
    ];
    for (idx, prim) in clipped.iter().enumerate() {
        assert_eq!(marker_kind_tag(prim), shape_tag(expected_shapes[idx]));
        let expected_color = theme.series[idx % theme.series.len()];
        match prim {
            ChartPrimitive::Circle {
                fill,
                stroke,
                radius,
                ..
            } => {
                assert_eq!(*fill, Some(expected_color));
                assert_eq!(stroke.unwrap().color, theme.marker_halo_color);
                assert!((stroke.unwrap().width.get() - 0.75).abs() < 1e-5);
                assert!((radius.get() - 3.5).abs() < 1e-5);
            }
            ChartPrimitive::Rect { fill, stroke, .. }
            | ChartPrimitive::Polygon { fill, stroke, .. } => {
                assert_eq!(*fill, Some(expected_color));
                assert_eq!(stroke.unwrap().color, theme.marker_halo_color);
                assert!((stroke.unwrap().width.get() - 0.75).abs() < 1e-5);
            }
            other => panic!("unexpected marker primitive: {other:?}"),
        }
    }

    // Legend defaults to Top (ShowWhenNonEmpty) with all 7 labels above plot_box.
    let plot_top = out.scene.plot_box.y().get();
    for idx in 0..7 {
        let name = format!("S{idx}");
        let legend_txt = out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == name => Some(t),
                _ => None,
            })
            .expect("expected top legend label");
        assert!(legend_txt.position.y.get() < plot_top);
    }

    // Matching marker swatches exist outside ClipRect in the legend slice.
    let clip_idx = out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let legend_markers: Vec<&ChartPrimitive> =
        ChartPrimitive::iter_leaves(&out.scene.primitives[clip_idx + 1..])
            .filter(|p| {
                matches!(
                    p,
                    ChartPrimitive::Circle { .. }
                        | ChartPrimitive::Rect { .. }
                        | ChartPrimitive::Polygon { .. }
                )
            })
            .collect();
    assert_eq!(legend_markers.len(), 7);
    for (idx, swatch) in legend_markers.iter().enumerate() {
        assert_eq!(marker_kind_tag(swatch), shape_tag(expected_shapes[idx]));
    }

    // Compact viewport uses 2.75pt radius.
    let compact_out = render_scatter(
        &input,
        ChartViewport::new(pt(240.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let c_clipped =
        clipped_children_for_plot(&compact_out.scene.primitives, compact_out.scene.plot_box);
    match c_clipped[0] {
        ChartPrimitive::Circle { radius, .. } => assert!((radius.get() - 2.75).abs() < 1e-5),
        ref other => panic!("expected Circle for series 0, got {other:?}"),
    }

    // legendLoc: None hides the legend.
    let hidden = ScatterInput {
        legend_loc: Some(ChartLegendLoc::None),
        ..input
    };
    let hidden_out = render_scatter(&hidden, vp, &theme, &shaper).unwrap();
    assert!(
        !hidden_out
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "S0"))
    );
}

#[test]
fn c08_scenario_4_bubble_scaling_size_max_painters_order_opacity_and_zoom_invariance() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(280.0)).unwrap();

    let s0_color = rgb(37, 99, 235);
    let s1_color = rgb(16, 185, 129);
    let input = BubbleInput {
        size_legend_style: None,
        series: vec![
            BubbleSeriesInput {
                name: "A".to_owned(),
                points: vec![
                    BubblePointInput {
                        x: 10.0,
                        y: 10.0,
                        size: 1.0,
                        label: None,
                    },
                    BubblePointInput {
                        x: 50.0,
                        y: 50.0,
                        size: 25.0,
                        label: None,
                    },
                ],
                color: Some(s0_color),
            },
            BubbleSeriesInput {
                name: "B".to_owned(),
                points: vec![
                    BubblePointInput {
                        x: 80.0,
                        y: 80.0,
                        size: 100.0,
                        label: None,
                    },
                    BubblePointInput {
                        x: 60.0,
                        y: 40.0,
                        size: 25.0, // tie with (0, 1) -> drawn AFTER (0, 1)
                        label: None,
                    },
                ],
                color: Some(s1_color),
            },
        ],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        size_label: None,
        size_fmt: None,
        size_max: None,
        size_legend_loc: None,
        fill_opacity: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };

    let wrapped = ChartRenderSpec::Bubble(input.clone());
    assert_eq!(wrapped.preset_name(), "bubble");
    let out = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    assert_eq!(out, render_bubble(&input, vp, &theme, &shaper).unwrap());
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let circles: Vec<(f32, Option<Rgba>, Rgba, f32)> =
        clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box)
            .iter()
            .map(|p| match p {
                ChartPrimitive::Circle {
                    radius,
                    fill,
                    stroke,
                    ..
                } => {
                    let s = stroke.expect("expected ring stroke");
                    (radius.get(), *fill, s.color, s.width.get())
                }
                other => panic!("expected Circle, got {other:?}"),
            })
            .collect();
    assert_eq!(circles.len(), 4);
    // Painter's order: 100 (s1), 25 (s0), 25 (s1), 1 (s0).
    assert!((f64::from(circles[0].0) - BUBBLE_MAX_RADIUS_REGULAR_PT).abs() < 1e-5);
    assert_eq!(circles[0].2, s1_color);
    assert!((f64::from(circles[1].0) - 0.5 * BUBBLE_MAX_RADIUS_REGULAR_PT).abs() < 1e-5);
    assert_eq!(circles[1].2, s0_color);
    assert!((f64::from(circles[2].0) - 0.5 * BUBBLE_MAX_RADIUS_REGULAR_PT).abs() < 1e-5);
    assert_eq!(circles[2].2, s1_color);
    assert!((f64::from(circles[3].0) - BUBBLE_MIN_RADIUS_REGULAR_PT).abs() < 1e-5);
    assert_eq!(circles[3].2, s0_color);

    // Default fill opacity = 0.72, opaque ring stroke = 1.0pt.
    assert_eq!(
        circles[0].1,
        Some(scale_rgba_alpha(s1_color, DEFAULT_BUBBLE_FILL_OPACITY))
    );
    assert!((circles[0].3 - 1.0).abs() < 1e-5);

    // Zooming xLim excludes the size=100 bubble at x=80 WITHOUT distorting size=25 radii.
    let zoomed = BubbleInput {
        x_lim: Some((0.0, 65.0)),
        ..input.clone()
    };
    let z_out = render_bubble(&zoomed, vp, &theme, &shaper).unwrap();
    assert_eq!(z_out.scene.clip_state, ChartClipState::Clipped);
    let z_clipped = clipped_children_for_plot(&z_out.scene.primitives, z_out.scene.plot_box);
    assert_eq!(z_clipped.len(), 3);
    match z_clipped[0] {
        ChartPrimitive::Circle { radius, .. } => {
            assert!((f64::from(radius.get()) - 0.5 * BUBBLE_MAX_RADIUS_REGULAR_PT).abs() < 1e-5);
        }
        ref other => panic!("expected Circle, got {other:?}"),
    }

    // Extreme small size + explicit sizeMax + fillOpacity 0.0 (hollow plot circles AND hollow legend swatch!).
    let hollow = BubbleInput {
        series: vec![BubbleSeriesInput {
            name: "Tiny".to_owned(),
            points: vec![
                BubblePointInput {
                    x: 20.0,
                    y: 20.0,
                    size: 0.0001,
                    label: None,
                },
                BubblePointInput {
                    x: 80.0,
                    y: 80.0,
                    size: 50.0,
                    label: None,
                },
            ],
            color: Some(s0_color),
        }],
        size_max: Some(200.0),
        fill_opacity: Some(0.0),
        size_legend_loc: Some(BubbleSizeLegendLoc::None),
        ..input
    };
    let h_out = render_bubble(&hollow, vp, &theme, &shaper).unwrap();
    let h_clipped = clipped_children_for_plot(&h_out.scene.primitives, h_out.scene.plot_box);
    assert_eq!(h_clipped.len(), 2);
    match (&h_clipped[0], &h_clipped[1]) {
        (
            ChartPrimitive::Circle {
                radius: r_hi,
                fill: f_hi,
                stroke: st_hi,
                ..
            },
            ChartPrimitive::Circle {
                radius: r_lo,
                fill: f_lo,
                stroke: st_lo,
                ..
            },
        ) => {
            assert!((f64::from(r_hi.get()) - 0.5 * BUBBLE_MAX_RADIUS_REGULAR_PT).abs() < 1e-5);
            assert!((f64::from(r_lo.get()) - BUBBLE_MIN_RADIUS_REGULAR_PT).abs() < 1e-5);
            assert_eq!(*f_hi, None);
            assert_eq!(*f_lo, None);
            assert_eq!(st_hi.unwrap().color, s0_color);
            assert_eq!(st_lo.unwrap().color, s0_color);
        }
        other => panic!("expected two Circles, got {other:?}"),
    }
    // Verify series legend circle swatch is hollow (`fill: None`, `stroke: Some(s0_color)`).
    let clip_idx = h_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let legend_circle = ChartPrimitive::iter_leaves(&h_out.scene.primitives[clip_idx + 1..])
        .find_map(|p| match p {
            ChartPrimitive::Circle { fill, stroke, .. } => Some((*fill, *stroke)),
            _ => None,
        })
        .expect("expected bubble series legend circle swatch");
    assert_eq!(legend_circle.0, None);
    assert_eq!(legend_circle.1.unwrap().color, s0_color);

    // Compact floor check (2.25pt min, 10.0pt max, 0.75pt stroke).
    let compact_out = render_bubble(
        &hollow,
        ChartViewport::new(pt(240.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let cc = clipped_children_for_plot(&compact_out.scene.primitives, compact_out.scene.plot_box);
    match (&cc[0], &cc[1]) {
        (
            ChartPrimitive::Circle {
                radius: r_hi,
                stroke: st_hi,
                ..
            },
            ChartPrimitive::Circle { radius: r_lo, .. },
        ) => {
            assert!((f64::from(r_hi.get()) - 0.5 * BUBBLE_MAX_RADIUS_COMPACT_PT).abs() < 1e-5);
            assert!((f64::from(r_lo.get()) - BUBBLE_MIN_RADIUS_COMPACT_PT).abs() < 1e-5);
            assert!((st_hi.unwrap().width.get() - 0.75).abs() < 1e-5);
        }
        other => panic!("expected two Circles, got {other:?}"),
    }
}

#[test]
fn c08_scenario_5_bubble_size_legend_samples_stacking_wrapping_and_collisions() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(300.0)).unwrap();

    // Pure deterministic sample selection: [0, 25, 50, 75, 100] -> [25, 50, 100].
    let samples = compute_bubble_size_legend_samples(10.0, 100.0).unwrap();
    assert_eq!(samples.values, vec![25.0, 50.0, 100.0]);
    let single = compute_bubble_size_legend_samples(50.0, 50.0).unwrap();
    assert_eq!(single.values, vec![50.0]);

    let make_bubble =
        |loc: Option<BubbleSizeLegendLoc>, series_loc: Option<ChartLegendLoc>| BubbleInput {
            size_legend_style: None,
            series: vec![BubbleSeriesInput {
                name: "EMEA".to_owned(),
                points: vec![
                    BubblePointInput {
                        x: 10.0,
                        y: 20.0,
                        size: 25.0,
                        label: None,
                    },
                    BubblePointInput {
                        x: 80.0,
                        y: 70.0,
                        size: 100.0,
                        label: None,
                    },
                ],
                color: None,
            }],
            x_axis_label: Some("Growth".to_owned()),
            y_axis_label: Some("Margin".to_owned()),
            x_value_fmt: None,
            y_value_fmt: None,
            x_lim: Some((0.0, 100.0)),
            y_lim: Some((0.0, 100.0)),
            x_domain_mode: None,
            y_domain_mode: None,
            x_scale: crate::spec::NumericScaleKind::Linear,
            y_scale: crate::spec::NumericScaleKind::Linear,
            size_label: Some("Revenue".to_owned()),
            size_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
            size_max: None,
            size_legend_loc: loc,
            fill_opacity: None,
            legend_loc: series_loc,
            legend_ncol: None,
            marks: Vec::new(),
            chrome: crate::charts::XyChrome::default(),
        };

    // Default (Bottom) + Bottom series legend -> merges onto ONE shared row when both fit horizontally.
    let both_bot = render_bubble(
        &make_bubble(None, Some(ChartLegendLoc::Bottom)),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        both_bot.diagnostics.is_empty(),
        "{:?}",
        both_bot.diagnostics
    );
    let (series_x, series_y) = both_bot
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "EMEA" => {
                Some((t.position.x.get(), t.position.y.get()))
            }
            _ => None,
        })
        .unwrap();
    let (size_title_x, size_title_y) = both_bot
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Revenue" => {
                Some((t.position.x.get(), t.position.y.get()))
            }
            _ => None,
        })
        .unwrap();
    let x_label_y = both_bot
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Growth" => Some(t.position.y.get()),
            _ => None,
        })
        .unwrap();
    assert!(
        x_label_y < series_y && (series_y - size_title_y).abs() < 0.01 && series_x < size_title_x,
        "expected shared bottom row: x_label_y={x_label_y}, series=({series_x},{series_y}), size=({size_title_x},{size_title_y})"
    );

    // 1:1 true-scale hollow circle radii match bubble_radius(sample, 100.0, false).
    let clip_idx = both_bot
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let size_circles: Vec<f64> =
        ChartPrimitive::iter_leaves(&both_bot.scene.primitives[clip_idx + 1..])
            .filter_map(|p| match p {
                ChartPrimitive::Circle {
                    fill: None,
                    radius,
                    stroke: Some(st),
                    ..
                } if st.color == theme.muted_label_color => Some(f64::from(radius.get())),
                _ => None,
            })
            .collect();
    assert_eq!(size_circles.len(), 3);
    for (actual, sample_val) in size_circles.iter().zip([25.0, 50.0, 100.0]) {
        assert!((actual - bubble_radius(sample_val, 100.0, false)).abs() < 1e-4);
    }

    // Both Top -> merges onto ONE shared row above yAxisLabel when both fit horizontally.
    let both_top = render_bubble(
        &make_bubble(Some(BubbleSizeLegendLoc::Top), Some(ChartLegendLoc::Top)),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        both_top.diagnostics.is_empty(),
        "{:?}",
        both_top.diagnostics
    );
    let (top_series_x, top_series_y) = both_top
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "EMEA" => {
                Some((t.position.x.get(), t.position.y.get()))
            }
            _ => None,
        })
        .unwrap();
    let (top_size_x, top_size_y) = both_top
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Revenue" => {
                Some((t.position.x.get(), t.position.y.get()))
            }
            _ => None,
        })
        .unwrap();
    let top_y_label_y = both_top
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Margin" => Some(t.position.y.get()),
            _ => None,
        })
        .unwrap();
    assert!(
        (top_series_y - top_size_y).abs() < 0.01
            && top_series_x < top_size_x
            && top_series_y < top_y_label_y,
        "expected shared top row: series=({top_series_x},{top_series_y}), size=({top_size_x},{top_size_y}), y_label_y={top_y_label_y}"
    );

    // Wide series list exceeding combined single-row width -> falls back to stacked bands cleanly
    // on both Bottom+Bottom and Top+Top.
    let mut wide_legend = make_bubble(None, Some(ChartLegendLoc::Bottom));
    wide_legend.series = vec![
        BubbleSeriesInput {
            name: "North America Core".to_owned(),
            points: vec![BubblePointInput {
                x: 10.0,
                y: 20.0,
                size: 25.0,
                label: None,
            }],
            color: None,
        },
        BubbleSeriesInput {
            name: "Europe & UK Grid".to_owned(),
            points: vec![BubblePointInput {
                x: 20.0,
                y: 40.0,
                size: 50.0,
                label: None,
            }],
            color: None,
        },
        BubbleSeriesInput {
            name: "Asia-Pacific Utility".to_owned(),
            points: vec![BubblePointInput {
                x: 30.0,
                y: 60.0,
                size: 100.0,
                label: None,
            }],
            color: None,
        },
    ];
    let stacked_bot = render_bubble(&wide_legend, vp, &theme, &shaper).unwrap();
    assert!(
        stacked_bot.diagnostics.is_empty(),
        "{:?}",
        stacked_bot.diagnostics
    );
    let sb_series_y = stacked_bot
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "North America Core" => {
                Some(t.position.y.get())
            }
            _ => None,
        })
        .unwrap();
    let sb_size_y = stacked_bot
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Revenue" => Some(t.position.y.get()),
            _ => None,
        })
        .unwrap();
    let sb_x_label_y = stacked_bot
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Growth" => Some(t.position.y.get()),
            _ => None,
        })
        .unwrap();
    assert!(sb_x_label_y < sb_series_y && sb_series_y < sb_size_y);
    assert!(
        both_bot.scene.plot_box.height().get() > stacked_bot.scene.plot_box.height().get(),
        "shared single-row legend must preserve strictly taller plotBox than stacked fallback"
    );

    let mut wide_top = wide_legend;
    wide_top.legend_loc = Some(ChartLegendLoc::Top);
    wide_top.size_legend_loc = Some(BubbleSizeLegendLoc::Top);
    let stacked_top = render_bubble(&wide_top, vp, &theme, &shaper).unwrap();
    assert!(
        stacked_top.diagnostics.is_empty(),
        "{:?}",
        stacked_top.diagnostics
    );
    let st_series_y = stacked_top
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "North America Core" => {
                Some(t.position.y.get())
            }
            _ => None,
        })
        .unwrap();
    let st_size_y = stacked_top
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Revenue" => Some(t.position.y.get()),
            _ => None,
        })
        .unwrap();
    let st_y_label_y = stacked_top
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Margin" => Some(t.position.y.get()),
            _ => None,
        })
        .unwrap();
    assert!(st_series_y < st_size_y && st_size_y < st_y_label_y);

    // Constant size -> single sample circle.
    let mut constant_spec = make_bubble(Some(BubbleSizeLegendLoc::Bottom), None);
    constant_spec.series[0].points[0].size = 100.0;
    let const_out = render_bubble(&constant_spec, vp, &theme, &shaper).unwrap();
    let c_clip = const_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let const_circles = ChartPrimitive::iter_leaves(&const_out.scene.primitives[c_clip + 1..])
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Circle {
                    fill: None,
                    stroke: Some(st),
                    ..
                } if st.color == theme.muted_label_color
            )
        })
        .count();
    assert_eq!(const_circles, 1);

    // None omits size legend completely.
    let none_out = render_bubble(
        &make_bubble(Some(BubbleSizeLegendLoc::None), None),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        !none_out
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Revenue"))
    );

    // Narrow viewport wraps size legend across multiple rows inside [pad_outer, vw - pad_outer].
    let wrap_spec = XyCartesianFrameSpec {
        size_legend: Some(BubbleSizeLegendSpec {
            style: crate::spec::BubbleSizeLegendStyle::Inline,
            loc: BubbleSizeLegendLoc::Bottom,
            title: Some("Annual Revenue Scale".to_owned()),
            stroke_width: pt(0.75),
            samples: vec![
                BubbleSizeLegendSample {
                    label: "$25,000M".to_owned(),
                    radius: pt(5.0),
                },
                BubbleSizeLegendSample {
                    label: "$50,000M".to_owned(),
                    radius: pt(7.07),
                },
                BubbleSizeLegendSample {
                    label: "$100,000M".to_owned(),
                    radius: pt(10.0),
                },
            ],
        }),
        ..base_xy_frame_spec()
    };
    let narrow_vp = ChartViewport::new(pt(180.0), pt(260.0)).unwrap();
    let mut external_boxes_count = 0_usize;
    let wrap_out = render_xy_cartesian_frame_with(&wrap_spec, narrow_vp, &theme, &shaper, |ctx| {
        external_boxes_count = ctx.external_legend_boxes.len();
        for entry in ctx.external_legend_boxes {
            let l = entry.rect.x().get();
            let r = entry.rect.right().unwrap().get();
            assert!(l >= 4.0 - 1e-3, "wrapped box left {l} < pad_outer");
            assert!(r <= 176.0 + 1e-3, "wrapped box right {r} > vw - pad_outer");
        }
        // Prove emitted size-legend bounds trigger unified CHART_LABEL_COLLISION detection.
        let overlapping_label = LabeledRect {
            rect: ctx.external_legend_boxes[0].rect,
            text: "Bubble A".to_owned(),
        };
        finalize_xy_overlay_marks_and_collisions(
            ctx,
            &[],
            XyAxisLimitKinds {
                x: AxisLimitKind::Explicit,
                y: AxisLimitKind::Explicit,
            },
            "bubble",
            &[overlapping_label],
            &SeriesObstacles::default(),
        )?;
        Ok(())
    })
    .unwrap();
    assert_eq!(external_boxes_count, 4); // title + 3 samples participate in collision obstacles
    assert!(wrap_out.diagnostics.iter().any(|d| {
        d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error
    }));
    let circle_ys: Vec<f32> = iter_unclipped_leaves(&wrap_out.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Circle { center, .. } => Some(center.y.get()),
            _ => None,
        })
        .collect();
    assert_eq!(circle_ys.len(), 3);
    assert!(
        circle_ys.windows(2).any(|w| (w[0] - w[1]).abs() > 1.0),
        "expected wrapped multi-row size legend, got ys={circle_ys:?}"
    );
}

#[test]
fn c08_scenario_6_direct_point_labels_inside_fit_fallback_edge_and_collisions() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(280.0)).unwrap();

    // 1. Uncovered large dark bubble fits short label "DE" centered inside with white contrasting color & no pill.
    let dark_navy = rgb(15, 23, 42);
    let uncovered = BubbleInput {
        size_legend_style: None,
        series: vec![BubbleSeriesInput {
            name: "Core".to_owned(),
            points: vec![BubblePointInput {
                x: 50.0,
                y: 50.0,
                size: 100.0,
                label: Some("DE".to_owned()),
            }],
            color: Some(dark_navy),
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        size_label: None,
        size_fmt: None,
        size_max: None,
        size_legend_loc: Some(BubbleSizeLegendLoc::None),
        fill_opacity: Some(1.0),
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let u_out = render_bubble(&uncovered, vp, &theme, &shaper).unwrap();
    assert!(u_out.diagnostics.is_empty(), "{:?}", u_out.diagnostics);
    let clip_idx = u_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let bubble_center =
        match clipped_children_for_plot(&u_out.scene.primitives, u_out.scene.plot_box)[0] {
            ChartPrimitive::Circle { center, .. } => center,
            ref other => panic!("expected Circle, got {other:?}"),
        };
    let unclipped = &u_out.scene.primitives[clip_idx + 1..];
    assert!(
        !ChartPrimitive::iter_leaves(unclipped).any(|p| matches!(p, ChartPrimitive::Rect { .. })),
        "inside-bubble label must not emit a backdrop pill"
    );
    let de_txt = ChartPrimitive::iter_leaves(unclipped)
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "DE" => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(de_txt.position, *bubble_center);
    assert_eq!(de_txt.anchor, ChartTextAnchor::Middle);
    assert_eq!(de_txt.baseline, ChartTextBaseline::CapCenter);
    assert_eq!(de_txt.color, theme.marker_halo_color); // white on dark navy

    // 2. Large bubble covered at center by a smaller bubble drawn later falls back to perimeter.
    let mut covered = uncovered.clone();
    covered.series[0].points.push(BubblePointInput {
        x: 50.0,
        y: 50.0,
        size: 16.0,
        label: None,
    });
    let cov_out = render_bubble(&covered, vp, &theme, &shaper).unwrap();
    let cov_txt = cov_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "DE" => Some(t),
            _ => None,
        })
        .unwrap();
    assert_ne!(
        cov_txt.position, *bubble_center,
        "covered bubble must fall back off center"
    );
    assert_eq!(cov_txt.color, theme.label_color);

    // 3. Edge-straddling large bubble at x=0 (center on plot_box left edge): centered text exceeds plot_aabb,
    //    so it must NOT center inside the clipped overhang (Precision Note 2).
    let mut edge_bubble = uncovered;
    edge_bubble.series[0].points[0].x = 0.0;
    let edge_out = render_bubble(&edge_bubble, vp, &theme, &shaper).unwrap();
    let edge_txt = edge_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "DE" => Some(t),
            _ => None,
        })
        .unwrap();
    let edge_x = edge_out.scene.plot_box.x().get();
    assert!(
        (edge_txt.position.x.get() - edge_x).abs() > 1.0,
        "edge-straddling bubble label must fall back off clipped left edge"
    );

    // 4. Unoccluded scatter label emits NO backdrop pill; surrounded scatter label emits callout_fill pill.
    let clean_scatter = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "S".to_owned(),
            points: vec![ScatterPointInput {
                x: 50.0,
                y: 50.0,
                label: Some("Solo".to_owned()),
            }],
            color: None,
            shape: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let cs_out = render_scatter(&clean_scatter, vp, &theme, &shaper).unwrap();
    let cs_clip = cs_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    assert!(
        !ChartPrimitive::iter_leaves(&cs_out.scene.primitives[cs_clip + 1..])
            .any(|p| matches!(p, ChartPrimitive::Rect { .. }))
    );

    // Dense grid of unlabeled points surrounding (50, 50) forces backdrop pill on "Crowded".
    let mut crowded_pts = vec![ScatterPointInput {
        x: 50.0,
        y: 50.0,
        label: Some("Crowded".to_owned()),
    }];
    for dx in -10..=10 {
        for dy in -10..=10 {
            if dx == 0 && dy == 0 {
                continue;
            }
            crowded_pts.push(ScatterPointInput {
                x: 50.0 + (dx as f64) * 1.8,
                y: 50.0 + (dy as f64) * 2.5,
                label: None,
            });
        }
    }
    let crowded_scatter = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "S".to_owned(),
            points: crowded_pts,
            color: None,
            shape: None,
        }],
        ..clean_scatter.clone()
    };
    let cr_out = render_scatter(&crowded_scatter, vp, &theme, &shaper).unwrap();
    let cr_clip = cr_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    assert!(
        ChartPrimitive::iter_leaves(&cr_out.scene.primitives[cr_clip + 1..]).any(|p| {
            matches!(
                p,
                ChartPrimitive::Rect {
                    fill: Some(c),
                    stroke: None,
                    ..
                } if *c == theme.callout_fill
            )
        })
    );

    // 5a. 10 duplicate (x, y) labeled points escalate cleanly via the 3-tier x 8-direction radial
    // leader fallback (32 total slots) with `ChartPart::Leader` lines and zero collisions.
    let dup_10_pts: Vec<ScatterPointInput> = (0..10)
        .map(|i| ScatterPointInput {
            x: 50.0,
            y: 50.0,
            label: Some(format!("DupLabel{i}")),
        })
        .collect();
    let dup_10_out = render_scatter(
        &ScatterInput {
            series: vec![ScatterSeriesInput {
                name: "S".to_owned(),
                points: dup_10_pts,
                color: None,
                shape: None,
            }],
            ..clean_scatter.clone()
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        dup_10_out.diagnostics.is_empty(),
        "expected radial leader fallback to resolve 10 clustered points cleanly: {:?}",
        dup_10_out.diagnostics
    );

    // 5b. Tightly packed duplicate (x, y) labeled points exceeding all 32 slots (8 Tier-0 + 24 radial)
    // still emit CHART_LABEL_COLLISION (Error).
    let dup_pts: Vec<ScatterPointInput> = (0..36)
        .map(|i| ScatterPointInput {
            x: 50.0,
            y: 50.0,
            label: Some(format!("DupLabel{i}")),
        })
        .collect();
    let dup_out = render_scatter(
        &ScatterInput {
            series: vec![ScatterSeriesInput {
                name: "S".to_owned(),
                points: dup_pts,
                color: None,
                shape: None,
            }],
            ..clean_scatter
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let diag = dup_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION for 36 duplicate labeled points");
    assert_eq!(diag.severity, Severity::Error);
}

#[test]
fn c08_scenario_7_auto_domain_headroom_and_explicit_limit_clipping() {
    use crate::charts::xy::{
        BUBBLE_AUTO_PAD_FRACTION, SCATTER_AUTO_PAD_FRACTION, compute_xy_auto_headroom,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // Positive ZeroAnchored keeps 0.0 anchor (pads hi only).
    assert_eq!(
        compute_xy_auto_headroom(
            &[10.0, 100.0],
            crate::spec::NumericScaleKind::Linear,
            ValueDomainMode::ZeroAnchored,
            SCATTER_AUTO_PAD_FRACTION,
            "series",
        )
        .unwrap(),
        vec![105.0]
    );
    // Negative ZeroAnchored keeps 0.0 anchor (pads lo only).
    assert_eq!(
        compute_xy_auto_headroom(
            &[-100.0, -10.0],
            crate::spec::NumericScaleKind::Linear,
            ValueDomainMode::ZeroAnchored,
            BUBBLE_AUTO_PAD_FRACTION,
            "series",
        )
        .unwrap(),
        vec![-112.0]
    );
    // Mixed-sign AutoFit pads both ends.
    assert_eq!(
        compute_xy_auto_headroom(
            &[-50.0, 50.0],
            crate::spec::NumericScaleKind::Linear,
            ValueDomainMode::AutoFit,
            SCATTER_AUTO_PAD_FRACTION,
            "series",
        )
        .unwrap(),
        vec![-55.0, 55.0]
    );
    // Degenerate single point / constant axis under AutoFit returns empty headroom.
    assert!(
        compute_xy_auto_headroom(
            &[42.0],
            crate::spec::NumericScaleKind::Linear,
            ValueDomainMode::AutoFit,
            BUBBLE_AUTO_PAD_FRACTION,
            "series",
        )
        .unwrap()
        .is_empty()
    );
    // Overflow fails fast.
    assert!(
        compute_xy_auto_headroom(
            &[-1e308, 1e308],
            crate::spec::NumericScaleKind::Linear,
            ValueDomainMode::AutoFit,
            SCATTER_AUTO_PAD_FRACTION,
            "series",
        )
        .is_err()
    );

    // Single-point scatter expands cleanly via compute_nice_linear_domain.
    let single_pt = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "One".to_owned(),
            points: vec![ScatterPointInput {
                x: 50.0,
                y: 0.0,
                label: Some("Solo".to_owned()),
            }],
            color: None,
            shape: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: None,
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let s_out = render_scatter(&single_pt, vp, &theme, &shaper).unwrap();
    assert!(s_out.diagnostics.is_empty(), "{:?}", s_out.diagnostics);
    assert_eq!(s_out.scene.clip_state, ChartClipState::Unclipped);

    // Explicit xLim only clips out-of-range point and omits BOTH marker and label.
    let clipped_scatter = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "S".to_owned(),
            points: vec![
                ScatterPointInput {
                    x: 10.0,
                    y: 20.0,
                    label: Some("In".to_owned()),
                },
                ScatterPointInput {
                    x: 150.0,
                    y: 80.0,
                    label: Some("Out".to_owned()),
                },
            ],
            color: None,
            shape: None,
        }],
        x_lim: Some((0.0, 100.0)),
        y_lim: None,
        ..single_pt.clone()
    };
    let cl_out = render_scatter(&clipped_scatter, vp, &theme, &shaper).unwrap();
    assert_eq!(cl_out.scene.clip_state, ChartClipState::Clipped);
    assert_eq!(
        clipped_children_for_plot(&cl_out.scene.primitives, cl_out.scene.plot_box).len(),
        1
    );
    assert!(
        cl_out
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "In"))
    );
    assert!(
        !cl_out
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Out"))
    );

    // Explicit limits that enclose all points stay Unclipped.
    let unclipped_scatter = ScatterInput {
        x_lim: Some((0.0, 200.0)),
        y_lim: Some((0.0, 100.0)),
        ..clipped_scatter
    };
    let uc_out = render_scatter(&unclipped_scatter, vp, &theme, &shaper).unwrap();
    assert_eq!(uc_out.scene.clip_state, ChartClipState::Unclipped);
    assert_eq!(
        clipped_children_for_plot(&uc_out.scene.primitives, uc_out.scene.plot_box).len(),
        2
    );
}

#[test]
fn c08_scenario_9_too_small_and_missing_glyph_parity() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();

    let bubble = BubbleInput {
        size_legend_style: None,
        series: vec![BubbleSeriesInput {
            name: "Series \u{4E00}".to_owned(),
            points: vec![BubblePointInput {
                x: 10.0,
                y: 20.0,
                size: 50.0,
                label: Some("Pt \u{4E01}".to_owned()),
            }],
            color: None,
        }],
        x_axis_label: Some("X \u{4E03}".to_owned()),
        y_axis_label: Some("Y \u{4E07}".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: None,
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        size_label: Some("Sz \u{4E08}".to_owned()),
        size_fmt: None,
        size_max: None,
        size_legend_loc: Some(BubbleSizeLegendLoc::Bottom),
        fill_opacity: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: Some(NonZeroUsize::new(1).unwrap()),
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };

    let out = render_bubble(&bubble, tiny_vp, &theme, &shaper).unwrap();
    assert!(out.scene.primitives.is_empty());
    assert!(
        out.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let mg = out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("expected MISSING_GLYPH alongside CHART_TOO_SMALL");
    for cp in ["U+4E00", "U+4E01", "U+4E03", "U+4E07", "U+4E08"] {
        assert!(
            mg.message.contains(cp),
            "expected {cp} in message: {}",
            mg.message
        );
    }

    // When sizeLegendLoc is None, unrendered sizeLabel must NOT emit MISSING_GLYPH.
    let hidden_size = BubbleInput {
        series: vec![BubbleSeriesInput {
            name: "Plain".to_owned(),
            points: vec![BubblePointInput {
                x: 10.0,
                y: 20.0,
                size: 50.0,
                label: None,
            }],
            color: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        size_label: Some("Hidden \u{4E08}".to_owned()),
        size_legend_loc: Some(BubbleSizeLegendLoc::None),
        ..bubble
    };
    let hidden_out = render_bubble(
        &hidden_size,
        ChartViewport::new(pt(420.0), pt(240.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        !hidden_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph),
        "unrendered sizeLabel must not report MISSING_GLYPH: {:?}",
        hidden_out.diagnostics
    );
}

#[test]
fn xy_frame_populates_resolved_domains_for_readable_and_too_small_viewports() {
    use crate::charts::scene::{ChartAxisBounds, ChartResolvedDomains};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let readable_vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();

    let spec = XyCartesianFrameSpec {
        x_domain_values: vec![10.0, 45.0],
        x_extra_domain_values: Vec::new(),
        x_scale: crate::spec::NumericScaleKind::Linear,
        x_domain_mode: ValueDomainMode::AutoFit,
        x_explicit_lim: Some((0.0, 50.0)),
        x_axis_label: Some("X".to_owned()),
        x_value_fmt: None,
        y_domain_values: vec![-15.0, 35.0],
        y_extra_domain_values: Vec::new(),
        y_scale: crate::spec::NumericScaleKind::Linear,
        y_domain_mode: ValueDomainMode::AutoFit,
        y_explicit_lim: None,
        y_axis_label: Some("Y".to_owned()),
        y_value_fmt: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        size_legend: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::XyChrome::default(),
    };

    let solved_readable = solve_xy_plot_box(&spec, readable_vp, &theme, &shaper).unwrap();
    let out_readable = render_xy_cartesian_frame(&spec, readable_vp, &theme, &shaper).unwrap();
    assert!(out_readable.diagnostics.is_empty());
    assert_eq!(
        out_readable.scene.domains,
        Some(ChartResolvedDomains::Xy {
            x: ChartAxisBounds::new(0.0, 50.0).unwrap(),
            y: ChartAxisBounds::new(
                solved_readable.y_domain.min(),
                solved_readable.y_domain.max()
            )
            .unwrap(),
            x_scale: crate::spec::NumericScaleKind::Linear,
            y_scale: crate::spec::NumericScaleKind::Linear,
        })
    );
    assert_eq!(out_readable.scene.segment_labels, None);
    assert_eq!(out_readable.scene.polar, None);

    let solved_tiny = solve_xy_plot_box(&spec, tiny_vp, &theme, &shaper).unwrap();
    let out_tiny = render_xy_cartesian_frame(&spec, tiny_vp, &theme, &shaper).unwrap();
    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert_eq!(
        out_tiny.scene.domains,
        Some(ChartResolvedDomains::Xy {
            x: ChartAxisBounds::new(0.0, 50.0).unwrap(),
            y: ChartAxisBounds::new(solved_tiny.y_domain.min(), solved_tiny.y_domain.max())
                .unwrap(),
            x_scale: crate::spec::NumericScaleKind::Linear,
            y_scale: crate::spec::NumericScaleKind::Linear,
        })
    );
    assert_eq!(out_tiny.scene.segment_labels, None);
    assert_eq!(out_tiny.scene.polar, None);
    assert_eq!(out_tiny.scene.legend, None);
}

#[test]
fn telemetry_xy_corner_legend_overlap_and_bubble_size_legend_culprits() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();

    // 1. Scatter with UpperLeft corner legend overlapping point at (5, 95) vs clean LowerRight.
    let scatter_overlap = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "Series Alpha".to_owned(),
            points: vec![
                ScatterPointInput {
                    x: 5.0,
                    y: 95.0,
                    label: None,
                },
                ScatterPointInput {
                    x: 15.0,
                    y: 90.0,
                    label: None,
                },
            ],
            color: None,
            shape: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let out_ov = render_scatter(&scatter_overlap, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_ov.scene.legend,
        Some(ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::UpperLeft,
            overlaps_series: true,
        })
    );

    let scatter_clean = ScatterInput {
        legend_loc: Some(ChartLegendLoc::LowerRight),
        ..scatter_overlap
    };
    let out_clean = render_scatter(&scatter_clean, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_clean.scene.legend,
        Some(ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::LowerRight,
            overlaps_series: false,
        })
    );

    // 2. Bubble with wide overflowing sizeLegend title reports named title in CHART_LABEL_COLLISION.
    let bubble_oob = BubbleInput {
        size_legend_style: None,
        series: vec![BubbleSeriesInput {
            name: "EMEA".to_owned(),
            points: vec![
                BubblePointInput {
                    x: 20.0,
                    y: 30.0,
                    size: 10.0,
                    label: None,
                },
                BubblePointInput {
                    x: 70.0,
                    y: 60.0,
                    size: 100.0,
                    label: None,
                },
            ],
            color: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        size_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        fill_opacity: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        size_legend_loc: Some(BubbleSizeLegendLoc::Top),
        size_label: Some("Extremely Wide Overflowing Bubble Size Metric Title".to_owned()),
        size_max: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let out_bubble = render_bubble(
        &bubble_oob,
        ChartViewport::new(pt(150.0), pt(180.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(
        out_bubble.scene.legend, None,
        "bubble sizeLegend does not populate series ChartLegendStats"
    );
    let diag = out_bubble
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION for overflowing bubble sizeLegend title");
    assert!(
        diag.message
            .contains("legend entry outside chart bounds [\"Extremely Wide Overflowi...\"]"),
        "expected named bubble sizeLegend culprit, got: {}",
        diag.message
    );
}

#[test]
fn editorial_tier_1a_scenarios_2_3_4_5_6_xy_chrome_top_axis_row_sharing_and_tick_marks() {
    use crate::charts::{
        ChartVisibility, TickUnitMode, XAxisPosition, XyChrome, XyGridlinesMode, XyTickMarksMode,
        XyZeroBaselineMode,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let wide_vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();
    let narrow_vp = ChartViewport::new(pt(240.0), pt(220.0)).unwrap();

    // 1. Scenario 2: Independent xAxis / yAxis hiding with unmapped glyph format -> zero phantom MISSING_GLYPH + reclaimed margin.
    let mut x_hid = base_xy_frame_spec();
    x_hid.x_value_fmt = Some(ValueFormatSpec::parse("\u{4E00}{:.0f}").unwrap());
    x_hid.y_value_fmt = Some(ValueFormatSpec::parse("${:.0f}M").unwrap());
    x_hid.x_axis_label = Some("X Metric".to_owned());
    x_hid.y_axis_label = Some("Y Metric".to_owned());
    x_hid.chrome.x_axis = ChartVisibility::Hidden;
    let out_xh = render_xy_cartesian_frame(&x_hid, wide_vp, &theme, &shaper).unwrap();
    assert!(out_xh.diagnostics.is_empty(), "{:?}", out_xh.diagnostics);
    assert!(
        !out_xh
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content.contains('\u{4E00}')))
    );
    assert!(
        out_xh
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "X Metric"))
    );

    let mut y_hid = base_xy_frame_spec();
    y_hid.y_value_fmt = Some(ValueFormatSpec::parse("\u{4E01}{:.0f}").unwrap());
    y_hid.chrome.y_axis = ChartVisibility::Hidden;
    let out_yh = render_xy_cartesian_frame(&y_hid, wide_vp, &theme, &shaper).unwrap();
    assert!(out_yh.diagnostics.is_empty(), "{:?}", out_yh.diagnostics);
    assert!(
        out_yh.scene.plot_box.x().get() < out_xh.scene.plot_box.x().get(),
        "hiding yAxis must reclaim left margin"
    );

    // 2. Scenario 3: ySpine: hidden + xSpine: visible + gridlines: horizontal + zeroBaseline: horizontal
    //    on x in [0, 10], y in [-20, 40] draws NO vertical line at x=0 and draws horizontal zero baseline at y=0.
    let mut xy_s3 = base_xy_frame_spec();
    xy_s3.x_domain_values = vec![0.0, 10.0];
    xy_s3.y_domain_values = vec![-20.0, 40.0];
    xy_s3.x_explicit_lim = Some((0.0, 10.0));
    xy_s3.y_explicit_lim = Some((-20.0, 40.0));
    xy_s3.chrome = XyChrome {
        y_spine: ChartVisibility::Hidden,
        x_spine: ChartVisibility::Visible,
        gridlines: XyGridlinesMode::Horizontal,
        zero_baseline: XyZeroBaselineMode::Horizontal,
        ..XyChrome::default()
    };
    let out_s3 = render_xy_cartesian_frame(&xy_s3, wide_vp, &theme, &shaper).unwrap();
    assert!(out_s3.diagnostics.is_empty(), "{:?}", out_s3.diagnostics);
    let pb_s3 = out_s3.scene.plot_box;
    let vert_lines_s3 = iter_unclipped_leaves(&out_s3.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, .. } if (start.x.get() - end.x.get()).abs() < 1e-4
            )
        })
        .count();
    assert_eq!(
        vert_lines_s3, 0,
        "hidden ySpine + horizontal gridlines/zeroBaseline must draw zero vertical lines"
    );
    let horiz_axis_s3 = iter_unclipped_leaves(&out_s3.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (start.y.get() - end.y.get()).abs() < 1e-4
            )
        })
        .count();
    assert_eq!(
        horiz_axis_s3, 2,
        "bottom xSpine (-20) + horizontal zeroBaseline (0) = 2 horizontal axis lines"
    );

    // Top-spine deduplication on yLim: [-100, 0] with xAxisPosition: Top, xSpine: Visible, zeroBaseline: Both.
    let mut xy_top_dedup = base_xy_frame_spec();
    xy_top_dedup.x_explicit_lim = Some((10.0, 50.0));
    xy_top_dedup.y_explicit_lim = Some((-100.0, 0.0));
    xy_top_dedup.chrome = XyChrome {
        x_axis_position: XAxisPosition::Top,
        x_spine: ChartVisibility::Visible,
        y_spine: ChartVisibility::Hidden,
        zero_baseline: XyZeroBaselineMode::Both,
        gridlines: XyGridlinesMode::Horizontal,
        ..XyChrome::default()
    };
    let out_td = render_xy_cartesian_frame(&xy_top_dedup, wide_vp, &theme, &shaper).unwrap();
    assert!(out_td.diagnostics.is_empty(), "{:?}", out_td.diagnostics);
    let pb_td = out_td.scene.plot_box;
    let top_zero_lines = iter_unclipped_leaves(&out_td.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (start.y.get() - pb_td.y().get()).abs() < 1e-3
                        && (end.y.get() - pb_td.y().get()).abs() < 1e-3
            )
        })
        .count();
    assert_eq!(
        top_zero_lines, 1,
        "y=0 top spine and zeroBaseline must deduplicate to 1 line"
    );
    let bot_grid_present = iter_unclipped_leaves(&out_td.scene.primitives).any(|p| {
        matches!(
            p,
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == theme.grid_color
                    && (start.y.get() - pb_td.bottom().unwrap().get()).abs() < 1e-3
                    && (end.y.get() - pb_td.bottom().unwrap().get()).abs() < 1e-3
        )
    });
    assert!(
        bot_grid_present,
        "top xSpine must NOT suppress horizontal gridline at y=-100 (plot_bottom)"
    );

    // 3. Scenario 4: XY tickMarks: Both (regular 3.5pt & compact 2.5pt) + Pass 3 hidden-axis rejections.
    for (vp, expected_len) in [(wide_vp, 3.5_f32), (narrow_vp, 2.5_f32)] {
        let mut tm_spec = base_xy_frame_spec();
        tm_spec.chrome.tick_marks = XyTickMarksMode::Both;
        let out_tm = render_xy_cartesian_frame(&tm_spec, vp, &theme, &shaper).unwrap();
        assert!(out_tm.diagnostics.is_empty(), "{:?}", out_tm.diagnostics);
        let pb = out_tm.scene.plot_box;
        let x_tm = iter_unclipped_leaves(&out_tm.scene.primitives)
            .filter(|p| {
                matches!(
                    p,
                    ChartPrimitive::Line { start, end, stroke }
                        if stroke.color == theme.axis_color
                            && (start.x.get() - end.x.get()).abs() < 1e-4
                            && (start.y.get() - pb.bottom().unwrap().get()).abs() < 1e-3
                            && ((end.y.get() - start.y.get()) - expected_len).abs() < 1e-3
                )
            })
            .count();
        let y_tm = iter_unclipped_leaves(&out_tm.scene.primitives)
            .filter(|p| {
                matches!(
                    p,
                    ChartPrimitive::Line { start, end, stroke }
                        if stroke.color == theme.axis_color
                            && (start.y.get() - end.y.get()).abs() < 1e-4
                            && (start.x.get() - pb.x().get()).abs() < 1e-3
                            && ((start.x.get() - end.x.get()) - expected_len).abs() < 1e-3
                )
            })
            .count();
        assert!(x_tm >= 2 && y_tm >= 2);
    }

    for (x_axis, y_axis, tick_marks) in [
        (
            ChartVisibility::Hidden,
            ChartVisibility::Visible,
            XyTickMarksMode::X,
        ),
        (
            ChartVisibility::Hidden,
            ChartVisibility::Visible,
            XyTickMarksMode::Both,
        ),
        (
            ChartVisibility::Visible,
            ChartVisibility::Hidden,
            XyTickMarksMode::Y,
        ),
        (
            ChartVisibility::Visible,
            ChartVisibility::Hidden,
            XyTickMarksMode::Both,
        ),
    ] {
        let mut bad = base_xy_frame_spec();
        bad.chrome.x_axis = x_axis;
        bad.chrome.y_axis = y_axis;
        bad.chrome.tick_marks = tick_marks;
        assert!(matches!(
            solve_xy_plot_box(&bad, wide_vp, &theme, &shaper),
            Err(ChartError::InvalidInput {
                field: "chrome.tick_marks",
                ..
            })
        ));
    }

    // 4. Scenario 5 & 6: XY top X-axis wide row-sharing vs. narrow stacking (xAxis visible & hidden),
    //    tickUnits: TopOnly, scatter + bubble (sizeLegendLoc: Top) clean render.
    let mut top_labels_spec = base_xy_frame_spec();
    top_labels_spec.x_axis_label = Some("EV / Sales Multiple".to_owned());
    top_labels_spec.y_axis_label = Some("EBITDA Margin (%)".to_owned());
    top_labels_spec.x_value_fmt = Some(ValueFormatSpec::parse("{:.0f}x").unwrap());
    top_labels_spec.y_value_fmt = Some(ValueFormatSpec::parse("${:.0f}M").unwrap());
    top_labels_spec.chrome = XyChrome {
        x_axis_position: XAxisPosition::Top,
        tick_marks: XyTickMarksMode::Both,
        tick_units: TickUnitMode::TopOnly,
        ..XyChrome::default()
    };

    // Wide viewport shares one row cleanly.
    let out_wide = render_xy_cartesian_frame(&top_labels_spec, wide_vp, &theme, &shaper).unwrap();
    assert!(
        out_wide.diagnostics.is_empty(),
        "{:?}",
        out_wide.diagnostics
    );
    fn find_lbl<'a>(out: &'a crate::charts::ChartOutput, s: &str) -> &'a crate::charts::ChartText {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == s => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing `{s}`"))
    }
    let y_wide = find_lbl(&out_wide, "EBITDA Margin (%)");
    let x_wide = find_lbl(&out_wide, "EV / Sales Multiple");
    assert!(
        (y_wide.position.y.get() - x_wide.position.y.get()).abs() < 1e-3,
        "wide viewport must share one row for yAxisLabel and xAxisLabel"
    );
    // Tick units TopOnly: terminal X tick ends with `x`, terminal Y tick starts with `$` and ends with `M`.
    let x_tick_texts: Vec<&str> = out_wide
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.tnum && t.anchor == ChartTextAnchor::Middle && t.weight == 400 =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    let y_tick_texts: Vec<&str> = out_wide
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.tnum && t.anchor == ChartTextAnchor::End && t.weight == 400 =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert!(x_tick_texts.last().unwrap().ends_with('x'));
    assert!(
        x_tick_texts[..x_tick_texts.len() - 1]
            .iter()
            .all(|s| !s.ends_with('x'))
    );
    assert!(y_tick_texts.last().unwrap().starts_with('$'));
    assert!(
        y_tick_texts[..y_tick_texts.len() - 1]
            .iter()
            .all(|s| !s.contains('$'))
    );

    // Narrow viewport stacks yAxisLabel strictly above xAxisLabel (both with xAxis Visible and Hidden).
    for x_vis in [ChartVisibility::Visible, ChartVisibility::Hidden] {
        let mut narrow_spec = top_labels_spec.clone();
        narrow_spec.chrome.x_axis = x_vis;
        narrow_spec.chrome.tick_marks = if x_vis == ChartVisibility::Hidden {
            XyTickMarksMode::Y
        } else {
            XyTickMarksMode::Both
        };
        let out_narrow =
            render_xy_cartesian_frame(&narrow_spec, narrow_vp, &theme, &shaper).unwrap();
        assert!(
            out_narrow.diagnostics.is_empty(),
            "x_vis={x_vis:?}: {:?}",
            out_narrow.diagnostics
        );
        let yn = find_lbl(&out_narrow, "EBITDA Margin (%)");
        let xn = find_lbl(&out_narrow, "EV / Sales Multiple");
        assert!(
            yn.position.y.get() < xn.position.y.get(),
            "narrow viewport (x_vis={x_vis:?}) must stack yAxisLabel ({}) above xAxisLabel ({})",
            yn.position.y.get(),
            xn.position.y.get()
        );
    }

    // Bubble with sizeLegendLoc: Top + xAxisPosition: Top renders cleanly with zero collisions.
    let bubble_top = BubbleInput {
        size_legend_style: None,
        series: vec![BubbleSeriesInput {
            name: "Core".to_owned(),
            points: vec![
                BubblePointInput {
                    x: 20.0,
                    y: 30.0,
                    size: 25.0,
                    label: None,
                },
                BubblePointInput {
                    x: 70.0,
                    y: 80.0,
                    size: 100.0,
                    label: None,
                },
            ],
            color: None,
        }],
        x_axis_label: Some("Growth".to_owned()),
        y_axis_label: Some("Margin".to_owned()),
        x_value_fmt: Some(ValueFormatSpec::parse("{:.0f}%").unwrap()),
        y_value_fmt: Some(ValueFormatSpec::parse("{:.0f}%").unwrap()),
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        size_label: Some("Revenue".to_owned()),
        size_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        size_max: None,
        size_legend_loc: Some(BubbleSizeLegendLoc::Top),
        fill_opacity: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: XyChrome {
            x_axis_position: XAxisPosition::Top,
            tick_marks: XyTickMarksMode::Both,
            tick_units: TickUnitMode::TopOnly,
            ..XyChrome::default()
        },
    };
    let out_bub = render_bubble(&bubble_top, wide_vp, &theme, &shaper).unwrap();
    assert!(out_bub.diagnostics.is_empty(), "{:?}", out_bub.diagnostics);
    assert!(pb_s3.width().get() > 0.0);
}

#[test]
fn editorial_2b_scenario_3_log10_frame_chrome_minor_ticks_density_zero_baseline_and_hidden_axis() {
    use crate::charts::scene::{ChartAxisBounds, ChartResolvedDomains};
    use crate::charts::tag::{ChartChromeKind, ChartTag};
    use crate::charts::{
        ChartVisibility, TickUnitMode, XAxisPosition, XyChrome, XyGridlinesMode, XyTickMarksMode,
        XyZeroBaselineMode,
    };
    use crate::spec::NumericScaleKind;

    const GRIDLINE_WIDTH_PT: f32 = 0.5;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let wide_vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();
    let compact_vp = ChartViewport::new(pt(240.0), pt(170.0)).unwrap();

    let mut base = base_xy_frame_spec();
    base.x_domain_values = vec![1.0, 1_000.0];
    base.x_scale = NumericScaleKind::Log10;
    base.x_explicit_lim = Some((1.0, 1_000.0));
    base.x_value_fmt = None;
    base.y_domain_values = vec![10.0, 10_000.0];
    base.y_scale = NumericScaleKind::Log10;
    base.y_explicit_lim = Some((10.0, 10_000.0));
    base.y_value_fmt = None;

    // 1. Default `tickMarks: "none"` emits zero minor ticks and skips zero baselines on both log axes.
    let mut default_log = base.clone();
    default_log.chrome.zero_baseline = XyZeroBaselineMode::Both;
    let out_def = render_xy_cartesian_frame(&default_log, wide_vp, &theme, &shaper).unwrap();
    assert!(out_def.diagnostics.is_empty(), "{:?}", out_def.diagnostics);
    assert_eq!(out_def.scene.zero_baseline, None);
    assert_eq!(
        out_def.scene.domains,
        Some(ChartResolvedDomains::Xy {
            x: ChartAxisBounds::new(1.0, 1_000.0).unwrap(),
            y: ChartAxisBounds::new(10.0, 10_000.0).unwrap(),
            x_scale: NumericScaleKind::Log10,
            y_scale: NumericScaleKind::Log10,
        })
    );
    let pb_def = out_def.scene.plot_box;
    let minor_like_def = iter_unclipped_leaves(&out_def.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (stroke.width.get() - GRIDLINE_WIDTH_PT).abs() < 1e-4
                        && ((start.x.get() - end.x.get()).hypot(start.y.get() - end.y.get()) < 3.0)
            )
        })
        .count();
    assert_eq!(
        minor_like_def, 0,
        "tickMarks: none must emit zero minor tick marks"
    );
    // Gridlines draw on major ticks only: [1, 10, 100, 1000] = 4 vertical gridlines (minus spine at x=1 -> 3 interior),
    // [10, 100, 1000, 10000] = 4 horizontal gridlines (minus spine at y=10 -> 3 interior).
    let vert_grids = iter_unclipped_leaves(&out_def.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.grid_color
                        && (start.x.get() - end.x.get()).abs() < 1e-4
            )
        })
        .count();
    let horiz_grids = iter_unclipped_leaves(&out_def.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.grid_color
                        && (start.y.get() - end.y.get()).abs() < 1e-4
            )
        })
        .count();
    assert_eq!(vert_grids, 3, "major-only vertical gridlines for [1, 1000]");
    assert_eq!(
        horiz_grids, 3,
        "major-only horizontal gridlines for [10, 10000]"
    );
    assert!(pb_def.width().get() > 0.0);

    // 2. Semi-log X (`xScale: Log10`, `yScale: Linear` crossing 0) with `zeroBaseline: Both` and hidden spines:
    //    skips vertical zero baseline on log X, keeps horizontal zero baseline on linear Y.
    let mut semilog_zb = base.clone();
    semilog_zb.y_scale = NumericScaleKind::Linear;
    semilog_zb.y_domain_values = vec![-20.0, 40.0];
    semilog_zb.y_explicit_lim = Some((-20.0, 40.0));
    semilog_zb.chrome = XyChrome {
        x_spine: ChartVisibility::Hidden,
        y_spine: ChartVisibility::Hidden,
        zero_baseline: XyZeroBaselineMode::Both,
        gridlines: XyGridlinesMode::None,
        ..XyChrome::default()
    };
    let out_sl_zb = render_xy_cartesian_frame(&semilog_zb, wide_vp, &theme, &shaper).unwrap();
    assert!(
        out_sl_zb.diagnostics.is_empty(),
        "{:?}",
        out_sl_zb.diagnostics
    );
    let axis_lines_sl: Vec<_> = iter_unclipped_leaves(&out_sl_zb.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == theme.axis_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        axis_lines_sl.len(),
        1,
        "semi-log with hidden spines + zeroBaseline=both must draw exactly 1 line (horizontal linear y=0)"
    );
    assert!(
        (axis_lines_sl[0].0.y.get() - axis_lines_sl[0].1.y.get()).abs() < 1e-4,
        "sole zero baseline must be horizontal"
    );

    // 3. `tickMarks: Both | X | Y` emits minor tick marks: 2.0pt regular / 1.5pt compact, 0.5pt stroke,
    //    `theme.axis_color`, tagged `Chrome(Axis)`.
    for (vp, expected_minor_len) in [(wide_vp, 2.0_f32), (compact_vp, 1.5_f32)] {
        let mut tm_both = base.clone();
        tm_both.chrome.tick_marks = XyTickMarksMode::Both;
        let out_tm = render_xy_cartesian_frame(&tm_both, vp, &theme, &shaper).unwrap();
        assert!(out_tm.diagnostics.is_empty(), "{:?}", out_tm.diagnostics);
        let pb = out_tm.scene.plot_box;

        let mut x_minor_count = 0_usize;
        let mut y_minor_count = 0_usize;
        for prim in &out_tm.scene.primitives {
            if let ChartPrimitive::Tagged { tag, children } = prim {
                let is_axis_tag = matches!(tag, ChartTag::Chrome(ChartChromeKind::Axis));
                for leaf in ChartPrimitive::iter_leaves(children) {
                    if let ChartPrimitive::Line { start, end, stroke } = leaf
                        && stroke.color == theme.axis_color
                        && (stroke.width.get() - GRIDLINE_WIDTH_PT).abs() < 1e-4
                    {
                        if (start.x.get() - end.x.get()).abs() < 1e-4
                            && (start.y.get() - pb.bottom().unwrap().get()).abs() < 1e-3
                            && ((end.y.get() - start.y.get()) - expected_minor_len).abs() < 1e-3
                        {
                            assert!(is_axis_tag, "X minor tick must be tagged Chrome(Axis)");
                            x_minor_count += 1;
                        } else if (start.y.get() - end.y.get()).abs() < 1e-4
                            && (start.x.get() - pb.x().get()).abs() < 1e-3
                            && ((start.x.get() - end.x.get()) - expected_minor_len).abs() < 1e-3
                        {
                            assert!(is_axis_tag, "Y minor tick must be tagged Chrome(Axis)");
                            y_minor_count += 1;
                        }
                    }
                }
            }
        }
        // 3 decades * 8 sub-decade minor ticks = 24 each (decade_pt well above 28pt on both viewports).
        assert_eq!(x_minor_count, 24, "expected 24 X minor ticks on {vp:?}");
        assert_eq!(y_minor_count, 24, "expected 24 Y minor ticks on {vp:?}");
    }

    // `tickMarks: X` emits X minor ticks only; `tickMarks: Y` emits Y minor ticks only.
    for (mode, expect_x, expect_y) in [
        (XyTickMarksMode::X, true, false),
        (XyTickMarksMode::Y, false, true),
    ] {
        let mut tm_one = base.clone();
        tm_one.chrome.tick_marks = mode;
        let out_one = render_xy_cartesian_frame(&tm_one, wide_vp, &theme, &shaper).unwrap();
        let pb = out_one.scene.plot_box;
        let has_x = iter_unclipped_leaves(&out_one.scene.primitives).any(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (stroke.width.get() - GRIDLINE_WIDTH_PT).abs() < 1e-4
                        && (start.x.get() - end.x.get()).abs() < 1e-4
                        && ((end.y.get() - start.y.get()) - 2.0).abs() < 1e-3
                        && (start.y.get() - pb.bottom().unwrap().get()).abs() < 1e-3
            )
        });
        let has_y = iter_unclipped_leaves(&out_one.scene.primitives).any(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (stroke.width.get() - GRIDLINE_WIDTH_PT).abs() < 1e-4
                        && (start.y.get() - end.y.get()).abs() < 1e-4
                        && ((start.x.get() - end.x.get()) - 2.0).abs() < 1e-3
                        && (start.x.get() - pb.x().get()).abs() < 1e-3
            )
        });
        assert_eq!(has_x, expect_x, "mode={mode:?}");
        assert_eq!(has_y, expect_y, "mode={mode:?}");
    }

    // 4. `xAxisPosition: Top` emits X minor ticks upward from `plot_box.y()`.
    let mut top_log = base.clone();
    top_log.chrome.x_axis_position = XAxisPosition::Top;
    top_log.chrome.tick_marks = XyTickMarksMode::X;
    let out_top = render_xy_cartesian_frame(&top_log, wide_vp, &theme, &shaper).unwrap();
    assert!(out_top.diagnostics.is_empty(), "{:?}", out_top.diagnostics);
    let pb_top = out_top.scene.plot_box;
    let upward_x_minors = iter_unclipped_leaves(&out_top.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (stroke.width.get() - GRIDLINE_WIDTH_PT).abs() < 1e-4
                        && (start.x.get() - end.x.get()).abs() < 1e-4
                        && (start.y.get() - pb_top.y().get()).abs() < 1e-3
                        && ((start.y.get() - end.y.get()) - 2.0).abs() < 1e-3
            )
        })
        .count();
    assert_eq!(
        upward_x_minors, 24,
        "xAxisPosition: Top must draw 24 upward X minor ticks from plot_box.y()"
    );

    // 5. Density suppression thresholds:
    //    (a) Sub-decade / stride == 1 suppressed when `decade_pt < 28.0pt`:
    //        y in [1, 1e4] (4 decades, 5 major ticks -> stride == 1 even on compact short height)
    //        on height 155pt -> plot height ~95pt -> ~23.75pt/decade < 28pt -> 0 Y minor ticks!
    let mut dense_sub = base.clone();
    dense_sub.y_domain_values = vec![1.0, 1e4];
    dense_sub.y_explicit_lim = Some((1.0, 1e4));
    dense_sub.chrome.tick_marks = XyTickMarksMode::Y;
    let tight_h_vp = ChartViewport::new(pt(420.0), pt(155.0)).unwrap();
    let solved_ds = solve_xy_plot_box(&dense_sub, tight_h_vp, &theme, &shaper).unwrap();
    assert!(
        matches!(
            solved_ds.y_domain,
            crate::charts::scales::NiceAxisDomain::Log10(ref d)
                if d.spacing == crate::charts::scales::LogTickSpacing::Decade { stride: 1 }
        ),
        "test setup must use stride=1 spacing, got {:?}",
        solved_ds.y_domain
    );
    let out_dense_sub = render_xy_cartesian_frame(&dense_sub, tight_h_vp, &theme, &shaper).unwrap();
    let pb_ds = out_dense_sub.scene.plot_box;
    assert!(
        pb_ds.height().get() / 4.0 < 28.0,
        "test setup must have decade_pt < 28pt, got {}",
        pb_ds.height().get() / 4.0
    );
    let ds_y_minors = iter_unclipped_leaves(&out_dense_sub.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (stroke.width.get() - GRIDLINE_WIDTH_PT).abs() < 1e-4
                        && (start.y.get() - end.y.get()).abs() < 1e-4
                        && (start.x.get() - pb_ds.x().get()).abs() < 1e-3
            )
        })
        .count();
    assert_eq!(
        ds_y_minors, 0,
        "stride=1 minor ticks must be suppressed when decade_pt < 28pt"
    );

    //    (b) `stride >= 2` suppressed when `decade_pt < 4.0pt` and emitted when `>= 4.0pt`:
    //        [1, 1e20] (20 decades, stride >= 4): on short height ~115pt -> plot_h ~72pt ->
    //        ~3.6pt/decade < 4pt (suppressed), while on wide X ~370pt -> ~18.5pt/decade >= 4pt (emitted)!
    let mut stride_spec = base.clone();
    stride_spec.x_axis_label = None;
    stride_spec.y_axis_label = None;
    stride_spec.x_domain_values = vec![1.0, 1e20];
    stride_spec.x_explicit_lim = Some((1.0, 1e20));
    stride_spec.y_domain_values = vec![1.0, 1e20];
    stride_spec.y_explicit_lim = Some((1.0, 1e20));
    stride_spec.x_value_fmt = None;
    stride_spec.y_value_fmt = None;
    stride_spec.chrome.tick_marks = XyTickMarksMode::Both;
    let wide_short_vp = ChartViewport::new(pt(540.0), pt(95.0)).unwrap();
    let out_stride =
        render_xy_cartesian_frame(&stride_spec, wide_short_vp, &theme, &shaper).unwrap();
    let pb_st = out_stride.scene.plot_box;
    assert!(
        pb_st.width().get() / 20.0 >= 4.0,
        "expected X decade_pt >= 4.0, got {}",
        pb_st.width().get() / 20.0
    );
    assert!(
        pb_st.height().get() / 20.0 < 4.0,
        "expected Y decade_pt < 4.0, got {}",
        pb_st.height().get() / 20.0
    );
    let st_x_minors = iter_unclipped_leaves(&out_stride.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (stroke.width.get() - GRIDLINE_WIDTH_PT).abs() < 1e-4
                        && (start.x.get() - end.x.get()).abs() < 1e-4
                        && (start.y.get() - pb_st.bottom().unwrap().get()).abs() < 1e-3
            )
        })
        .count();
    let st_y_minors = iter_unclipped_leaves(&out_stride.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.axis_color
                        && (stroke.width.get() - GRIDLINE_WIDTH_PT).abs() < 1e-4
                        && (start.y.get() - end.y.get()).abs() < 1e-4
                        && (start.x.get() - pb_st.x().get()).abs() < 1e-3
            )
        })
        .count();
    assert!(
        st_x_minors > 0,
        "stride>=2 X minor ticks must emit when decade_pt >= 4pt"
    );
    assert_eq!(
        st_y_minors, 0,
        "stride>=2 Y minor ticks must suppress when decade_pt < 4pt"
    );

    // 6. Hidden log axis reclaims margin, suppresses MISSING_GLYPH on unmapped glyph in valueFmt,
    //    and still eagerly rejects PercentageOverflow!
    let mut hidden_log = base.clone();
    hidden_log.x_value_fmt = Some(ValueFormatSpec::parse("\u{4E00}{:.0f}").unwrap());
    hidden_log.y_value_fmt = Some(ValueFormatSpec::parse("\u{4E01}{:.0f}").unwrap());
    hidden_log.chrome.x_axis = ChartVisibility::Hidden;
    hidden_log.chrome.y_axis = ChartVisibility::Hidden;
    hidden_log.chrome.tick_units = TickUnitMode::TopOnly;
    let out_hid = render_xy_cartesian_frame(&hidden_log, wide_vp, &theme, &shaper).unwrap();
    assert!(
        out_hid.diagnostics.is_empty(),
        "hidden log axes must not emit phantom MISSING_GLYPH: {:?}",
        out_hid.diagnostics
    );
    assert!(
        out_hid.scene.plot_box.x().get() < out_def.scene.plot_box.x().get(),
        "hidden log yAxis must reclaim left margin"
    );
    assert!(
        out_hid.scene.plot_box.height().get() > out_def.scene.plot_box.height().get(),
        "hidden log xAxis must reclaim vertical margin"
    );

    let mut hidden_pct_overflow = hidden_log;
    hidden_pct_overflow.y_domain_values = vec![1e305, 1e307];
    hidden_pct_overflow.y_explicit_lim = Some((1e305, 1e307));
    hidden_pct_overflow.y_value_fmt = Some(ValueFormatSpec::parse("{:.0%}").unwrap());
    assert!(
        matches!(
            render_xy_cartesian_frame(&hidden_pct_overflow, wide_vp, &theme, &shaper),
            Err(ChartError::Format(_))
        ),
        "hidden log axis must still eagerly reject PercentageOverflow"
    );
}

#[test]
fn editorial_2b_log10_auto_headroom_unit_checks() {
    use crate::charts::xy::{
        BUBBLE_AUTO_PAD_FRACTION, SCATTER_AUTO_PAD_FRACTION, compute_xy_auto_headroom,
    };
    use crate::spec::NumericScaleKind;

    // Multiplicative headroom on [10, 1000] (log_span = 2.0) with 5% pad -> factor = 10^(0.1).
    let padded = compute_xy_auto_headroom(
        &[10.0, 1_000.0],
        NumericScaleKind::Log10,
        ValueDomainMode::AutoFit,
        SCATTER_AUTO_PAD_FRACTION,
        "series",
    )
    .unwrap();
    assert_eq!(padded.len(), 2);
    let expected_factor = 10.0_f64.powf(2.0 * SCATTER_AUTO_PAD_FRACTION);
    assert!((padded[0] - 10.0 / expected_factor).abs() < 1e-12);
    assert!((padded[1] - 1_000.0 * expected_factor).abs() < 1e-9);
    assert!(padded[0] < 10.0 && padded[1] > 1_000.0);

    // Bubble 12% headroom on [1, 100] (log_span = 2.0) -> factor = 10^(0.24).
    let bub_padded = compute_xy_auto_headroom(
        &[1.0, 100.0],
        NumericScaleKind::Log10,
        ValueDomainMode::AutoFit,
        BUBBLE_AUTO_PAD_FRACTION,
        "series",
    )
    .unwrap();
    let bub_factor = 10.0_f64.powf(2.0 * BUBBLE_AUTO_PAD_FRACTION);
    assert!((bub_padded[0] - 1.0 / bub_factor).abs() < 1e-12);
    assert!((bub_padded[1] - 100.0 * bub_factor).abs() < 1e-10);

    // Constant / collapsed log_span == 0.0 returns empty headroom.
    assert!(
        compute_xy_auto_headroom(
            &[42.0],
            NumericScaleKind::Log10,
            ValueDomainMode::AutoFit,
            SCATTER_AUTO_PAD_FRACTION,
            "series",
        )
        .unwrap()
        .is_empty()
    );
    assert!(
        compute_xy_auto_headroom(
            &[1e15, 1e15 + 1.0],
            NumericScaleKind::Log10,
            ValueDomainMode::AutoFit,
            SCATTER_AUTO_PAD_FRACTION,
            "series",
        )
        .unwrap()
        .is_empty()
    );

    // Rejects ZeroAnchored, non-positive values, overflow, and underflow.
    assert!(
        compute_xy_auto_headroom(
            &[1.0, 10.0],
            NumericScaleKind::Log10,
            ValueDomainMode::ZeroAnchored,
            SCATTER_AUTO_PAD_FRACTION,
            "series",
        )
        .is_err()
    );
    for bad in [0.0, -0.0, -5.0] {
        assert!(
            compute_xy_auto_headroom(
                &[bad, 10.0],
                NumericScaleKind::Log10,
                ValueDomainMode::AutoFit,
                SCATTER_AUTO_PAD_FRACTION,
                "series",
            )
            .is_err()
        );
    }
    assert!(
        compute_xy_auto_headroom(
            &[1.0, 1e308],
            NumericScaleKind::Log10,
            ValueDomainMode::AutoFit,
            BUBBLE_AUTO_PAD_FRACTION,
            "series",
        )
        .is_err()
    );
    assert!(
        compute_xy_auto_headroom(
            &[1e-307, 1e100],
            NumericScaleKind::Log10,
            ValueDomainMode::AutoFit,
            BUBBLE_AUTO_PAD_FRACTION,
            "series",
        )
        .is_err()
    );
}

#[test]
fn phase2_scenario_3_bubble_inside_label_avoids_point_marker() {
    use crate::charts::marks::{
        DEFAULT_POINT_MARKER_SHAPE, XyChartMark, XyPointMarkerMark, point_marker_obstacle_aabb,
        point_marker_radius_f64,
    };
    use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
    use crate::spec::{MarkLabelPlacement, NumericScaleKind};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let reg_vp = ChartViewport::new(pt(460.0), pt(280.0)).unwrap();
    let compact_vp = ChartViewport::new(pt(260.0), pt(160.0)).unwrap();

    fn find_tagged_xy_point(
        primitives: &[ChartPrimitive],
        expected_part: ChartPart,
    ) -> Vec<&ChartPrimitive> {
        let mut out = Vec::new();
        for prim in primitives {
            match prim {
                ChartPrimitive::Tagged { tag, children } => {
                    if matches!(
                        tag,
                        ChartTag::Target {
                            target: ChartTarget::XyPoint {
                                series_index: 0,
                                point_index: 0,
                            },
                            part,
                            ..
                        } if *part == expected_part
                    ) {
                        out.extend(children.iter());
                    }
                    out.extend(find_tagged_xy_point(children, expected_part));
                }
                ChartPrimitive::ClipRect { children, .. } => {
                    out.extend(find_tagged_xy_point(children, expected_part));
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

    fn bubble_center_and_label(
        out: &crate::charts::ChartOutput,
    ) -> ((f64, f64), &crate::charts::ChartText) {
        let shapes = find_tagged_xy_point(&out.scene.primitives, ChartPart::Shape);
        let center = shapes
            .into_iter()
            .find_map(|p| match p {
                ChartPrimitive::Circle { center, .. } => {
                    Some((f64::from(center.x.get()), f64::from(center.y.get())))
                }
                _ => None,
            })
            .expect("expected bubble Circle shape");
        let labels = find_tagged_xy_point(&out.scene.primitives, ChartPart::Label);
        let txt = labels
            .into_iter()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) => Some(t),
                _ => None,
            })
            .expect("expected bubble label");
        (center, txt)
    }

    let make_bubble = |x_scale: NumericScaleKind,
                       y_scale: NumericScaleKind,
                       x_lim: Option<(f64, f64)>,
                       y_lim: Option<(f64, f64)>,
                       pt_xy: (f64, f64),
                       marks: Vec<XyChartMark>| BubbleInput {
        series: vec![BubbleSeriesInput {
            name: "Core".to_owned(),
            points: vec![BubblePointInput {
                x: pt_xy.0,
                y: pt_xy.1,
                size: 100.0,
                label: Some("A".to_owned()),
            }],
            color: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim,
        y_lim,
        x_domain_mode: Some(ValueDomainMode::AutoFit),
        y_domain_mode: Some(ValueDomainMode::AutoFit),
        x_scale,
        y_scale,
        size_label: None,
        size_fmt: None,
        size_max: Some(100.0),
        size_legend_loc: Some(BubbleSizeLegendLoc::None),
        size_legend_style: None,
        fill_opacity: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        chrome: crate::charts::XyChrome::default(),
        marks,
    };

    // 1. Control without PointMarker: short label `"A"` renders centered INSIDE the large bubble.
    let ctrl_spec = make_bubble(
        NumericScaleKind::Linear,
        NumericScaleKind::Linear,
        Some((0.0, 100.0)),
        Some((0.0, 100.0)),
        (50.0, 50.0),
        Vec::new(),
    );
    let ctrl_out = render_bubble(&ctrl_spec, reg_vp, &theme, &shaper).unwrap();
    assert!(ctrl_out.diagnostics.is_empty());
    let (ctrl_c, ctrl_lbl) = bubble_center_and_label(&ctrl_out);
    assert!(
        (f64::from(ctrl_lbl.position.x.get()) - ctrl_c.0)
            .hypot(f64::from(ctrl_lbl.position.y.get()) - ctrl_c.1)
            < 0.1,
        "control label must render inside bubble center"
    );

    // 2. Centered PointMarker (regular & compact, default Diamond & explicit Square, inline label).
    let mut reg_n_slot = None;
    for (case_name, vp, shape, inline_label, pm_xy) in [
        ("reg_default_center", reg_vp, None, None, (50.0, 50.0)),
        ("compact_center", compact_vp, None, None, (50.0, 50.0)),
        (
            "explicit_square_inline_label",
            reg_vp,
            Some(ChartMarkerShape::Square),
            Some("Target"),
            (50.0, 50.0),
        ),
        (
            "edge_adjacent_triangle",
            reg_vp,
            Some(ChartMarkerShape::TriangleUp),
            None,
            (51.0, 50.5),
        ),
    ] {
        let pm = XyPointMarkerMark {
            x: pm_xy.0,
            y: pm_xy.1,
            shape,
            label: inline_label.map(str::to_owned),
            label_placement: inline_label.map(|_| MarkLabelPlacement::Inline),
            color: Some(rgb(220, 38, 38)),
        };
        let spec = make_bubble(
            NumericScaleKind::Linear,
            NumericScaleKind::Linear,
            Some((0.0, 100.0)),
            Some((0.0, 100.0)),
            (50.0, 50.0),
            vec![XyChartMark::PointMarker(pm)],
        );
        let out = render_bubble(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "{case_name}: unexpected diagnostics {:?}",
            out.diagnostics
        );
        let (center, lbl) = bubble_center_and_label(&out);
        let dist_from_center = (f64::from(lbl.position.x.get()) - center.0)
            .hypot(f64::from(lbl.position.y.get()) - center.1);
        assert!(
            dist_from_center > 5.0,
            "{case_name}: bubble label must displace to perimeter, dist={dist_from_center}"
        );
        // Compute PointMarker optical AABB and verify displaced bubble label clears it completely.
        let is_compact = theme.resolve_viewport(vp).unwrap().is_compact;
        let pb = out.scene.plot_box;
        let pm_ax = pt(pb.x().get() + (pm_xy.0 as f32 / 100.0) * pb.width().get());
        let pm_ay = pt(pb.bottom().unwrap().get() - (pm_xy.1 as f32 / 100.0) * pb.height().get());
        let pm_aabb = point_marker_obstacle_aabb(
            shape.unwrap_or(DEFAULT_POINT_MARKER_SHAPE),
            pm_ax,
            pm_ay,
            point_marker_radius_f64(is_compact),
            Aabb::from_rect(pb),
        )
        .expect("in-domain PointMarker AABB");
        let lbl_aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, lbl));
        assert!(
            !lbl_aabb.overlaps(pm_aabb),
            "{case_name}: displaced label {lbl_aabb:?} overlaps PointMarker {pm_aabb:?}"
        );
        if case_name == "reg_default_center" {
            let lbl_cx = 0.5 * (lbl_aabb.left + lbl_aabb.right);
            assert!(
                (lbl_cx - center.0).abs() < 1.0 && lbl_aabb.bottom < center.1,
                "reg_default_center should place evicted label on preferred Tier-0 N slot above center {center:?}, got {lbl_aabb:?}"
            );
            reg_n_slot = Some((lbl_aabb, pb));
        }
        if let Some(expected_inline) = inline_label {
            assert!(
                out.scene.iter_leaves().any(|p| matches!(
                    p,
                    ChartPrimitive::Text(t) if t.content == expected_inline
                )),
                "{case_name}: missing PointMarker inline label `{expected_inline}`"
            );
        }
    }

    // 2b. Second PointMarker directly on the bubble's preferred Tier-0 N perimeter slot alongside
    //     the center marker forces `place_perimeter_point_label` (via `perimeter_obstacles`) to
    //     relocate the evicted label off the N slot without overlapping either PointMarker.
    let (n_slot_aabb, n_slot_pb) = reg_n_slot.expect("captured reg_default_center N slot");
    let n_slot_cx = 0.5 * (n_slot_aabb.left + n_slot_aabb.right);
    let n_slot_cy = 0.5 * (n_slot_aabb.top + n_slot_aabb.bottom);
    let n_slot_x =
        ((n_slot_cx - f64::from(n_slot_pb.x().get())) / f64::from(n_slot_pb.width().get())) * 100.0;
    let n_slot_y = ((f64::from(n_slot_pb.bottom().unwrap().get()) - n_slot_cy)
        / f64::from(n_slot_pb.height().get()))
        * 100.0;
    let dual_pm_spec = make_bubble(
        NumericScaleKind::Linear,
        NumericScaleKind::Linear,
        Some((0.0, 100.0)),
        Some((0.0, 100.0)),
        (50.0, 50.0),
        vec![
            XyChartMark::PointMarker(XyPointMarkerMark {
                x: 50.0,
                y: 50.0,
                shape: None,
                label: None,
                label_placement: None,
                color: Some(rgb(220, 38, 38)),
            }),
            XyChartMark::PointMarker(XyPointMarkerMark {
                x: n_slot_x,
                y: n_slot_y,
                shape: None,
                label: None,
                label_placement: None,
                color: Some(rgb(37, 99, 235)),
            }),
        ],
    );
    let dual_out = render_bubble(&dual_pm_spec, reg_vp, &theme, &shaper).unwrap();
    assert!(
        dual_out.diagnostics.is_empty(),
        "dual_pm_perimeter_avoidance: unexpected diagnostics {:?}",
        dual_out.diagnostics
    );
    let (dual_center, dual_lbl) = bubble_center_and_label(&dual_out);
    let dual_lbl_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        dual_lbl,
    ));
    let dual_pb = dual_out.scene.plot_box;
    let dual_is_compact = theme.resolve_viewport(reg_vp).unwrap().is_compact;
    let dual_pm_r = point_marker_radius_f64(dual_is_compact);
    let dual_pm_aabb_for = |(mx, my): (f64, f64)| {
        let ax = pt(dual_pb.x().get() + (mx as f32 / 100.0) * dual_pb.width().get());
        let ay = pt(dual_pb.bottom().unwrap().get() - (my as f32 / 100.0) * dual_pb.height().get());
        point_marker_obstacle_aabb(
            DEFAULT_POINT_MARKER_SHAPE,
            ax,
            ay,
            dual_pm_r,
            Aabb::from_rect(dual_pb),
        )
        .expect("in-domain PointMarker AABB")
    };
    let pm_center_aabb = dual_pm_aabb_for((50.0, 50.0));
    let pm_n_slot_aabb = dual_pm_aabb_for((n_slot_x, n_slot_y));
    assert!(
        n_slot_aabb.overlaps(pm_n_slot_aabb),
        "second PointMarker {pm_n_slot_aabb:?} must occupy preferred Tier-0 N slot {n_slot_aabb:?}"
    );
    let dual_lbl_cx = 0.5 * (dual_lbl_aabb.left + dual_lbl_aabb.right);
    let dual_lbl_cy = 0.5 * (dual_lbl_aabb.top + dual_lbl_aabb.bottom);
    assert!(
        (dual_lbl_cx - n_slot_cx).hypot(dual_lbl_cy - n_slot_cy) > 5.0
            && !dual_lbl_aabb.overlaps(n_slot_aabb),
        "evicted bubble label must relocate off blocked Tier-0 N slot {n_slot_aabb:?}, got {dual_lbl_aabb:?}"
    );
    assert!(
        (f64::from(dual_lbl.position.x.get()) - dual_center.0)
            .hypot(f64::from(dual_lbl.position.y.get()) - dual_center.1)
            > 5.0,
        "evicted bubble label must remain on perimeter"
    );
    assert!(
        !dual_lbl_aabb.overlaps(pm_center_aabb),
        "relocated label {dual_lbl_aabb:?} overlaps center PointMarker {pm_center_aabb:?}"
    );
    assert!(
        !dual_lbl_aabb.overlaps(pm_n_slot_aabb),
        "relocated label {dual_lbl_aabb:?} overlaps perimeter PointMarker {pm_n_slot_aabb:?}"
    );

    // 3. Log10 scales: centered PointMarker at (100, 100) displaces inside label cleanly.
    let log_spec = make_bubble(
        NumericScaleKind::Log10,
        NumericScaleKind::Log10,
        Some((10.0, 1000.0)),
        Some((10.0, 1000.0)),
        (100.0, 100.0),
        vec![XyChartMark::PointMarker(XyPointMarkerMark {
            x: 100.0,
            y: 100.0,
            shape: None,
            label: Some("LogMark".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: Some(rgb(220, 38, 38)),
        })],
    );
    let log_out = render_bubble(&log_spec, reg_vp, &theme, &shaper).unwrap();
    assert!(log_out.diagnostics.is_empty(), "{:?}", log_out.diagnostics);
    let (log_c, log_lbl) = bubble_center_and_label(&log_out);
    assert!(
        (f64::from(log_lbl.position.x.get()) - log_c.0)
            .hypot(f64::from(log_lbl.position.y.get()) - log_c.1)
            > 5.0,
        "Log10 PointMarker must displace bubble inside label"
    );

    // 4. Out-of-domain PointMarker does NOT displace inside label and leaves clip attribution intact.
    let ood_spec = make_bubble(
        NumericScaleKind::Linear,
        NumericScaleKind::Linear,
        Some((0.0, 100.0)),
        Some((0.0, 100.0)),
        (50.0, 50.0),
        vec![XyChartMark::PointMarker(XyPointMarkerMark {
            x: 250.0,
            y: 50.0,
            shape: None,
            label: None,
            label_placement: None,
            color: None,
        })],
    );
    let ood_out = render_bubble(&ood_spec, reg_vp, &theme, &shaper).unwrap();
    assert!(ood_out.diagnostics.is_empty());
    assert_eq!(ood_out.scene.clip_state, ChartClipState::Clipped);
    let (ood_c, ood_lbl) = bubble_center_and_label(&ood_out);
    assert!(
        (f64::from(ood_lbl.position.x.get()) - ood_c.0)
            .hypot(f64::from(ood_lbl.position.y.get()) - ood_c.1)
            < 0.1,
        "out-of-domain PointMarker must not displace bubble inside label"
    );
}

#[test]
fn phase2_scenario_4_xy_scatter_and_bubble_sub_threshold_scientific_ticks_and_size_legend() {
    use std::collections::BTreeSet;

    use crate::charts::scales::LinearAutoFormat;
    use crate::charts::xy::bubble::format_bubble_size_samples;
    use crate::spec::{NumericScaleKind, TickUnitMode};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(500.0), pt(300.0)).unwrap();

    // 1. Unit check: bubble size legend samples & formatting for `[1e-105, 2e-105]` and `[5e-106, 2.5e-105]`.
    let samples = compute_bubble_size_legend_samples(1e-105, 2e-105).unwrap();
    assert_eq!(
        samples.auto_format,
        LinearAutoFormat::Scientific { decimals: 105 }
    );
    assert_eq!(
        format_bubble_size_samples(&samples, None).unwrap(),
        vec!["1e-105", "2e-105"]
    );
    let samples_half = compute_bubble_size_legend_samples(5e-106, 1.5e-105).unwrap();
    assert_eq!(
        samples_half.auto_format,
        LinearAutoFormat::Scientific { decimals: 106 }
    );
    assert_eq!(
        format_bubble_size_samples(&samples_half, None).unwrap(),
        vec!["5e-106", "1e-105", "1.5e-105"]
    );
    // Explicit `size_fmt` remains unchanged.
    let explicit_fmt = ValueFormatSpec::parse("${:.2f}").unwrap();
    assert_eq!(
        format_bubble_size_samples(&samples, Some(&explicit_fmt)).unwrap(),
        vec!["$0.00", "$0.00"]
    );

    // 2. Render `scatter` on `[1e-105, 2e-105]` and `[1e-307, 2e-307]` without CHART_TOO_SMALL.
    for (lo, hi) in [(1e-105, 2e-105), (1e-100, 5e-100), (1e-307, 2e-307)] {
        let scatter = ScatterInput {
            series: vec![ScatterSeriesInput {
                name: "S".to_owned(),
                points: vec![
                    ScatterPointInput {
                        x: lo,
                        y: lo,
                        label: None,
                    },
                    ScatterPointInput {
                        x: hi,
                        y: hi,
                        label: None,
                    },
                ],
                color: None,
                shape: None,
            }],
            x_axis_label: None,
            y_axis_label: None,
            x_value_fmt: None,
            y_value_fmt: None,
            x_lim: None,
            y_lim: None,
            x_domain_mode: Some(ValueDomainMode::AutoFit),
            y_domain_mode: Some(ValueDomainMode::AutoFit),
            x_scale: NumericScaleKind::Linear,
            y_scale: NumericScaleKind::Linear,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            chrome: crate::charts::XyChrome::default(),
            marks: Vec::new(),
        };
        let out = render_scatter(&scatter, vp, &theme, &shaper).unwrap();
        assert!(
            !out.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::ChartTooSmall),
            "scatter ({lo}, {hi}) must not fail with CHART_TOO_SMALL: {:?}",
            out.diagnostics
        );
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let y_ticks: Vec<&str> = out
            .scene
            .iter_leaves()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.tnum && t.position.x.get() < out.scene.plot_box.x().get() =>
                {
                    Some(t.content.as_str())
                }
                _ => None,
            })
            .collect();
        let uniq: BTreeSet<&str> = y_ticks.iter().copied().collect();
        assert_eq!(
            uniq.len(),
            y_ticks.len(),
            "duplicate scatter Y ticks: {y_ticks:?}"
        );
        assert!(y_ticks.iter().any(|t| t.contains("e-")));
    }

    // 3. Render `bubble` with `[1e-105, 2e-105]` coords AND `[1e-105, 2e-105]` sizes.
    let bubble = BubbleInput {
        series: vec![BubbleSeriesInput {
            name: "Tiny".to_owned(),
            points: vec![
                BubblePointInput {
                    x: 1e-105,
                    y: 1e-105,
                    size: 1e-105,
                    label: None,
                },
                BubblePointInput {
                    x: 2e-105,
                    y: 2e-105,
                    size: 2e-105,
                    label: None,
                },
            ],
            color: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: None,
        y_lim: None,
        x_domain_mode: Some(ValueDomainMode::AutoFit),
        y_domain_mode: Some(ValueDomainMode::AutoFit),
        x_scale: NumericScaleKind::Linear,
        y_scale: NumericScaleKind::Linear,
        size_label: Some("Weight".to_owned()),
        size_fmt: None,
        size_max: None,
        size_legend_loc: Some(BubbleSizeLegendLoc::Bottom),
        size_legend_style: None,
        fill_opacity: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: crate::charts::XyChrome {
            tick_units: TickUnitMode::TopOnly,
            ..crate::charts::XyChrome::default()
        },
        marks: Vec::new(),
    };
    let bub_out = render_bubble(&bubble, vp, &theme, &shaper).unwrap();
    assert!(
        bub_out.diagnostics.is_empty(),
        "bubble sub-threshold render failed: {:?}",
        bub_out.diagnostics
    );
    let all_texts: Vec<&str> = bub_out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    for expected in ["1e-105", "2e-105"] {
        assert!(
            all_texts.contains(&expected),
            "expected bubble size-legend label `{expected}` in {all_texts:?}"
        );
    }
}
