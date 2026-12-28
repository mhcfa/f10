use super::{
    bundled_latin_fonts, clipped_children_for_plot, iter_unclipped_leaves, measure_chart_text_aabb,
    pt, rgb, sample_theme,
};
use crate::charts::marks::Aabb;
use crate::charts::multi_scenario_lines::{
    PavLabelInput, clip_segment_to_value_slab, solve_pav_1d,
};
use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
use crate::charts::{
    ChartClipState, ChartCornerLegendLoc, ChartEndLabelStats, ChartError, ChartLegendLoc,
    ChartLegendStats, ChartPrimitive, ChartRenderSpec, ChartTextAnchor, ChartViewport,
    EndLabelMode, LineGapMode, LineSeriesInput, MultiScenarioLinesInput, PathCommand, SeriesMarker,
    render_chart, render_multi_scenario_lines,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{FontMeasurer, TextMeasureStyle, TextShaper};

#[test]
fn s21_scenario_3_multi_scenario_lines_sparse_curves_markers_halo_and_f64_slab_clip() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();

    // 1. Direct unit test of overflow-safe f64 vertical slab clipping.
    assert_eq!(
        clip_segment_to_value_slab(0.0, 200.0, 100.0, 300.0, 0.0, 100.0),
        None
    );
    assert_eq!(
        clip_segment_to_value_slab(0.0, -50.0, 100.0, -10.0, 0.0, 100.0),
        None
    );
    // Exact slope check: (0, -100) -> (100, 300) crossing [0, 100] enters at x=25, exits at x=50.
    let ((cx0, cv0), (cx1, cv1)) =
        clip_segment_to_value_slab(0.0, -100.0, 100.0, 300.0, 0.0, 100.0).unwrap();
    assert!((cx0 - 25.0).abs() < 1e-9 && (cv0 - 0.0).abs() < 1e-9);
    assert!((cx1 - 50.0).abs() < 1e-9 && (cv1 - 100.0).abs() < 1e-9);
    // Extreme ±1e308 crossing [-10, 10] both ascending and descending without f64 overflow.
    let ((ex0, ev0), (ex1, ev1)) =
        clip_segment_to_value_slab(10.0, -1e308, 110.0, 1e308, -10.0, 10.0).unwrap();
    assert!((ex0 - 60.0).abs() < 1e-9 && (ev0 - (-10.0)).abs() < 1e-9);
    assert!((ex1 - 60.0).abs() < 1e-9 && (ev1 - 10.0).abs() < 1e-9);
    let ((dx0, dv0), (dx1, dv1)) =
        clip_segment_to_value_slab(10.0, 1e308, 110.0, -1e308, -10.0, 10.0).unwrap();
    assert!((dx0 - 60.0).abs() < 1e-9 && (dv0 - 10.0).abs() < 1e-9);
    assert!((dx1 - 60.0).abs() < 1e-9 && (dv1 - (-10.0)).abs() < 1e-9);

    // 2. Branching dataset: Historical ending at FY24, Bull/Base/Bear starting at FY24,
    // gapped series with None in the middle, isolated single-point series, and SeriesMarker::None series.
    let input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Historical".to_owned(),
                values: vec![Some(80.0), Some(92.0), Some(100.0), None, None],
                color: Some(rgb(30, 41, 59)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Auto, // idx 0 -> Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Bull".to_owned(),
                values: vec![None, None, Some(100.0), Some(130.0), Some(165.0)],
                color: Some(rgb(16, 185, 129)),
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::Auto, // idx 1 -> TriangleUp (3-pt Polygon),
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![None, None, Some(100.0), Some(115.0), Some(130.0)],
                color: Some(rgb(37, 99, 235)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Auto, // idx 2 -> Square (Rect),
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Bear".to_owned(),
                values: vec![None, None, Some(100.0), Some(90.0), Some(75.0)],
                color: Some(rgb(239, 68, 68)),
                line_style: Some(StrokeStyle::Dotted),
                marker: SeriesMarker::Diamond, // explicit override -> 4-pt Polygon,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Gapped".to_owned(),
                values: vec![Some(60.0), Some(68.0), None, Some(58.0), Some(50.0)],
                color: Some(rgb(139, 92, 246)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::None, // omitted markers,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Spot".to_owned(),
                values: vec![None, Some(140.0), None, None, None],
                color: Some(rgb(245, 158, 11)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Plus, // isolated single point -> 12-pt Polygon, no polyline,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None, // test clean curves/markers without crowded early labels
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };

    let wrapped = ChartRenderSpec::MultiScenarioLines(input.clone());
    assert_eq!(wrapped.preset_name(), "multiScenarioLines");
    let out = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    let out_direct = render_multi_scenario_lines(&input, vp, &theme, &shaper).unwrap();
    assert_eq!(out, out_direct, "render_chart must delegate identically");
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out.diagnostics
    );

    let plot = out.scene.plot_box;
    let clipped = clipped_children_for_plot(&out.scene.primitives, plot);

    // Polylines:
    // - Historical: 1 path (3 pts)
    // - Bull: 1 path (3 pts, Dashed)
    // - Base: 1 path (3 pts)
    // - Bear: 1 path (3 pts, Dotted)
    // - Gapped: 2 separate paths (2 pts + 2 pts across None gap!)
    // - Spot: 0 paths (single isolated point)
    // Total = 6 Path primitives strictly inside ClipRect { rect: plot_box }.
    let paths: Vec<_> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands, stroke, ..
            } => Some((commands, stroke.unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(
        paths.len(),
        6,
        "expected 6 split polyline paths across sparse/gapped/isolated series, got {}",
        paths.len()
    );
    let gapped_paths: Vec<_> = paths
        .iter()
        .filter(|(_, s)| s.color == rgb(139, 92, 246))
        .collect();
    assert_eq!(
        gapped_paths.len(),
        2,
        "gapped series must split into 2 disconnected paths across None"
    );
    assert!(gapped_paths.iter().all(|(cmds, _)| cmds.len() == 2));
    assert!(
        paths.iter().all(|(_, s)| s.color != rgb(245, 158, 11)),
        "isolated single-point series must emit zero polyline paths"
    );
    assert!(
        paths
            .iter()
            .any(|(_, s)| s.color == rgb(16, 185, 129) && s.style == StrokeStyle::Dashed)
    );
    assert!(
        paths
            .iter()
            .any(|(_, s)| s.color == rgb(239, 68, 68) && s.style == StrokeStyle::Dotted)
    );

    // Markers inside ClipRect, all stroked with theme.marker_halo_color:
    // - Historical (Circle): 3 Circles
    // - Bull (TriangleUp): 3 3-vertex Polygons
    // - Base (Square): 3 Rects
    // - Bear (Diamond): 3 4-vertex Polygons
    // - Gapped (None): 0 markers with purple fill
    // - Spot (Plus): 1 12-vertex Polygon
    let circles: Vec<_> = clipped
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Circle { fill: Some(c), stroke: Some(st), .. }
                if *c == rgb(30, 41, 59) && st.color == theme.marker_halo_color
            )
        })
        .collect();
    assert_eq!(circles.len(), 3);

    let tri_ups: Vec<_> = clipped
        .iter()
        .filter(|p| matches!(
            p,
            ChartPrimitive::Polygon { points, fill: Some(c), stroke: Some(st) }
            if points.len() == 3 && *c == rgb(16, 185, 129) && st.color == theme.marker_halo_color
        ))
        .collect();
    assert_eq!(tri_ups.len(), 3);

    let squares: Vec<_> = clipped
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Rect { fill: Some(c), stroke: Some(st), .. }
                if *c == rgb(37, 99, 235) && st.color == theme.marker_halo_color
            )
        })
        .collect();
    assert_eq!(squares.len(), 3);

    let diamonds: Vec<_> = clipped
        .iter()
        .filter(|p| matches!(
            p,
            ChartPrimitive::Polygon { points, fill: Some(c), stroke: Some(st) }
            if points.len() == 4 && *c == rgb(239, 68, 68) && st.color == theme.marker_halo_color
        ))
        .collect();
    assert_eq!(diamonds.len(), 3);

    let plus_markers: Vec<_> = clipped
        .iter()
        .filter(|p| matches!(
            p,
            ChartPrimitive::Polygon { points, fill: Some(c), stroke: Some(st) }
            if points.len() == 12 && *c == rgb(245, 158, 11) && st.color == theme.marker_halo_color
        ))
        .collect();
    assert_eq!(plus_markers.len(), 1);

    // Gapped series with `SeriesMarker::None` emits ZERO markers anywhere.
    let gapped_markers = clipped.iter().filter(|p| match p {
        ChartPrimitive::Circle { fill: Some(c), .. }
        | ChartPrimitive::Rect { fill: Some(c), .. }
        | ChartPrimitive::Polygon { fill: Some(c), .. } => *c == rgb(139, 92, 246),
        _ => false,
    });
    assert_eq!(gapped_markers.count(), 0);

    // Zero Path/marker primitives leak outside ClipRect.
    assert!(
        !iter_unclipped_leaves(&out.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Path { .. } | ChartPrimitive::Circle { .. }
        ))
    );

    // 3. Extreme out-of-range points under explicit `yLim` clip cleanly in f64 without error or drift.
    let extreme_input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![LineSeriesInput {
            name: "Extreme".to_owned(),
            values: vec![Some(-1e308), Some(50.0), Some(1e308), Some(200.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ext = render_multi_scenario_lines(&extreme_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_ext.diagnostics.is_empty(),
        "extreme yLim clipped line must produce zero diagnostics, got {:?}",
        out_ext.diagnostics
    );
    let ext_plot = out_ext.scene.plot_box;
    let ext_clipped = clipped_children_for_plot(&out_ext.scene.primitives, ext_plot);
    // Only index 1 (`50.0`) is inside `[0.0, 100.0]`, so exactly 1 Circle marker emits.
    let ext_circles: Vec<_> = ext_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Circle { .. }))
        .collect();
    assert_eq!(ext_circles.len(), 1);
    // Clipped polyline segments must have all coordinates strictly inside plot_box.
    let ext_paths: Vec<_> = ext_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => Some(commands),
            _ => None,
        })
        .collect();
    assert_eq!(ext_paths.len(), 1);
    for cmd in ext_paths[0] {
        let pt_pos = match *cmd {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => p,
            _ => continue,
        };
        assert!(pt_pos.x.get() >= ext_plot.x().get() - 1e-3);
        assert!(pt_pos.x.get() <= ext_plot.x().get() + ext_plot.width().get() + 1e-3);
        assert!(pt_pos.y.get() >= ext_plot.y().get() - 1e-3);
        assert!(pt_pos.y.get() <= ext_plot.y().get() + ext_plot.height().get() + 1e-3);
    }
}

