use super::{
    RecordingMeasurer, bundled_latin_fonts, clipped_children_for_plot, iter_unclipped_leaves,
    measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::marks::{
    BandMark, BandSpan, CalloutMark, CategoryLineMark, ChartMark, GrowthArrowMark, LineOverlayAxis,
    LineOverlayMark, MIN_VISIBLE_BAND_SWATCH_OPACITY, PointMarkerMark, ReferenceLineMark,
    scale_rgba_alpha,
};
use crate::charts::{
    AreaSeriesInput, BandScale, ChartAxisBounds, ChartCategoryTickStats, ChartClipState,
    ChartEndLabelStats, ChartError, ChartLegendLoc, ChartMarkerShape, ChartPrimitive,
    ChartRenderSpec, ChartResolvedDomains, ChartStackedAreaStats, ChartViewport,
    DEFAULT_STACKED_AREA_FILL_OPACITY, EndLabelMode, PathCommand, StackMode, StackedAreaInput,
    render_chart, render_stacked_area,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Rect};
use crate::spec::{CategoryLinePosition, MarkLabelPlacement, Rgba, SeriesMarker, StrokeStyle};
use crate::text::TextShaper;

fn polygon_points_in_plot(primitives: &[ChartPrimitive], plot_box: Rect) -> Vec<&[Point]> {
    clipped_children_for_plot(primitives, plot_box)
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Polygon { points, .. } => Some(points.as_slice()),
            _ => None,
        })
        .collect()
}

fn path_commands_in_plot(
    primitives: &[ChartPrimitive],
    plot_box: Rect,
) -> Vec<(&[PathCommand], crate::charts::ChartStroke)> {
    clipped_children_for_plot(primitives, plot_box)
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands,
                stroke: Some(st),
                fill,
            } if fill.is_none() => Some((commands.as_slice(), *st)),
            _ => None,
        })
        .collect()
}

fn assert_point_in_plot_box(p: Point, plot: Rect, eps: f32) {
    assert!(p.x.get().is_finite() && p.y.get().is_finite());
    assert!(
        p.x.get() >= plot.x().get() - eps && p.x.get() <= plot.x().get() + plot.width().get() + eps,
        "x={} outside plot_box [{}, {}]",
        p.x.get(),
        plot.x().get(),
        plot.x().get() + plot.width().get()
    );
    assert!(
        p.y.get() >= plot.y().get() - eps
            && p.y.get() <= plot.y().get() + plot.height().get() + eps,
        "y={} outside plot_box [{}, {}]",
        p.y.get(),
        plot.y().get(),
        plot.y().get() + plot.height().get()
    );
}

