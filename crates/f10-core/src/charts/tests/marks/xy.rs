//! Unit tests for dual-linear XY overlay marks (Scenario 8).

use super::super::{bundled_latin_fonts, clipped_children_for_plot, pt, rgb, sample_theme};
use crate::charts::marks::validate_xy_marks;
use crate::charts::{
    ChartClipState, ChartMarkerShape, ChartPrimitive, ChartViewport, MarkLabelPlacement,
    ScatterInput, ScatterPointInput, ScatterSeriesInput, XyAxis, XyBandMark, XyBandSpan,
    XyCalloutMark, XyChartMark, XyPointMarkerMark, XyReferenceLineMark,
    collect_xy_mark_domain_values, collect_xy_mark_legend_entries, render_scatter,
};
use crate::spec::StrokeStyle;
use crate::text::TextShaper;

#[test]
fn c08_scenario_8_xy_overlay_marks_z_order_gap_breaking_legend_and_per_axis_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(300.0)).unwrap();

    let band_color = rgb(16, 185, 129);
    let ref_color = rgb(220, 38, 38);
    let pm_color = rgb(124, 58, 237);
    let co_color = rgb(217, 119, 6);

    let marks = vec![
        XyChartMark::Band(XyBandMark {
            span: XyBandSpan::X {
                start: -20.0, // partially clipped against xLim [0, 100]
                end: 40.0,
            },
            label: Some("Low X Band".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: Some(band_color),
            opacity: Some(0.15),
            edge_style: Some(StrokeStyle::Dotted),
        }),
        XyChartMark::Band(XyBandMark {
            span: XyBandSpan::Y {
                start: 60.0,
                end: 90.0,
            },
            label: Some("Target Y Zone".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(band_color),
            opacity: Some(0.12),
            edge_style: Some(StrokeStyle::Dashed),
        }),
        XyChartMark::ReferenceLine(XyReferenceLineMark {
            axis: XyAxis::X,
            value: 50.0,
            label: Some("Mid X".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        }),
        XyChartMark::ReferenceLine(XyReferenceLineMark {
            axis: XyAxis::Y,
            value: 50.0,
            label: Some("Out Y Legend".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Solid),
        }),
        // Fully out-of-range legend mark still appends to legend!
        XyChartMark::ReferenceLine(XyReferenceLineMark {
            axis: XyAxis::Y,
            value: 200.0,
            label: Some("Clipped Ref".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dotted),
        }),
        XyChartMark::PointMarker(XyPointMarkerMark {
            x: 25.0,
            y: 35.0,
            shape: Some(ChartMarkerShape::TriangleUp),
            label: Some("Bench".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: Some(pm_color),
        }),
        XyChartMark::Callout(XyCalloutMark {
            x: 75.0,
            y: 75.0,
            text: "Star".to_owned(),
            color: Some(co_color),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }),
    ];

    let spec = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "Alpha".to_owned(),
            points: vec![
                // Labeled point right near y=50 and x=40 so horizontal reference line / band edge can break around it.
                ScatterPointInput {
                    x: 40.0,
                    y: 44.0,
                    label: Some("Crossing".to_owned()),
                },
                ScatterPointInput {
                    x: 80.0,
                    y: 20.0,
                    label: None,
                },
            ],
            color: Some(rgb(37, 99, 235)),
            shape: Some(ChartMarkerShape::Circle),
        }],
        x_axis_label: Some("X".to_owned()),
        y_axis_label: Some("Y".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        legend_loc: None,
        legend_ncol: None,
        marks: marks.clone(),
        chrome: crate::charts::XyChrome::default(),
    };

    let out = render_scatter(&spec, vp, &theme, &shaper).unwrap();
    assert_eq!(out.scene.clip_state, ChartClipState::Clipped);

    // Clipped z-order: [band_fill_0, band_edge_0(x=40 only, x=-20 omitted), band_fill_1, band_edges_1..., series circles..., ref lines..., pointMarker triangle].
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let first_circle_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Circle { .. }))
        .expect("expected series circle");
    let first_ref_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .expect("expected ref line");
    let pm_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Polygon { fill: Some(c), .. } if *c == pm_color))
        .expect("expected pointMarker polygon");

    // All band fill rects strictly precede first series circle.
    for (idx, prim) in clipped.iter().enumerate() {
        if matches!(prim, ChartPrimitive::Rect { .. }) {
            assert!(
                idx < first_circle_idx,
                "band fill at {idx} must sit behind series at {first_circle_idx}"
            );
        }
    }
    assert!(first_circle_idx < first_ref_idx);
    assert!(first_ref_idx < pm_idx);

    // Partially clipped X band (-20..40) must NOT emit an edge at x=0 (clamped), only at x=40.
    let plot_left = out.scene.plot_box.x().get();
    let band_x_edges: Vec<&ChartPrimitive> = clipped[..first_circle_idx]
        .iter()
        .copied()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.style == StrokeStyle::Dotted && (start.x.get() - end.x.get()).abs() < 1e-3
            )
        })
        .collect();
    assert!(!band_x_edges.is_empty());
    for edge in &band_x_edges {
        if let ChartPrimitive::Line { start, .. } = edge {
            assert!((start.x.get() - plot_left).abs() > 1.0);
        }
    }

    // Legend entries preserve declaration order after series "Alpha", including clipped ref line.
    let legend_entries = collect_xy_mark_legend_entries(&marks, &theme);
    let legend_labels: Vec<&str> = legend_entries.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(
        legend_labels,
        vec!["Target Y Zone", "Out Y Legend", "Clipped Ref"]
    );
    let clip_idx = out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let tail_texts: Vec<&str> = ChartPrimitive::iter_leaves(&out.scene.primitives[clip_idx + 1..])
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    let alpha_pos = tail_texts.iter().position(|&s| s == "Alpha").unwrap();
    let target_pos = tail_texts
        .iter()
        .position(|&s| s == "Target Y Zone")
        .unwrap();
    let out_y_pos = tail_texts
        .iter()
        .position(|&s| s == "Out Y Legend")
        .unwrap();
    let clipped_pos = tail_texts.iter().position(|&s| s == "Clipped Ref").unwrap();
    assert!(alpha_pos < target_pos && target_pos < out_y_pos && out_y_pos < clipped_pos);

    // Reference line gap-breaking: place a vertical reference line right through a direct point label at x=50.
    let gap_spec = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "S".to_owned(),
            points: vec![ScatterPointInput {
                x: 50.0,
                y: 50.0,
                label: Some("WIDE GAP LABEL".to_owned()),
            }],
            color: None,
            shape: Some(ChartMarkerShape::Circle),
        }],
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        legend_loc: Some(crate::charts::ChartLegendLoc::None),
        marks: vec![XyChartMark::ReferenceLine(XyReferenceLineMark {
            axis: XyAxis::X,
            value: 50.0,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Solid),
        })],
        ..spec.clone()
    };
    let gap_out = render_scatter(&gap_spec, vp, &theme, &shaper).unwrap();
    let gap_clipped = clipped_children_for_plot(&gap_out.scene.primitives, gap_out.scene.plot_box);
    let ref_segments = gap_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .count();
    assert_eq!(
        ref_segments, 2,
        "vertical reference line at x=50 should break into 2 segments around centered label above point"
    );

    // Per-axis domain collection and explicit clipping: out-of-range X mark with explicit yLim only stays Unclipped!
    let (mx, my) = collect_xy_mark_domain_values(&marks).unwrap();
    assert_eq!(mx, vec![-20.0, 40.0, 50.0, 25.0, 75.0]);
    assert_eq!(my, vec![60.0, 90.0, 50.0, 200.0, 35.0, 75.0]);

    let auto_x_explicit_y = ScatterInput {
        x_lim: None,
        y_lim: Some((0.0, 100.0)),
        marks: vec![XyChartMark::ReferenceLine(XyReferenceLineMark {
            axis: XyAxis::X,
            value: 500.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        })],
        ..gap_spec.clone()
    };
    let ax_out = render_scatter(&auto_x_explicit_y, vp, &theme, &shaper).unwrap();
    assert_eq!(ax_out.scene.clip_state, ChartClipState::Unclipped);

    // Out-of-range Y callout with explicit yLim flips Clipped and omits callout.
    let clip_y_callout = ScatterInput {
        x_lim: None,
        y_lim: Some((0.0, 100.0)),
        marks: vec![XyChartMark::Callout(XyCalloutMark {
            x: 50.0,
            y: 250.0,
            text: "Gone".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..gap_spec
    };
    let cy_out = render_scatter(&clip_y_callout, vp, &theme, &shaper).unwrap();
    assert_eq!(cy_out.scene.clip_state, ChartClipState::Clipped);
    assert!(
        !cy_out
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Gone"))
    );

    // Programmatic validation rejects bad marks.
    assert!(
        validate_xy_marks(
            &[XyChartMark::Band(XyBandMark {
                span: XyBandSpan::X {
                    start: 10.0,
                    end: 10.0
                },
                label: None,
                label_placement: None,
                color: None,
                opacity: None,
                edge_style: None,
            })],
            crate::spec::NumericScaleKind::Linear,
            crate::spec::NumericScaleKind::Linear,
        )
        .is_err()
    );
    assert!(
        validate_xy_marks(
            &[XyChartMark::ReferenceLine(XyReferenceLineMark {
                axis: XyAxis::Y,
                value: 10.0,
                label: None,
                label_placement: Some(MarkLabelPlacement::Legend),
                color: None,
                line_style: None,
            })],
            crate::spec::NumericScaleKind::Linear,
            crate::spec::NumericScaleKind::Linear,
        )
        .is_err()
    );
    assert!(
        validate_xy_marks(
            &[XyChartMark::Callout(XyCalloutMark {
                x: f64::NAN,
                y: 1.0,
                text: "Bad".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            })],
            crate::spec::NumericScaleKind::Linear,
            crate::spec::NumericScaleKind::Linear,
        )
        .is_err()
    );
}

#[test]
fn scenario_6bc_xy_callout_leader_anchor_diagnostics_and_large_bubble_perimeter_fallback() {
    use crate::charts::marks::{
        Aabb, Segment2D, callout_dot_outer_radius_pt, segment_intersects_aabb,
    };
    use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
    use crate::charts::{
        BubbleInput, BubblePointInput, BubbleSeriesInput, ChartLegendLoc, render_bubble,
    };
    use crate::diagnostic::{DiagnosticCode, Severity};
    use crate::geometry::Pt;
    use crate::text::{FontMeasurer, TextMeasureStyle};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(280.0)).unwrap();
    let co_color = rgb(217, 119, 6);

    // (b) `scatter`: `xyCallout` anchored directly inside an UpperLeft corner legend card emits
    // `CHART_LABEL_COLLISION` reporting `1 callout with leader or anchor overlapping labels`.
    let scatter_blocked = ScatterInput {
        series: vec![
            ScatterSeriesInput {
                name: "Enterprise Growth".to_owned(),
                points: vec![ScatterPointInput {
                    x: 80.0,
                    y: 25.0,
                    label: None,
                }],
                color: None,
                shape: Some(ChartMarkerShape::Circle),
            },
            ScatterSeriesInput {
                name: "Mid-Market Core".to_owned(),
                points: vec![ScatterPointInput {
                    x: 70.0,
                    y: 35.0,
                    label: None,
                }],
                color: None,
                shape: Some(ChartMarkerShape::Square),
            },
        ],
        x_axis_label: Some("X".to_owned()),
        y_axis_label: Some("Y".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: Some(std::num::NonZeroUsize::new(1).unwrap()),
        marks: vec![XyChartMark::Callout(XyCalloutMark {
            x: 8.0,
            y: 92.0,
            text: "Legend hit".to_owned(),
            color: Some(co_color),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::XyChrome::default(),
    };
    let out_scatter = render_scatter(&scatter_blocked, vp, &theme, &shaper).unwrap();
    let scatter_diag = out_scatter
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error)
        .expect("expected CHART_LABEL_COLLISION on scatter xyCallout hitting legend card");
    assert!(
        scatter_diag
            .message
            .contains("1 callout with leader or anchor overlapping labels"),
        "expected singular leader/anchor overlap reason, got `{}`",
        scatter_diag.message
    );

    // Also verify `scatter` `xyCallout` hitting a direct `point.label` (anchor placed directly on
    // the point label's centroid).
    let scatter_labeled = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "S".to_owned(),
            points: vec![ScatterPointInput {
                x: 50.0,
                y: 50.0,
                label: Some("ACME".to_owned()),
            }],
            color: None,
            shape: Some(ChartMarkerShape::Circle),
        }],
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        ..scatter_blocked.clone()
    };
    let out_probe = render_scatter(&scatter_labeled, vp, &theme, &shaper).unwrap();
    let acme_lbl = out_probe
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "ACME" => Some(t),
            _ => None,
        })
        .expect("expected ACME point label");
    let pb = out_probe.scene.plot_box;
    let label_x_val = 100.0 * (f64::from(acme_lbl.position.x.get()) - f64::from(pb.x().get()))
        / f64::from(pb.width().get());
    let label_y_val = 100.0
        * (f64::from(pb.bottom().unwrap().get()) - f64::from(acme_lbl.position.y.get()) + 2.0)
        / f64::from(pb.height().get());
    let scatter_hit_label = ScatterInput {
        marks: vec![XyChartMark::Callout(XyCalloutMark {
            x: label_x_val,
            y: label_y_val,
            text: "Hits ACME".to_owned(),
            color: Some(co_color),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..scatter_labeled
    };
    let out_hit_label = render_scatter(&scatter_hit_label, vp, &theme, &shaper).unwrap();
    assert!(
        out_hit_label.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::ChartLabelCollision
                && d.message
                    .contains("1 callout with leader or anchor overlapping labels")
        }),
        "expected CHART_LABEL_COLLISION when scatter xyCallout hits direct point.label, got {:?}",
        out_hit_label.diagnostics
    );

    // (c) Large labeled `bubble`: without callout, `"A"` centers inside the large bubble; with an
    // `xyCallout` anchored at `(50, 50)`, `"A"` falls back to perimeter placement and resolves
    // cleanly with 0 diagnostics and zero dot/leader-vs-label intersections!
    let bubble_base = BubbleInput {
        size_legend_style: None,
        series: vec![BubbleSeriesInput {
            name: "Cohort".to_owned(),
            points: vec![
                BubblePointInput {
                    x: 50.0,
                    y: 50.0,
                    size: 100.0,
                    label: Some("A".to_owned()),
                },
                BubblePointInput {
                    x: 20.0,
                    y: 25.0,
                    size: 20.0,
                    label: None,
                },
            ],
            color: Some(rgb(30, 58, 138)),
        }],
        x_axis_label: Some("X".to_owned()),
        y_axis_label: Some("Y".to_owned()),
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
        size_legend_loc: Some(crate::spec::BubbleSizeLegendLoc::None),
        fill_opacity: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let out_bubble_base = render_bubble(&bubble_base, vp, &theme, &shaper).unwrap();
    let base_circle = clipped_children_for_plot(
        &out_bubble_base.scene.primitives,
        out_bubble_base.scene.plot_box,
    )
    .iter()
    .find_map(|p| match p {
        ChartPrimitive::Circle { center, radius, .. } if radius.get() > 10.0 => Some(*center),
        _ => None,
    })
    .expect("expected large bubble circle");
    let base_a = out_bubble_base
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "A" => Some(t),
            _ => None,
        })
        .expect("expected centered bubble label A");
    assert!(
        (base_a.position.x.get() - base_circle.x.get()).abs() < 0.05
            && (base_a.position.y.get() - base_circle.y.get()).abs() < 0.05,
        "sanity: without xyCallout, large bubble label `A` centers inside circle"
    );

    let bubble_callout = BubbleInput {
        marks: vec![XyChartMark::Callout(XyCalloutMark {
            x: 50.0,
            y: 50.0,
            text: "Core asset".to_owned(),
            color: Some(co_color),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..bubble_base.clone()
    };
    let out_bubble_co = render_bubble(&bubble_callout, vp, &theme, &shaper).unwrap();
    assert!(
        out_bubble_co.diagnostics.is_empty(),
        "large labeled bubble with xyCallout must fall back to perimeter label cleanly, got {:?}",
        out_bubble_co.diagnostics
    );
    let moved_a = out_bubble_co
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "A" => Some(t),
            _ => None,
        })
        .expect("expected perimeter bubble label A");
    let dist_from_center = f64::from(moved_a.position.x.get() - base_circle.x.get())
        .hypot(f64::from(moved_a.position.y.get() - base_circle.y.get()));
    assert!(
        dist_from_center > 10.0,
        "expected bubble label `A` relocated onto perimeter outside circle, got dist={dist_from_center}"
    );

    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        "A",
        &TextMeasureStyle {
            families: &families,
            size: moved_a.size,
            weight: moved_a.weight,
            italic: moved_a.italic,
            letter_spacing: Pt::ZERO,
            tnum: moved_a.tnum,
        },
    );
    let moved_aabb = Aabb::from_rect(
        chart_text_aabb(
            moved_a.position,
            moved_a.anchor,
            moved_a.baseline,
            TextBoxMetrics::from_measured(&measured),
        )
        .unwrap(),
    );
    let (l_start, l_end) =
        crate::charts::tests::iter_unclipped_leaves(&out_bubble_co.scene.primitives)
            .find_map(|p| match p {
                ChartPrimitive::Line { start, end, stroke } if stroke.color == co_color => {
                    Some((*start, *end))
                }
                _ => None,
            })
            .expect("expected bubble xyCallout leader");
    assert!(!segment_intersects_aabb(
        Segment2D {
            x1: f64::from(l_start.x.get()),
            y1: f64::from(l_start.y.get()),
            x2: f64::from(l_end.x.get()),
            y2: f64::from(l_end.y.get()),
        },
        moved_aabb
    ));
    assert!(!moved_aabb.intersects_circle(
        f64::from(l_start.x.get()),
        f64::from(l_start.y.get()),
        callout_dot_outer_radius_pt(false)
    ));

    // Also verify bubble `xyCallout` anchored on corner legend emits `CHART_LABEL_COLLISION`,
    // and out-of-domain X callout with auto x_lim + explicit y_lim keeps `Unclipped` (no premature
    // `ctx.clip_state` mutation in `xy/bubble.rs`).
    let bubble_legend_blocked = BubbleInput {
        series: vec![
            BubbleSeriesInput {
                name: "Enterprise Growth".to_owned(),
                points: vec![BubblePointInput {
                    x: 80.0,
                    y: 25.0,
                    size: 50.0,
                    label: None,
                }],
                color: None,
            },
            BubbleSeriesInput {
                name: "Mid-Market Core".to_owned(),
                points: vec![BubblePointInput {
                    x: 70.0,
                    y: 35.0,
                    size: 30.0,
                    label: None,
                }],
                color: None,
            },
        ],
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: Some(std::num::NonZeroUsize::new(1).unwrap()),
        marks: vec![XyChartMark::Callout(XyCalloutMark {
            x: 8.0,
            y: 92.0,
            text: "Bubble legend hit".to_owned(),
            color: Some(co_color),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..bubble_base.clone()
    };
    let out_b_blocked = render_bubble(&bubble_legend_blocked, vp, &theme, &shaper).unwrap();
    assert!(
        out_b_blocked.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::ChartLabelCollision
                && d.severity == Severity::Error
                && d.message
                    .contains("1 callout with leader or anchor overlapping labels")
        }),
        "expected CHART_LABEL_COLLISION on bubble xyCallout hitting legend card, got {:?}",
        out_b_blocked.diagnostics
    );

    let bubble_clip_check = BubbleInput {
        x_lim: None,
        y_lim: Some((0.0, 100.0)),
        marks: vec![XyChartMark::Callout(XyCalloutMark {
            x: 500.0,
            y: 50.0,
            text: "Far X".to_owned(),
            color: Some(co_color),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..bubble_base
    };
    let out_b_clip = render_bubble(&bubble_clip_check, vp, &theme, &shaper).unwrap();
    assert_eq!(out_b_clip.scene.clip_state, ChartClipState::Unclipped);
}

#[test]
fn editorial_2b_xy_marks_on_log10_and_semilog_axes_mapping_clipping_and_validation() {
    use crate::spec::NumericScaleKind;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(300.0)).unwrap();

    // 1. Direct `validate_xy_marks` enforces `> 0` on log axes across all 4 variants while
    //    permitting `<= 0` on a linear companion axis.
    let bad_x_marks = [
        XyChartMark::ReferenceLine(XyReferenceLineMark {
            axis: XyAxis::X,
            value: 0.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        }),
        XyChartMark::Band(XyBandMark {
            span: XyBandSpan::X {
                start: -1.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        XyChartMark::PointMarker(XyPointMarkerMark {
            x: -0.0,
            y: 10.0,
            label: None,
            label_placement: None,
            color: None,
            shape: None,
        }),
        XyChartMark::Callout(XyCalloutMark {
            x: -5.0,
            y: 10.0,
            text: "Bad X".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }),
    ];
    for mark in &bad_x_marks {
        assert!(
            validate_xy_marks(
                std::slice::from_ref(mark),
                NumericScaleKind::Log10,
                NumericScaleKind::Linear
            )
            .is_err(),
            "log X must reject non-positive mark {mark:?}"
        );
        assert!(
            validate_xy_marks(
                std::slice::from_ref(mark),
                NumericScaleKind::Linear,
                NumericScaleKind::Log10
            )
            .is_ok(),
            "linear X with log Y must permit non-positive X mark {mark:?}"
        );
    }

    let bad_y_marks = [
        XyChartMark::ReferenceLine(XyReferenceLineMark {
            axis: XyAxis::Y,
            value: -2.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        }),
        XyChartMark::Band(XyBandMark {
            span: XyBandSpan::Y {
                start: 0.0,
                end: 100.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        XyChartMark::PointMarker(XyPointMarkerMark {
            x: 10.0,
            y: 0.0,
            label: None,
            label_placement: None,
            color: None,
            shape: None,
        }),
        XyChartMark::Callout(XyCalloutMark {
            x: 10.0,
            y: -0.0,
            text: "Bad Y".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }),
    ];
    for mark in &bad_y_marks {
        assert!(
            validate_xy_marks(
                std::slice::from_ref(mark),
                NumericScaleKind::Linear,
                NumericScaleKind::Log10
            )
            .is_err(),
            "log Y must reject non-positive mark {mark:?}"
        );
        assert!(
            validate_xy_marks(
                std::slice::from_ref(mark),
                NumericScaleKind::Log10,
                NumericScaleKind::Linear
            )
            .is_ok(),
            "log X with linear Y must permit non-positive Y mark {mark:?}"
        );
    }

    // 2. Render all 4 XY mark variants on a log-log scatter (`xLim: [1, 1000]`, `yLim: [1, 1000]`):
    //    reference line at x=10 sits at 1/3 plot width; band [0.5, 10] clips cleanly to [1, 10]
    //    (1/3 width); pointMarker at (100, 100) sits at (2/3 width, 1/3 from top); callout at
    //    (10, 100) resolves with 0 diagnostics.
    let band_color = rgb(16, 185, 129);
    let ref_color = rgb(220, 38, 38);
    let pm_color = rgb(124, 58, 237);
    let co_color = rgb(217, 119, 6);

    let log_scatter = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "Cohort".to_owned(),
            points: vec![
                ScatterPointInput {
                    x: 2.0,
                    y: 5.0,
                    label: None,
                },
                ScatterPointInput {
                    x: 500.0,
                    y: 600.0,
                    label: None,
                },
            ],
            color: Some(rgb(37, 99, 235)),
            shape: Some(ChartMarkerShape::Circle),
        }],
        x_axis_label: Some("Revenue ($M)".to_owned()),
        y_axis_label: Some("EV ($M)".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((1.0, 1_000.0)),
        y_lim: Some((1.0, 1_000.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Log10,
        legend_loc: Some(crate::charts::ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            XyChartMark::Band(XyBandMark {
                span: XyBandSpan::X {
                    start: 0.5, // clipped against xLim.min = 1.0 (still > 0!)
                    end: 10.0,
                },
                label: Some("Early".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(band_color),
                opacity: Some(0.15),
                edge_style: Some(StrokeStyle::Dotted),
            }),
            XyChartMark::ReferenceLine(XyReferenceLineMark {
                axis: XyAxis::X,
                value: 10.0,
                label: Some("10M".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            XyChartMark::PointMarker(XyPointMarkerMark {
                x: 100.0,
                y: 100.0,
                label: Some("Benchmark".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(pm_color),
                shape: Some(ChartMarkerShape::Diamond),
            }),
            XyChartMark::Callout(XyCalloutMark {
                x: 10.0,
                y: 100.0,
                text: "Inflection".to_owned(),
                color: Some(co_color),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::XyChrome::default(),
    };

    let out = render_scatter(&log_scatter, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert_eq!(out.scene.clip_state, ChartClipState::Clipped);

    let pb = out.scene.plot_box;
    let x_at_10 = pb.x().get() + pb.width().get() / 3.0;
    let x_at_100 = pb.x().get() + pb.width().get() * (2.0 / 3.0);
    let y_at_100 = pb.bottom().unwrap().get() - pb.height().get() * (2.0 / 3.0);

    // Band rect clipped to [pb.x, x_at_10].
    let band_rect = clipped_children_for_plot(&out.scene.primitives, pb)
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(c),
                ..
            } if c.r == band_color.r && c.g == band_color.g && c.b == band_color.b => Some(*rect),
            _ => None,
        })
        .expect("expected log-mapped clipped X band rect");
    assert!((band_rect.x().get() - pb.x().get()).abs() < 0.25);
    assert!((band_rect.width().get() - (pb.width().get() / 3.0)).abs() < 0.25);

    // Vertical reference line segments at x=10 sit at exact 1/3 plot width.
    let ref_xs: Vec<f32> = clipped_children_for_plot(&out.scene.primitives, pb)
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == ref_color && (start.x.get() - end.x.get()).abs() < 1e-3 =>
            {
                Some(start.x.get())
            }
            _ => None,
        })
        .collect();
    assert!(
        !ref_xs.is_empty(),
        "expected vertical reference line at x=10"
    );
    for rx in ref_xs {
        assert!(
            (rx - x_at_10).abs() < 0.25,
            "expected ref line at x_at_10={x_at_10}, got {rx}"
        );
    }

    // PointMarker diamond center sits at (x_at_100, y_at_100).
    let pm_center = clipped_children_for_plot(&out.scene.primitives, pb)
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Polygon {
                points,
                fill: Some(c),
                ..
            } if *c == pm_color && points.len() == 4 => {
                let cx = points.iter().map(|pt| pt.x.get()).sum::<f32>() / 4.0;
                let cy = points.iter().map(|pt| pt.y.get()).sum::<f32>() / 4.0;
                Some((cx, cy))
            }
            _ => None,
        })
        .expect("expected log-mapped pointMarker diamond");
    assert!((pm_center.0 - x_at_100).abs() < 0.25);
    assert!((pm_center.1 - y_at_100).abs() < 0.25);

    // Even when a mark lies outside explicit limits, non-positive values on a log axis still fail Pass 3!
    let mut oob_bad_mark = log_scatter;
    oob_bad_mark.marks = vec![XyChartMark::ReferenceLine(XyReferenceLineMark {
        axis: XyAxis::Y,
        value: -10.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    assert!(
        render_scatter(&oob_bad_mark, vp, &theme, &shaper).is_err(),
        "Pass 3 must reject non-positive log mark even outside explicit yLim"
    );
}