#[test]
fn s21_scenario_4_right_pad_pav_1d_relaxation_connectors_early_end_and_legend_suppression() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(220.0)).unwrap();

    // 1. Direct exact unit tests of `solve_pav_1d`:
    // Three tightly clustered labels at y = 100, 100.5, 101 with top=5, bot=4, min_gap=2 (sep=11).
    let clustered_pav = solve_pav_1d(
        &[
            PavLabelInput {
                target_y: 100.0,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
            PavLabelInput {
                target_y: 100.5,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
            PavLabelInput {
                target_y: 101.0,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
        ],
        2.0,
        10.0,
        200.0,
    );
    assert_eq!(clustered_pav.len(), 3);
    // L2-optimal mean center is 100.5, so optimal y = [89.5, 100.5, 111.5]!
    assert!((clustered_pav[0] - 89.5).abs() < 1e-9);
    assert!((clustered_pav[1] - 100.5).abs() < 1e-9);
    assert!((clustered_pav[2] - 111.5).abs() < 1e-9);

    // Box-constrained clamping at allowed_top = 10.0 (lo_0 = 15.0):
    let top_clamped_pav = solve_pav_1d(
        &[
            PavLabelInput {
                target_y: 12.0,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
            PavLabelInput {
                target_y: 13.0,
                top_offset: 5.0,
                bottom_offset: 4.0,
            },
        ],
        2.0,
        10.0,
        200.0,
    );
    assert!((top_clamped_pav[0] - 15.0).abs() < 1e-9);
    assert!((top_clamped_pav[1] - 26.0).abs() < 1e-9);

    // 2. Clustered terminal values (`100.0`, `100.5`, `101.0`) with default `endLabels: NameAndValue`
    // and omitted `legendLoc`: measured right_pad keeps labels inside viewport, legend suppressed,
    // 1D PAV separates strictly >= min_gap (2.0pt) with 0.6pt connectors and 0 collisions.
    let clustered_input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Bull Case".to_owned(),
                values: vec![Some(80.0), Some(90.0), Some(98.0), Some(101.0)],
                color: Some(rgb(16, 185, 129)),
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Base Case".to_owned(),
                values: vec![Some(80.0), Some(88.0), Some(95.0), Some(100.5)],
                color: Some(rgb(37, 99, 235)),
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Bear Case".to_owned(),
                values: vec![Some(80.0), Some(85.0), Some(92.0), Some(100.0)],
                color: Some(rgb(239, 68, 68)),
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: Some(2),
        axis_label: Some("Index".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}").unwrap()),
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };

    let out_clustered = render_multi_scenario_lines(&clustered_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_clustered.diagnostics.is_empty(),
        "PAV must cleanly separate clustered endpoint labels, got {:?}",
        out_clustered.diagnostics
    );

    let plot = out_clustered.scene.plot_box;
    let plot_right = plot.x().get() + plot.width().get();
    // Measured right_pad reserves substantial space on the right for "Bull Case 101.0".
    assert!(
        vp.width().get() - plot_right > 60.0,
        "expected FontMeasurer right_pad > 60pt, got {}",
        vp.width().get() - plot_right
    );

    // Default legend suppressed: no standalone "Bull Case" / "Base Case" legend text exists.
    assert!(
        !out_clustered
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Bull Case"))
    );

    // Find all 3 endpoint labels and verify viewport bounds & vertical gap >= 2.0pt.
    let mut end_label_aabbs: Vec<Rect> = Vec::new();
    for expected in ["Bull Case 101.0", "Base Case 100.5", "Bear Case 100.0"] {
        let txt = out_clustered
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == expected => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing endpoint label `{expected}`"));
        assert!(txt.position.x.get() > plot_right);
        let aabb = measure_chart_text_aabb(&shaper, &out_clustered.scene.font_families, txt);
        assert!(aabb.x().get() >= 0.0 && aabb.x().get() + aabb.width().get() <= vp.width().get());
        assert!(aabb.y().get() >= 0.0 && aabb.y().get() + aabb.height().get() <= vp.height().get());
        end_label_aabbs.push(aabb);
    }
    end_label_aabbs.sort_by(|a, b| a.y().get().total_cmp(&b.y().get()));
    for pair in end_label_aabbs.windows(2) {
        let gap = pair[1].y().get() - (pair[0].y().get() + pair[0].height().get());
        assert!(
            gap >= 1.95,
            "expected PAV vertical separation >= 2.0pt, got {gap}pt"
        );
    }

    // Connector lines (`0.6pt` width from `center(last_cat_idx) + point_clearance` to `plot_right + 8.0 - 1.5`) must exist for shifted labels.
    let last_cx = crate::charts::BandScale::new(
        &clustered_input.categories,
        (
            out_clustered.scene.plot_box.x(),
            out_clustered.scene.plot_box.right().unwrap(),
        ),
        0.0,
    )
    .unwrap()
    .center(clustered_input.categories.len() - 1)
    .unwrap()
    .get();
    let connectors: Vec<_> = iter_unclipped_leaves(&out_clustered.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                if (stroke.width.get() - 0.6).abs() < 1e-3
                    && start.x.get() >= last_cx + 1.45
                    && start.x.get() <= plot_right + 6.55
                    && (end.x.get() - (plot_right + 6.5)).abs() < 0.05
            )
        })
        .collect();
    assert!(
        connectors.len() >= 2,
        "expected >= 2 connector lines for shifted clustered labels, got {}",
        connectors.len()
    );

    // 3. Switching `endLabels: None` activates default `Top` legend with `LegendSwatch::Line { style, marker }`.
    let mut legend_mode_input = clustered_input.clone();
    legend_mode_input.end_labels = EndLabelMode::None;
    let out_legend = render_multi_scenario_lines(&legend_mode_input, vp, &theme, &shaper).unwrap();
    assert!(out_legend.diagnostics.is_empty());
    // Plot area expands rightward because right_pad = 0pt when endLabels == None.
    assert!(
        out_legend.scene.plot_box.width().get() > plot.width().get() + 50.0,
        "endLabels: None must reclaim right_pad"
    );
    // Top legend renders series names and line swatches above plot_box.y().
    for name in ["Bull Case", "Base Case", "Bear Case"] {
        assert!(out_legend.scene.iter_leaves().any(|p| matches!(
            p,
            ChartPrimitive::Text(t) if t.content == name && t.position.y.get() < out_legend.scene.plot_box.y().get()
        )));
    }
    let swatch_lines = iter_unclipped_leaves(&out_legend.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                if start.y.get() < out_legend.scene.plot_box.y().get()
                    && ((end.x.get() - start.x.get()) - 16.0).abs() < 0.1
                    && (stroke.width.get() - 1.4).abs() < 0.05
            )
        })
        .count();
    assert_eq!(
        swatch_lines, 3,
        "expected 3 LegendSwatch::Line swatches in Top legend"
    );

    // 4. `endLabels: Name` renders name-only endpoint labels; early-ending series label flips below
    // when near plot_top and uses PAV when multiple series terminate at the same early index.
    let early_input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["FY22", "FY23", "FY24", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Hist A".to_owned(),
                values: vec![Some(80.0), Some(100.0), None, None],
                color: Some(rgb(30, 41, 59)),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Hist B".to_owned(),
                values: vec![Some(78.0), Some(99.5), None, None],
                color: Some(rgb(100, 116, 139)),
                line_style: None,
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Proj".to_owned(),
                values: vec![None, Some(100.0), Some(100.0), Some(100.0)],
                color: Some(rgb(37, 99, 235)),
                line_style: None,
                marker: SeriesMarker::Diamond,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: Some(2),
        axis_label: Some("Revenue".to_owned()),
        value_fmt: None,
        y_lim: Some((50.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top), // verifies top_pad keeps "Proj" at plot_top below Top legend!
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_early = render_multi_scenario_lines(&early_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_early.diagnostics.is_empty(),
        "early-ending PAV + top_pad right-edge label must produce 0 collisions, got {:?}",
        out_early.diagnostics
    );

    // 5. Severely undersized height where 9 clustered endpoint labels cannot fit emits CHART_LABEL_COLLISION.
    let mut many_series = Vec::new();
    for i in 0..9 {
        many_series.push(LineSeriesInput {
            name: format!("S{i}"),
            values: vec![Some(50.0), Some(50.0 + (i as f64) * 0.1)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        });
    }
    let short_crowded = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: many_series,
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}").unwrap()),
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    // Height 92pt gives plot_box height ~56pt (> min_plot_size 50pt) so NOT CHART_TOO_SMALL,
    // while 9 labels of ~8.5pt height (~76.5pt) cannot fit -> CHART_LABEL_COLLISION!
    let vp_short = ChartViewport::new(pt(360.0), pt(92.0)).unwrap();
    let out_short = render_multi_scenario_lines(&short_crowded, vp_short, &theme, &shaper).unwrap();
    assert!(
        out_short
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error),
        "expected CHART_LABEL_COLLISION when 9 endpoint labels cannot fit in short viewport, got {:?}",
        out_short.diagnostics
    );
}