#[test]
fn c11_scenario_4_monotonic_band_geometry_z_order_fill_opacity_and_active_interval_splitting() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp_regular = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();
    let vp_compact = ChartViewport::new(pt(260.0), pt(175.0)).unwrap();

    assert!((DEFAULT_STACKED_AREA_FILL_OPACITY - 0.78).abs() < 1e-6);

    let c_base = rgb(37, 99, 235);
    let c_late = rgb(16, 185, 129);
    let c_split = rgb(245, 158, 11);
    let c_zero = rgb(139, 92, 246);

    // 1. Active-interval splitting, two-pass z-order, default fillOpacity (0.78), and all-zero series.
    let split_input = StackedAreaInput {
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "Base".to_owned(),
                values: vec![20.0, 25.0, 30.0, 35.0],
                color: Some(c_base),
            },
            AreaSeriesInput {
                name: "Late".to_owned(),
                values: vec![0.0, 0.0, 20.0, 30.0],
                color: Some(c_late),
            },
            AreaSeriesInput {
                name: "Split".to_owned(),
                values: vec![10.0, 0.0, 0.0, 10.0],
                color: Some(c_split),
            },
            AreaSeriesInput {
                name: "Zero".to_owned(),
                values: vec![0.0, 0.0, 0.0, 0.0],
                color: Some(c_zero),
            },
        ],
        forecast_start: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };

    let wrapped = ChartRenderSpec::StackedArea(split_input.clone());
    assert_eq!(wrapped.preset_name(), "stackedArea");
    let out = render_chart(&wrapped, vp_regular, &theme, &shaper).unwrap();
    let out_direct = render_stacked_area(&split_input, vp_regular, &theme, &shaper).unwrap();
    assert_eq!(out, out_direct, "render_chart must delegate identically");
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out.diagnostics
    );

    let plot = out.scene.plot_box;
    let clipped = clipped_children_for_plot(&out.scene.primitives, plot);
    let band_scale = BandScale::new(
        &split_input.categories,
        (plot.x(), plot.right().unwrap()),
        0.0,
    )
    .unwrap();
    let xs: Vec<f32> = (0..4)
        .map(|i| band_scale.center(i).unwrap().get())
        .collect();

    // Two-pass z-order: every fill Polygon (`stroke: None`) must precede every top-edge Path (`fill: None`).
    let mut last_poly_idx = None;
    let mut first_path_idx = None;
    let mut polys_by_color: Vec<(Rgba, &[Point])> = Vec::new();
    let mut paths_by_color: Vec<(Rgba, f32, &[PathCommand])> = Vec::new();
    for (idx, prim) in clipped.iter().enumerate() {
        match prim {
            ChartPrimitive::Polygon {
                points,
                fill: Some(fill),
                stroke,
            } => {
                assert!(stroke.is_none(), "area fill Polygon must have stroke: None");
                last_poly_idx = Some(idx);
                polys_by_color.push((*fill, points.as_slice()));
            }
            ChartPrimitive::Path {
                commands,
                fill,
                stroke: Some(st),
            } => {
                assert!(fill.is_none(), "top-edge Path must have fill: None");
                assert_eq!(st.style, StrokeStyle::Solid);
                first_path_idx.get_or_insert(idx);
                paths_by_color.push((st.color, st.width.get(), commands.as_slice()));
            }
            _ => {}
        }
    }
    assert!(
        last_poly_idx.unwrap() < first_path_idx.unwrap(),
        "all band fill polygons must paint strictly before all top-edge strokes"
    );

    // Regular stroke width == 1.25pt.
    for &(_, w, _) in &paths_by_color {
        assert!((w - 1.25).abs() < 1e-4, "expected 1.25pt stroke, got {w}");
    }

    // Default fill alpha scaled by 0.78.
    let exp_base_fill = scale_rgba_alpha(c_base, DEFAULT_STACKED_AREA_FILL_OPACITY);
    let exp_late_fill = scale_rgba_alpha(c_late, DEFAULT_STACKED_AREA_FILL_OPACITY);
    let exp_split_fill = scale_rgba_alpha(c_split, DEFAULT_STACKED_AREA_FILL_OPACITY);
    let exp_zero_fill = scale_rgba_alpha(c_zero, DEFAULT_STACKED_AREA_FILL_OPACITY);

    // Base: 1 continuous polygon & 1 path across [x0..x3].
    let base_polys: Vec<_> = polys_by_color
        .iter()
        .filter(|(c, _)| *c == exp_base_fill)
        .collect();
    assert_eq!(base_polys.len(), 1);
    let base_paths: Vec<_> = paths_by_color
        .iter()
        .filter(|(c, _, _)| *c == c_base)
        .collect();
    assert_eq!(base_paths.len(), 1);

    // Late (`[0, 0, 20, 30]`): active on `[1, 2]` (0->20 wedge) and `[2, 3]` (20->30), inactive on `[0, 1]`.
    // Zero vertices/stroke at `x0`!
    let late_polys: Vec<_> = polys_by_color
        .iter()
        .filter(|(c, _)| *c == exp_late_fill)
        .collect();
    assert_eq!(late_polys.len(), 1);
    for p in late_polys[0].1 {
        assert!(
            p.x.get() >= xs[1] - 1e-3,
            "Late fill polygon must not cover inactive [x0, x1], found x={} < x1={}",
            p.x.get(),
            xs[1]
        );
    }
    let late_paths: Vec<_> = paths_by_color
        .iter()
        .filter(|(c, _, _)| *c == c_late)
        .collect();
    assert_eq!(late_paths.len(), 1);
    for cmd in late_paths[0].2 {
        let pos = match *cmd {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => p,
            _ => continue,
        };
        assert!(
            pos.x.get() >= xs[1] - 1e-3,
            "Late top-edge stroke must not paint over Base on inactive [x0, x1]"
        );
    }

    // Split (`[10, 0, 0, 10]`): active on `[0, 1]` and `[2, 3]`, inactive on `[1, 2]`.
    // Must split into 2 disconnected Polygons and 2 disconnected Paths with zero bridge across `[x1, x2]`.
    let split_polys: Vec<_> = polys_by_color
        .iter()
        .filter(|(c, _)| *c == exp_split_fill)
        .collect();
    assert_eq!(
        split_polys.len(),
        2,
        "Split series must emit 2 disconnected fill polygons"
    );
    assert!(split_polys[0].1.iter().all(|p| p.x.get() <= xs[1] + 1e-3));
    assert!(split_polys[1].1.iter().all(|p| p.x.get() >= xs[2] - 1e-3));
    let split_paths: Vec<_> = paths_by_color
        .iter()
        .filter(|(c, _, _)| *c == c_split)
        .collect();
    assert_eq!(
        split_paths.len(),
        2,
        "Split series must emit 2 disconnected top-edge stroke paths"
    );

    // All-zero series emits 0 fill polygons and 0 top-edge paths, yet appears in endLabels.
    assert!(polys_by_color.iter().all(|(c, _)| *c != exp_zero_fill));
    assert!(paths_by_color.iter().all(|(c, _, _)| *c != c_zero));
    assert!(out.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "Zero $0M"
    )));

    // 2. Compact viewport uses 1.0pt stroke width.
    let mut compact_input = split_input.clone();
    compact_input.end_labels = EndLabelMode::None;
    let out_compact = render_stacked_area(&compact_input, vp_compact, &theme, &shaper).unwrap();
    let compact_paths =
        path_commands_in_plot(&out_compact.scene.primitives, out_compact.scene.plot_box);
    assert!(!compact_paths.is_empty());
    for (_, st) in compact_paths {
        assert!(
            (st.width.get() - 1.0).abs() < 1e-4,
            "expected compact 1.0pt stroke, got {}",
            st.width.get()
        );
    }

    // 3. Explicit `fillOpacity == 0.0` omits ALL fill polygons while preserving all active strokes.
    let mut zero_opacity = split_input.clone();
    zero_opacity.fill_opacity = Some(0.0);
    let out_zero_op = render_stacked_area(&zero_opacity, vp_regular, &theme, &shaper).unwrap();
    assert!(out_zero_op.diagnostics.is_empty());
    assert!(
        polygon_points_in_plot(&out_zero_op.scene.primitives, out_zero_op.scene.plot_box)
            .is_empty(),
        "fillOpacity == 0.0 must emit zero band fill polygons"
    );
    let zero_op_paths =
        path_commands_in_plot(&out_zero_op.scene.primitives, out_zero_op.scene.plot_box);
    assert_eq!(
        zero_op_paths.len(),
        4,
        "fillOpacity == 0.0 must keep all 4 active top-edge paths"
    );

    // 4. Explicit `fillOpacity == 1.0` preserves opaque alpha `255` and transparent base color omits both.
    let mut full_opacity = split_input.clone();
    full_opacity.fill_opacity = Some(1.0);
    full_opacity.series[0].color = Some(Rgba {
        r: 10,
        g: 20,
        b: 30,
        a: 0,
    });
    let out_full_op = render_stacked_area(&full_opacity, vp_regular, &theme, &shaper).unwrap();
    let full_clipped =
        clipped_children_for_plot(&out_full_op.scene.primitives, out_full_op.scene.plot_box);
    let transparent_rgb = Rgba {
        r: 10,
        g: 20,
        b: 30,
        a: 0,
    };
    assert!(
        !full_clipped.iter().any(|p| match p {
            ChartPrimitive::Polygon { fill: Some(c), .. } => c.r == 10 && c.g == 20 && c.b == 30,
            ChartPrimitive::Path {
                stroke: Some(st), ..
            } => st.color == transparent_rgb,
            _ => false,
        }),
        "transparent base color (a == 0) must emit neither fill nor stroke"
    );
    assert!(full_clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Polygon { fill: Some(c), .. } if *c == c_late && c.a == 255
    )));

    // 5. Continuous unclipped multi-series stack respects `<= 2 * S` shape budget.
    let continuous_input = StackedAreaInput {
        categories: ["Q1", "Q2", "Q3", "Q4", "Q5"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "S1".to_owned(),
                values: vec![10.0, 12.0, 15.0, 18.0, 20.0],
                color: None,
            },
            AreaSeriesInput {
                name: "S2".to_owned(),
                values: vec![20.0, 22.0, 25.0, 28.0, 30.0],
                color: None,
            },
            AreaSeriesInput {
                name: "S3".to_owned(),
                values: vec![5.0, 8.0, 10.0, 12.0, 15.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_cont = render_stacked_area(&continuous_input, vp_regular, &theme, &shaper).unwrap();
    let cont_clipped =
        clipped_children_for_plot(&out_cont.scene.primitives, out_cont.scene.plot_box);
    let data_shapes = cont_clipped
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Polygon { .. } | ChartPrimitive::Path { .. }
            )
        })
        .count();
    assert_eq!(data_shapes, 2 * continuous_input.series.len());

    // 6. All-zero dataset auto-domains to `[0, 1]` with zero data primitives and zero diagnostics.
    let all_zero_input = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![AreaSeriesInput {
            name: "Flat".to_owned(),
            values: vec![0.0, 0.0, 0.0],
            color: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_all_zero = render_stacked_area(&all_zero_input, vp_regular, &theme, &shaper).unwrap();
    assert!(out_all_zero.diagnostics.is_empty());
    assert_eq!(
        out_all_zero.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(0.0, 1.0).unwrap(),
            y2: None,
        })
    );
    assert!(
        polygon_points_in_plot(&out_all_zero.scene.primitives, out_all_zero.scene.plot_box)
            .is_empty()
    );
    assert!(
        path_commands_in_plot(&out_all_zero.scene.primitives, out_all_zero.scene.plot_box)
            .is_empty()
    );

    // 7. Normalized 0..1 share stack auto-domains cleanly to exact `[0, 1]` (`100%` top tick, zero overshoot).
    let normalized_input = StackedAreaInput {
        categories: vec!["FY23".to_owned(), "FY24".to_owned(), "FY25".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![0.40, 0.50, 0.62],
                color: None,
            },
            AreaSeriesInput {
                name: "Services".to_owned(),
                values: vec![0.35, 0.30, 0.25],
                color: None,
            },
            AreaSeriesInput {
                name: "Legacy".to_owned(),
                values: vec![0.25, 0.20, 0.13],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: Some("Revenue Share".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        y_lim: None,
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_norm = render_stacked_area(&normalized_input, vp_regular, &theme, &shaper).unwrap();
    assert!(out_norm.diagnostics.is_empty());
    assert_eq!(
        out_norm.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(0.0, 1.0).unwrap(),
            y2: None,
        })
    );
    assert!(out_norm.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "100%"
    )));

    // 8. Programmatic `ChartError::InvalidInput` rejections.
    let mut bad_cats = continuous_input.clone();
    bad_cats.categories = vec!["OnlyOne".to_owned()];
    bad_cats.series = vec![AreaSeriesInput {
        name: "S1".to_owned(),
        values: vec![10.0],
        color: None,
    }];
    assert!(matches!(
        render_stacked_area(&bad_cats, vp_regular, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "categories",
            ..
        })
    ));

    let mut bad_neg = continuous_input.clone();
    bad_neg.series[1].values[2] = -0.5;
    assert!(matches!(
        render_stacked_area(&bad_neg, vp_regular, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let mut bad_overflow = continuous_input.clone();
    bad_overflow.series[0].values[0] = 1e308;
    bad_overflow.series[1].values[0] = 1e308;
    assert!(matches!(
        render_stacked_area(&bad_overflow, vp_regular, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    for bad_op in [-0.01_f32, 1.01, f32::NAN, f32::INFINITY] {
        let mut bad_fill = continuous_input.clone();
        bad_fill.fill_opacity = Some(bad_op);
        assert!(matches!(
            render_stacked_area(&bad_fill, vp_regular, &theme, &shaper),
            Err(ChartError::InvalidInput {
                field: "fill_opacity",
                ..
            })
        ));
    }

    let mut bad_sec = continuous_input;
    bad_sec.end_labels = EndLabelMode::NameAndValue;
    bad_sec.marks.push(ChartMark::LineOverlay(LineOverlayMark {
        interpolation: crate::spec::LineInterpolation::Linear,
        values: vec![Some(0.1), Some(0.2), Some(0.3), Some(0.4), Some(0.5)],
        axis: LineOverlayAxis::Secondary {
            axis_label: Some("Margin".to_owned()),
            value_fmt: None,
            y_lim: None,
            domain_mode: None,
        },
        label: Some("GM".to_owned()),
        color: None,
        line_style: None,
        marker: SeriesMarker::Auto,
        show_values: false,
        emphasis: crate::spec::SeriesEmphasis::Secondary,
        marker_placement: None,
    }));
    assert!(matches!(
        render_stacked_area(&bad_sec, vp_regular, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "end_labels",
            ..
        })
    ));
}

#[test]
fn c11_scenario_5_overflow_safe_ylim_slab_clipping_and_clip_state() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. Mid-band clipping + rising above yLim.max with re-entry.
    // Lower band: [0..10, 0..80, 0..10] -> top crosses 50 twice (no stroke along plot_top).
    // Upper band: [10..30, 80..110 (above 50), 10..30] -> splits into 2 fill polygons & 2 stroke paths!
    let c_low = rgb(37, 99, 235);
    let c_high = rgb(16, 185, 129);
    let reentry_input = StackedAreaInput {
        categories: vec!["T0".to_owned(), "T1".to_owned(), "T2".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "Lower".to_owned(),
                values: vec![10.0, 80.0, 10.0],
                color: Some(c_low),
            },
            AreaSeriesInput {
                name: "Upper".to_owned(),
                values: vec![20.0, 30.0, 20.0],
                color: Some(c_high),
            },
        ],
        forecast_start: None,
        axis_label: Some("Value".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 50.0)),
        fill_opacity: Some(0.78),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_re = render_stacked_area(&reentry_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_re.diagnostics.is_empty(),
        "clipped re-entry chart must have 0 diagnostics, got {:?}",
        out_re.diagnostics
    );
    assert_eq!(out_re.scene.clip_state, ChartClipState::Clipped);

    let plot = out_re.scene.plot_box;
    let plot_top = plot.y().get();
    let plot_bottom = plot.y().get() + plot.height().get();
    let clipped = clipped_children_for_plot(&out_re.scene.primitives, plot);

    let high_fill = scale_rgba_alpha(c_high, 0.78);
    let high_polys: Vec<_> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Polygon {
                points,
                fill: Some(c),
                ..
            } if *c == high_fill => Some(points.as_slice()),
            _ => None,
        })
        .collect();
    assert_eq!(
        high_polys.len(),
        2,
        "Upper band exiting above yLim.max and re-entering must split into 2 fill polygons"
    );

    let all_polys = polygon_points_in_plot(&out_re.scene.primitives, plot);
    assert_eq!(
        all_polys.len(),
        3,
        "1 clipped Lower polygon + 2 Upper polygons"
    );
    for pts in all_polys {
        for &p in pts {
            assert_point_in_plot_box(p, plot, 1e-3);
        }
    }

    let paths = path_commands_in_plot(&out_re.scene.primitives, plot);
    assert_eq!(
        paths.len(),
        4,
        "both Lower and Upper top-edge strokes must split into 2 segments across exit/re-entry"
    );
    for (cmds, _) in &paths {
        let pts: Vec<Point> = cmds
            .iter()
            .filter_map(|c| match *c {
                PathCommand::MoveTo(p) | PathCommand::LineTo(p) => Some(p),
                _ => None,
            })
            .collect();
        for &p in &pts {
            assert_point_in_plot_box(p, plot, 1e-3);
        }
        // No false horizontal stroke along plot_top or plot_bottom!
        for seg in pts.windows(2) {
            let on_top = (seg[0].y.get() - plot_top).abs() < 0.05
                && (seg[1].y.get() - plot_top).abs() < 0.05
                && (seg[1].x.get() - seg[0].x.get()).abs() > 0.1;
            let on_bot = (seg[0].y.get() - plot_bottom).abs() < 0.05
                && (seg[1].y.get() - plot_bottom).abs() < 0.05
                && (seg[1].x.get() - seg[0].x.get()).abs() > 0.1;
            assert!(
                !on_top && !on_bot,
                "false horizontal stroke emitted along plot boundary: {:?}",
                seg
            );
        }
    }

    // 2. Truncated baseline (`yLim.min > 0`): dipping below `yLim.min` clips cleanly with zero false bottom strokes.
    let trunc_input = StackedAreaInput {
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "Floor".to_owned(),
                values: vec![30.0, 5.0, 35.0],
                color: Some(c_low),
            },
            AreaSeriesInput {
                name: "Cap".to_owned(),
                values: vec![20.0, 10.0, 25.0],
                color: Some(c_high),
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((20.0, 80.0)),
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_trunc = render_stacked_area(&trunc_input, vp, &theme, &shaper).unwrap();
    assert!(out_trunc.diagnostics.is_empty());
    assert_eq!(out_trunc.scene.clip_state, ChartClipState::Clipped);
    let t_plot = out_trunc.scene.plot_box;
    let t_bottom = t_plot.y().get() + t_plot.height().get();
    for pts in polygon_points_in_plot(&out_trunc.scene.primitives, t_plot) {
        for &p in pts {
            assert_point_in_plot_box(p, t_plot, 1e-3);
        }
    }
    for (cmds, _) in path_commands_in_plot(&out_trunc.scene.primitives, t_plot) {
        let pts: Vec<Point> = cmds
            .iter()
            .filter_map(|c| match *c {
                PathCommand::MoveTo(p) | PathCommand::LineTo(p) => Some(p),
                _ => None,
            })
            .collect();
        for seg in pts.windows(2) {
            let on_bot = (seg[0].y.get() - t_bottom).abs() < 0.05
                && (seg[1].y.get() - t_bottom).abs() < 0.05
                && (seg[1].x.get() - seg[0].x.get()).abs() > 0.1;
            assert!(!on_bot, "false stroke emitted along truncated plot_bottom");
        }
    }

    // 3. Extreme `1e100` out-of-range values with explicit `yLim` never trigger `ChartError::Geometry`.
    let extreme_input = StackedAreaInput {
        categories: ["P1", "P2", "P3", "P4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "Spike".to_owned(),
                values: vec![30.0, 1e100, 40.0, 20.0],
                color: Some(c_low),
            },
            AreaSeriesInput {
                name: "Top".to_owned(),
                values: vec![20.0, 1e100, 30.0, 1e100],
                color: Some(c_high),
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ext = render_stacked_area(&extreme_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_ext.diagnostics.is_empty(),
        "extreme 1e100 clipped area must emit 0 diagnostics, got {:?}",
        out_ext.diagnostics
    );
    assert_eq!(out_ext.scene.clip_state, ChartClipState::Clipped);
    let e_plot = out_ext.scene.plot_box;
    let ext_polys = polygon_points_in_plot(&out_ext.scene.primitives, e_plot);
    assert!(!ext_polys.is_empty());
    for pts in ext_polys {
        for &p in pts {
            assert_point_in_plot_box(p, e_plot, 1e-3);
        }
    }
    for (cmds, _) in path_commands_in_plot(&out_ext.scene.primitives, e_plot) {
        for cmd in cmds {
            if let PathCommand::MoveTo(p) | PathCommand::LineTo(p) = *cmd {
                assert_point_in_plot_box(p, e_plot, 1e-3);
            }
        }
    }

    // 4. Exact boundary equality (`yLim: [0, 100]` with totals max == 100.0) reports `Unclipped`.
    let exact_input = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "A".to_owned(),
                values: vec![40.0, 60.0],
                color: None,
            },
            AreaSeriesInput {
                name: "B".to_owned(),
                values: vec![20.0, 40.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_exact = render_stacked_area(&exact_input, vp, &theme, &shaper).unwrap();
    assert_eq!(out_exact.scene.clip_state, ChartClipState::Unclipped);
}

#[test]
fn c11_scenario_6_right_edge_pav_end_labels_legend_defaults_collisions_and_too_small() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(230.0)).unwrap();

    // 1. `NameAndValue` formats each series's own final value (NOT cumulative sum) with `tnum: true`,
    //    suppresses series legend by default, and ties on zero-height final bands preserve descending
    //    `series_idx` stack order (`Top` above `Mid` above `Base`) with 0.6pt connectors.
    let tie_input = StackedAreaInput {
        categories: ["FY23", "FY24", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "Base".to_owned(),
                values: vec![50.0, 70.0, 80.0],
                color: Some(rgb(37, 99, 235)),
            },
            AreaSeriesInput {
                name: "Mid".to_owned(),
                values: vec![20.0, 15.0, 0.0],
                color: Some(rgb(16, 185, 129)),
            },
            AreaSeriesInput {
                name: "Top".to_owned(),
                values: vec![15.0, 10.0, 0.0],
                color: Some(rgb(245, 158, 11)),
            },
        ],
        forecast_start: Some(2),
        axis_label: Some("ARR ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let recorder = RecordingMeasurer::new(&shaper);
    let out_tie = render_stacked_area(&tie_input, vp, &theme, &recorder).unwrap();
    assert!(
        out_tie.diagnostics.is_empty(),
        "PAV must cleanly separate zero-height final bands, got {:?}",
        out_tie.diagnostics
    );

    // Verify `tnum: true` used for `NameAndValue` measurements and own final values formatted.
    {
        let queries = recorder.queries.borrow();
        for expected in ["Base $80M", "Mid $0M", "Top $0M"] {
            assert!(
                queries.iter().any(|(txt, tnum)| txt == expected && *tnum),
                "expected `{expected}` measured with tnum=true"
            );
        }
    }

    // Legend suppressed by default when endLabels != None (no standalone series name text).
    assert!(
        !out_tie
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Base"))
    );

    let find_text_y = |primitives: &[ChartPrimitive], content: &str| -> f32 {
        ChartPrimitive::iter_leaves(primitives)
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == content => Some(t.position.y.get()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing label `{content}`"))
    };
    let y_top = find_text_y(&out_tie.scene.primitives, "Top $0M");
    let y_mid = find_text_y(&out_tie.scene.primitives, "Mid $0M");
    let y_base = find_text_y(&out_tie.scene.primitives, "Base $80M");
    assert!(
        y_top < y_mid && y_mid < y_base,
        "descending series_idx tie-break must keep Top ({y_top}) above Mid ({y_mid}) above Base ({y_base})"
    );

    // Check pairwise PAV vertical gap >= 2.0pt and connector lines (`0.6pt`) for shifted tied bands.
    let plot = out_tie.scene.plot_box;
    let plot_right = plot.x().get() + plot.width().get();
    let mut aabbs: Vec<Rect> = ["Top $0M", "Mid $0M", "Base $80M"]
        .into_iter()
        .map(|label| {
            let txt = out_tie
                .scene
                .iter_leaves()
                .find_map(|p| match p {
                    ChartPrimitive::Text(t) if t.content == label => Some(t),
                    _ => None,
                })
                .unwrap();
            assert!(txt.position.x.get() > plot_right);
            let aabb = measure_chart_text_aabb(&shaper, &out_tie.scene.font_families, txt);
            assert!(
                aabb.x().get() >= 0.0 && aabb.x().get() + aabb.width().get() <= vp.width().get()
            );
            assert!(
                aabb.y().get() >= 0.0 && aabb.y().get() + aabb.height().get() <= vp.height().get()
            );
            aabb
        })
        .collect();
    aabbs.sort_by(|a, b| a.y().get().total_cmp(&b.y().get()));
    for pair in aabbs.windows(2) {
        let gap = pair[1].y().get() - (pair[0].y().get() + pair[0].height().get());
        assert!(gap >= 1.95, "expected PAV gap >= 2.0pt, got {gap}pt");
    }
    let connectors = iter_unclipped_leaves(&out_tie.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { end, stroke, .. }
                if (stroke.width.get() - 0.6).abs() < 1e-3
                    && (end.x.get() - (plot_right + 6.5)).abs() < 0.05
            )
        })
        .count();
    assert!(
        connectors >= 1,
        "shifted tied end labels must emit 0.6pt connector lines"
    );

    // 2. Clamped final bands above `yLim.max` also preserve descending `series_idx` order.
    let clamped_tie = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "S0".to_owned(),
                values: vec![20.0, 60.0],
                color: None,
            },
            AreaSeriesInput {
                name: "S1".to_owned(),
                values: vec![10.0, 20.0],
                color: None,
            },
            AreaSeriesInput {
                name: "S2".to_owned(),
                values: vec![10.0, 25.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 50.0)),
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let rec_name = RecordingMeasurer::new(&shaper);
    let out_clamped = render_stacked_area(&clamped_tie, vp, &theme, &rec_name).unwrap();
    assert!(out_clamped.diagnostics.is_empty());
    // `EndLabelMode::Name` uses `tnum: false`.
    {
        let queries = rec_name.queries.borrow();
        assert!(queries.iter().any(|(txt, tnum)| txt == "S2" && !*tnum));
    }
    let y_s2 = find_text_y(&out_clamped.scene.primitives, "S2");
    let y_s1 = find_text_y(&out_clamped.scene.primitives, "S1");
    let y_s0 = find_text_y(&out_clamped.scene.primitives, "S0");
    assert!(
        y_s2 < y_s1 && y_s1 < y_s0,
        "clamped bands must keep S2 ({y_s2}) above S1 ({y_s1}) above S0 ({y_s0})"
    );

    // 3. Omitted `legendLoc` + `endLabels != None` + mark with legend entry auto-shows marks-only Top legend.
    let mut marks_only_legend = tie_input.clone();
    marks_only_legend
        .marks
        .push(ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(60.0), Some(75.0), Some(90.0)],
            axis: LineOverlayAxis::Primary,
            label: Some("Target Path".to_owned()),
            color: Some(rgb(15, 23, 42)),
            line_style: Some(StrokeStyle::Dashed),
            marker: SeriesMarker::None,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }));
    let out_mark_leg = render_stacked_area(&marks_only_legend, vp, &theme, &shaper).unwrap();
    assert!(out_mark_leg.diagnostics.is_empty());
    assert!(out_mark_leg.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "Target Path" && t.position.y.get() < out_mark_leg.scene.plot_box.y().get()
    )));
    assert!(
        !out_mark_leg.scene.iter_leaves().any(|p| matches!(
            p,
            ChartPrimitive::Text(t) if t.content == "Base" && t.position.y.get() < out_mark_leg.scene.plot_box.y().get()
        )),
        "marks-only auto-shown legend must NOT include suppressed series entries"
    );

    // 4. Omitted `legendLoc` + `endLabels: None` defaults to Top legend with `LegendSwatch::Band`
    //    and boosted swatch opacity >= MIN_VISIBLE_BAND_SWATCH_OPACITY for low positive fillOpacity.
    let mut band_legend_input = tie_input.clone();
    band_legend_input.end_labels = EndLabelMode::None;
    band_legend_input.fill_opacity = Some(0.10);
    let out_leg = render_stacked_area(&band_legend_input, vp, &theme, &shaper).unwrap();
    assert!(out_leg.diagnostics.is_empty());
    assert!(
        out_leg.scene.plot_box.width().get() > out_tie.scene.plot_box.width().get() + 40.0,
        "endLabels: None must reclaim right_pad"
    );
    let expected_boosted_base = scale_rgba_alpha(rgb(37, 99, 235), MIN_VISIBLE_BAND_SWATCH_OPACITY);
    let band_swatches: Vec<_> = iter_unclipped_leaves(&out_leg.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Rect { rect, fill: Some(_), stroke: Some(_), .. }
                if rect.y().get() < out_leg.scene.plot_box.y().get()
            )
        })
        .collect();
    assert_eq!(
        band_swatches.len(),
        3,
        "expected 3 LegendSwatch::Band stroked rects in default Top legend"
    );
    assert!(
        iter_unclipped_leaves(&out_leg.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { rect, fill: Some(f), stroke: Some(st), .. }
            if rect.y().get() < out_leg.scene.plot_box.y().get()
                && *f == expected_boosted_base
                && st.color == rgb(37, 99, 235)
        ))
    );

    // 5. Cramped short viewport with 9 series emits `CHART_LABEL_COLLISION` (`Severity::Error`).
    let mut crowded_series = Vec::new();
    for i in 0..9 {
        crowded_series.push(AreaSeriesInput {
            name: format!("Band {i}"),
            values: vec![10.0, 10.0],
            color: None,
        });
    }
    let crowded_input = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: crowded_series,
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let vp_short = ChartViewport::new(pt(360.0), pt(92.0)).unwrap();
    let out_short = render_stacked_area(&crowded_input, vp_short, &theme, &shaper).unwrap();
    assert!(
        out_short
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error),
        "expected CHART_LABEL_COLLISION on infeasible PAV, got {:?}",
        out_short.diagnostics
    );

    // 6. `CHART_TOO_SMALL` preserves exact pre-measured `MISSING_GLYPH` parity for CJK end labels & growthArrow.
    let cjk_input = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![AreaSeriesInput {
            name: "核心业务".to_owned(),
            values: vec![40.0, 60.0],
            color: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::GrowthArrow(GrowthArrowMark {
            start_index: 0,
            end_index: 1,
            start_series_index: None,
            end_series_index: None,
            start_value: 40.0,
            end_value: 60.0,
            label: "增幅".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let vp_tiny = ChartViewport::new(pt(95.0), pt(65.0)).unwrap();
    let out_readable = render_stacked_area(&cjk_input, vp, &theme, &shaper).unwrap();
    let out_tiny = render_stacked_area(&cjk_input, vp_tiny, &theme, &shaper).unwrap();
    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let readable_mg = out_readable
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("readable viewport must emit MISSING_GLYPH");
    let tiny_mg = out_tiny
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("CHART_TOO_SMALL viewport must preserve pre-measured MISSING_GLYPH");
    assert_eq!(tiny_mg.message, readable_mg.message);
}

#[test]
fn c11_scenario_7_all_seven_overlay_marks_and_filled_area_obstacle_avoidance() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(560.0), pt(320.0)).unwrap();

    // 1. All 7 categorical overlay marks with primary `lineOverlay` + `forecastStart`.
    let full_marks_input = StackedAreaInput {
        categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "Core".to_owned(),
                values: vec![40.0, 44.0, 48.0, 52.0, 56.0],
                color: Some(rgb(37, 99, 235)),
            },
            AreaSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![15.0, 22.0, 30.0, 40.0, 52.0],
                color: Some(rgb(16, 185, 129)),
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("ARR ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: Some((0.0, 150.0)),
        fill_opacity: Some(0.78),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 115.0,
                    end: 135.0,
                },
                label: Some("Target Range".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: Some(rgb(16, 185, 129)),
                opacity: Some(0.12),
                edge_style: None,
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Category {
                    start_index: 1,
                    end_index: 2,
                },
                label: Some("Expansion".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: Some(rgb(245, 158, 11)),
                opacity: Some(0.10),
                edge_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 110.0,
                label: Some("Plan $110M".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(100, 116, 139)),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 2,
                position: CategoryLinePosition::Center,
                label: Some("Launch".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: Some(rgb(100, 116, 139)),
                line_style: Some(StrokeStyle::Dotted),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 66.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("Inflection".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(239, 68, 68)),
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 4,
                start_series_index: None,
                end_series_index: None,
                start_value: 55.0,
                end_value: 108.0,
                label: "+96%".to_owned(),
                color: Some(rgb(22, 101, 52)),
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 3,
                value: 92.0,
                text: "Cloud inflection".to_owned(),
                color: Some(rgb(15, 23, 42)),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(52.0), Some(62.0), Some(76.0), Some(90.0), Some(104.0)],
                axis: LineOverlayAxis::Primary,
                label: Some("Prior Plan".to_owned()),
                color: Some(rgb(15, 23, 42)),
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::None,
                show_values: false,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };

    let out_marks = render_stacked_area(&full_marks_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_marks.diagnostics.is_empty(),
        "expected 0 diagnostics with all 7 marks, got {:?}",
        out_marks.diagnostics
    );

    // Verify overlay marks align exactly on `BandScale::center` (`band_padding = 0.0`).
    let plot = out_marks.scene.plot_box;
    let mark_scale = BandScale::new(
        &full_marks_input.categories,
        (plot.x(), plot.right().unwrap()),
        0.0,
    )
    .unwrap();
    let mark_clipped = clipped_children_for_plot(&out_marks.scene.primitives, plot);
    let c1_x = mark_scale.center(1).unwrap().get();
    let c2_x = mark_scale.center(2).unwrap().get();
    let c3_x = mark_scale.center(3).unwrap().get();
    assert!(
        mark_clipped.iter().any(|p| matches!(
            p,
            ChartPrimitive::Line { start, end, stroke }
            if stroke.style == StrokeStyle::Dotted
                && (start.x.get() - c2_x).abs() < 0.05
                && (end.x.get() - c2_x).abs() < 0.05
        )),
        "categoryLine at index 2 must align on BandScale::center(2)={c2_x}"
    );
    assert!(
        mark_clipped.iter().any(|p| matches!(
            p,
            ChartPrimitive::Polygon { points, fill: Some(c), .. }
            if *c == rgb(239, 68, 68)
                && points.len() == 4
                && ((points.iter().map(|pt| pt.x.get()).sum::<f32>() / 4.0) - c1_x).abs() < 0.05
        )),
        "pointMarker diamond at index 1 must align on BandScale::center(1)={c1_x}"
    );
    assert!(
        iter_unclipped_leaves(&out_marks.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Circle { center, .. }
            if (center.x.get() - c3_x).abs() < 0.05
        )),
        "callout anchor dot at index 3 must align on BandScale::center(3)={c3_x}"
    );

    // GrowthArrow pill "+96%" must clear the upper stack envelope (above max stack top at 108.0).
    let stack_top_108_y = plot.y().get() + plot.height().get() * (1.0 - 108.0 / 150.0);
    let growth_pill_txt = out_marks
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "+96%" => Some(t),
            _ => None,
        })
        .expect("missing growthArrow pill label `+96%`");
    assert!(
        growth_pill_txt.position.y.get() < stack_top_108_y,
        "growthArrow pill ({}) must sit above the upper stack envelope ({})",
        growth_pill_txt.position.y.get(),
        stack_top_108_y
    );

    // Secondary `lineOverlay` with `endLabels: None` reports both `y_domain` and `y2_domain`.
    let secondary_input = StackedAreaInput {
        categories: ["FY22", "FY23", "FY24", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "Core".to_owned(),
                values: vec![40.0, 45.0, 50.0, 55.0],
                color: None,
            },
            AreaSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![15.0, 25.0, 35.0, 50.0],
                color: None,
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(0.22), Some(0.26), Some(0.31), Some(0.35)],
            axis: LineOverlayAxis::Secondary {
                axis_label: Some("EBITDA Margin".to_owned()),
                value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
                y_lim: Some((0.0, 0.5)),
                domain_mode: None,
            },
            label: Some("Margin".to_owned()),
            color: Some(rgb(180, 83, 9)),
            line_style: Some(StrokeStyle::Solid),
            marker: SeriesMarker::Circle,
            show_values: true,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_sec = render_stacked_area(&secondary_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_sec.diagnostics.is_empty(),
        "secondary lineOverlay with endLabels: None must produce 0 diagnostics, got {:?}",
        out_sec.diagnostics
    );
    assert!(matches!(
        out_sec.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y2: Some(y2),
            ..
        }) if y2 == ChartAxisBounds::new(0.0, 0.5).unwrap()
    ));

    // 2. Differential filled-area `AreaTrapezoid` obstacle avoidance test:
    //    - 8 categories keep `plot_right - x_last` narrower than `"Floor target 25"`, so the
    //      `referenceLine` inline label at `value = 25.0` AND the `pointMarker` inline label at
    //      `(3, 25.0)` both sit strictly inside the `[0, 60]` filled stack (far from the `60.0`
    //      top-edge stroke).
    //    - Callout anchored at `(4, 55.0)` must land in the open whitespace ABOVE the stack.
    //    - Both inline mark labels must emit `calloutFill` backdrops when `fillOpacity = 0.78`,
    //      and emit NO backdrops when `fillOpacity = 0.0`!
    let make_obstacle_input = |fill_opacity: f32| StackedAreaInput {
        categories: ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6", "Q7", "Q8"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![AreaSeriesInput {
            name: "Total".to_owned(),
            values: vec![60.0; 8],
            color: Some(rgb(37, 99, 235)),
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 120.0)),
        fill_opacity: Some(fill_opacity),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 4,
                value: 55.0,
                text: "Peak margin".to_owned(),
                color: Some(rgb(15, 23, 42)),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 25.0,
                label: Some("Floor target 25".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(100, 116, 139)),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 2,
                value: 35.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("Mid-band".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(239, 68, 68)),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };

    let out_filled = render_stacked_area(&make_obstacle_input(0.78), vp, &theme, &shaper).unwrap();
    let out_hollow = render_stacked_area(&make_obstacle_input(0.0), vp, &theme, &shaper).unwrap();
    assert!(out_filled.diagnostics.is_empty());
    assert!(out_hollow.diagnostics.is_empty());

    let f_plot = out_filled.scene.plot_box;
    let stack_top_60_y = f_plot.y().get() + f_plot.height().get() * (1.0 - 60.0 / 120.0);

    // Callout text "Peak margin" must sit in the open whitespace strictly above the filled stack!
    let callout_txt = out_filled
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Peak margin" => Some(t),
            _ => None,
        })
        .expect("missing callout text `Peak margin`");
    let callout_aabb =
        measure_chart_text_aabb(&shaper, &out_filled.scene.font_families, callout_txt);
    assert!(
        callout_aabb.y().get() + callout_aabb.height().get() <= stack_top_60_y + 1.0,
        "callout card must choose open whitespace above filled stack (bottom={}, stack_top={})",
        callout_aabb.y().get() + callout_aabb.height().get(),
        stack_top_60_y
    );

    // Inline referenceLine & pointMarker labels overlapping filled band receive `calloutFill`
    // backdrops when `fillOpacity = 0.78`, and receive NO backdrops when `fillOpacity = 0.0`!
    let has_backdrop_behind_text = |primitives: &[ChartPrimitive], label: &str| -> bool {
        let Some(txt) = ChartPrimitive::iter_leaves(primitives).find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == label => Some(t),
            _ => None,
        }) else {
            panic!("missing inline label `{label}`");
        };
        let aabb = measure_chart_text_aabb(&shaper, &theme.font_families, txt);
        iter_unclipped_leaves(primitives).any(|p| {
            matches!(
                p,
                ChartPrimitive::Rect { rect, fill: Some(f), stroke: None, .. }
                if *f == theme.callout_fill
                    && rect.x().get() <= aabb.x().get() + 0.5
                    && rect.x().get() + rect.width().get() >= aabb.x().get() + aabb.width().get() - 0.5
                    && rect.y().get() <= aabb.y().get() + 0.5
                    && rect.y().get() + rect.height().get() >= aabb.y().get() + aabb.height().get() - 0.5
            )
        })
    };

    for label in ["Floor target 25", "Mid-band"] {
        assert!(
            has_backdrop_behind_text(&out_filled.scene.primitives, label),
            "inline mark label `{label}` overlapping filled stack band must emit a calloutFill backdrop"
        );
        assert!(
            !has_backdrop_behind_text(&out_hollow.scene.primitives, label),
            "inline mark label `{label}` with fillOpacity=0.0 (no filled area obstacle) must NOT emit a backdrop"
        );
    }
}

