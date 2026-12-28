use super::super::{bundled_latin_fonts, clipped_children_for_plot, pt, rgb, sample_theme};
use crate::charts::marks::Aabb;
use crate::charts::{
    CalloutMark, ChartMark, ChartPrimitive, ChartViewport, HorizontalBarsInput, ReferenceLineMark,
    TimelineBarsInput, render_horizontal_bars, render_timeline_bars,
};
use crate::geometry::Rect;
use crate::spec::StrokeStyle;
use crate::text::TextShaper;

#[test]
fn c05_scenario_6_point_marker_rendering_shapes_obstacles_and_inline_labels() {
    use super::super::measure_chart_text_aabb;
    use crate::charts::{
        BandScale, ChartMarkerShape, HORIZONTAL_BARS_BAND_PADDING, LinearScale, PointMarkerMark,
        TIMELINE_BARS_BAND_PADDING,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let regular_vp = ChartViewport::new(pt(420.0), pt(250.0)).unwrap();
    let compact_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();

    // 1. Vertical: auto-domain encloses value, default Diamond + theme.reference_line_color, 3.5pt regular /
    //    2.75pt compact radius, 0.75pt solid markerHaloColor stroke, strictly after series & refLine.
    let explicit_color = rgb(220, 38, 38);
    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![40.0, 60.0, 50.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 80.0,
                label: None,
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 140.0,
                shape: None,
                label: Some("Peak".to_owned()),
                label_placement: None,
                color: None,
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 2,
                value: 110.0,
                shape: Some(ChartMarkerShape::Circle),
                label: None,
                label_placement: None,
                color: Some(explicit_color),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out = render_timeline_bars(&tb, regular_vp, &theme, &shaper).unwrap();
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let ref_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Line { .. }))
        .expect("expected referenceLine");
    let diamond_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Polygon { points, fill, .. } if points.len() == 4 && *fill == Some(theme.reference_line_color)))
        .expect("expected default diamond pointMarker with theme.reference_line_color");
    let circle_idx = clipped
        .iter()
        .position(
            |p| matches!(p, ChartPrimitive::Circle { fill, .. } if *fill == Some(explicit_color)),
        )
        .expect("expected circle pointMarker");
    assert!(diamond_idx > ref_idx && circle_idx > diamond_idx);

    let ChartPrimitive::Circle { radius, stroke, .. } = clipped[circle_idx] else {
        panic!("expected circle");
    };
    assert!((f64::from(radius.get()) - 3.5).abs() < 1e-4);
    let halo = stroke.expect("expected marker halo stroke");
    assert_eq!(halo.color, theme.marker_halo_color);
    assert!((f64::from(halo.width.get()) - 0.75).abs() < 1e-4);
    assert_eq!(halo.style, StrokeStyle::Solid);

    // Compact radius == 2.75pt.
    let out_c = render_timeline_bars(&tb, compact_vp, &theme, &shaper).unwrap();
    let clipped_c = clipped_children_for_plot(&out_c.scene.primitives, out_c.scene.plot_box);
    let c_radius = clipped_c
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Circle { radius, fill, .. } if *fill == Some(explicit_color) => {
                Some(*radius)
            }
            _ => None,
        })
        .expect("expected compact circle marker");
    assert!((f64::from(c_radius.get()) - 2.75).abs() < 1e-4);

    // 2. Horizontal transposition: (value, categoryIndex) exact coordinates.
    let cats: Vec<String> = ["R0", "R1", "R2"].into_iter().map(str::to_owned).collect();
    let hb = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: cats.clone(),
        values: vec![20.0, 40.0, 30.0],
        color_mode: crate::charts::BarColorMode::Uniform,
        highlight_index: None,
        bar_color: None,
        positive_color: None,
        negative_color: None,
        highlight_color: None,
        bar_label: None,
        positive_label: None,
        negative_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 2,
            value: 75.0,
            shape: Some(ChartMarkerShape::Circle),
            label: Some("Goal".to_owned()),
            label_placement: None,
            color: Some(explicit_color),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let h_out = render_horizontal_bars(&hb, regular_vp, &theme, &shaper).unwrap();
    let h_plot = h_out.scene.plot_box;
    let h_cat = BandScale::new(
        &cats,
        (h_plot.y(), h_plot.bottom().unwrap()),
        HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let h_val = LinearScale::new((0.0, 100.0), (h_plot.x(), h_plot.right().unwrap())).unwrap();
    let h_clipped = clipped_children_for_plot(&h_out.scene.primitives, h_plot);
    let h_center = h_clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Circle { center, fill, .. } if *fill == Some(explicit_color) => {
                Some(*center)
            }
            _ => None,
        })
        .expect("expected horizontal circle marker");
    assert_eq!(h_center.x, h_val.map(75.0).unwrap());
    assert_eq!(h_center.y, h_cat.center(2).unwrap());

    // 3. Obstacle registration: second pointMarker placed directly north of first forces first's
    //    inline label away from N slot, and a callout avoids a nearby pointMarker obstacle.
    let v_obs = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: cats.clone(),
        values: vec![10.0, 10.0, 10.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 50.0,
                shape: Some(ChartMarkerShape::Square),
                label: Some("M1".to_owned()),
                label_placement: None,
                color: Some(rgb(37, 99, 235)),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 56.0,
                shape: Some(ChartMarkerShape::Square),
                label: None,
                label_placement: None,
                color: Some(rgb(16, 185, 129)),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 35.0,
                text: "Note".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let obs_out = render_timeline_bars(&v_obs, regular_vp, &theme, &shaper).unwrap();
    let v_plot = obs_out.scene.plot_box;
    let v_cat = BandScale::new(
        &cats,
        (v_plot.x(), v_plot.right().unwrap()),
        TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let v_val = LinearScale::new((0.0, 100.0), (v_plot.bottom().unwrap(), v_plot.y())).unwrap();
    let m2_x = f64::from(v_cat.center(1).unwrap().get());
    let m2_y = f64::from(v_val.map(56.0).unwrap().get());
    let m2_aabb = Aabb::from_ltrb(m2_x - 3.875, m2_y - 3.875, m2_x + 3.875, m2_y + 3.875);
    let m1_txt = obs_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "M1" => Some(t),
            _ => None,
        })
        .expect("expected M1 label");
    let m1_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        m1_txt,
    ));
    assert!(
        !m1_aabb.overlaps(m2_aabb),
        "M1 inline label {m1_aabb:?} should avoid neighboring pointMarker M2 {m2_aabb:?}"
    );
    assert!(obs_out.diagnostics.is_empty(), "{:?}", obs_out.diagnostics);

    // Callout avoids a pointMarker directly in its preferred tier-1 N slot.
    let co_only = TimelineBarsInput {
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 40.0,
            text: "Callout".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..v_obs.clone()
    };
    let co_only_out = render_timeline_bars(&co_only, regular_vp, &theme, &shaper).unwrap();
    let find_card = |prims: &[ChartPrimitive]| -> Rect {
        crate::charts::tests::iter_unclipped_leaves(prims)
            .find_map(|p| match p {
                ChartPrimitive::Rect {
                    rect,
                    stroke: Some(_),
                    fill,
                    ..
                } if *fill == Some(theme.callout_fill) => Some(*rect),
                _ => None,
            })
            .expect("expected callout card rect")
    };
    let card_free = find_card(&co_only_out.scene.primitives);
    // Compute data value at the center of card_free and place a pointMarker there.
    let free_cy = f64::from(card_free.y().get()) + 0.5 * f64::from(card_free.height().get());
    let plot_bot_f = f64::from(co_only_out.scene.plot_box.bottom().unwrap().get());
    let plot_top_f = f64::from(co_only_out.scene.plot_box.y().get());
    let blocker_val = ((plot_bot_f - free_cy) / (plot_bot_f - plot_top_f)) * 100.0;
    let co_blocked = TimelineBarsInput {
        marks: vec![
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: blocker_val,
                shape: Some(ChartMarkerShape::Square),
                label: None,
                label_placement: None,
                color: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 40.0,
                text: "Callout".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        ..v_obs.clone()
    };
    let co_blocked_out = render_timeline_bars(&co_blocked, regular_vp, &theme, &shaper).unwrap();
    let card_blocked = find_card(&co_blocked_out.scene.primitives);
    assert_ne!(
        card_blocked, card_free,
        "callout must relocate away from pointMarker obstacle placed in its preferred slot"
    );

    // pointMarker inline label emits callout_fill backdrop pill iff crossing series bars.
    let pm_overlap_bar = TimelineBarsInput {
        categories: vec!["A".to_owned(), "B".to_owned()],
        values: vec![100.0, 100.0],
        y_lim: Some((0.0, 100.0)),
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 50.0,
            shape: None,
            label: Some("Wide Inline Marker Label".to_owned()),
            label_placement: None,
            color: None,
        })],
        ..v_obs.clone()
    };
    let pm_ov_out = render_timeline_bars(&pm_overlap_bar, regular_vp, &theme, &shaper).unwrap();
    assert!(
        crate::charts::tests::iter_unclipped_leaves(&pm_ov_out.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill, stroke: None, radius, .. }
                if *fill == Some(theme.callout_fill) && radius.is_positive()
        ))
    );
    assert!(
        !crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill, stroke: None, radius, .. }
                if *fill == Some(theme.callout_fill) && radius.is_positive()
        ))
    );

    // 4. All 6 shapes lower cleanly without error.
    let all_shapes = [
        ChartMarkerShape::Circle,
        ChartMarkerShape::TriangleUp,
        ChartMarkerShape::Square,
        ChartMarkerShape::Diamond,
        ChartMarkerShape::TriangleDown,
        ChartMarkerShape::Plus,
    ];
    let shape_tb = TimelineBarsInput {
        marks: all_shapes
            .into_iter()
            .enumerate()
            .map(|(i, shape)| {
                ChartMark::PointMarker(PointMarkerMark {
                    category_index: i % 3,
                    value: 20.0 + (i as f64) * 12.0,
                    shape: Some(shape),
                    label: None,
                    label_placement: None,
                    color: None,
                })
            })
            .collect(),
        ..v_obs
    };
    let shape_out = render_timeline_bars(&shape_tb, regular_vp, &theme, &shaper).unwrap();
    assert!(shape_out.diagnostics.is_empty());
}