#[test]
fn s21_regression_pav_f32_quantization_viewport_bottom_and_bottom_legend_bounds() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);

    // Tall value font (`37.3pt`) vs tiny tick font (`6.0pt`) causes `plot_bottom + bot_offset`
    // to clamp against viewport bottom (`h = 120.0`) and against `Bottom` legend (`h = 140.0`).
    // Feasible PAV placements must NEVER emit spurious `CHART_LABEL_COLLISION` from `f32` rounding.
    let mut theme = sample_theme();
    theme.typography.regular.value_size = pt(37.3);
    theme.typography.compact.value_size = pt(37.3);
    theme.typography.regular.tick_size = pt(6.0);
    theme.typography.compact.tick_size = pt(6.0);
    theme.typography.regular.legend_size = pt(6.0);
    theme.typography.compact.legend_size = pt(6.0);

    let base_low = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![LineSeriesInput {
            name: "Low".to_owned(),
            values: vec![Some(50.0), Some(0.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };

    // 1. Viewport-bottom clamping swept across fractional heights around `120.0pt`.
    for step in 0..=10 {
        let h = 118.0 + (step as f32) * 0.5;
        let vp = ChartViewport::new(pt(420.0), pt(h)).unwrap();
        let out = render_multi_scenario_lines(&base_low, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "viewport-bottom PAV clamp at h={h} must emit zero spurious collisions, got {:?}",
            out.diagnostics
        );
    }

    // 2. `Bottom` external legend clamping swept across fractional heights around `140.0pt`.
    let mut bottom_leg_low = base_low;
    bottom_leg_low.legend_loc = Some(ChartLegendLoc::Bottom);
    for step in 0..=10 {
        let h = 138.0 + (step as f32) * 0.5;
        let vp = ChartViewport::new(pt(420.0), pt(h)).unwrap();
        let out = render_multi_scenario_lines(&bottom_leg_low, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "Bottom-legend PAV clamp at h={h} must emit zero spurious collisions, got {:?}",
            out.diagnostics
        );
    }
}

#[test]
fn s21_regression_premeasured_endpoint_missing_glyph_parity_under_chart_too_small() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // CJK `series[0].name` with default `legendLoc: None` (legend suppressed) and `endLabels: NameAndValue`:
    // both readable and `CHART_TOO_SMALL` viewports must emit the exact same `MISSING_GLYPH` diagnostic!
    let cjk_series = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![LineSeriesInput {
            name: "乐观预期".to_owned(),
            values: vec![Some(10.0), Some(20.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };

    let readable_vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
    let tiny_vp = ChartViewport::new(pt(95.0), pt(65.0)).unwrap();

    let out_readable =
        render_multi_scenario_lines(&cjk_series, readable_vp, &theme, &shaper).unwrap();
    let out_tiny = render_multi_scenario_lines(&cjk_series, tiny_vp, &theme, &shaper).unwrap();

    let readable_mg = out_readable
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("readable chart must emit MISSING_GLYPH for CJK series name");
    let tiny_mg = out_tiny
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect(
            "CHART_TOO_SMALL chart must also emit MISSING_GLYPH for pre-measured CJK series name",
        );
    assert!(
        out_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall),
        "expected CHART_TOO_SMALL on tiny viewport"
    );
    assert_eq!(
        tiny_mg.message, readable_mg.message,
        "MISSING_GLYPH message must have exact parity between readable and CHART_TOO_SMALL viewports"
    );
    assert_eq!(
        tiny_mg.message,
        "missing glyphs: U+4E50, U+89C2, U+9884, U+671F"
    );
}

#[test]
fn early_ending_line_label_avoids_sibling_polylines_and_backs_occluded_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();

    let extract_line_segments =
        |out: &crate::charts::ChartOutput, color: Rgba| -> Vec<crate::charts::marks::Segment2D> {
            let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
            let mut segs = Vec::new();
            for p in clipped {
                if let ChartPrimitive::Path {
                    commands,
                    stroke: Some(stroke),
                    ..
                } = p
                    && stroke.color == color
                {
                    let mut cur: Option<Point> = None;
                    for cmd in commands {
                        match cmd {
                            PathCommand::MoveTo(pt) => cur = Some(*pt),
                            PathCommand::LineTo(pt) => {
                                if let Some(prev) = cur {
                                    segs.push(crate::charts::marks::Segment2D {
                                        x1: f64::from(prev.x.get()),
                                        y1: f64::from(prev.y.get()),
                                        x2: f64::from(pt.x.get()),
                                        y2: f64::from(pt.y.get()),
                                    });
                                }
                                cur = Some(*pt);
                            }
                            PathCommand::CubicTo { to, .. } => {
                                cur = Some(*to);
                            }
                            PathCommand::Close => {}
                        }
                    }
                }
            }
            segs
        };

    let measure_aabb = |t: &crate::charts::ChartText| -> Aabb {
        let m = shaper.measure_text(
            &t.content,
            &TextMeasureStyle {
                families: &families,
                size: t.size,
                weight: t.weight,
                italic: t.italic,
                letter_spacing: Pt::ZERO,
                tnum: t.tnum,
            },
        );
        Aabb::from_rect(
            chart_text_aabb(
                t.position,
                t.anchor,
                t.baseline,
                TextBoxMetrics::from_measured(&m),
            )
            .unwrap(),
        )
    };

    // Case A (reproduces exec summary Exhibit 2): Consensus ends below Base with wide open space beneath.
    let base_color = rgb(41, 132, 209);
    let case_a = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["FY25", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Upside".to_owned(),
                values: vec![Some(115.0), Some(134.0), Some(158.0), Some(184.0)],
                color: Some(rgb(0, 53, 107)),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![Some(115.0), Some(128.0), Some(144.0), Some(158.0)],
                color: Some(base_color),
                line_style: None,
                marker: SeriesMarker::TriangleUp,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Consensus".to_owned(),
                values: vec![Some(115.0), Some(122.0), Some(131.0), None],
                color: Some(rgb(157, 195, 230)),
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Downside".to_owned(),
                values: vec![Some(115.0), Some(108.0), Some(104.0), Some(109.0)],
                color: Some(rgb(31, 122, 112)),
                line_style: None,
                marker: SeriesMarker::Diamond,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: Some(1),
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_a = render_multi_scenario_lines(
        &case_a,
        ChartViewport::new(pt(340.0), pt(128.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(out_a.diagnostics.is_empty(), "{:?}", out_a.diagnostics);
    let cons_lbl = out_a
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Consensus $131" => Some(t),
            _ => None,
        })
        .expect("expected Consensus early-end label");
    let cons_aabb = measure_aabb(cons_lbl);
    for seg in extract_line_segments(&out_a, base_color) {
        assert!(
            crate::charts::marks::segment_interior_overlap_length(seg, cons_aabb) == 0.0,
            "Consensus label {cons_aabb:?} should avoid crossing Base polyline {seg:?}"
        );
    }

    // Case B (reproduces dark Exhibit 4): Peer Avg ends at FY26E with Accelerated rising sharply to its right.
    let accel_color = rgb(96, 165, 250);
    let case_b = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["FY24", "FY25", "FY26E", "FY27E", "FY28E", "FY29E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Accelerated".to_owned(),
                values: vec![
                    Some(37.8),
                    Some(40.5),
                    Some(44.8),
                    Some(49.5),
                    Some(54.2),
                    Some(58.6),
                ],
                color: Some(accel_color),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Base Plan".to_owned(),
                values: vec![
                    Some(37.8),
                    Some(40.5),
                    Some(44.0),
                    Some(47.4),
                    Some(50.8),
                    Some(53.4),
                ],
                color: Some(rgb(56, 189, 248)),
                line_style: None,
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Peer Avg".to_owned(),
                values: vec![Some(42.0), Some(44.2), Some(46.0), None, None, None],
                color: Some(rgb(163, 163, 163)),
                line_style: Some(StrokeStyle::Dotted),
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: Some(2),
        axis_label: Some("% of Revenue".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}%").unwrap()),
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_b = render_multi_scenario_lines(
        &case_b,
        ChartViewport::new(pt(430.0), pt(290.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(out_b.diagnostics.is_empty(), "{:?}", out_b.diagnostics);
    let peer_lbl = out_b
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Peer Avg 46.0%" => Some(t),
            _ => None,
        })
        .expect("expected Peer Avg early-end label");
    let peer_aabb = measure_aabb(peer_lbl);
    for seg in extract_line_segments(&out_b, accel_color) {
        assert!(
            crate::charts::marks::segment_interior_overlap_length(seg, peer_aabb) == 0.0,
            "Peer Avg label {peer_aabb:?} should shift left to avoid crossing Accelerated polyline {seg:?}"
        );
    }

    // Case C: Early-ending label boxed in above and below by crossing lines gets a callout_fill backdrop pill.
    let case_c = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["C0", "C1", "C2", "C3"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Top".to_owned(),
                values: vec![Some(53.0), Some(53.0), Some(53.0), Some(53.0)],
                color: Some(rgb(0, 53, 107)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Bot".to_owned(),
                values: vec![Some(47.0), Some(47.0), Some(47.0), Some(47.0)],
                color: Some(rgb(31, 122, 112)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Early".to_owned(),
                values: vec![Some(50.0), Some(50.0), None, None],
                color: Some(rgb(192, 57, 43)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_c = render_multi_scenario_lines(
        &case_c,
        ChartViewport::new(pt(300.0), pt(120.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let leaves: Vec<_> = iter_unclipped_leaves(&out_c.scene.primitives).collect();
    let early_idx = leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Early"))
        .expect("expected Early label");
    assert!(
        early_idx > 0
            && matches!(
                leaves[early_idx - 1],
                ChartPrimitive::Rect { fill, stroke: None, .. } if *fill == Some(theme.callout_fill)
            ),
        "expected callout_fill backdrop Rect behind trapped early-ending label"
    );
}

#[test]
fn polish_scenario_11_right_connector_origin_and_early_ending_group_anchors() {
    use crate::charts::BandScale;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();

    // 1. Clustered right-edge endpoints trigger PAV shift and connector starts at center(last_idx) + clearance.
    let clustered = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            LineSeriesInput {
                name: "Alpha".to_owned(),
                values: vec![Some(40.0), Some(45.0), Some(50.0)],
                color: Some(rgb(30, 58, 138)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Beta".to_owned(),
                values: vec![Some(60.0), Some(55.0), Some(50.0)],
                color: Some(rgb(22, 101, 52)),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out = render_multi_scenario_lines(&clustered, vp, &theme, &shaper).unwrap();
    let pb = out.scene.plot_box;
    let band = BandScale::new(&clustered.categories, (pb.x(), pb.right().unwrap()), 0.0).unwrap();
    let last_cx = f64::from(band.center(2).unwrap().get());
    let plot_right = f64::from(pb.right().unwrap().get());

    let alpha_conn = iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == rgb(30, 58, 138) && stroke.width == pt(0.6) =>
            {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected Alpha connector line");
    assert!(
        (f64::from(alpha_conn.0.x.get()) - (last_cx + 1.5)).abs() < 1e-2,
        "Alpha connector x0={} expected {} (not plot_right+1.5={})",
        alpha_conn.0.x.get(),
        last_cx + 1.5,
        plot_right + 1.5
    );
    let beta_conn = iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == rgb(22, 101, 52) && stroke.width == pt(0.6) =>
            {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected Beta connector line");
    // Circle regular r=3.0 + 0.5*0.75 halo = 3.375 + 1.5 = 4.875.
    assert!(
        (f64::from(beta_conn.0.x.get()) - (last_cx + 4.875)).abs() < 1e-2,
        "Beta connector x0={} expected {}",
        beta_conn.0.x.get(),
        last_cx + 4.875
    );

    // 2. Multiple series terminating at `last_idx == 0` with an UpperLeft legend card.
    // Long labels on a narrower viewport make `Middle` overflow the left edge / hit Y ticks,
    // so `Start` strictly wins while clearing the `UpperLeft` legend card vertically.
    let early = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec![
            "Q1".to_owned(),
            "Q2".to_owned(),
            "Q3".to_owned(),
            "Q4".to_owned(),
            "Q5".to_owned(),
            "Q6".to_owned(),
        ],
        series: vec![
            LineSeriesInput {
                name: "Early Ending Series Alpha (Long)".to_owned(),
                values: vec![Some(90.0), None, None, None, None, None],
                color: Some(rgb(30, 58, 138)),
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Early Ending Series Beta (Long)".to_owned(),
                values: vec![Some(85.0), None, None, None, None, None],
                color: Some(rgb(22, 101, 52)),
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Full".to_owned(),
                values: vec![
                    Some(10.0),
                    Some(15.0),
                    Some(20.0),
                    Some(25.0),
                    Some(30.0),
                    Some(35.0),
                ],
                color: Some(rgb(153, 27, 27)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let narrow_vp = ChartViewport::new(pt(300.0), pt(220.0)).unwrap();
    let out_early = render_multi_scenario_lines(&early, narrow_vp, &theme, &shaper).unwrap();
    assert!(
        out_early
            .diagnostics
            .iter()
            .all(|d| d.code != DiagnosticCode::ChartLabelCollision),
        "early-ending group at last_idx=0 collided: {:?}",
        out_early.diagnostics
    );
    for name in [
        "Early Ending Series Alpha (Long)",
        "Early Ending Series Beta (Long)",
    ] {
        let lbl = out_early
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == name && t.weight == 500 => Some(t),
                _ => None,
            })
            .expect("expected early-ending label");
        assert_eq!(
            lbl.anchor,
            crate::charts::ChartTextAnchor::Start,
            "expected Start anchor for `{name}` at last_idx=0"
        );
    }
}

#[test]
fn polish_scenario_5_and_7_line_label_contrast_and_clamped_marker_obstacles() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.marker_halo_color = rgb(0xFF, 0xFF, 0xFF);
    theme.label_color = rgb(0x26, 0x26, 0x26);
    let series2_blue = rgb(0x29, 0x84, 0xD1); // ~3.95:1 on #FFFFFF -> kept
    let series3_pale = rgb(0x9D, 0xC3, 0xE6); // ~1.84:1 on #FFFFFF -> falls back to label_color

    let input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            LineSeriesInput {
                name: "S2Right".to_owned(),
                values: vec![Some(30.0), Some(40.0), Some(50.0)],
                color: Some(series2_blue),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "S3Right".to_owned(),
                values: vec![Some(60.0), Some(70.0), Some(80.0)],
                color: Some(series3_pale),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "S3Early".to_owned(),
                values: vec![Some(20.0), None, None],
                color: Some(series3_pale),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out = render_multi_scenario_lines(
        &input,
        ChartViewport::new(pt(420.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let find_lbl = |name: &str| {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == name && t.weight == 500 => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing `{name}` label"))
    };
    assert_eq!(find_lbl("S2Right").color, series2_blue);
    assert_eq!(find_lbl("S3Right").color, theme.label_color);
    assert_eq!(find_lbl("S3Early").color, theme.label_color);

    // Clamped marker obstacle AABB: Diamond marker at y=100 (plot_top) extends optically
    // 3.45 + 0.375 = 3.825pt above plot_top if unclamped, which would collide with a
    // referenceLine(100) RightAbove label (offset 3.0pt above plot_top) and trigger a backdrop pill.
    let clamped_input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![LineSeriesInput {
            name: "Top".to_owned(),
            values: vec![Some(20.0), Some(40.0), Some(100.0)],
            color: Some(series2_blue),
            line_style: None,
            marker: SeriesMarker::Diamond,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![crate::charts::ChartMark::ReferenceLine(
            crate::charts::ReferenceLineMark {
                value: 100.0,
                label: Some("Ceiling".to_owned()),
                label_placement: None,
                color: None,
                line_style: Some(StrokeStyle::Dashed),
            },
        )],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_clamped = render_multi_scenario_lines(
        &clamped_input,
        ChartViewport::new(pt(420.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let clamped_leaves: Vec<_> = iter_unclipped_leaves(&out_clamped.scene.primitives).collect();
    let ceil_idx = clamped_leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Ceiling"))
        .expect("expected Ceiling referenceLine label");
    let ceil_txt = match clamped_leaves[ceil_idx] {
        ChartPrimitive::Text(t) => t,
        _ => unreachable!(),
    };
    assert_eq!(ceil_txt.anchor, crate::charts::ChartTextAnchor::End);
    assert!(
        ceil_idx == 0
            || !matches!(
                clamped_leaves[ceil_idx - 1],
                ChartPrimitive::Rect { fill: Some(c), stroke: None, .. } if *c == theme.callout_fill
            ),
        "clamped top-edge Diamond obstacle must not extend above plot_top to force a backdrop pill"
    );
}

#[test]
fn polish_scenario_11_connector_clamping_oob_endpoint_and_lower_corner_legends() {
    use crate::charts::BandScale;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let c_a = rgb(30, 58, 138);
    let c_b = rgb(22, 101, 52);

    // 1. Connector start clamps visible marker extent to `plot_right` (then `+ 1.5pt`, capped at
    //    `conn_x1`) when a dense last slot pushes `last_cat_x + marker_clearance > plot_right`
    //    (compact mode: `conn_x1 = plot_right + 6.0 - 1.5 = plot_right + 4.5`, Diamond half-extent
    //    `= 2.5 * 1.15 + 0.375 = 3.25`, so the marker clips at `plot_right` and the leader starts
    //    cleanly at `plot_right + 1.5` rather than collapsing onto `conn_x1` or reversing).
    let dense_cats: Vec<String> = (0..400).map(|i| format!("D{i}")).collect();
    let dense_vals_a: Vec<Option<f64>> = (0..400).map(|_| Some(50.0)).collect();
    let dense_vals_b: Vec<Option<f64>> = (0..400).map(|_| Some(50.0)).collect();
    let dense = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: dense_cats,
        series: vec![
            LineSeriesInput {
                name: "DA".to_owned(),
                values: dense_vals_a,
                color: Some(c_a),
                line_style: None,
                marker: SeriesMarker::Diamond,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "DB".to_owned(),
                values: dense_vals_b,
                color: Some(c_b),
                line_style: None,
                marker: SeriesMarker::Diamond,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_dense = render_multi_scenario_lines(
        &dense,
        ChartViewport::new(pt(220.0), pt(150.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let dense_pb = out_dense.scene.plot_box;
    let dense_band = BandScale::new(
        &dense.categories,
        (dense_pb.x(), dense_pb.right().unwrap()),
        0.0,
    )
    .unwrap();
    let dense_last_cx = f64::from(dense_band.center(399).unwrap().get());
    let plot_right = f64::from(dense_pb.right().unwrap().get());
    let conn_x0_expected = plot_right + 1.5;
    let conn_x1 = plot_right + 6.0 - 1.5;
    let compact_diamond_clearance = 2.5 * 1.15 + 0.375;
    assert!(
        dense_last_cx + compact_diamond_clearance > plot_right,
        "sanity: expected last_cx + marker_clearance ({}) > plot_right ({plot_right})",
        dense_last_cx + compact_diamond_clearance
    );
    let dense_conn = iter_unclipped_leaves(&out_dense.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == c_a => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected clamped connector line");
    assert!(
        (f64::from(dense_conn.0.x.get()) - conn_x0_expected).abs() < 1e-2
            && (f64::from(dense_conn.1.x.get()) - conn_x1).abs() < 1e-2,
        "expected connector from plot_right+1.5={conn_x0_expected} to conn_x1={conn_x1}, got {dense_conn:?}"
    );

    // 2. Out-of-range right-edge endpoint with explicit Circle marker draws NO marker (`drew_marker == None`),
    //    so connector starts at `last_cat_x + 1.5pt` (not `last_cat_x + 4.875pt`).
    let oob = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![
            LineSeriesInput {
                name: "OverA".to_owned(),
                values: vec![Some(80.0), Some(90.0), Some(150.0)],
                color: Some(c_a),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "OverB".to_owned(),
                values: vec![Some(75.0), Some(85.0), Some(140.0)],
                color: Some(c_b),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_oob = render_multi_scenario_lines(
        &oob,
        ChartViewport::new(pt(420.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let oob_pb = out_oob.scene.plot_box;
    let oob_last_cx = f64::from(
        BandScale::new(&oob.categories, (oob_pb.x(), oob_pb.right().unwrap()), 0.0)
            .unwrap()
            .center(2)
            .unwrap()
            .get(),
    );
    let oob_conn = iter_unclipped_leaves(&out_oob.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == c_b => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected OOB endpoint connector line");
    assert!(
        (f64::from(oob_conn.0.x.get()) - (oob_last_cx + 1.5)).abs() < 1e-2,
        "OOB right endpoint without drawn marker must use 1.5pt clearance (got {}, expected {})",
        oob_conn.0.x.get(),
        oob_last_cx + 1.5
    );

    // 3. LowerLeft & LowerRight corner-legend vertical window clamping keeps early-ending group
    //    labels strictly above the corner legend card with 0 collisions.
    for (loc, end_idx) in [
        (ChartLegendLoc::LowerLeft, 0_usize),
        (ChartLegendLoc::LowerRight, 4_usize),
    ] {
        let mut vals_a = vec![None; 6];
        let mut vals_b = vec![None; 6];
        for i in 0..=end_idx {
            vals_a[i] = Some(10.0);
            vals_b[i] = Some(14.0);
        }
        let lower = MultiScenarioLinesInput {
            interpolation: crate::spec::LineInterpolation::Linear,
            categories: ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            series: vec![
                LineSeriesInput {
                    name: "Early Low Alpha".to_owned(),
                    values: vals_a,
                    color: Some(c_a),
                    line_style: None,
                    marker: SeriesMarker::Circle,
                    emphasis: crate::spec::SeriesEmphasis::Secondary,
                    marker_placement: None,
                },
                LineSeriesInput {
                    name: "Early Low Beta".to_owned(),
                    values: vals_b,
                    color: Some(c_b),
                    line_style: None,
                    marker: SeriesMarker::Circle,
                    emphasis: crate::spec::SeriesEmphasis::Secondary,
                    marker_placement: None,
                },
                LineSeriesInput {
                    name: "FullTop".to_owned(),
                    values: vec![Some(85.0); 6],
                    color: Some(rgb(153, 27, 27)),
                    line_style: None,
                    marker: SeriesMarker::None,
                    emphasis: crate::spec::SeriesEmphasis::Secondary,
                    marker_placement: None,
                },
            ],
            forecast_start: None,
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            domain_mode: None,
            gap_mode: LineGapMode::Break,
            end_labels: EndLabelMode::Name,
            category_tick_step: None,
            legend_loc: Some(loc),
            legend_ncol: None,
            marks: Vec::new(),
            chrome: crate::charts::CartesianChrome::default(),
        };
        let out_lower = render_multi_scenario_lines(
            &lower,
            ChartViewport::new(pt(360.0), pt(220.0)).unwrap(),
            &theme,
            &shaper,
        )
        .unwrap();
        assert!(
            out_lower
                .diagnostics
                .iter()
                .all(|d| d.code != DiagnosticCode::ChartLabelCollision),
            "{loc:?} early-ending group collided: {:?}",
            out_lower.diagnostics
        );
        let legend_card = iter_unclipped_leaves(&out_lower.scene.primitives)
            .find_map(|p| match p {
                ChartPrimitive::Rect {
                    rect,
                    fill: Some(f),
                    stroke: Some(s),
                    ..
                } if *f == theme.legend_card_fill && s.color == theme.legend_card_border => {
                    Some(*rect)
                }
                _ => None,
            })
            .expect("expected lower corner legend card");
        for name in ["Early Low Alpha", "Early Low Beta"] {
            let lbl = out_lower
                .scene
                .iter_leaves()
                .find_map(|p| match p {
                    ChartPrimitive::Text(t) if t.content == name && t.weight == 500 => Some(t),
                    _ => None,
                })
                .expect("expected early-ending label");
            let lbl_box = super::measure_chart_text_aabb(&shaper, &theme.font_families, lbl);
            assert!(
                lbl_box.bottom().unwrap().get() <= legend_card.y().get() + 1e-2,
                "{loc:?} `{name}` bottom ({}) must stay above legend card top ({})",
                lbl_box.bottom().unwrap().get(),
                legend_card.y().get()
            );
        }
    }
}

#[test]
fn early_ending_group_prefers_unshifted_anchor_over_legend_clamped_middle() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // Two early-ending series finish near y=92/82 at index 1, just right of the UpperLeft legend
    // card: `Middle` overlaps the card's x-span (forcing downward PAV clamping), whereas `Start`
    // clears the card horizontally with ~0 displacement and must win over clamped `Middle`.
    let input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Early Alpha".to_owned(),
                values: vec![Some(92.0), Some(92.0), None, None, None, None],
                color: Some(rgb(30, 58, 138)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Early Beta".to_owned(),
                values: vec![Some(82.0), Some(82.0), None, None, None, None],
                color: Some(rgb(13, 115, 119)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![
                    Some(10.0),
                    Some(10.0),
                    Some(10.0),
                    Some(10.0),
                    Some(10.0),
                    Some(10.0),
                ],
                color: Some(rgb(100, 116, 139)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out = render_multi_scenario_lines(&input, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics, got {:?}",
        out.diagnostics
    );
    let legend_card = iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(f),
                stroke: Some(s),
                ..
            } if *f == theme.legend_card_fill && s.color == theme.legend_card_border => Some(*rect),
            _ => None,
        })
        .expect("expected UpperLeft legend card");
    let card_right = legend_card.right().unwrap().get();
    let card_bottom = legend_card.bottom().unwrap().get();

    for name in ["Early Alpha", "Early Beta"] {
        let lbl = out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == name && t.weight == 500 => Some(t),
                _ => None,
            })
            .expect("expected early-ending label");
        let lbl_box = super::measure_chart_text_aabb(&shaper, &theme.font_families, lbl);
        let anchor_x = lbl.position.x.get();
        if name == "Early Alpha" {
            let half_w = 0.5 * lbl_box.width().get();
            assert!(
                anchor_x - half_w - 2.5 < card_right && anchor_x - 2.5 > card_right,
                "fixture must put Middle across card_right ({card_right}) and Start clear right of it (anchor_x={anchor_x}, half_w={half_w})"
            );
        }
        assert_eq!(
            lbl.anchor,
            ChartTextAnchor::Start,
            "`{name}` must prefer unshifted Start over legend-clamped Middle"
        );
        assert!(
            lbl.position.y.get() < card_bottom,
            "`{name}` must remain beside UpperLeft legend (y={} < card_bottom={card_bottom})",
            lbl.position.y.get()
        );
    }
}

#[test]
fn telemetry_multi_scenario_lines_end_labels_and_corner_legend_overlap() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();

    // 1. Clean well-separated right-edge labels, with the upper series pinned at exact `yLim.max`
    // (`100.0`) so `PAV_QUANT_MARGIN_PT` (0.01pt <= 1.0pt threshold) nudges `relaxed_y != target_y`
    // while keeping `displaced == 0` and `max_shift == Pt::ZERO`.
    let clean = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![
            LineSeriesInput {
                name: "Consolidated Revenue High".to_owned(),
                values: vec![Some(90.0), Some(95.0), Some(100.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Consolidated Revenue Low".to_owned(),
                values: vec![Some(20.0), Some(15.0), Some(10.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_clean = render_multi_scenario_lines(&clean, vp, &theme, &shaper).unwrap();
    let plot_right = out_clean.scene.plot_box.right().unwrap().get();
    let high_label_y = out_clean
        .scene
        .iter_leaves()
        .find_map(|prim| {
            if let ChartPrimitive::Text(t) = prim
                && t.content == "Consolidated Revenue High"
                && t.position.x.get() > plot_right
            {
                Some(t.position.y.get())
            } else {
                None
            }
        })
        .expect("expected rendered High end label");
    let plot_top = out_clean.scene.plot_box.y().get();
    assert!(
        high_label_y > plot_top && (high_label_y - plot_top) <= 1.0,
        "expected sub-threshold PAV_QUANT_MARGIN_PT nudge above plot_top={plot_top}, got y={high_label_y}"
    );
    assert_eq!(
        out_clean.scene.end_labels,
        Some(ChartEndLabelStats::new(2, 0, Pt::ZERO).unwrap())
    );
    // UpperLeft card overlaps the High line starting at y=80..85.
    assert_eq!(
        out_clean.scene.legend,
        Some(ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::UpperLeft,
            overlaps_series: true,
        })
    );

    // 2. Corner legend in open empty corner (`LowerRight` with lines at y=70..90) -> `overlaps_series: false`.
    let clear_corner = MultiScenarioLinesInput {
        series: vec![
            LineSeriesInput {
                name: "A".to_owned(),
                values: vec![Some(75.0), Some(80.0), Some(85.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "B".to_owned(),
                values: vec![Some(60.0), Some(65.0), Some(70.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        legend_loc: Some(ChartLegendLoc::LowerRight),
        ..clean.clone()
    };
    let out_clear = render_multi_scenario_lines(&clear_corner, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_clear.scene.legend,
        Some(ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::LowerRight,
            overlaps_series: false,
        })
    );

    // 3. Tied right-edge endpoints displace via 1D PAV -> `displaced == 2, max_shift > 1pt`.
    let tied = MultiScenarioLinesInput {
        series: vec![
            LineSeriesInput {
                name: "Alpha".to_owned(),
                values: vec![Some(40.0), Some(50.0), Some(50.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Beta".to_owned(),
                values: vec![Some(60.0), Some(50.0), Some(50.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        legend_loc: Some(ChartLegendLoc::None),
        ..clean.clone()
    };
    let out_tied = render_multi_scenario_lines(&tied, vp, &theme, &shaper).unwrap();
    let tied_stats = out_tied
        .scene
        .end_labels
        .expect("expected displaced end_labels");
    assert_eq!(tied_stats.total(), 2);
    assert_eq!(tied_stats.displaced(), 2);
    assert!(tied_stats.max_shift().get() > 1.0);

    // 4. All series ending early -> `scene.end_labels == None` (no right-edge PAV labels).
    let early_only = MultiScenarioLinesInput {
        series: vec![LineSeriesInput {
            name: "Early".to_owned(),
            values: vec![Some(40.0), Some(50.0), None],
            color: None,
            line_style: None,
            marker: SeriesMarker::None,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        legend_loc: Some(ChartLegendLoc::None),
        ..clean
    };
    let out_early = render_multi_scenario_lines(&early_only, vp, &theme, &shaper).unwrap();
    assert_eq!(out_early.scene.end_labels, None);
}

#[test]
fn multi_scenario_lines_gap_mode_connect_bridges_interior_nulls_preserves_markers_end_labels_and_obstacles()
 {
    use crate::charts::BandScale;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();

    // 1. Series `[null, 10, null, null, 25, null]` (6 categories) + single-point `[null, 10, null, null, null, null]`:
    //    `Break` emits 0 segments for both; `Connect` emits 1 continuous segment from idx 1 -> idx 4
    //    (leaving leading idx 0 and trailing idx 5 unbridged), 0 segments for single-point,
    //    markers strictly at non-null indices, and unchanged early `endLabels` terminal selection at idx 4.
    let c_bridged = rgb(37, 99, 235);
    let c_single = rgb(245, 158, 11);
    let base_6 = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["C0", "C1", "C2", "C3", "C4", "C5"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Bridged".to_owned(),
                values: vec![None, Some(10.0), None, None, Some(25.0), None],
                color: Some(c_bridged),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Single".to_owned(),
                values: vec![None, Some(10.0), None, None, None, None],
                color: Some(c_single),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 30.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let connect_6 = MultiScenarioLinesInput {
        gap_mode: LineGapMode::Connect,
        ..base_6.clone()
    };

    let out_break_6 = render_multi_scenario_lines(&base_6, vp, &theme, &shaper).unwrap();
    let out_connect_6 = render_multi_scenario_lines(&connect_6, vp, &theme, &shaper).unwrap();
    assert!(out_break_6.diagnostics.is_empty());
    assert!(out_connect_6.diagnostics.is_empty());
    assert_eq!(out_break_6.scene.plot_box, out_connect_6.scene.plot_box);

    let plot_6 = out_connect_6.scene.plot_box;
    let cat_scale_6 = BandScale::new(
        &base_6.categories,
        (plot_6.x(), plot_6.right().unwrap()),
        0.0,
    )
    .unwrap();
    let x1_6 = cat_scale_6.center(1).unwrap().get();
    let x4_6 = cat_scale_6.center(4).unwrap().get();

    let break_6_clipped = clipped_children_for_plot(&out_break_6.scene.primitives, plot_6);
    let connect_6_clipped = clipped_children_for_plot(&out_connect_6.scene.primitives, plot_6);

    let break_6_paths: Vec<_> = break_6_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Path { .. }))
        .collect();
    assert_eq!(
        break_6_paths.len(),
        0,
        "Break mode must emit 0 polyline segments for `[null, 10, null, null, 25, null]` and single-point series"
    );

    let connect_6_paths: Vec<_> = connect_6_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands, stroke, ..
            } => Some((commands, stroke.unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(
        connect_6_paths.len(),
        1,
        "Connect mode must emit exactly 1 bridged path for Bridged and 0 for Single"
    );
    assert_eq!(connect_6_paths[0].1.color, c_bridged);
    assert_eq!(connect_6_paths[0].0.len(), 2);
    let (PathCommand::MoveTo(start_pt), PathCommand::LineTo(end_pt)) =
        (connect_6_paths[0].0[0], connect_6_paths[0].0[1])
    else {
        panic!("expected MoveTo + LineTo for bridged 2-vertex path");
    };
    assert!(
        (start_pt.x.get() - x1_6).abs() < 1e-3,
        "bridged segment must start at idx 1 (x={x1_6}), got {}",
        start_pt.x.get()
    );
    assert!(
        (end_pt.x.get() - x4_6).abs() < 1e-3,
        "bridged segment must end at idx 4 (x={x4_6}), got {}",
        end_pt.x.get()
    );

    // Markers strictly at non-null indices in both modes (2 Circles for Bridged at idx 1 & 4; 1 Rect for Single at idx 1).
    for (label, clipped) in [("break", &break_6_clipped), ("connect", &connect_6_clipped)] {
        let bridged_marker_xs: Vec<f32> = clipped
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Circle {
                    center,
                    fill: Some(c),
                    ..
                } if *c == c_bridged => Some(center.x.get()),
                _ => None,
            })
            .collect();
        assert_eq!(
            bridged_marker_xs.len(),
            2,
            "{label}: Bridged must emit exactly 2 markers"
        );
        assert!((bridged_marker_xs[0] - x1_6).abs() < 1e-3);
        assert!((bridged_marker_xs[1] - x4_6).abs() < 1e-3);

        let single_markers = clipped
            .iter()
            .filter(|p| {
                matches!(
                    p,
                    ChartPrimitive::Rect { fill: Some(c), .. } if *c == c_single
                )
            })
            .count();
        assert_eq!(
            single_markers, 1,
            "{label}: Single must emit exactly 1 marker"
        );
    }

    // Early `endLabels` terminal selection stays at idx 4 (`x4_6`) with `"Bridged 25"`.
    let find_end_label = |scene: &crate::charts::ChartScene, text: &str| {
        scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == text => Some(t.position),
                _ => None,
            })
            .expect("expected end label")
    };
    let break_end_pos = find_end_label(&out_break_6.scene, "Bridged 25");
    let connect_end_pos = find_end_label(&out_connect_6.scene, "Bridged 25");
    assert!((break_end_pos.x.get() - x4_6).abs() < 1e-3);
    assert!((connect_end_pos.x.get() - x4_6).abs() < 1e-3);
    assert_eq!(break_end_pos, connect_end_pos);
    assert_eq!(out_break_6.scene.end_labels, None);
    assert_eq!(out_connect_6.scene.end_labels, None);

    // 2. Exact 3-category `[null, 10, null]` single-point series under Break vs Connect.
    let single_3_break = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Spot".to_owned(),
            values: vec![None, Some(10.0), None],
            color: Some(c_single),
            line_style: Some(StrokeStyle::Solid),
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 20.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let single_3_connect = MultiScenarioLinesInput {
        gap_mode: LineGapMode::Connect,
        ..single_3_break.clone()
    };
    let out_s3_break = render_multi_scenario_lines(&single_3_break, vp, &theme, &shaper).unwrap();
    let out_s3_connect =
        render_multi_scenario_lines(&single_3_connect, vp, &theme, &shaper).unwrap();
    assert_eq!(out_s3_break, out_s3_connect);
    let s3_clipped = clipped_children_for_plot(
        &out_s3_connect.scene.primitives,
        out_s3_connect.scene.plot_box,
    );
    assert_eq!(
        s3_clipped
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Path { .. }))
            .count(),
        0
    );
    assert_eq!(
        s3_clipped
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Circle { .. }))
            .count(),
        1
    );

    // 3. Dashed `[10, 20, null, 30, 40]` (5 categories): `Break` emits 2 disconnected paths,
    //    `Connect` merges into 1 single 4-vertex dashed `Path` while keeping markers at `[0, 1, 3, 4]`
    //    and right-edge `endLabels` at idx 4 unchanged.
    let dashed_break = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3", "Q4", "Q5"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![LineSeriesInput {
            name: "Dashed".to_owned(),
            values: vec![Some(10.0), Some(20.0), None, Some(30.0), Some(40.0)],
            color: Some(c_bridged),
            line_style: Some(StrokeStyle::Dashed),
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 50.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let dashed_connect = MultiScenarioLinesInput {
        gap_mode: LineGapMode::Connect,
        ..dashed_break.clone()
    };
    let out_db = render_multi_scenario_lines(&dashed_break, vp, &theme, &shaper).unwrap();
    let out_dc = render_multi_scenario_lines(&dashed_connect, vp, &theme, &shaper).unwrap();
    assert_eq!(out_db.scene.plot_box, out_dc.scene.plot_box);
    assert_eq!(out_db.scene.end_labels, out_dc.scene.end_labels);
    assert_eq!(
        find_end_label(&out_db.scene, "Dashed 40"),
        find_end_label(&out_dc.scene, "Dashed 40")
    );

    let db_clipped = clipped_children_for_plot(&out_db.scene.primitives, out_db.scene.plot_box);
    let dc_clipped = clipped_children_for_plot(&out_dc.scene.primitives, out_dc.scene.plot_box);
    let db_paths: Vec<_> = db_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands, stroke, ..
            } => Some((commands, stroke.unwrap())),
            _ => None,
        })
        .collect();
    let dc_paths: Vec<_> = dc_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands, stroke, ..
            } => Some((commands, stroke.unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(db_paths.len(), 2, "Break must emit 2 disconnected paths");
    assert!(db_paths.iter().all(|(cmds, _)| cmds.len() == 2));
    assert_eq!(
        dc_paths.len(),
        1,
        "Connect must emit 1 continuous 4-vertex path"
    );
    assert_eq!(dc_paths[0].1.style, StrokeStyle::Dashed);
    assert_eq!(dc_paths[0].0.len(), 4);
    assert!(matches!(dc_paths[0].0[0], PathCommand::MoveTo(_)));
    assert!(
        dc_paths[0].0[1..]
            .iter()
            .all(|cmd| matches!(cmd, PathCommand::LineTo(_)))
    );

    // 4. Obstacle registration: bridged segment registers in `obstacles.segments`,
    //    so a horizontal bridged line at y=49 crossing directly through the preferred above-slot
    //    of an early-ending series at (idx 2, y=45) forces the early-ending label to avoid the
    //    bridged segment (flipping below under Connect vs staying above under Break where the gap is open).
    let obstacle_break = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["C0", "C1", "C2", "C3", "C4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Bridge".to_owned(),
                values: vec![Some(49.0), None, None, None, Some(49.0)],
                color: Some(c_bridged),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Early".to_owned(),
                values: vec![Some(45.0), Some(45.0), Some(45.0), None, None],
                color: Some(c_single),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let obstacle_connect = MultiScenarioLinesInput {
        gap_mode: LineGapMode::Connect,
        ..obstacle_break.clone()
    };
    let out_obs_break = render_multi_scenario_lines(&obstacle_break, vp, &theme, &shaper).unwrap();
    let out_obs_connect =
        render_multi_scenario_lines(&obstacle_connect, vp, &theme, &shaper).unwrap();
    let early_break_y = find_end_label(&out_obs_break.scene, "Early").y.get();
    let early_connect_y = find_end_label(&out_obs_connect.scene, "Early").y.get();
    assert!(
        early_connect_y > early_break_y,
        "bridged segment at y=49 must push Early label below y=45 under Connect (break_y={early_break_y}, connect_y={early_connect_y})"
    );
}

#[test]
fn multi_scenario_lines_gap_mode_connect_clips_to_ylim_and_extreme_endpoints_with_clipped_audit() {
    use crate::charts::BandScale;
    use crate::images::ImageAssets;
    use crate::{MarkdownOptions, MarkdownView, compile};
    use serde_json::json;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();

    // 1. `[10, null, 200, null, 15]` under `Connect` with explicit `yLim: (0, 100)`:
    //    2 disconnected clipped paths with exact f64 entry/exit slopes at y=100,
    //    out-of-bounds marker at idx 2 omitted, `ChartClipState::Clipped`.
    let overshoot = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["C0", "C1", "C2", "C3", "C4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![LineSeriesInput {
            name: "Spike".to_owned(),
            values: vec![Some(10.0), None, Some(200.0), None, Some(15.0)],
            color: Some(rgb(37, 99, 235)),
            line_style: Some(StrokeStyle::Solid),
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Connect,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_over = render_multi_scenario_lines(&overshoot, vp, &theme, &shaper).unwrap();
    assert!(out_over.diagnostics.is_empty());
    assert_eq!(out_over.scene.clip_state, ChartClipState::Clipped);

    let plot = out_over.scene.plot_box;
    let plot_top = f64::from(plot.y().get());
    let plot_bottom = plot_top + f64::from(plot.height().get());
    let cat_scale = BandScale::new(
        &overshoot.categories,
        (plot.x(), plot.right().unwrap()),
        0.0,
    )
    .unwrap();
    let x0 = f64::from(cat_scale.center(0).unwrap().get());
    let x2 = f64::from(cat_scale.center(2).unwrap().get());
    let x4 = f64::from(cat_scale.center(4).unwrap().get());
    let expected_exit_x = x0 + (90.0 / 190.0) * (x2 - x0);
    let expected_enter_x = x2 + (100.0 / 185.0) * (x4 - x2);
    let expected_y10 = plot_bottom - 0.10 * f64::from(plot.height().get());
    let expected_y15 = plot_bottom - 0.15 * f64::from(plot.height().get());

    let over_clipped = clipped_children_for_plot(&out_over.scene.primitives, plot);
    let over_paths: Vec<_> = over_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => Some(commands),
            _ => None,
        })
        .collect();
    assert_eq!(
        over_paths.len(),
        2,
        "overshoot bridged series must split into 2 clipped paths exiting and re-entering y=100"
    );
    let (PathCommand::MoveTo(p0_start), PathCommand::LineTo(p0_end)) =
        (over_paths[0][0], over_paths[0][1])
    else {
        panic!("expected 2-vertex first clipped path");
    };
    let (PathCommand::MoveTo(p1_start), PathCommand::LineTo(p1_end)) =
        (over_paths[1][0], over_paths[1][1])
    else {
        panic!("expected 2-vertex second clipped path");
    };
    assert!((f64::from(p0_start.x.get()) - x0).abs() < 1e-3);
    assert!((f64::from(p0_start.y.get()) - expected_y10).abs() < 1e-3);
    assert!((f64::from(p0_end.x.get()) - expected_exit_x).abs() < 1e-3);
    assert!((f64::from(p0_end.y.get()) - plot_top).abs() < 1e-3);

    assert!((f64::from(p1_start.x.get()) - expected_enter_x).abs() < 1e-3);
    assert!((f64::from(p1_start.y.get()) - plot_top).abs() < 1e-3);
    assert!((f64::from(p1_end.x.get()) - x4).abs() < 1e-3);
    assert!((f64::from(p1_end.y.get()) - expected_y15).abs() < 1e-3);

    // Marker at idx 2 (200 > 100) omitted; only idx 0 and idx 4 emit markers.
    let over_marker_xs: Vec<f64> = over_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Circle { center, .. } => Some(f64::from(center.x.get())),
            _ => None,
        })
        .collect();
    assert_eq!(over_marker_xs.len(), 2);
    assert!((over_marker_xs[0] - x0).abs() < 1e-3);
    assert!((over_marker_xs[1] - x4).abs() < 1e-3);

    // 2. `[-f64::MAX, null, f64::MAX]` under `Connect` with explicit `yLim: (0, 100)`:
    //    1 finite vertical slab-crossing segment without overflow, 0 markers, `ChartClipState::Clipped`.
    let extreme = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["L", "M", "R"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Extreme".to_owned(),
            values: vec![Some(-f64::MAX), None, Some(f64::MAX)],
            color: Some(rgb(239, 68, 68)),
            line_style: Some(StrokeStyle::Solid),
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Connect,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ext = render_multi_scenario_lines(&extreme, vp, &theme, &shaper).unwrap();
    assert!(out_ext.diagnostics.is_empty());
    assert_eq!(out_ext.scene.clip_state, ChartClipState::Clipped);

    let ext_plot = out_ext.scene.plot_box;
    let ext_scale = BandScale::new(
        &extreme.categories,
        (ext_plot.x(), ext_plot.right().unwrap()),
        0.0,
    )
    .unwrap();
    let expected_mid_x = 0.5
        * (f64::from(ext_scale.center(0).unwrap().get())
            + f64::from(ext_scale.center(2).unwrap().get()));
    let ext_top = f64::from(ext_plot.y().get());
    let ext_bottom = ext_top + f64::from(ext_plot.height().get());

    let ext_clipped = clipped_children_for_plot(&out_ext.scene.primitives, ext_plot);
    let ext_paths: Vec<_> = ext_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => Some(commands),
            _ => None,
        })
        .collect();
    assert_eq!(ext_paths.len(), 1);
    let (PathCommand::MoveTo(e0), PathCommand::LineTo(e1)) = (ext_paths[0][0], ext_paths[0][1])
    else {
        panic!("expected 2-vertex vertical slab-crossing path");
    };
    assert!((f64::from(e0.x.get()) - expected_mid_x).abs() < 1e-3);
    assert!((f64::from(e1.x.get()) - expected_mid_x).abs() < 1e-3);
    assert!((f64::from(e0.y.get()) - ext_bottom).abs() < 1e-3);
    assert!((f64::from(e1.y.get()) - ext_top).abs() < 1e-3);
    assert_eq!(
        ext_clipped
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Circle { .. }))
            .count(),
        0,
        "both ±f64::MAX endpoints are out of yLim, so 0 markers must emit"
    );

    // 3. Full `compile()` layout Markdown reports `clipped` for both bridged overshoot & extreme cases.
    let doc = json!({
        "defaultPageSize": { "width": 500.0, "height": 520.0 },
        "defaultTheme": "light",
        "themes": {
            "light": {
                "colors": { "ink": "#111827", "bg": "#ffffff", "muted": "#64748b", "border": "#cbd5e1", "accent": "#2563eb" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": { "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" } },
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent", "#dc2626"],
                    "actualColor": "accent",
                    "forecastColor": "#93c5fd",
                    "positiveColor": "#16a34a",
                    "negativeColor": "#dc2626",
                    "mutedBarColor": "#94a3b8",
                    "axisColor": "border",
                    "gridColor": "#e2e8f0",
                    "labelColor": "ink",
                    "mutedLabelColor": "muted",
                    "forecastZoneFill": "#f1f5f9",
                    "legendCardFill": "#ffffff",
                    "legendCardBorder": "border",
                    "calloutFill": "bg",
                    "referenceLineColor": "muted",
                    "markerHaloColor": "bg",
                    "compactThresholds": { "narrowWidth": 220.0, "shortHeight": 140.0 },
                    "minPlotSize": { "width": 60.0, "height": 40.0 },
                    "typography": {
                        "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
                        "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
                    }
                }
            }
        },
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "width": 460.0,
                            "height": 240.0,
                            "child": {
                                "type": "chart",
                                "label": "spike-clipped",
                                "spec": {
                                    "type": "multiScenarioLines",
                                    "categories": ["C0", "C1", "C2", "C3", "C4"],
                                    "series": [{ "name": "Spike", "values": [10.0, null, 200.0, null, 15.0] }],
                                    "yLim": { "min": 0.0, "max": 100.0 },
                                    "gapMode": "connect",
                                    "endLabels": "none",
                                    "legendLoc": "none"
                                }
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 460.0,
                            "height": 240.0,
                            "child": {
                                "type": "chart",
                                "label": "extreme-clipped",
                                "spec": {
                                    "type": "multiScenarioLines",
                                    "categories": ["L", "M", "R"],
                                    "series": [{ "name": "Extreme", "values": [-1.7976931348623157e308, null, 1.7976931348623157e308] }],
                                    "yLim": { "min": 0.0, "max": 100.0 },
                                    "gapMode": "connect",
                                    "endLabels": "none",
                                    "legendLoc": "none"
                                }
                            }
                        }
                    }
                ]
            }
        }]
    });
    let images = ImageAssets::new();
    let compiled = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let spike_line = md
        .lines()
        .find(|line| line.contains("spike-clipped"))
        .expect("spike-clipped line");
    let extreme_line = md
        .lines()
        .find(|line| line.contains("extreme-clipped"))
        .expect("extreme-clipped line");
    assert!(
        spike_line.contains("| clipped"),
        "expected `clipped` cue on spike-clipped line: {spike_line}"
    );
    assert!(
        extreme_line.contains("| clipped"),
        "expected `clipped` cue on extreme-clipped line: {extreme_line}"
    );
}

#[test]
fn multi_scenario_lines_gap_mode_default_byte_parity_and_line_overlay_isolation() {
    use crate::charts::{ChartMark, LineOverlayAxis, LineOverlayMark};
    use crate::compile;
    use crate::images::ImageAssets;
    use serde_json::json;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();

    // 1. `lineOverlay` with interior `null` continues breaking even when hosted on a
    //    `multiScenarioLines` chart using `gap_mode: LineGapMode::Connect`.
    let c_host = rgb(37, 99, 235);
    let c_overlay = rgb(220, 38, 38);
    let host_with_overlay = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3", "Q4", "Q5"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![LineSeriesInput {
            name: "Host".to_owned(),
            values: vec![Some(10.0), Some(20.0), None, Some(30.0), Some(40.0)],
            color: Some(c_host),
            line_style: Some(StrokeStyle::Solid),
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 60.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Connect,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(50.0), Some(45.0), None, Some(35.0), Some(25.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: Some(c_overlay),
            line_style: Some(StrokeStyle::Dashed),
            marker: SeriesMarker::Square,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ov = render_multi_scenario_lines(&host_with_overlay, vp, &theme, &shaper).unwrap();
    assert!(out_ov.diagnostics.is_empty());
    let clipped = clipped_children_for_plot(&out_ov.scene.primitives, out_ov.scene.plot_box);
    let host_paths: Vec<_> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands,
                stroke: Some(s),
                ..
            } if s.color == c_host => Some(commands.len()),
            _ => None,
        })
        .collect();
    let overlay_paths: Vec<_> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands,
                stroke: Some(s),
                ..
            } if s.color == c_overlay => Some(commands.len()),
            _ => None,
        })
        .collect();
    assert_eq!(
        host_paths,
        vec![4],
        "host multiScenarioLines under Connect must emit 1 continuous 4-vertex path"
    );
    assert_eq!(
        overlay_paths,
        vec![2, 2],
        "lineOverlay must still break across interior null into 2 disconnected 2-vertex paths"
    );

    // 2. Omitted `gapMode` vs explicit `"gapMode": "break"` produce bit-for-bit identical PDF, PPTX, and raster bytes.
    let make_doc = |explicit_break: bool| {
        let mut chart_spec = json!({
            "type": "multiScenarioLines",
            "categories": ["Q1", "Q2", "Q3", "Q4", "Q5"],
            "series": [
                { "name": "Base", "values": [10.0, 20.0, null, 30.0, 40.0] },
                { "name": "Spot", "values": [null, 15.0, null, null, null] }
            ]
        });
        if explicit_break {
            chart_spec["gapMode"] = json!("break");
        }
        json!({
            "defaultPageSize": { "width": 480.0, "height": 260.0 },
            "defaultTheme": "light",
            "themes": {
                "light": {
                    "colors": { "ink": "#111827", "bg": "#ffffff", "muted": "#64748b", "border": "#cbd5e1", "accent": "#2563eb" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": { "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" } },
                    "tableStyles": {},
                    "chart": {
                        "fontRole": "sans",
                        "series": ["accent", "#10b981"],
                        "actualColor": "accent",
                        "forecastColor": "#93c5fd",
                        "positiveColor": "#16a34a",
                        "negativeColor": "#dc2626",
                        "mutedBarColor": "#94a3b8",
                        "axisColor": "border",
                        "gridColor": "#e2e8f0",
                        "labelColor": "ink",
                        "mutedLabelColor": "muted",
                        "forecastZoneFill": "#f1f5f9",
                        "legendCardFill": "#ffffff",
                        "legendCardBorder": "border",
                        "calloutFill": "bg",
                        "referenceLineColor": "muted",
                        "markerHaloColor": "bg",
                        "compactThresholds": { "narrowWidth": 220.0, "shortHeight": 140.0 },
                        "minPlotSize": { "width": 60.0, "height": 40.0 },
                        "typography": {
                            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
                            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
                        }
                    }
                }
            },
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": { "type": "chart", "spec": chart_spec }
                }
            }]
        })
    };

    let images = ImageAssets::new();
    let compiled_omitted = compile(&make_doc(false).to_string(), &fonts, &images).unwrap();
    let compiled_break = compile(&make_doc(true).to_string(), &fonts, &images).unwrap();
    assert!(!compiled_omitted.has_errors());
    assert!(!compiled_break.has_errors());
    assert_eq!(
        compiled_omitted.emit_pdf().unwrap(),
        compiled_break.emit_pdf().unwrap()
    );
    #[cfg(feature = "pptx")]
    assert_eq!(
        compiled_omitted
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap(),
        compiled_break
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap()
    );
    #[cfg(feature = "raster")]
    {
        let opts = crate::raster::RasterOptions {
            size: crate::raster::RasterSize::Scale { scale: 1.0 },
        };
        let p1 = crate::PageSelector::Id("p1".to_owned());
        assert_eq!(
            compiled_omitted.emit_png(&p1, &opts).unwrap(),
            compiled_break.emit_png(&p1, &opts).unwrap()
        );
    }
}

#[test]
fn editorial_tier_1a_scenario_7_emphasis_paint_order_legend_swatches_and_marker_placement() {
    use crate::charts::{CartesianChrome, ChartTarget, MarkerPlacement, SeriesEmphasis};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let reg_vp = ChartViewport::new(pt(480.0), pt(250.0)).unwrap();
    let cmp_vp = ChartViewport::new(pt(260.0), pt(175.0)).unwrap();

    let c_pri = rgb(30, 58, 138);
    let c_mut = rgb(140, 140, 140); // at 0.50 alpha fails 3:1 over white -> muted_label_color
    let c_sec = rgb(13, 115, 119);

    // 1. Mixed declaration order [Primary, MutedRight, MutedEarly, Secondary] verifies:
    //    - paint order: Muted strokes -> Muted markers -> Secondary strokes -> Secondary markers -> Primary strokes -> Primary markers
    //    - exact stroke widths & marker radii in regular & compact
    //    - muted alpha 0.50 (`128`) on strokes, markers, and legend swatch (while legend text stays `theme.label_color`)
    //    - end-label weights (600 / 500 / 400) & muted `muted_label_color` fallback on BOTH right-edge and early-ending labels
    //    - declaration order preserved in legend & ChartTarget::Series indices.
    let spec = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Lead".to_owned(),
                values: vec![Some(30.0), Some(50.0), Some(70.0), Some(90.0)],
                color: Some(c_pri),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: SeriesEmphasis::Primary,
                marker_placement: Some(MarkerPlacement::Last),
            },
            LineSeriesInput {
                name: "PeerRight".to_owned(),
                values: vec![Some(20.0), Some(30.0), Some(35.0), Some(40.0)],
                color: Some(c_mut),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: SeriesEmphasis::Muted,
                marker_placement: Some(MarkerPlacement::Endpoints),
            },
            LineSeriesInput {
                name: "PeerEarly".to_owned(),
                values: vec![Some(55.0), Some(60.0), None, None],
                color: Some(c_mut),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: SeriesEmphasis::Muted,
                marker_placement: Some(MarkerPlacement::Last),
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![Some(10.0), Some(15.0), Some(18.0), Some(20.0)],
                color: Some(c_sec),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: SeriesEmphasis::Secondary,
                marker_placement: Some(MarkerPlacement::All),
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: Vec::new(),
    };

    for (vp, sw_mut, sw_sec, sw_pri, r_mut, r_sec, r_pri) in [
        (
            reg_vp, 0.95_f32, 1.4_f32, 2.0_f32, 2.25_f32, 3.0_f32, 3.5_f32,
        ),
        (
            cmp_vp, 0.8_f32, 1.15_f32, 1.6_f32, 1.9_f32, 2.5_f32, 2.9_f32,
        ),
    ] {
        let out = render_multi_scenario_lines(&spec, vp, &theme, &shaper).unwrap();
        let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
        let mut seq: Vec<(&'static str, f32, u8)> = Vec::new();
        for p in &clipped {
            match p {
                ChartPrimitive::Path {
                    stroke: Some(s), ..
                } => seq.push(("stroke", s.width.get(), s.color.a)),
                ChartPrimitive::Circle {
                    radius,
                    fill: Some(c),
                    ..
                } => seq.push(("marker", radius.get(), c.a)),
                _ => {}
            }
        }
        // Expected tier paint order:
        // Muted: 2 strokes (PeerRight, PeerEarly), then 3 markers (2 endpoints for PeerRight + 1 last for PeerEarly)
        // Secondary: 1 stroke (Base), then 4 markers (All)
        // Primary: 1 stroke (Lead), then 1 marker (Last)
        assert_eq!(
            seq,
            vec![
                ("stroke", sw_mut, 128),
                ("stroke", sw_mut, 128),
                ("marker", r_mut, 128),
                ("marker", r_mut, 128),
                ("marker", r_mut, 128),
                ("stroke", sw_sec, 255),
                ("marker", r_sec, 255),
                ("marker", r_sec, 255),
                ("marker", r_sec, 255),
                ("marker", r_sec, 255),
                ("stroke", sw_pri, 255),
                ("marker", r_pri, 255),
            ]
        );
    }

    // Check regular render details: legend swatches, end-label weights/colors, ChartTarget indices.
    let out_reg = render_multi_scenario_lines(&spec, reg_vp, &theme, &shaper).unwrap();
    assert!(out_reg.diagnostics.is_empty(), "{:?}", out_reg.diagnostics);

    // Legend swatches appear in declaration order [Lead(2.0), PeerRight(0.95, a=128), PeerEarly(0.95, a=128), Base(1.4)].
    let legend_swatch_lines: Vec<(f32, u8)> = iter_unclipped_leaves(&out_reg.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if start.y == end.y
                    && start.y.get() < out_reg.scene.plot_box.y().get()
                    && (end.x.get() - start.x.get() - 16.0).abs() < 1e-2 =>
            {
                Some((stroke.width.get(), stroke.color.a))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        legend_swatch_lines,
        vec![(2.0, 255), (0.95, 128), (0.95, 128), (1.4, 255)]
    );
    // Legend text stays `theme.label_color` even for Muted series.
    let legend_peer_txt = out_reg
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "PeerRight"
                    && t.position.y.get() < out_reg.scene.plot_box.y().get() =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected PeerRight legend label");
    assert_eq!(legend_peer_txt.color, theme.label_color);

    // End labels: Lead weight 600, Base weight 500, PeerRight & PeerEarly weight 400 + muted_label_color fallback.
    let find_end_lbl = |name: &str| {
        out_reg
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.content == name
                        && t.position.y.get() >= out_reg.scene.plot_box.y().get() =>
                {
                    Some(t)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected end label `{name}`"))
    };
    assert_eq!(find_end_lbl("Lead").weight, 600);
    assert_eq!(find_end_lbl("Base").weight, 500);
    assert_eq!(find_end_lbl("PeerRight").weight, 400);
    assert_eq!(find_end_lbl("PeerRight").color, theme.muted_label_color);
    assert_eq!(find_end_lbl("PeerEarly").weight, 400);
    assert_eq!(find_end_lbl("PeerEarly").color, theme.muted_label_color);

    // ChartTarget::Series preserves authored declaration index 0 for Lead even though painted last.
    let has_lead_series_0 = out_reg.scene.primitives.iter().any(|p| {
        let ChartPrimitive::ClipRect { children, .. } = p else {
            return false;
        };
        children.iter().any(|child| {
            matches!(
                child,
                ChartPrimitive::Tagged {
                    tag: crate::charts::tag::ChartTag::Target {
                        target: ChartTarget::Series { series_index: 0 },
                        ..
                    },
                    ..
                }
            )
        })
    });
    assert!(has_lead_series_0);

    // 2. Sparse markerPlacement edge cases:
    //    - 1-point series with Endpoints emits 1 marker (no duplicate)
    //    - interior nulls `[10, null, 30, null, 50]` with Endpoints under BOTH Break and Connect emits
    //      strictly 2 markers at indices 0 and 4 (never at interior gap edge 2!)
    //    - out-of-domain endpoint under explicit yLim is skipped without shifting inward.
    for gap_mode in [LineGapMode::Break, LineGapMode::Connect] {
        let sparse = MultiScenarioLinesInput {
            interpolation: crate::spec::LineInterpolation::Linear,
            categories: ["C0", "C1", "C2", "C3", "C4"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            series: vec![
                LineSeriesInput {
                    name: "SparseEndpoints".to_owned(),
                    values: vec![Some(20.0), None, Some(50.0), None, Some(80.0)],
                    color: Some(c_pri),
                    line_style: None,
                    marker: SeriesMarker::Circle,
                    emphasis: SeriesEmphasis::Secondary,
                    marker_placement: Some(MarkerPlacement::Endpoints),
                },
                LineSeriesInput {
                    name: "OnePt".to_owned(),
                    values: vec![None, None, Some(40.0), None, None],
                    color: Some(c_sec),
                    line_style: None,
                    marker: SeriesMarker::Square,
                    emphasis: SeriesEmphasis::Secondary,
                    marker_placement: Some(MarkerPlacement::Endpoints),
                },
                LineSeriesInput {
                    name: "OobLast".to_owned(),
                    values: vec![Some(30.0), Some(40.0), Some(150.0), None, None],
                    color: Some(rgb(180, 20, 20)),
                    line_style: None,
                    marker: SeriesMarker::Diamond,
                    emphasis: SeriesEmphasis::Secondary,
                    marker_placement: Some(MarkerPlacement::Last),
                },
            ],
            forecast_start: None,
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            domain_mode: None,
            gap_mode,
            end_labels: EndLabelMode::None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        };
        let out_sp = render_multi_scenario_lines(&sparse, reg_vp, &theme, &shaper).unwrap();
        let clipped_sp = clipped_children_for_plot(&out_sp.scene.primitives, out_sp.scene.plot_box);
        let circles = clipped_sp
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Circle { .. }))
            .count();
        let squares = clipped_sp
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Rect { .. }))
            .count();
        let diamonds = clipped_sp
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Polygon { points, .. } if points.len() == 4))
            .count();
        assert_eq!(
            circles, 2,
            "{gap_mode:?}: Endpoints on [20,null,50,null,80] must emit 2 markers"
        );
        assert_eq!(
            squares, 1,
            "{gap_mode:?}: 1-point Endpoints must emit 1 marker"
        );
        assert_eq!(
            diamonds, 0,
            "{gap_mode:?}: OOB Last endpoint must emit 0 markers without shifting inward"
        );
    }

    // 3. Pass 3 rejects marker: None + explicit markerPlacement.
    let mut bad = spec;
    bad.series[0].marker = SeriesMarker::None;
    bad.series[0].marker_placement = Some(MarkerPlacement::Endpoints);
    assert!(matches!(
        render_multi_scenario_lines(&bad, reg_vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));
}

#[test]
fn custom_theme_line_widths_apply_to_regular_compact_and_cap_legend_swatches() {
    use crate::charts::{CartesianChrome, ChartLineWidthScale, ChartLineWidths, SeriesEmphasis};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.line_widths = ChartLineWidths {
        regular: ChartLineWidthScale {
            primary: pt(4.0),
            secondary: pt(2.2),
            muted: pt(1.2),
        },
        compact: ChartLineWidthScale {
            primary: pt(2.2),
            secondary: pt(1.5),
            muted: pt(0.9),
        },
    };

    let spec = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Lead".to_owned(),
                values: vec![Some(50.0), Some(65.0), Some(78.0), Some(90.0)],
                color: Some(rgb(30, 58, 138)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Primary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![Some(30.0), Some(40.0), Some(48.0), Some(55.0)],
                color: Some(rgb(16, 185, 129)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Peer".to_owned(),
                values: vec![Some(15.0), Some(20.0), Some(24.0), Some(28.0)],
                color: Some(rgb(100, 116, 139)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Muted,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: Vec::new(),
    };

    let reg_vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();
    let cmp_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();

    for (vp, expected_strokes) in [
        (reg_vp, vec![1.2_f32, 2.2_f32, 4.0_f32]),
        (cmp_vp, vec![0.9_f32, 1.5_f32, 2.2_f32]),
    ] {
        let out = render_multi_scenario_lines(&spec, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let strokes: Vec<f32> =
            clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box)
                .iter()
                .filter_map(|p| match p {
                    ChartPrimitive::Path {
                        stroke: Some(s), ..
                    } => Some(s.width.get()),
                    _ => None,
                })
                .collect();
        assert_eq!(strokes, expected_strokes);

        // Legend swatches use `regular` widths capped at `3.0pt` in declaration order [Lead(3.0), Base(2.2), Peer(1.2)].
        let swatches: Vec<f32> = iter_unclipped_leaves(&out.scene.primitives)
            .filter_map(|p| match p {
                ChartPrimitive::Line { start, end, stroke }
                    if start.y == end.y
                        && start.y.get() < out.scene.plot_box.y().get()
                        && (end.x.get() - start.x.get() - 16.0).abs() < 1e-2 =>
                {
                    Some(stroke.width.get())
                }
                _ => None,
            })
            .collect();
        assert_eq!(swatches, vec![3.0_f32, 2.2_f32, 1.2_f32]);
    }
}