#[test]
fn c11_regression_callout_inside_100pct_and_interior_bands_avoids_strokes_without_false_collision()
{
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(600.0), pt(340.0)).unwrap();

    // 1. 100% normalized share stack with an interior callout inside the wide EMEA band:
    //    must place cleanly inside the band without crossing strokes and emit 0 diagnostics.
    let share_100 = StackedAreaInput {
        categories: ["2020", "2021", "2022", "2023", "2024", "2025"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "Americas".to_owned(),
                values: vec![0.52, 0.50, 0.48, 0.45, 0.43, 0.41],
                color: Some(rgb(37, 99, 235)),
            },
            AreaSeriesInput {
                name: "EMEA".to_owned(),
                values: vec![0.30, 0.31, 0.30, 0.31, 0.30, 0.29],
                color: Some(rgb(16, 185, 129)),
            },
            AreaSeriesInput {
                name: "APAC".to_owned(),
                values: vec![0.18, 0.19, 0.22, 0.24, 0.27, 0.30],
                color: Some(rgb(245, 158, 11)),
            },
        ],
        forecast_start: None,
        axis_label: Some("Regional Mix".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        y_lim: None,
        fill_opacity: Some(0.78),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 2,
            value: 0.62,
            text: "EMEA steady".to_owned(),
            color: Some(rgb(15, 23, 42)),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_share = render_stacked_area(&share_100, vp, &theme, &shaper).unwrap();
    assert!(
        out_share.diagnostics.is_empty(),
        "callout inside wide 100% stackedArea band must emit 0 diagnostics, got {:?}",
        out_share.diagnostics
    );

    // 2. Single solid `[100; 4]` band with interior callout far from top stroke -> 0 diagnostics.
    let solid_interior = StackedAreaInput {
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![AreaSeriesInput {
            name: "All".to_owned(),
            values: vec![100.0; 4],
            color: Some(rgb(37, 99, 235)),
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        fill_opacity: Some(0.78),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 2,
            value: 40.0,
            text: "Core steady".to_owned(),
            color: Some(rgb(15, 23, 42)),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_solid = render_stacked_area(&solid_interior, vp, &theme, &shaper).unwrap();
    assert!(
        out_solid.diagnostics.is_empty(),
        "callout cleanly inside solid filled band must emit 0 diagnostics, got {:?}",
        out_solid.diagnostics
    );

    // 3. Callout near a secondary `lineOverlay` must prioritize clearing the stroke over dodging
    //    translucent area fill, avoiding false `CHART_LABEL_COLLISION`.
    let overlay_near_callout = StackedAreaInput {
        categories: ["T1", "T2", "T3", "T4", "T5"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "Lower".to_owned(),
                values: vec![15.0, 70.0, 75.0, 25.0, 40.0],
                color: Some(rgb(37, 99, 235)),
            },
            AreaSeriesInput {
                name: "Upper".to_owned(),
                values: vec![25.0, 50.0, 45.0, 30.0, 35.0],
                color: Some(rgb(16, 185, 129)),
            },
        ],
        forecast_start: None,
        axis_label: Some("Volume".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((20.0, 100.0)),
        fill_opacity: Some(0.65),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 3,
                value: 55.0,
                text: "Re-entry".to_owned(),
                color: Some(rgb(15, 23, 42)),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(0.18), Some(0.25), Some(0.32), Some(0.28), Some(0.36)],
                axis: LineOverlayAxis::Secondary {
                    axis_label: Some("Margin %".to_owned()),
                    value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
                    y_lim: Some((0.0, 0.5)),
                    domain_mode: None,
                },
                label: Some("Gross Margin".to_owned()),
                color: Some(rgb(245, 158, 11)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
                show_values: true,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ov = render_stacked_area(&overlay_near_callout, vp, &theme, &shaper).unwrap();
    assert!(
        out_ov.diagnostics.is_empty(),
        "callout must clear lineOverlay stroke before dodging translucent area fill, got {:?}",
        out_ov.diagnostics
    );

    // 4. Negative guard: when every candidate slot for a callout still intersects dense series
    //    top-edge strokes, `CHART_LABEL_COLLISION` MUST still fire.
    let dense_stripes = StackedAreaInput {
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: (0..12)
            .map(|i| AreaSeriesInput {
                name: format!("S{i}"),
                values: vec![10.0; 4],
                color: None,
            })
            .collect(),
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 120.0)),
        fill_opacity: Some(0.78),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 60.0,
            text: "Crowded callout".to_owned(),
            color: Some(rgb(15, 23, 42)),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let vp_compact = ChartViewport::new(pt(360.0), pt(160.0)).unwrap();
    let out_dense = render_stacked_area(&dense_stripes, vp_compact, &theme, &shaper).unwrap();
    assert!(
        out_dense
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision),
        "callout crossing dense series top-edge strokes must still emit CHART_LABEL_COLLISION, got {:?}",
        out_dense.diagnostics
    );
}

#[test]
fn c11_regression_transparent_series_omit_phantom_area_obstacles() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(520.0), pt(300.0)).unwrap();

    let has_backdrop_behind_text = |primitives: &[ChartPrimitive], label: &str| -> bool {
        let txt = ChartPrimitive::iter_leaves(primitives)
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == label => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing inline label `{label}`"));
        let aabb = measure_chart_text_aabb(&shaper, &theme.font_families, txt);
        iter_unclipped_leaves(primitives).any(|p| {
            matches!(
                p,
                ChartPrimitive::Rect { rect, fill: Some(f), stroke: None, .. }
                if *f == theme.callout_fill
                    && rect.x().get() <= aabb.x().get() + 0.5
                    && rect.x().get() + rect.width().get() >= aabb.x().get() + aabb.width().get() - 0.5
                    && rect.y().get() <= aabb.y().get() + 0.5
                    && rect.y().get() + rect.height().get() >= aabb.y().get() + aabb.height().get() - 0.5
            )
        })
    };

    let transparent = Rgba {
        r: 239,
        g: 68,
        b: 68,
        a: 0,
    };

    // 1. Opaque all-zero lower series + transparent upper series -> 0 fill polygons and NO phantom
    //    backdrop behind inline referenceLine at y=30.
    let zero_plus_transparent = StackedAreaInput {
        categories: ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6", "Q7", "Q8"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "ZeroOpaque".to_owned(),
                values: vec![0.0; 8],
                color: Some(rgb(37, 99, 235)),
            },
            AreaSeriesInput {
                name: "HiddenBig".to_owned(),
                values: vec![60.0; 8],
                color: Some(transparent),
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        fill_opacity: Some(0.78),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 30.0,
            label: Some("Midline 30".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: Some(rgb(100, 116, 139)),
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_z = render_stacked_area(&zero_plus_transparent, vp, &theme, &shaper).unwrap();
    assert!(out_z.diagnostics.is_empty());
    assert!(polygon_points_in_plot(&out_z.scene.primitives, out_z.scene.plot_box).is_empty());
    assert!(
        !has_backdrop_behind_text(&out_z.scene.primitives, "Midline 30"),
        "all-zero opaque + transparent series must NOT emit phantom calloutFill backdrop"
    );

    // 2. Transparent lower spacer band `[0, 40]` + opaque upper band `[40, 70]`:
    //    inline mark inside empty transparent gap `[0, 40]` gets NO backdrop, while inline mark
    //    inside visible band `[40, 70]` DOES get a backdrop.
    let floating_band = StackedAreaInput {
        categories: ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6", "Q7", "Q8"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "ClearBottom".to_owned(),
                values: vec![40.0; 8],
                color: Some(transparent),
            },
            AreaSeriesInput {
                name: "VisibleBand".to_owned(),
                values: vec![30.0; 8],
                color: Some(rgb(16, 185, 129)),
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        fill_opacity: Some(0.78),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 20.0,
                label: Some("Empty Gap 20".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(100, 116, 139)),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 55.0,
                label: Some("Visible Band 55".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(100, 116, 139)),
                line_style: Some(StrokeStyle::Dashed),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_float = render_stacked_area(&floating_band, vp, &theme, &shaper).unwrap();
    assert!(out_float.diagnostics.is_empty());
    assert!(
        !has_backdrop_behind_text(&out_float.scene.primitives, "Empty Gap 20"),
        "inline label inside transparent lower band must NOT receive a phantom backdrop"
    );
    assert!(
        has_backdrop_behind_text(&out_float.scene.primitives, "Visible Band 55"),
        "inline label inside opaque upper band must receive a calloutFill backdrop"
    );

    // 3. Double-clipped sloped floating band (transparent lower `10 -> 70`, opaque upper `+20 -> +50`
    //    under `yLim: (20, 100)`): `lo` crosses `d_min = 20` and `hi` crosses `d_max = 100` at
    //    distinct interior x-knots; verify clean zero-diagnostic render and backdrop accuracy.
    let sloped_floating = StackedAreaInput {
        categories: ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "ClearSlope".to_owned(),
                values: vec![10.0, 22.0, 34.0, 46.0, 58.0, 70.0],
                color: Some(transparent),
            },
            AreaSeriesInput {
                name: "VisibleSlope".to_owned(),
                values: vec![20.0, 26.0, 32.0, 38.0, 44.0, 50.0],
                color: Some(rgb(16, 185, 129)),
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((20.0, 100.0)),
        fill_opacity: Some(0.78),
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 4,
                value: 35.0,
                shape: Some(ChartMarkerShape::Circle),
                label: Some("BelowSlope".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(239, 68, 68)),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 4,
                value: 80.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("InSlope".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(37, 99, 235)),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_sloped = render_stacked_area(&sloped_floating, vp, &theme, &shaper).unwrap();
    assert!(
        out_sloped.diagnostics.is_empty(),
        "sloped double-clipped floating band must emit 0 diagnostics, got {:?}",
        out_sloped.diagnostics
    );
    assert!(
        !has_backdrop_behind_text(&out_sloped.scene.primitives, "BelowSlope"),
        "inline label in transparent region below sloped band must NOT receive a backdrop"
    );
    assert!(
        has_backdrop_behind_text(&out_sloped.scene.primitives, "InSlope"),
        "inline label inside clipped sloped visible band must receive a calloutFill backdrop"
    );
}

#[test]
fn telemetry_stacked_area_end_labels_and_min_band_handles_ramp_in_all_zero_clipped_and_too_small() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(220.0)).unwrap();

    // 1. Thin top band (`Marketplace`) with ramp-in zero + displaced PAV end labels.
    let thin = StackedAreaInput {
        categories: ["FY22", "FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            AreaSeriesInput {
                name: "Core".to_owned(),
                values: vec![100.0, 120.0, 140.0, 160.0],
                color: None,
            },
            AreaSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![0.0, 10.0, 20.0, 30.0],
                color: None,
            },
            AreaSeriesInput {
                name: "Add-ons".to_owned(),
                values: vec![0.0, 0.0, 1.5, 2.0],
                color: None,
            },
            AreaSeriesInput {
                name: "Marketplace".to_owned(),
                values: vec![0.0, 0.0, 0.5, 1.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: Some((0.0, 200.0)),
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_thin = render_stacked_area(&thin, vp, &theme, &shaper).unwrap();
    let end_stats: ChartEndLabelStats = out_thin
        .scene
        .end_labels
        .expect("expected end_labels on stackedArea");
    assert_eq!(end_stats.total(), 4);
    assert!(
        end_stats.displaced() >= 1 && end_stats.max_shift().is_positive(),
        "expected PAV displacement on thin stacked top band, got {end_stats:?}"
    );
    let area_stats: ChartStackedAreaStats = out_thin
        .scene
        .stacked_area
        .expect("expected stacked_area min_series_peak_height");
    assert!(
        area_stats.min_series_peak_height().get() > 0.0
            && area_stats.min_series_peak_height().get() < 3.0,
        "Marketplace peak (1/200 of plot height) must be < 3pt, got {:?}",
        area_stats.min_series_peak_height()
    );

    // 2. All-zero series and wholly clipped series both omit `stacked_area` (`None`).
    let all_zero = StackedAreaInput {
        series: vec![AreaSeriesInput {
            name: "Zero".to_owned(),
            values: vec![0.0, 0.0, 0.0, 0.0],
            color: None,
        }],
        y_lim: Some((0.0, 100.0)),
        end_labels: EndLabelMode::None,
        ..thin.clone()
    };
    let out_zero = render_stacked_area(&all_zero, vp, &theme, &shaper).unwrap();
    assert_eq!(out_zero.scene.stacked_area, None);
    assert_eq!(out_zero.scene.end_labels, None);

    let wholly_clipped = StackedAreaInput {
        series: vec![AreaSeriesInput {
            name: "Low".to_owned(),
            values: vec![5.0, 8.0, 9.0, 10.0],
            color: None,
        }],
        y_lim: Some((50.0, 100.0)),
        end_labels: EndLabelMode::None,
        ..thin.clone()
    };
    let out_clipped = render_stacked_area(&wholly_clipped, vp, &theme, &shaper).unwrap();
    assert_eq!(out_clipped.scene.stacked_area, None);

    // 3. CHART_TOO_SMALL omits both `end_labels` and `stacked_area`.
    let out_tiny = render_stacked_area(
        &thin,
        ChartViewport::new(pt(60.0), pt(40.0)).unwrap(),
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
    assert_eq!(out_tiny.scene.end_labels, None);
    assert_eq!(out_tiny.scene.stacked_area, None);
}

#[test]
fn scenario_1_float_roundtrip_and_compensated_stacking_preserve_exact_unit_domain_and_top_stroke() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. JSON float round-trip + compensated stacking on `[41, 23, 17, 13, 4, 3] / 101`.
    let raw_101: Vec<f64> = [41.0, 23.0, 17.0, 13.0, 4.0, 3.0]
        .into_iter()
        .map(|v| v / 101.0)
        .collect();
    let json_101 = serde_json::to_string(&raw_101).unwrap();
    let parsed_101: Vec<f64> = serde_json::from_str(&json_101).unwrap();
    assert_eq!(
        parsed_101, raw_101,
        "serde_json float_roundtrip must preserve exact f64 bit patterns across JSON"
    );

    let partitions: [(&str, Vec<f64>); 3] = [
        ("101-partition", parsed_101),
        (
            "13-partition",
            [5.0, 2.0, 2.0, 1.0, 0.0, 3.0]
                .into_iter()
                .map(|v| v / 13.0)
                .collect(),
        ),
        ("decimal-partition", vec![0.33, 0.56, 0.11]),
    ];

    for (label, shares) in partitions {
        let series: Vec<AreaSeriesInput> = shares
            .iter()
            .enumerate()
            .map(|(idx, &share)| AreaSeriesInput {
                name: format!("S{idx}"),
                values: vec![share, share],
                color: None,
            })
            .collect();

        // Omitted yLim must snap cleanly to exact [0, 1] (never [0, 1.25] or [0, 1.5]).
        let auto_input = StackedAreaInput {
            categories: vec!["Q1".to_owned(), "Q2".to_owned()],
            series: series.clone(),
            forecast_start: None,
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
            y_lim: None,
            fill_opacity: None,
            stack_mode: crate::spec::StackMode::Absolute,
            end_labels: EndLabelMode::None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            marks: Vec::new(),
            chrome: crate::charts::CartesianChrome::default(),
        };
        let out_auto = render_stacked_area(&auto_input, vp, &theme, &shaper).unwrap();
        assert!(
            out_auto.diagnostics.is_empty(),
            "{label}: unexpected diagnostics {:?}",
            out_auto.diagnostics
        );
        assert_eq!(
            out_auto.scene.domains,
            Some(ChartResolvedDomains::Vertical {
                y: ChartAxisBounds::new(0.0, 1.0).unwrap(),
                y2: None,
            }),
            "{label}: omitted yLim drifted beyond [0, 1]"
        );

        // Explicit yLim: [0, 1] must stay Unclipped and preserve the top series's top-edge stroke flush at plot_top.
        let active_series_count = shares.iter().filter(|&&s| s > 0.0).count();
        let explicit_input = StackedAreaInput {
            y_lim: Some((0.0, 1.0)),
            ..auto_input
        };
        let out_explicit = render_stacked_area(&explicit_input, vp, &theme, &shaper).unwrap();
        assert!(out_explicit.diagnostics.is_empty());
        assert_eq!(
            out_explicit.scene.clip_state,
            ChartClipState::Unclipped,
            "{label}: explicit yLim [0, 1] falsely clipped"
        );
        let plot_explicit = out_explicit.scene.plot_box;
        let paths = path_commands_in_plot(&out_explicit.scene.primitives, plot_explicit);
        assert_eq!(
            paths.len(),
            active_series_count,
            "{label}: expected all {active_series_count} active series top-edge strokes intact under yLim [0, 1]"
        );
        let top_stroke = paths.last().expect("expected top-edge stroke");
        for cmd in top_stroke.0 {
            if let PathCommand::MoveTo(p) | PathCommand::LineTo(p) = *cmd {
                assert!(
                    (p.y.get() - plot_explicit.y().get()).abs() < 1e-3,
                    "{label}: top-edge stroke y={} must sit flush at plot_top={}",
                    p.y.get(),
                    plot_explicit.y().get()
                );
            }
        }
    }

    // 2. Genuine overflow (1.001) still expands auto-domain beyond 1.0 and triggers Clipped under [0, 1].
    let overflow_input = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "A".to_owned(),
                values: vec![0.50, 0.50],
                color: None,
            },
            AreaSeriesInput {
                name: "B".to_owned(),
                values: vec![0.501, 0.50],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
        y_lim: None,
        fill_opacity: None,
        stack_mode: crate::spec::StackMode::Absolute,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ov_auto = render_stacked_area(&overflow_input, vp, &theme, &shaper).unwrap();
    let Some(ChartResolvedDomains::Vertical { y, .. }) = out_ov_auto.scene.domains else {
        panic!("expected vertical domain");
    };
    assert!(
        y.max() > 1.0,
        "genuine 1.001 overflow must expand auto-domain past 1.0, got {y:?}"
    );
    let out_ov_explicit = render_stacked_area(
        &StackedAreaInput {
            y_lim: Some((0.0, 1.0)),
            ..overflow_input
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out_ov_explicit.scene.clip_state, ChartClipState::Clipped);
}

#[test]
fn scenario_2_stacked_area_percent_mode_defaults_overrides_clipping_large_values_overlay_and_zero_entries()
 {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    // 1. Canonical Scenario 2: 6 series, 2 categories summing to 100 and 103, omitted valueFmt,
    //    endLabels: NameAndValue, referenceLine(0.5, "50%").
    let raw_cols: [[f64; 2]; 6] = [
        [45.0, 33.0],
        [25.0, 29.0],
        [15.0, 17.0],
        [8.0, 11.0],
        [5.0, 7.0],
        [2.0, 6.0],
    ];
    let series: Vec<AreaSeriesInput> = raw_cols
        .iter()
        .enumerate()
        .map(|(i, vals)| AreaSeriesInput {
            name: format!("S{i}"),
            values: vals.to_vec(),
            color: None,
        })
        .collect();

    let percent_spec = StackedAreaInput {
        categories: vec!["FY24".to_owned(), "FY25".to_owned()],
        series: series.clone(),
        forecast_start: None,
        axis_label: Some("Mix".to_owned()),
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: StackMode::Percent,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 0.5,
            label: Some("50%".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: Some(rgb(100, 116, 139)),
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };

    let out = render_stacked_area(&percent_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics for Scenario 2 percent stackedArea, got {:?}",
        out.diagnostics
    );
    assert_eq!(out.scene.clip_state, ChartClipState::Unclipped);
    assert_eq!(
        out.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(0.0, 1.0).unwrap(),
            y2: None,
        })
    );

    let texts: Vec<&str> = out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    // Default `{:.0%}` formats Y ticks and exact normalized final shares (`v / 103`).
    assert!(texts.contains(&"0%"), "missing 0% tick in {texts:?}");
    assert!(texts.contains(&"100%"), "missing 100% tick in {texts:?}");
    for expected in ["S0 32%", "S1 28%", "S2 17%", "S3 11%", "S4 7%", "S5 6%"] {
        assert!(
            texts.contains(&expected),
            "missing expected percent endLabel `{expected}` in {texts:?}"
        );
    }

    // Top series envelope (last emitted top-edge stroke, series 5) sits flush at plot_box.y() (y == 1.0).
    let plot = out.scene.plot_box;
    let top_paths = path_commands_in_plot(&out.scene.primitives, plot);
    assert_eq!(
        top_paths.len(),
        6,
        "expected 6 top-edge strokes for 6 non-zero percent series"
    );
    let top_stroke = top_paths
        .last()
        .expect("expected top-edge stroke for top series S5");
    let top_ys: Vec<f32> = top_stroke
        .0
        .iter()
        .filter_map(|cmd| match *cmd {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => Some(p.y.get()),
            _ => None,
        })
        .collect();
    assert_eq!(top_ys.len(), 2);
    for y in top_ys {
        assert!(
            (y - plot.y().get()).abs() < 1e-3,
            "top series envelope y={y} must sit flush at plot_top={}",
            plot.y().get()
        );
    }

    // referenceLine(0.5) renders at exact vertical mid-plot.
    let expected_mid_y = plot.y().get() + 0.5 * plot.height().get();
    let ref_line_found = clipped_children_for_plot(&out.scene.primitives, plot)
        .iter()
        .any(|p| match p {
            ChartPrimitive::Line {
                start, end, stroke, ..
            } => {
                stroke.style == StrokeStyle::Dashed
                    && (start.y.get() - expected_mid_y).abs() < 1e-2
                    && (end.y.get() - expected_mid_y).abs() < 1e-2
            }
            _ => false,
        });
    assert!(
        ref_line_found,
        "expected dashed referenceLine(0.5) at mid-plot y={expected_mid_y}"
    );

    // 2. Explicit `valueFmt: "{:.1%}"` overrides the default `"{:.0%}"`.
    let out_explicit_fmt = render_stacked_area(
        &StackedAreaInput {
            value_fmt: Some(ValueFormatSpec::parse("{:.1%}").unwrap()),
            ..percent_spec.clone()
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(out_explicit_fmt.diagnostics.is_empty());
    let fmt_texts: Vec<&str> = out_explicit_fmt
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        fmt_texts.contains(&"100.0%"),
        "explicit valueFmt must override Y-axis default: {fmt_texts:?}"
    );
    assert!(
        fmt_texts.contains(&"S0 32.0%"),
        "explicit valueFmt must override endLabel default: {fmt_texts:?}"
    );

    // 3. Explicit `yLim: [0, 0.5]` clips normalized `[0, 1]` shares.
    let out_clipped = render_stacked_area(
        &StackedAreaInput {
            y_lim: Some((0.0, 0.5)),
            marks: Vec::new(),
            ..percent_spec.clone()
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out_clipped.scene.clip_state, ChartClipState::Clipped);
    assert_eq!(
        out_clipped.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(0.0, 0.5).unwrap(),
            y2: None,
        })
    );

    // 4. Huge raw values (`1e307`) normalize cleanly to `[0, 1]` without PercentageOverflow.
    let huge_spec = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "BigA".to_owned(),
                values: vec![1e307, 1e307],
                color: None,
            },
            AreaSeriesInput {
                name: "BigB".to_owned(),
                values: vec![1e307, 3e307],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: StackMode::Percent,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_huge = render_stacked_area(&huge_spec, vp, &theme, &shaper).unwrap();
    assert!(out_huge.diagnostics.is_empty());
    assert_eq!(
        out_huge.scene.domains,
        Some(ChartResolvedDomains::Vertical {
            y: ChartAxisBounds::new(0.0, 1.0).unwrap(),
            y2: None,
        })
    );
    let huge_texts: Vec<&str> = out_huge
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(huge_texts.contains(&"BigA 25%"));
    assert!(huge_texts.contains(&"BigB 75%"));

    // 5. Primary `lineOverlay` operates in `[0, 1]` units and inherits default `"{:.0%}"`.
    let overlay_spec = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "Core".to_owned(),
                values: vec![60.0, 50.0, 40.0],
                color: None,
            },
            AreaSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![40.0, 50.0, 60.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: StackMode::Percent,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(0.35), Some(0.55), Some(0.75)],
            axis: LineOverlayAxis::Primary,
            label: Some("Target".to_owned()),
            color: Some(rgb(15, 23, 42)),
            line_style: Some(StrokeStyle::Solid),
            marker: SeriesMarker::Circle,
            show_values: true,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ov = render_stacked_area(&overlay_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_ov.diagnostics.is_empty(),
        "primary lineOverlay in [0, 1] units under percent mode must render cleanly, got {:?}",
        out_ov.diagnostics
    );
    let ov_texts: Vec<&str> = out_ov
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(ov_texts.contains(&"35%"));
    assert!(ov_texts.contains(&"55%"));
    assert!(ov_texts.contains(&"75%"));

    // 6. Zero-valued series entry remains valid (`0%` share) when column total > 0.
    let zero_entry_spec = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "Core".to_owned(),
                values: vec![10.0, 20.0],
                color: None,
            },
            AreaSeriesInput {
                name: "ZeroEnd".to_owned(),
                values: vec![10.0, 0.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: StackMode::Percent,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_zero = render_stacked_area(&zero_entry_spec, vp, &theme, &shaper).unwrap();
    assert!(out_zero.diagnostics.is_empty());
    let zero_texts: Vec<&str> = out_zero
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(zero_texts.contains(&"Core 100%"));
    assert!(zero_texts.contains(&"ZeroEnd 0%"));
}

#[test]
fn scenario_3_stacked_area_percent_mode_rejects_zero_columns_and_share_underflow() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();

    // 1. All-zero column at category 1.
    let zero_col = StackedAreaInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![
            AreaSeriesInput {
                name: "A".to_owned(),
                values: vec![10.0, 0.0],
                color: None,
            },
            AreaSeriesInput {
                name: "B".to_owned(),
                values: vec![20.0, 0.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: StackMode::Percent,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let err_zero = render_stacked_area(&zero_col, vp, &theme, &shaper).unwrap_err();
    assert!(
        matches!(
            err_zero,
            ChartError::InvalidInput {
                field: "series",
                ref message,
            } if message.contains("category 1")
        ),
        "unexpected error for all-zero column: {err_zero:?}"
    );

    // 2. Positive share underflow (`1e-200 / 1e200 == 0.0`).
    let underflow = StackedAreaInput {
        series: vec![
            AreaSeriesInput {
                name: "Huge".to_owned(),
                values: vec![10.0, 1e200],
                color: None,
            },
            AreaSeriesInput {
                name: "Tiny".to_owned(),
                values: vec![10.0, 1e-200],
                color: None,
            },
        ],
        ..zero_col
    };
    let err_under = render_stacked_area(&underflow, vp, &theme, &shaper).unwrap_err();
    assert!(
        matches!(
            err_under,
            ChartError::InvalidInput {
                field: "series",
                ref message,
            } if message.contains("series[1].values[1]") && message.contains("underflows")
        ),
        "unexpected error for share underflow: {err_under:?}"
    );
}

#[test]
fn scenario_4_and_5_dense_18_month_stacked_area_tick_collision_and_category_tick_step() {
    use std::num::NonZeroUsize;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(410.0), pt(218.0)).unwrap();

    let months: Vec<String> = [
        "Jan'25", "Feb'25", "Mar'25", "Apr'25", "May'25", "Jun'25", "Jul'25", "Aug'25", "Sep'25",
        "Oct'25", "Nov'25", "Dec'25", "Jan'26", "Feb'26", "Mar'26", "Apr'26", "May'26", "Jun'26",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();

    let base_18m = StackedAreaInput {
        categories: months,
        series: vec![
            AreaSeriesInput {
                name: "Core".to_owned(),
                values: vec![45.0; 18],
                color: None,
            },
            AreaSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![35.0; 18],
                color: None,
            },
            AreaSeriesInput {
                name: "Services".to_owned(),
                values: vec![20.0; 18],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: StackMode::Percent,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };

    // Scenario 4: Omitted `categoryTickStep` collides adjacent month ticks and reports capped culprits.
    let out_dense = render_stacked_area(&base_18m, vp, &theme, &shaper).unwrap();
    let coll = out_dense
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on 18-month 410x218pt stackedArea");
    assert_eq!(coll.severity, Severity::Error);
    assert!(
        coll.message.contains("overlapping category tick pairs [")
            && coll.message.contains("\"Jan'25\" vs \"Feb'25\"")
            && coll.message.contains("more]"),
        "unexpected 18-month tick collision message: {}",
        coll.message
    );
    assert_eq!(out_dense.scene.category_ticks, None);

    // Scenario 5: `categoryTickStep: 3` renders strictly 0, 3, 6, 9, 12, 15 with 0 diagnostics & stats 6/18.
    let out_stepped = render_stacked_area(
        &StackedAreaInput {
            category_tick_step: NonZeroUsize::new(3),
            ..base_18m
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        out_stepped.diagnostics.is_empty(),
        "categoryTickStep: 3 must resolve all tick collisions, got {:?}",
        out_stepped.diagnostics
    );
    assert_eq!(
        out_stepped.scene.category_ticks,
        Some(ChartCategoryTickStats::new(6, 18).unwrap())
    );
    let rendered_months: Vec<&str> = out_stepped
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.content.contains('\'') => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        rendered_months,
        vec!["Jan'25", "Apr'25", "Jul'25", "Oct'25", "Jan'26", "Apr'26"]
    );
}