#[test]
fn point_marker_relocates_bar_value_labels_and_audits_unresolvable_overlaps() {
    use super::super::measure_chart_text_aabb;
    use crate::charts::marks::POINT_MARKER_HALO_STROKE_PT;
    use crate::charts::{BarColorMode, ChartMarkerShape, MarkLabelPlacement, PointMarkerMark};
    use crate::diagnostic::{DiagnosticCode, Severity};
    use crate::format::ValueFormatSpec;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(433.5), pt(275.0)).unwrap();

    // 1. Vertical timelineBars: short bar ($18) with diamond pointMarker at the bar top (Slide 6 Ex. 2).
    //    Bar is too short for crown placement, so `$18` must shift outward above the diamond halo.
    let marker_color = rgb(23, 120, 108);
    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY22", "FY23", "FY24", "FY25", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![-84.0, -42.0, 18.0, 68.0, 126.0, 205.0, 308.0],
        forecast_start: Some(4),
        actual_color: None,
        forecast_color: None,
        actual_label: Some("Actual".to_owned()),
        forecast_label: Some("Forecast".to_owned()),
        axis_label: Some("USD Millions".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 2,
            value: 18.0,
            shape: Some(ChartMarkerShape::Diamond),
            label: Some("FCF breakeven".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(marker_color),
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let diamond_pts = clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Polygon { points, fill, .. } if *fill == Some(marker_color) => {
                Some(points)
            }
            _ => None,
        })
        .expect("expected diamond pointMarker polygon");
    let half_halo = 0.5 * POINT_MARKER_HALO_STROKE_PT;
    let d_left = diamond_pts
        .iter()
        .map(|p| f64::from(p.x.get()))
        .fold(f64::INFINITY, f64::min)
        - half_halo;
    let d_right = diamond_pts
        .iter()
        .map(|p| f64::from(p.x.get()))
        .fold(f64::NEG_INFINITY, f64::max)
        + half_halo;
    let d_top = diamond_pts
        .iter()
        .map(|p| f64::from(p.y.get()))
        .fold(f64::INFINITY, f64::min)
        - half_halo;
    let d_bottom = diamond_pts
        .iter()
        .map(|p| f64::from(p.y.get()))
        .fold(f64::NEG_INFINITY, f64::max)
        + half_halo;
    let diamond_aabb = Aabb::from_ltrb(d_left, d_top, d_right, d_bottom);

    let val18 = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$18" => Some(t),
            _ => None,
        })
        .expect("expected $18 bar value label");
    let val18_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        val18,
    ));
    assert!(
        !val18_aabb.overlaps(diamond_aabb),
        "$18 label {val18_aabb:?} must clear diamond pointMarker {diamond_aabb:?}"
    );
    assert!(
        val18_aabb.bottom <= diamond_aabb.top,
        "$18 label {val18_aabb:?} should shift above diamond {diamond_aabb:?}"
    );

    // 2. Horizontal horizontalBars: pointMarker right at the bar tip shifts value label clear.
    let hb = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![40.0, 60.0, 25.0],
        color_mode: BarColorMode::Uniform,
        highlight_index: None,
        bar_color: None,
        positive_color: None,
        negative_color: None,
        highlight_color: None,
        bar_label: None,
        positive_label: None,
        negative_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 1,
            value: 60.0,
            shape: Some(ChartMarkerShape::Diamond),
            label: None,
            label_placement: None,
            color: Some(marker_color),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let h_out = render_horizontal_bars(&hb, vp, &theme, &shaper).unwrap();
    assert!(h_out.diagnostics.is_empty(), "{:?}", h_out.diagnostics);
    let h_clipped = clipped_children_for_plot(&h_out.scene.primitives, h_out.scene.plot_box);
    let h_pts = h_clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Polygon { points, fill, .. } if *fill == Some(marker_color) => {
                Some(points)
            }
            _ => None,
        })
        .expect("expected horizontal diamond pointMarker");
    let h_diamond = Aabb::from_ltrb(
        h_pts
            .iter()
            .map(|p| f64::from(p.x.get()))
            .fold(f64::INFINITY, f64::min)
            - half_halo,
        h_pts
            .iter()
            .map(|p| f64::from(p.y.get()))
            .fold(f64::INFINITY, f64::min)
            - half_halo,
        h_pts
            .iter()
            .map(|p| f64::from(p.x.get()))
            .fold(f64::NEG_INFINITY, f64::max)
            + half_halo,
        h_pts
            .iter()
            .map(|p| f64::from(p.y.get()))
            .fold(f64::NEG_INFINITY, f64::max)
            + half_halo,
    );
    let val60 = h_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "60" => Some(t),
            _ => None,
        })
        .expect("expected 60 horizontal bar label");
    let val60_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        val60,
    ));
    assert!(
        !val60_aabb.overlaps(h_diamond),
        "horizontal 60 label {val60_aabb:?} must clear diamond pointMarker {h_diamond:?}"
    );

    // 3. Unresolvable overlap on a narrow groupedBars cluster (short narrow bar where crown fails
    //    and outward shift past the pointMarker overlaps the taller adjacent bar in the same
    //    cluster) must emit CHART_LABEL_COLLISION naming `overlapping pointMarker shapes`.
    use crate::charts::{BarSeriesInput, ChartLegendLoc, GroupedBarsInput, render_grouped_bars};
    let blocked_grouped = GroupedBarsInput {
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Short".to_owned(),
                values: vec![980.0, 1094.0, 1181.0, 1320.0, 1450.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Tall".to_owned(),
                values: vec![1850.0, 1900.0, 1950.0, 1950.0, 1950.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:,.0f}").unwrap()),
        y_lim: Some((0.0, 2000.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 1,
            value: 1190.0,
            shape: Some(ChartMarkerShape::Diamond),
            label: None,
            label_placement: None,
            color: Some(marker_color),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let tight_vp = ChartViewport::new(pt(255.0), pt(185.0)).unwrap();
    let tight_out = render_grouped_bars(&blocked_grouped, tight_vp, &theme, &shaper).unwrap();
    let diag = tight_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION for unresolvable pointMarker overlap");
    assert_eq!(diag.severity, Severity::Error);
    assert!(
        diag.message
            .contains("1 label overlapping pointMarker shapes"),
        "expected pointMarker overlap reason, got: {}",
        diag.message
    );
}
