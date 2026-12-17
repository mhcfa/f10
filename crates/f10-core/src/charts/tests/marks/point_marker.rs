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
        show_values: false,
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
        show_values: false,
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
        show_values: false,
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
            }),
        ],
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
        .primitives
        .iter()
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
        })],
        ..v_obs.clone()
    };
    let co_only_out = render_timeline_bars(&co_only, regular_vp, &theme, &shaper).unwrap();
    let find_card = |prims: &[ChartPrimitive]| -> Rect {
        prims
            .iter()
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
    assert!(pm_ov_out.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill, stroke: None, radius, .. }
            if *fill == Some(theme.callout_fill) && radius.is_positive()
    )));
    assert!(!out.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill, stroke: None, radius, .. }
            if *fill == Some(theme.callout_fill) && radius.is_positive()
    )));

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
