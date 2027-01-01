//! Pure-Rust polar (`pie` and `donut`) chart renderer tests (Scenarios 3–8).

use std::num::NonZeroUsize;

use crate::charts::marks::{Aabb, Segment2D, segment_intersects_aabb};
use crate::charts::tests::{
    RecordingMeasurer, bundled_latin_fonts, measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::theme::choose_contrasting_color;
use crate::charts::{
    ChartClipState, ChartError, ChartExternalLegendLoc, ChartLegendStats, ChartPolarStats,
    ChartPrimitive, ChartRenderSpec, ChartSliceLabelStats, ChartText, ChartTextAnchor, ChartTheme,
    ChartViewport, DonutInput, PathCommand, PieInput, PieLegendLoc, PieSliceInput, SliceLabelMode,
    SliceLabelPlacement, render_chart, render_donut, render_pie,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{GeometryError, GeometryErrorKind, Point, Pt};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::TextShaper;

fn dark_theme() -> ChartTheme {
    let mut theme = sample_theme();
    theme.series = vec![
        rgb(56, 189, 248), // bright sky (dark text contrasts best)
        rgb(30, 58, 138),  // deep navy (light text contrasts best)
        rgb(250, 204, 21), // bright yellow (dark text contrasts best)
        rgb(153, 27, 27),  // deep crimson (light text contrasts best)
    ];
    theme.label_color = rgb(248, 250, 252);
    theme.muted_label_color = rgb(148, 163, 184);
    theme.marker_halo_color = rgb(15, 23, 42);
    theme.axis_color = rgb(100, 116, 139);
    theme
}

fn slice(label: &str, value: f64) -> PieSliceInput {
    PieSliceInput {
        label: label.to_owned(),
        value,
        color: None,
    }
}

fn sample_pie(slices: Vec<PieSliceInput>) -> PieInput {
    PieInput {
        slices,
        value_fmt: None,
        percent_fmt: None,
        slice_labels: SliceLabelMode::Percent,
        label_placement: SliceLabelPlacement::Auto,
        legend_loc: None,
        legend_ncol: None,
    }
}

fn sample_donut(slices: Vec<PieSliceInput>) -> DonutInput {
    DonutInput {
        slices,
        inner_radius_ratio: None,
        center_value: None,
        center_label: None,
        value_fmt: None,
        percent_fmt: None,
        slice_labels: SliceLabelMode::Percent,
        label_placement: SliceLabelPlacement::Auto,
        legend_loc: None,
        legend_ncol: None,
    }
}

fn eval_cubic(
    p0: (f64, f64),
    c1: (f64, f64),
    c2: (f64, f64),
    p3: (f64, f64),
    u: f64,
) -> (f64, f64) {
    let inv = 1.0 - u;
    let b0 = inv * inv * inv;
    let b1 = 3.0 * inv * inv * u;
    let b2 = 3.0 * inv * u * u;
    let b3 = u * u * u;
    (
        b0 * p0.0 + b1 * c1.0 + b2 * c2.0 + b3 * p3.0,
        b0 * p0.1 + b1 * c1.1 + b2 * c2.1 + b3 * p3.1,
    )
}

fn point_f64(p: Point) -> (f64, f64) {
    (f64::from(p.x.get()), f64::from(p.y.get()))
}

fn collect_texts(primitives: &[ChartPrimitive]) -> Vec<&ChartText> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t),
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Tagged { .. } => None,
        })
        .collect()
}

fn collect_filled_paths(
    primitives: &[ChartPrimitive],
) -> Vec<(&[PathCommand], Rgba, Option<crate::charts::ChartStroke>)> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands,
                fill: Some(fill),
                stroke,
            } => Some((commands.as_slice(), *fill, *stroke)),
            ChartPrimitive::Path { fill: None, .. }
            | ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Tagged { .. }
            | ChartPrimitive::Text(_) => None,
        })
        .collect()
}

fn collect_leader_paths(primitives: &[ChartPrimitive]) -> Vec<&[PathCommand]> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands,
                fill: None,
                stroke: Some(_),
            } => Some(commands.as_slice()),
            ChartPrimitive::Path { .. }
            | ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Tagged { .. }
            | ChartPrimitive::Text(_) => None,
        })
        .collect()
}

fn segment_min_dist_to_point(seg: Segment2D, px: f64, py: f64) -> f64 {
    let dx = seg.x2 - seg.x1;
    let dy = seg.y2 - seg.y1;
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq > 0.0 {
        (((px - seg.x1) * dx + (py - seg.y1) * dy) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = seg.x1 + t * dx;
    let cy = seg.y1 + t * dy;
    (cx - px).hypot(cy - py)
}

#[test]
fn c10_scenario_3_multi_slice_pie_and_donut_geometry_quadrant_arcs_and_wcag_contrast() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let vp_regular = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();
    let vp_compact = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();

    // Light theme with alternating dark and light slices to exercise WCAG contrast switching.
    let mut light_theme = sample_theme();
    light_theme.series = vec![
        rgb(15, 23, 42),    // very dark -> white inside text
        rgb(241, 245, 249), // very light -> dark inside text
        rgb(37, 99, 235),   // blue -> white inside text
        rgb(250, 204, 21),  // yellow -> dark inside text
    ];

    let pie_input = sample_pie(vec![
        slice("Equities", 40.0),
        slice("Bonds", 25.0),
        slice("Credit", 20.0),
        slice("Cash", 15.0),
    ]);

    for (theme, vp, expected_sep_w) in [
        (&light_theme, vp_regular, 1.0_f32),
        (&dark_theme(), vp_regular, 1.0_f32),
        (&light_theme, vp_compact, 0.75_f32),
    ] {
        let out = render_pie(&pie_input, vp, theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "expected zero diagnostics, got {:?}",
            out.diagnostics
        );
        assert_eq!(out.scene.domains, None);
        assert_eq!(out.scene.segment_labels, None);
        assert_eq!(out.scene.clip_state, ChartClipState::Unclipped);

        // Dispatch via ChartRenderSpec::Pie must match render_pie bit-for-bit.
        let dispatched =
            render_chart(&ChartRenderSpec::Pie(pie_input.clone()), vp, theme, &shaper).unwrap();
        assert_eq!(dispatched, out);

        let wedges = collect_filled_paths(&out.scene.primitives);
        assert_eq!(wedges.len(), 4);

        // First wedge starts at center, goes straight up to 12 o'clock (cx, cy - r).
        let (cmds0, fill0, stroke0) = wedges[0];
        assert_eq!(fill0, theme.series[0]);
        let s0 = stroke0.expect("multi-slice pie must have separator stroke");
        assert_eq!(s0.color, theme.marker_halo_color);
        assert_eq!(s0.width, pt(expected_sep_w));
        assert_eq!(s0.style, StrokeStyle::Solid);

        let PathCommand::MoveTo(center_pt) = cmds0[0] else {
            panic!("pie wedge must start with MoveTo(center)");
        };
        let PathCommand::LineTo(top_pt) = cmds0[1] else {
            panic!("pie wedge must LineTo(outer_start)");
        };
        let (cx, cy) = point_f64(center_pt);
        let (sx, sy) = point_f64(top_pt);
        assert!(
            (sx - cx).abs() < 1e-4,
            "first slice must start at 12 o'clock"
        );
        assert!(sy < cy, "12 o'clock must be above center");
        let r = cy - sy;

        // First slice is 40% (144 deg), which crosses 3 o'clock (90 deg) -> at least 2 CubicTo segments.
        let cubic_count_0 = cmds0
            .iter()
            .filter(|c| matches!(c, PathCommand::CubicTo { .. }))
            .count();
        assert_eq!(
            cubic_count_0, 2,
            "40% slice from 12 o'clock crosses 3 o'clock -> exactly 2 quadrant-split cubics"
        );

        // Verify EVERY cubic control point stays inside [cx - r, cx + r] x [cy - r, cy + r]
        // and arc midpoint radial error is < 0.03%.
        for (slice_idx, &(cmds, fill, stroke)) in wedges.iter().enumerate() {
            assert_eq!(fill, theme.series[slice_idx % theme.series.len()]);
            assert_eq!(stroke.unwrap().color, theme.marker_halo_color);
            assert_eq!(*cmds.last().unwrap(), PathCommand::Close);

            let mut cur = (cx, cy);
            for cmd in cmds {
                match *cmd {
                    PathCommand::MoveTo(p) | PathCommand::LineTo(p) => {
                        cur = point_f64(p);
                    }
                    PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                        let c1 = point_f64(ctrl1);
                        let c2 = point_f64(ctrl2);
                        let p3 = point_f64(to);
                        for (x, y) in [c1, c2, p3] {
                            assert!(
                                x >= cx - r - 1e-4 && x <= cx + r + 1e-4,
                                "x={x} outside [{}, {}]",
                                cx - r,
                                cx + r
                            );
                            assert!(
                                y >= cy - r - 1e-4 && y <= cy + r + 1e-4,
                                "y={y} outside [{}, {}]",
                                cy - r,
                                cy + r
                            );
                        }
                        let mid = eval_cubic(cur, c1, c2, p3, 0.5);
                        let mid_r = (mid.0 - cx).hypot(mid.1 - cy);
                        let rel_err = (mid_r - r).abs() / r;
                        assert!(
                            rel_err < 0.0003,
                            "quadrant-split cubic radial error {rel_err} must be < 0.03%"
                        );
                        cur = p3;
                    }
                    PathCommand::Close => {}
                }
            }
        }

        // Verify inside slice labels pick exact WCAG-contrasting color.
        let texts = collect_texts(&out.scene.primitives);
        for (idx, expected_text) in ["40%", "25%", "20%", "15%"].into_iter().enumerate() {
            let txt = texts
                .iter()
                .find(|t| t.content == expected_text)
                .unwrap_or_else(|| panic!("expected slice label {expected_text}"));
            let expected_color = choose_contrasting_color(
                theme.series[idx],
                theme.marker_halo_color,
                theme.label_color,
                theme.marker_halo_color,
            );
            assert_eq!(
                txt.color, expected_color,
                "inside label {expected_text} must use WCAG contrasting color"
            );
            assert!(txt.tnum);
        }
    }

    // Multi-slice donut: single simple closed Path per slice with outer CW + LineTo + inner CCW + Close,
    // quadrant-split radial accuracy (< 0.03%) on both outer and inner arcs, and light + dark WCAG contrast.
    let donut_input = sample_donut(vec![
        slice("Equities", 50.0),
        slice("Bonds", 30.0),
        slice("Cash", 20.0),
    ]);
    for theme in [&light_theme, &dark_theme()] {
        let donut_out = render_donut(&donut_input, vp_regular, theme, &shaper).unwrap();
        assert!(
            donut_out.diagnostics.is_empty(),
            "expected zero diagnostics on multi-slice donut, got {:?}",
            donut_out.diagnostics
        );
        assert_eq!(donut_out.scene.domains, None);
        let donut_wedges = collect_filled_paths(&donut_out.scene.primitives);
        assert_eq!(donut_wedges.len(), 3);

        // Slice 0 is 50% (180 deg) -> 2 outer CW cubics + 1 LineTo + 2 inner CCW cubics = 4 cubics.
        let (d_cmds0, _, d_stroke0) = donut_wedges[0];
        let PathCommand::MoveTo(outer_top) = d_cmds0[0] else {
            panic!("donut wedge 0 must start with MoveTo(outer_start)");
        };
        assert_eq!(
            d_cmds0
                .iter()
                .filter(|c| matches!(c, PathCommand::CubicTo { .. }))
                .count(),
            4
        );
        assert_eq!(
            d_cmds0
                .iter()
                .filter(|c| matches!(c, PathCommand::LineTo(_)))
                .count(),
            1
        );
        assert_eq!(*d_cmds0.last().unwrap(), PathCommand::Close);
        assert_eq!(d_stroke0.unwrap().color, theme.marker_halo_color);

        // Extract exact donut center, outer radius, and inner radius from slice 0 (12 -> 6 o'clock).
        let (cx, top_y) = point_f64(outer_top);
        let line_pos = d_cmds0
            .iter()
            .position(|c| matches!(c, PathCommand::LineTo(_)))
            .expect("multi-slice donut wedge must have LineTo(inner_end)");
        let PathCommand::CubicTo {
            to: outer_bottom, ..
        } = d_cmds0[line_pos - 1]
        else {
            panic!("expected outer arc CubicTo before LineTo");
        };
        let PathCommand::LineTo(inner_bottom) = d_cmds0[line_pos] else {
            panic!("expected LineTo(inner_end)");
        };
        let cy = 0.5 * (top_y + f64::from(outer_bottom.y.get()));
        let r_outer = cy - top_y;
        let r_inner = f64::from(inner_bottom.y.get()) - cy;
        assert!(
            ((r_inner / r_outer) - 0.58).abs() < 1e-3,
            "default donut inner/outer ratio should be ~0.58 (got {})",
            r_inner / r_outer
        );

        // Verify outer-CW + inner-CCW winding, bounding square, and < 0.03% radial error on all wedges.
        for &(cmds, _, _) in &donut_wedges {
            let mut cur = (cx, cy);
            let mut on_inner_arc = false;
            for cmd in cmds {
                match *cmd {
                    PathCommand::MoveTo(p) => {
                        cur = point_f64(p);
                    }
                    PathCommand::LineTo(p) => {
                        cur = point_f64(p);
                        on_inner_arc = true;
                    }
                    PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                        let c1 = point_f64(ctrl1);
                        let c2 = point_f64(ctrl2);
                        let p3 = point_f64(to);
                        let target_r = if on_inner_arc { r_inner } else { r_outer };
                        for (x, y) in [c1, c2, p3] {
                            assert!(
                                x >= cx - target_r - 1e-4 && x <= cx + target_r + 1e-4,
                                "donut cubic x={x} outside [{}, {}]",
                                cx - target_r,
                                cx + target_r
                            );
                            assert!(
                                y >= cy - target_r - 1e-4 && y <= cy + target_r + 1e-4,
                                "donut cubic y={y} outside [{}, {}]",
                                cy - target_r,
                                cy + target_r
                            );
                        }
                        let mid = eval_cubic(cur, c1, c2, p3, 0.5);
                        let mid_r = (mid.0 - cx).hypot(mid.1 - cy);
                        let rel_err = (mid_r - target_r).abs() / target_r;
                        assert!(
                            rel_err < 0.0003,
                            "donut cubic radial error {rel_err} must be < 0.03%"
                        );
                        // In screen coordinates (+x right, +y down), CW arcs have positive cross product
                        // (cur - c) x (p3 - c) > 0, and CCW arcs have negative cross product < 0.
                        let cross = (cur.0 - cx) * (p3.1 - cy) - (cur.1 - cy) * (p3.0 - cx);
                        if on_inner_arc {
                            assert!(cross < 0.0, "donut inner arc must wind CCW (cross={cross})");
                        } else {
                            assert!(cross > 0.0, "donut outer arc must wind CW (cross={cross})");
                        }
                        cur = p3;
                    }
                    PathCommand::Close => {}
                }
            }
        }

        // Verify inside slice labels on both light and dark donuts use exact WCAG contrast.
        let donut_texts = collect_texts(&donut_out.scene.primitives);
        for (idx, expected_text) in ["50%", "30%", "20%"].into_iter().enumerate() {
            let txt = donut_texts
                .iter()
                .find(|t| t.content == expected_text)
                .unwrap_or_else(|| panic!("expected donut slice label {expected_text}"));
            let expected_color = choose_contrasting_color(
                theme.series[idx],
                theme.marker_halo_color,
                theme.label_color,
                theme.marker_halo_color,
            );
            assert_eq!(
                txt.color, expected_color,
                "donut inside label {expected_text} must use WCAG contrasting color"
            );
            assert!(txt.tnum);
        }
    }
}

#[test]
fn c10_scenario_4_single_slice_100_percent_pie_and_donut_have_no_radial_seam() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(300.0), pt(200.0)).unwrap();

    // 1-slice pie emits ChartPrimitive::Circle with stroke: None and zero wedge Path primitives.
    let pie_out = render_pie(&sample_pie(vec![slice("Core", 100.0)]), vp, &theme, &shaper).unwrap();
    assert!(pie_out.diagnostics.is_empty());
    let circles: Vec<_> = pie_out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Circle {
                center,
                radius,
                fill,
                stroke,
            } => Some((*center, *radius, *fill, *stroke)),
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Tagged { .. }
            | ChartPrimitive::Text(_) => None,
        })
        .collect();
    assert_eq!(circles.len(), 1);
    assert_eq!(circles[0].2, Some(theme.series[0]));
    assert_eq!(circles[0].3, None, "100% pie circle must have stroke: None");
    assert!(collect_filled_paths(&pie_out.scene.primitives).is_empty());

    // 1-slice donut emits 1 Path with stroke: None and 2 oppositely wound closed subpaths.
    let donut_out = render_donut(
        &sample_donut(vec![slice("Core", 100.0)]),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(donut_out.diagnostics.is_empty());
    let paths = collect_filled_paths(&donut_out.scene.primitives);
    assert_eq!(paths.len(), 1);
    let (cmds, fill, stroke) = paths[0];
    assert_eq!(fill, theme.series[0]);
    assert_eq!(stroke, None, "100% donut ring must have stroke: None");

    let move_indices: Vec<usize> = cmds
        .iter()
        .enumerate()
        .filter_map(|(i, c)| matches!(c, PathCommand::MoveTo(_)).then_some(i))
        .collect();
    let close_count = cmds
        .iter()
        .filter(|c| matches!(c, PathCommand::Close))
        .count();
    let cubic_count = cmds
        .iter()
        .filter(|c| matches!(c, PathCommand::CubicTo { .. }))
        .count();
    let line_count = cmds
        .iter()
        .filter(|c| matches!(c, PathCommand::LineTo(_)))
        .count();
    assert_eq!(move_indices.len(), 2, "expected 2 closed subpaths");
    assert_eq!(close_count, 2);
    assert_eq!(cubic_count, 8, "4 outer CW + 4 inner CCW quadrant cubics");
    assert_eq!(line_count, 0, "no radial seam LineTo in 100% donut");

    // Verify opposite winding: outer goes right (+x) from 12 o'clock, inner goes left (-x).
    let PathCommand::MoveTo(outer_start) = cmds[move_indices[0]] else {
        panic!("expected MoveTo");
    };
    let PathCommand::CubicTo {
        to: outer_q1_end, ..
    } = cmds[move_indices[0] + 1]
    else {
        panic!("expected outer CubicTo");
    };
    assert!(
        outer_q1_end.x.get() > outer_start.x.get(),
        "outer subpath must wind CW (to 3 o'clock first)"
    );

    let PathCommand::MoveTo(inner_start) = cmds[move_indices[1]] else {
        panic!("expected MoveTo");
    };
    let PathCommand::CubicTo {
        to: inner_q1_end, ..
    } = cmds[move_indices[1] + 1]
    else {
        panic!("expected inner CubicTo");
    };
    assert!(
        inner_q1_end.x.get() < inner_start.x.get(),
        "inner subpath must wind CCW (to 9 o'clock first)"
    );
}

#[test]
fn c10_scenario_5_label_modes_placements_pav_deoverlap_and_circle_avoiding_elbows() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. All 5 SliceLabelModes format accurately and set `tnum: true` on all numeric modes.
    let base_slices = vec![slice("Alpha", 600.0), slice("Beta", 400.0)];
    let mode_cases = [
        (SliceLabelMode::Percent, vec!["60%", "40%"]),
        (SliceLabelMode::Value, vec!["$600M", "$400M"]),
        (
            SliceLabelMode::NameAndPercent,
            vec!["Alpha 60.0%", "Beta 40.0%"],
        ),
        (
            SliceLabelMode::NameAndValue,
            vec!["Alpha $600M", "Beta $400M"],
        ),
        (SliceLabelMode::None, vec![]),
    ];
    for (mode, expected) in mode_cases {
        let recorder = RecordingMeasurer::new(&shaper);
        let mut spec = sample_pie(base_slices.clone());
        spec.slice_labels = mode;
        spec.value_fmt = Some(ValueFormatSpec::parse("${:,.0f}M").unwrap());
        if matches!(mode, SliceLabelMode::NameAndPercent) {
            spec.percent_fmt = Some(ValueFormatSpec::parse("{:.1%}").unwrap());
        }
        spec.legend_loc = Some(PieLegendLoc::None);
        let out = render_pie(&spec, vp, &theme, &recorder).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "mode {mode:?}: {:?}",
            out.diagnostics
        );

        let texts = collect_texts(&out.scene.primitives);
        let got: Vec<&str> = texts.iter().map(|t| t.content.as_str()).collect();
        assert_eq!(got, expected, "unexpected labels for {mode:?}");
        for txt in &texts {
            assert!(
                txt.tnum,
                "slice label `{}` must set tnum: true",
                txt.content
            );
        }
        if !expected.is_empty() {
            let queries = recorder.queries.borrow();
            for exp in &expected {
                assert!(
                    queries.iter().any(|(q, tnum)| q == exp && *tnum),
                    "expected RecordingMeasurer query (`{exp}`, tnum=true)"
                );
            }
        }
    }

    // 2. `auto` puts large slices inside and falls back small slices to circle-avoiding outside elbows.
    let mixed_slices = vec![
        slice("Enterprise", 50.0),
        slice("Mid-Market", 35.0),
        slice("SMB", 5.0),
        slice("Direct", 4.0),
        slice("Partner", 3.5),
        slice("Other", 2.5),
    ];
    let mut auto_spec = sample_pie(mixed_slices.clone());
    auto_spec.slice_labels = SliceLabelMode::Percent;
    auto_spec.label_placement = SliceLabelPlacement::Auto;
    auto_spec.legend_loc = Some(PieLegendLoc::Right);
    let auto_out = render_pie(&auto_spec, vp, &theme, &shaper).unwrap();
    assert!(
        auto_out.diagnostics.is_empty(),
        "expected zero diagnostics on auto mixed slices, got {:?}",
        auto_out.diagnostics
    );
    let leaders = collect_leader_paths(&auto_out.scene.primitives);
    assert!(
        leaders.len() >= 2 && leaders.len() < mixed_slices.len(),
        "auto should keep large slices inside and push small slices outside; leaders={}",
        leaders.len()
    );

    // Extract circle center & radius from wedge 0.
    let wedges = collect_filled_paths(&auto_out.scene.primitives);
    let PathCommand::MoveTo(c_pt) = wedges[0].0[0] else {
        panic!("expected MoveTo");
    };
    let PathCommand::LineTo(top_pt) = wedges[0].0[1] else {
        panic!("expected LineTo");
    };
    let (cx, cy) = point_f64(c_pt);
    let r = cy - f64::from(top_pt.y.get());

    // Every leader path uses theme.axis_color, 0.6pt solid stroke, and NEVER enters circle interior.
    for prim in auto_out.scene.iter_leaves() {
        if let ChartPrimitive::Path {
            commands,
            fill: None,
            stroke: Some(s),
        } = prim
        {
            assert_eq!(s.color, theme.axis_color);
            assert_eq!(s.width, pt(0.6));
            assert_eq!(s.style, StrokeStyle::Solid);
            let pts: Vec<(f64, f64)> = commands
                .iter()
                .filter_map(|c| match *c {
                    PathCommand::MoveTo(p) | PathCommand::LineTo(p) => Some(point_f64(p)),
                    PathCommand::CubicTo { .. } | PathCommand::Close => None,
                })
                .collect();
            for pair in pts.windows(2) {
                let seg = Segment2D {
                    x1: pair[0].0,
                    y1: pair[0].1,
                    x2: pair[1].0,
                    y2: pair[1].1,
                };
                let dist = segment_min_dist_to_point(seg, cx, cy);
                assert!(
                    dist >= r - 0.05,
                    "leader segment {seg:?} cut inside circle (dist={dist}, r={r})"
                );
            }
        }
    }

    // 3. `outside` separates clustered labels on BOTH hemispheres via 1D PAV with zero overlaps
    // and uniform per-side column X.
    let clustered_slices = vec![
        slice("R1", 5.0),
        slice("R2", 5.0),
        slice("R3", 5.0),
        slice("R4", 35.0),
        slice("L1", 35.0),
        slice("L2", 5.0),
        slice("L3", 5.0),
        slice("L4", 5.0),
    ];
    let mut outside_spec = sample_pie(clustered_slices);
    outside_spec.slice_labels = SliceLabelMode::NameAndPercent;
    outside_spec.label_placement = SliceLabelPlacement::Outside;
    outside_spec.legend_loc = Some(PieLegendLoc::None);
    let outside_out = render_pie(&outside_spec, vp, &theme, &shaper).unwrap();
    assert!(
        outside_out.diagnostics.is_empty(),
        "outside PAV should separate clustered labels cleanly, got {:?}",
        outside_out.diagnostics
    );
    let out_texts = collect_texts(&outside_out.scene.primitives);
    assert_eq!(out_texts.len(), 8);
    let right_texts: Vec<_> = out_texts
        .iter()
        .filter(|t| t.anchor == ChartTextAnchor::Start)
        .collect();
    let left_texts: Vec<_> = out_texts
        .iter()
        .filter(|t| t.anchor == ChartTextAnchor::End)
        .collect();
    assert_eq!(right_texts.len(), 4);
    assert_eq!(left_texts.len(), 4);
    // Uniform column X per side.
    for t in &right_texts {
        assert_eq!(t.position.x, right_texts[0].position.x);
    }
    for t in &left_texts {
        assert_eq!(t.position.x, left_texts[0].position.x);
    }
    // Zero pairwise AABB overlaps across all 8 labels, strict plot_box vertical containment,
    // and zero leader-to-non-host-label intersections.
    let plot_top = f64::from(outside_out.scene.plot_box.y().get());
    let plot_bottom = plot_top + f64::from(outside_out.scene.plot_box.height().get());
    let boxes: Vec<Aabb> = out_texts
        .iter()
        .map(|t| Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, t)))
        .collect();
    for b in &boxes {
        assert!(
            b.top >= plot_top - 0.05 && b.bottom <= plot_bottom + 0.05,
            "outside PAV label box {b:?} exited plot_box vertical bounds [{plot_top}, {plot_bottom}]"
        );
    }
    for i in 0..boxes.len() {
        for j in (i + 1)..boxes.len() {
            assert!(
                !boxes[i].overlaps(boxes[j]),
                "PAV outside labels {i} and {j} overlapped"
            );
        }
    }
    // Check leader paths don't intersect any label box at all (separated by leader_text_gap).
    for cmds in collect_leader_paths(&outside_out.scene.primitives) {
        let pts: Vec<(f64, f64)> = cmds
            .iter()
            .filter_map(|c| match *c {
                PathCommand::MoveTo(p) | PathCommand::LineTo(p) => Some(point_f64(p)),
                PathCommand::CubicTo { .. } | PathCommand::Close => None,
            })
            .collect();
        for pair in pts.windows(2) {
            let seg = Segment2D {
                x1: pair[0].0,
                y1: pair[0].1,
                x2: pair[1].0,
                y2: pair[1].1,
            };
            for b in &boxes {
                assert!(!segment_intersects_aabb(seg, *b));
            }
        }
    }

    // 4. PAV-infeasible many-slice `outside` chart emits CHART_LABEL_COLLISION.
    let crowded_slices: Vec<PieSliceInput> =
        (1..=30).map(|i| slice(&format!("S{i}"), 1.0)).collect();
    let mut crowded_outside = sample_pie(crowded_slices);
    crowded_outside.slice_labels = SliceLabelMode::Percent;
    crowded_outside.label_placement = SliceLabelPlacement::Outside;
    crowded_outside.legend_loc = Some(PieLegendLoc::None);
    let compact_short_vp = ChartViewport::new(pt(300.0), pt(120.0)).unwrap();
    let crowded_out = render_pie(&crowded_outside, compact_short_vp, &theme, &shaper).unwrap();
    assert!(
        crowded_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision
                && d.message.contains("overlapping label")),
        "expected PAV-infeasible outside labels to emit CHART_LABEL_COLLISION, got {:?}",
        crowded_out.diagnostics
    );

    // 5. `inside` emits CHART_LABEL_COLLISION when a small slice cannot contain its label.
    let mut inside_overflow = sample_pie(vec![slice("Major", 97.0), slice("Tiny", 3.0)]);
    inside_overflow.label_placement = SliceLabelPlacement::Inside;
    inside_overflow.legend_loc = Some(PieLegendLoc::None);
    let overflow_out = render_pie(&inside_overflow, vp, &theme, &shaper).unwrap();
    assert!(
        overflow_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error),
        "expected CHART_LABEL_COLLISION for overflowing inside label, got {:?}",
        overflow_out.diagnostics
    );
}

#[test]
fn c10_scenario_6_legend_locations_smart_defaults_and_tall_right_legend_too_small() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();
    let slices = vec![
        slice("Equities", 50.0),
        slice("Bonds", 30.0),
        slice("Cash", 20.0),
    ];

    let count_swatch_rects = |prims: &[ChartPrimitive]| -> usize {
        ChartPrimitive::iter_leaves(prims)
            .filter(|p| matches!(p, ChartPrimitive::Rect { .. }))
            .count()
    };

    // Omitted legendLoc defaults to `none` for NameAndPercent & NameAndValue.
    for mode in [SliceLabelMode::NameAndPercent, SliceLabelMode::NameAndValue] {
        let mut spec = sample_pie(slices.clone());
        spec.slice_labels = mode;
        spec.legend_loc = None;
        let out = render_pie(&spec, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty());
        assert_eq!(count_swatch_rects(&out.scene.primitives), 0);
    }

    // Omitted legendLoc defaults to `right` for Percent, Value, and None.
    for mode in [
        SliceLabelMode::Percent,
        SliceLabelMode::Value,
        SliceLabelMode::None,
    ] {
        let mut spec = sample_pie(slices.clone());
        spec.slice_labels = mode;
        spec.legend_loc = None;
        let out = render_pie(&spec, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty());
        assert_eq!(count_swatch_rects(&out.scene.primitives), 3);
        let plot_right =
            f64::from(out.scene.plot_box.x().get()) + f64::from(out.scene.plot_box.width().get());
        for prim in out.scene.iter_leaves() {
            if let ChartPrimitive::Rect { rect, .. } = prim {
                assert!(
                    f64::from(rect.x().get()) > plot_right,
                    "default right legend swatch must lie to the right of plot_box"
                );
            }
        }
    }

    // Explicit `top`, `bottom`, `right` (with legendNcol: 2), and `none`.
    for (loc, ncol) in [
        (PieLegendLoc::Top, None),
        (PieLegendLoc::Bottom, Some(NonZeroUsize::new(2).unwrap())),
        (PieLegendLoc::Right, Some(NonZeroUsize::new(2).unwrap())),
        (PieLegendLoc::None, None),
    ] {
        let mut spec = sample_pie(slices.clone());
        spec.legend_loc = Some(loc);
        spec.legend_ncol = ncol;
        let out = render_pie(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "loc={loc:?} ncol={ncol:?}: {:?}",
            out.diagnostics
        );
        let expected_swatches = if loc == PieLegendLoc::None { 0 } else { 3 };
        assert_eq!(count_swatch_rects(&out.scene.primitives), expected_swatches);

        let plot_top = f64::from(out.scene.plot_box.y().get());
        let plot_bottom = plot_top + f64::from(out.scene.plot_box.height().get());
        let plot_right =
            f64::from(out.scene.plot_box.x().get()) + f64::from(out.scene.plot_box.width().get());
        let mut swatch_xs: Vec<i64> = Vec::new();
        for prim in out.scene.iter_leaves() {
            if let ChartPrimitive::Rect { rect, .. } = prim {
                swatch_xs.push((f64::from(rect.x().get()) * 100.0).round() as i64);
                match loc {
                    PieLegendLoc::Top => assert!(f64::from(rect.y().get()) < plot_top),
                    PieLegendLoc::Bottom => assert!(f64::from(rect.y().get()) >= plot_bottom),
                    PieLegendLoc::Right => assert!(f64::from(rect.x().get()) > plot_right),
                    PieLegendLoc::None => {}
                }
            }
        }
        if ncol == Some(NonZeroUsize::new(2).unwrap()) {
            swatch_xs.sort_unstable();
            swatch_xs.dedup();
            assert_eq!(
                swatch_xs.len(),
                2,
                "legendNcol: 2 at {loc:?} must produce 2 distinct swatch X columns, got {swatch_xs:?}"
            );
        }
    }

    // Overly tall `right` legend exceeds viewport height -> emits CHART_TOO_SMALL.
    let many_slices: Vec<PieSliceInput> = (1..=12)
        .map(|i| slice(&format!("Category {i}"), 10.0))
        .collect();
    let mut tall_right = sample_pie(many_slices);
    tall_right.legend_loc = Some(PieLegendLoc::Right);
    tall_right.slice_labels = SliceLabelMode::None;
    let short_vp = ChartViewport::new(pt(360.0), pt(100.0)).unwrap();
    let tall_out = render_pie(&tall_right, short_vp, &theme, &shaper).unwrap();
    assert_eq!(tall_out.diagnostics.len(), 1);
    assert_eq!(tall_out.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert!(tall_out.scene.primitives.is_empty());

    // Overly wide `top` legend entry exceeding viewport width emits CHART_LABEL_COLLISION.
    let mut wide_top = sample_pie(vec![
        slice(
            "An Excessively Long Single Legend Entry Name Exceeding The Entire Chart Viewport Width",
            60.0,
        ),
        slice("Other", 40.0),
    ]);
    wide_top.legend_loc = Some(PieLegendLoc::Top);
    wide_top.slice_labels = SliceLabelMode::None;
    let narrow_top_vp = ChartViewport::new(pt(200.0), pt(180.0)).unwrap();
    let wide_top_out = render_pie(&wide_top, narrow_top_vp, &theme, &shaper).unwrap();
    assert!(
        wide_top_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision
                && d.message.contains("outside chart bounds")),
        "expected overly wide top legend to emit CHART_LABEL_COLLISION, got {:?}",
        wide_top_out.diagnostics
    );
}

#[test]
fn c10_scenario_7_donut_center_readout_alignment_styling_and_overflow_collision() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(340.0), pt(220.0)).unwrap();
    let slices = vec![slice("Americas", 60.0), slice("EMEA", 40.0)];

    // Both centerValue + centerLabel.
    let mut both = sample_donut(slices.clone());
    both.center_value = Some("$4.2B".to_owned());
    both.center_label = Some("Total AUM".to_owned());
    let both_out = render_donut(&both, vp, &theme, &shaper).unwrap();
    assert!(
        both_out.diagnostics.is_empty(),
        "expected clean center readout, got {:?}",
        both_out.diagnostics
    );
    let texts = collect_texts(&both_out.scene.primitives);
    let cv = texts.iter().find(|t| t.content == "$4.2B").unwrap();
    let cl = texts.iter().find(|t| t.content == "Total AUM").unwrap();
    assert_eq!(cv.anchor, ChartTextAnchor::Middle);
    assert_eq!(cl.anchor, ChartTextAnchor::Middle);
    assert_eq!(cv.position.x, cl.position.x);
    assert!(
        cv.position.y < cl.position.y,
        "centerValue sits above centerLabel"
    );
    assert!(cv.tnum, "centerValue must set tnum: true");
    assert!(!cl.tnum, "centerLabel must set tnum: false");
    assert_eq!(cv.color, theme.label_color);
    assert_eq!(cl.color, theme.muted_label_color);
    let cv_aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, cv));
    let cl_aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, cl));
    assert!(!cv_aabb.overlaps(cl_aabb));

    // centerValue alone and centerLabel alone each center at (cx, cy).
    let expected_cy = f64::from(both_out.scene.plot_box.y().get())
        + 0.5 * f64::from(both_out.scene.plot_box.height().get());
    let mut val_only = sample_donut(slices.clone());
    val_only.center_value = Some("$4.2B".to_owned());
    let val_out = render_donut(&val_only, vp, &theme, &shaper).unwrap();
    assert!(val_out.diagnostics.is_empty());
    let val_txt = collect_texts(&val_out.scene.primitives)
        .into_iter()
        .find(|t| t.content == "$4.2B")
        .unwrap();
    assert!((f64::from(val_txt.position.y.get()) - expected_cy).abs() < 0.1);

    let mut lbl_only = sample_donut(slices.clone());
    lbl_only.center_label = Some("Total AUM".to_owned());
    let lbl_out = render_donut(&lbl_only, vp, &theme, &shaper).unwrap();
    assert!(lbl_out.diagnostics.is_empty());
    let lbl_txt = collect_texts(&lbl_out.scene.primitives)
        .into_iter()
        .find(|t| t.content == "Total AUM")
        .unwrap();
    assert!((f64::from(lbl_txt.position.y.get()) - expected_cy).abs() < 0.1);
    assert_eq!(lbl_txt.color, theme.muted_label_color);

    // Overly wide center text inside small innerRadiusRatio (0.25) emits CHART_LABEL_COLLISION.
    let mut overflow = sample_donut(slices);
    overflow.inner_radius_ratio = Some(0.25);
    overflow.center_value = Some("$999,999,999.99M".to_owned());
    overflow.center_label = Some("Excessively Long Center Subtitle".to_owned());
    let ov_out = render_donut(&overflow, vp, &theme, &shaper).unwrap();
    assert!(
        ov_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision
                && d.message.contains("donut center")),
        "expected donut center overflow diagnostic, got {:?}",
        ov_out.diagnostics
    );
}

#[test]
fn c10_scenario_8_too_small_missing_glyph_parity_programmatic_errors_and_determinism() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // Unmapped Private Use Area glyphs in slice label (also used in legend) and donut center text.
    let mut donut = sample_donut(vec![slice("Alpha\u{E001}", 60.0), slice("Beta", 40.0)]);
    donut.center_value = Some("$10\u{E002}".to_owned());
    donut.center_label = Some("Sum\u{E003}".to_owned());
    donut.slice_labels = SliceLabelMode::NameAndPercent;
    donut.legend_loc = Some(PieLegendLoc::Right);

    let readable_vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let readable_out = render_donut(&donut, readable_vp, &theme, &shaper).unwrap();
    let readable_mg = readable_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("readable viewport must emit MISSING_GLYPH");
    assert!(readable_mg.message.contains("U+E001"));
    assert!(readable_mg.message.contains("U+E002"));
    assert!(readable_mg.message.contains("U+E003"));

    // 1. Failing minPlotSize viewport: emits CHART_TOO_SMALL + identical MISSING_GLYPH, empty primitives.
    let tiny_vp = ChartViewport::new(pt(70.0), pt(50.0)).unwrap();
    let tiny_out = render_donut(&donut, tiny_vp, &theme, &shaper).unwrap();
    assert!(tiny_out.scene.primitives.is_empty());
    assert!(
        tiny_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let tiny_mg = tiny_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("tiny viewport must preserve MISSING_GLYPH parity");
    assert_eq!(tiny_mg.message, readable_mg.message);

    // 2. Failing circle diameter floor via wide outside callouts on narrow readable plotBox.
    let mut wide_outside = sample_donut(vec![
        slice("VeryLongLeftHemisphereLabel\u{E001}", 50.0),
        slice("VeryLongRightHemisphereLabel", 50.0),
    ]);
    wide_outside.center_value = Some("$1\u{E002}".to_owned());
    wide_outside.center_label = Some("X\u{E003}".to_owned());
    wide_outside.slice_labels = SliceLabelMode::NameAndPercent;
    wide_outside.label_placement = SliceLabelPlacement::Outside;
    wide_outside.legend_loc = Some(PieLegendLoc::None);
    let narrow_vp = ChartViewport::new(pt(140.0), pt(120.0)).unwrap();
    let diam_out = render_donut(&wide_outside, narrow_vp, &theme, &shaper).unwrap();
    assert!(diam_out.scene.primitives.is_empty());
    assert!(
        diam_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall && d.message.contains("diameter")),
        "expected diameter floor CHART_TOO_SMALL, got {:?}",
        diam_out.diagnostics
    );
    let diam_mg = diam_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("diameter-floor CHART_TOO_SMALL must preserve MISSING_GLYPH parity");
    assert_eq!(diam_mg.message, readable_mg.message);

    // 3. Failing `right` legend height: emits CHART_TOO_SMALL + identical MISSING_GLYPH, empty primitives.
    let mut tall_legend_slices = vec![slice("Alpha\u{E001}", 20.0)];
    for i in 2..=12 {
        tall_legend_slices.push(slice(&format!("Category {i}"), 10.0));
    }
    let mut tall_right_donut = sample_donut(tall_legend_slices);
    tall_right_donut.center_value = Some("$10\u{E002}".to_owned());
    tall_right_donut.center_label = Some("Sum\u{E003}".to_owned());
    tall_right_donut.slice_labels = SliceLabelMode::None;
    tall_right_donut.legend_loc = Some(PieLegendLoc::Right);
    let short_wide_vp = ChartViewport::new(pt(360.0), pt(100.0)).unwrap();
    let right_tall_out = render_donut(&tall_right_donut, short_wide_vp, &theme, &shaper).unwrap();
    assert!(right_tall_out.scene.primitives.is_empty());
    assert!(
        right_tall_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall
                && d.message.contains("right legend height")),
        "expected right-legend CHART_TOO_SMALL, got {:?}",
        right_tall_out.diagnostics
    );
    let right_tall_mg = right_tall_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("right-legend CHART_TOO_SMALL must preserve MISSING_GLYPH parity");
    assert_eq!(right_tall_mg.message, readable_mg.message);

    // Determinism: repeated renders produce bit-for-bit identical ChartOutput.
    let repeat_a = render_donut(&donut, readable_vp, &theme, &shaper).unwrap();
    let repeat_b = render_donut(&donut, readable_vp, &theme, &shaper).unwrap();
    assert_eq!(repeat_a, repeat_b);

    // Programmatic validation errors fail fast via ChartError::InvalidInput.
    assert!(matches!(
        render_pie(&sample_pie(vec![]), readable_vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "slices",
            ..
        })
    ));
    assert!(matches!(
        render_pie(
            &sample_pie(vec![slice("Zero", 0.0)]),
            readable_vp,
            &theme,
            &shaper
        ),
        Err(ChartError::InvalidInput {
            field: "slices",
            ..
        })
    ));
    assert!(matches!(
        render_pie(
            &sample_pie(vec![slice("Neg", -1.0)]),
            readable_vp,
            &theme,
            &shaper
        ),
        Err(ChartError::InvalidInput {
            field: "slices",
            ..
        })
    ));
    assert!(matches!(
        render_pie(
            &sample_pie(vec![slice("A", 1e308), slice("B", 1e308)]),
            readable_vp,
            &theme,
            &shaper
        ),
        Err(ChartError::InvalidInput {
            field: "slices",
            ..
        })
    ));
    assert!(matches!(
        render_pie(
            &sample_pie(vec![slice("Big", 1e308), slice("Tiny", 1e-308)]),
            readable_vp,
            &theme,
            &shaper
        ),
        Err(ChartError::InvalidInput {
            field: "slices",
            ..
        })
    ));
    let mut bad_ratio = sample_donut(vec![slice("A", 1.0)]);
    bad_ratio.inner_radius_ratio = Some(0.1);
    assert!(matches!(
        render_donut(&bad_ratio, readable_vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "inner_radius_ratio",
            ..
        })
    ));
}

#[test]
fn c10_regression_auto_step2_spill_reserves_margin_and_too_small() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // (a) Readable donut where Step 2 spills wider labels to outside:
    // must reserve full outside margins and emit zero diagnostics (matching explicit `outside`).
    let mut donut = sample_donut(vec![
        slice("X", 2.0),
        slice("RightWideLabelHere", 15.0),
        slice("Bottom", 34.0),
        slice("LeftSliceLabel", 15.0),
        slice("TopLeft", 34.0),
    ]);
    donut.inner_radius_ratio = Some(0.45);
    donut.slice_labels = SliceLabelMode::NameAndPercent;
    donut.label_placement = SliceLabelPlacement::Auto;
    donut.legend_loc = Some(PieLegendLoc::None);

    let donut_vp = ChartViewport::new(pt(280.0), pt(280.0)).unwrap();
    let donut_out = render_donut(&donut, donut_vp, &theme, &shaper).unwrap();
    assert!(
        donut_out.diagnostics.is_empty(),
        "readable donut with Auto Step 2 spill must emit zero diagnostics, got {:?}",
        donut_out.diagnostics
    );
    let vp_aabb = Aabb::from_viewport(donut_vp);
    for txt in collect_texts(&donut_out.scene.primitives) {
        let box_aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, txt));
        assert!(
            !box_aabb.exceeds(vp_aabb),
            "label `{}` exited viewport bounds: {box_aabb:?}",
            txt.content
        );
    }

    // (b) Tight pie viewport where Step 2 spills and full outside reservation drops diameter
    // below `min_diameter`: must emit CHART_TOO_SMALL (empty primitives), not OOB collision.
    let mut tight_pie = sample_pie(vec![
        slice("X", 2.0),
        slice("RightWideLabelHere", 15.0),
        slice("Bottom", 34.0),
        slice("LeftSliceLabel", 15.0),
        slice("TopLeft", 34.0),
    ]);
    tight_pie.slice_labels = SliceLabelMode::NameAndPercent;
    tight_pie.label_placement = SliceLabelPlacement::Auto;
    tight_pie.legend_loc = Some(PieLegendLoc::None);

    let tight_vp = ChartViewport::new(pt(200.0), pt(200.0)).unwrap();
    let tight_out = render_pie(&tight_pie, tight_vp, &theme, &shaper).unwrap();
    assert!(
        tight_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall && d.message.contains("diameter")),
        "tight pie with Step 2 spill below diameter floor must emit CHART_TOO_SMALL, got {:?}",
        tight_out.diagnostics
    );
    assert!(
        !tight_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision),
        "must not emit spurious CHART_LABEL_COLLISION instead of CHART_TOO_SMALL, got {:?}",
        tight_out.diagnostics
    );
    assert!(tight_out.scene.primitives.is_empty());
    assert_eq!(tight_out.scene.polar, None);
    assert_eq!(tight_out.scene.legend, None);
}

#[test]
fn polar_telemetry_scenario_1_and_2_stats_constructors_and_scene_polar_invariants() {
    // Scenario 1: Public re-exported constructor validation & accessors.
    assert!(matches!(
        ChartSliceLabelStats::new(0, 0),
        Err(ChartError::InvalidInput {
            field: "slice_labels",
            ..
        })
    ));
    assert!(matches!(
        ChartSliceLabelStats::new(usize::MAX, 1),
        Err(ChartError::InvalidInput {
            field: "slice_labels",
            ..
        })
    ));
    assert!(matches!(
        ChartPolarStats::new(Pt::ZERO, None),
        Err(ChartError::Geometry(GeometryError {
            field: "radius",
            kind: GeometryErrorKind::NonPositive,
            ..
        }))
    ));
    assert!(matches!(
        ChartPolarStats::new(pt(-2.0), Some(ChartSliceLabelStats::new(1, 0).unwrap())),
        Err(ChartError::Geometry(GeometryError {
            field: "radius",
            kind: GeometryErrorKind::NonPositive,
            ..
        }))
    ));
    let sample_stats = ChartSliceLabelStats::new(2, 1).unwrap();
    assert_eq!(sample_stats.inside(), 2);
    assert_eq!(sample_stats.outside(), 1);
    assert_eq!(sample_stats.total(), 3);
    let sample_polar = ChartPolarStats::new(pt(55.0), Some(sample_stats)).unwrap();
    assert_eq!(sample_polar.radius(), pt(55.0));
    assert_eq!(sample_polar.slice_labels(), Some(sample_stats));

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // Scenario 2(a): All-inside labels -> polar.radius matches wedge outer radius, slice_labels == 4in/0out.
    let all_in_pie = sample_pie(vec![
        slice("Equities", 40.0),
        slice("Bonds", 25.0),
        slice("Credit", 20.0),
        slice("Cash", 15.0),
    ]);
    let all_in_out = render_pie(&all_in_pie, vp, &theme, &shaper).unwrap();
    assert!(all_in_out.diagnostics.is_empty());
    let all_in_polar = all_in_out.scene.polar.expect("rendered pie sets polar");
    assert!(all_in_polar.radius().is_positive());
    assert_eq!(
        all_in_polar.slice_labels(),
        Some(ChartSliceLabelStats::new(4, 0).unwrap())
    );
    let wedges = collect_filled_paths(&all_in_out.scene.primitives);
    let (PathCommand::MoveTo(c_pt), PathCommand::LineTo(top_pt)) = (wedges[0].0[0], wedges[0].0[1])
    else {
        panic!("expected MoveTo + LineTo on pie wedge 0");
    };
    let expected_r = f64::from(c_pt.y.get()) - f64::from(top_pt.y.get());
    assert!(
        (f64::from(all_in_polar.radius().get()) - expected_r).abs() < 1e-3,
        "polar.radius ({}) must match rendered outer radius ({expected_r})",
        all_in_polar.radius().get()
    );

    // Scenario 2(b): Mixed inside/outside `auto` labels -> inside > 0, outside > 0, sum == slices.len().
    let mut mixed_pie = sample_pie(vec![
        slice("Enterprise", 50.0),
        slice("Mid-Market", 35.0),
        slice("SMB", 5.0),
        slice("Direct", 4.0),
        slice("Partner", 3.5),
        slice("Other", 2.5),
    ]);
    mixed_pie.slice_labels = SliceLabelMode::Percent;
    mixed_pie.label_placement = SliceLabelPlacement::Auto;
    let mixed_out = render_pie(&mixed_pie, vp, &theme, &shaper).unwrap();
    assert!(mixed_out.diagnostics.is_empty());
    let mixed_stats = mixed_out
        .scene
        .polar
        .expect("mixed auto pie sets polar")
        .slice_labels()
        .expect("Percent mode populates slice_labels");
    assert!(mixed_stats.inside() >= 2);
    assert!(mixed_stats.outside() >= 2);
    assert_eq!(mixed_stats.total(), 6);
    assert_eq!(
        collect_leader_paths(&mixed_out.scene.primitives).len(),
        mixed_stats.outside()
    );

    // Scenario 2(c): All-outside labels -> 0in/Nout.
    let mut all_out_donut = sample_donut(vec![
        slice("North America", 45.0),
        slice("EMEA", 30.0),
        slice("APAC", 25.0),
    ]);
    all_out_donut.slice_labels = SliceLabelMode::NameAndPercent;
    all_out_donut.label_placement = SliceLabelPlacement::Outside;
    let all_out_res = render_donut(&all_out_donut, vp, &theme, &shaper).unwrap();
    assert!(all_out_res.diagnostics.is_empty());
    let all_out_polar = all_out_res.scene.polar.expect("rendered donut sets polar");
    assert!(all_out_polar.radius().is_positive());
    assert_eq!(
        all_out_polar.slice_labels(),
        Some(ChartSliceLabelStats::new(0, 3).unwrap())
    );

    // Scenario 2(d): `sliceLabels: "none"` -> polar is Some with slice_labels == None.
    let mut none_donut = sample_donut(vec![slice("Core", 65.0), slice("Growth", 35.0)]);
    none_donut.slice_labels = SliceLabelMode::None;
    let none_out = render_donut(&none_donut, vp, &theme, &shaper).unwrap();
    assert!(none_out.diagnostics.is_empty());
    let none_polar = none_out.scene.polar.expect("none-label donut sets polar");
    assert!(none_polar.radius().is_positive());
    assert_eq!(none_polar.slice_labels(), None);

    // Scenario 2(e): `labelPlacement: "inside"` overflow (`CHART_LABEL_COLLISION`) and `MISSING_GLYPH`
    // both keep `polar: Some(...)` because the polar body rendered.
    let mut inside_ov = sample_pie(vec![slice("Major", 97.0), slice("Tiny", 3.0)]);
    inside_ov.label_placement = SliceLabelPlacement::Inside;
    inside_ov.legend_loc = Some(PieLegendLoc::None);
    let inside_ov_out = render_pie(&inside_ov, vp, &theme, &shaper).unwrap();
    assert!(
        inside_ov_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision)
    );
    assert_eq!(
        inside_ov_out
            .scene
            .polar
            .expect("rendered colliding pie still populates polar")
            .slice_labels(),
        Some(ChartSliceLabelStats::new(2, 0).unwrap())
    );

    let mut missing_glyph_pie = sample_pie(vec![slice("Alpha\u{E001}", 60.0), slice("Beta", 40.0)]);
    missing_glyph_pie.slice_labels = SliceLabelMode::NameAndPercent;
    let mg_out = render_pie(&missing_glyph_pie, vp, &theme, &shaper).unwrap();
    assert!(
        mg_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph)
    );
    let mg_polar = mg_out
        .scene
        .polar
        .expect("rendered pie with MISSING_GLYPH still populates polar");
    assert!(mg_polar.radius().is_positive());
    assert_eq!(mg_polar.slice_labels().unwrap().total(), 2);

    // Scenario 2(f): All three CHART_TOO_SMALL paths produce `polar: None`.
    // (i) Tiny viewport
    let tiny_vp = ChartViewport::new(pt(70.0), pt(50.0)).unwrap();
    let tiny_out = render_pie(&all_in_pie, tiny_vp, &theme, &shaper).unwrap();
    assert!(
        tiny_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert_eq!(tiny_out.scene.polar, None);

    // (ii) Diameter floor via wide outside labels
    let mut wide_outside = sample_donut(vec![
        slice("VeryLongLeftHemisphereLabel", 50.0),
        slice("VeryLongRightHemisphereLabel", 50.0),
    ]);
    wide_outside.slice_labels = SliceLabelMode::NameAndPercent;
    wide_outside.label_placement = SliceLabelPlacement::Outside;
    wide_outside.legend_loc = Some(PieLegendLoc::None);
    let diam_out = render_donut(
        &wide_outside,
        ChartViewport::new(pt(140.0), pt(120.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        diam_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall && d.message.contains("diameter"))
    );
    assert_eq!(diam_out.scene.polar, None);

    // (iii) Tall right legend exceeding viewport height
    let many_slices: Vec<PieSliceInput> = (1..=12)
        .map(|i| slice(&format!("Category {i}"), 10.0))
        .collect();
    let mut tall_right = sample_pie(many_slices);
    tall_right.legend_loc = Some(PieLegendLoc::Right);
    tall_right.slice_labels = SliceLabelMode::None;
    let tall_out = render_pie(
        &tall_right,
        ChartViewport::new(pt(360.0), pt(100.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        tall_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall
                && d.message.contains("right legend height"))
    );
    assert_eq!(tall_out.scene.polar, None);
}

#[test]
fn polar_monotonic_scenario_3_donut_orientation_bias_promotes_all_four_outside() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 4-slice donut mirroring Meridian Grid Exhibit 10 where slice 0 (`178`, 2:30 o'clock) fails
    // inside fit horizontally while smaller slice 1 (`91`, 6:00 o'clock) fits geometrically inside
    // the ring. Monotonic `auto` promotion must push all 4 slices outside (`0in/4out`).
    let mut spec = sample_donut(vec![
        slice("Storage (LFP)", 178.0),
        slice("Power", 91.0),
        slice("GridOS Software", 120.0),
        slice("Lifecycle O&M", 43.0),
    ]);
    spec.inner_radius_ratio = Some(0.58);
    spec.center_value = Some("$432M".to_owned());
    spec.center_label = Some("FY26E Gross Profit".to_owned());
    spec.percent_fmt = Some(ValueFormatSpec::parse("{:.1%}").unwrap());
    spec.slice_labels = SliceLabelMode::NameAndPercent;
    spec.label_placement = SliceLabelPlacement::Auto;
    spec.legend_loc = Some(PieLegendLoc::None);

    let vp = ChartViewport::new(pt(420.0), pt(260.0)).unwrap();
    let out = render_donut(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics on monotonic auto donut, got {:?}",
        out.diagnostics
    );
    let polar = out.scene.polar.expect("rendered donut sets polar");
    assert!(polar.radius().is_positive());
    assert_eq!(
        polar.slice_labels(),
        Some(ChartSliceLabelStats::new(0, 4).unwrap()),
        "when largest slice (178) fails inside fit, all 4 slices must promote outside"
    );
    assert_eq!(
        collect_leader_paths(&out.scene.primitives).len(),
        4,
        "expected 4 outside leader paths"
    );

    let vp_aabb = Aabb::from_viewport(vp);
    for txt in collect_texts(&out.scene.primitives) {
        let box_aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, txt));
        assert!(
            !box_aabb.exceeds(vp_aabb),
            "label `{}` exited viewport bounds: {box_aabb:?}",
            txt.content
        );
    }
}

#[test]
fn polar_monotonic_scenario_4_preserves_large_inside_split_and_equal_share_symmetry() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // (a) Mixed pie with large slices (50, 35) and small tail slices (5, 4, 3.5, 2.5):
    // preserves large-inside / tail-outside split and strict monotonicity by value.
    let mixed_slices = vec![
        slice("Enterprise", 50.0),
        slice("Mid-Market", 35.0),
        slice("SMB", 5.0),
        slice("Direct", 4.0),
        slice("Partner", 3.5),
        slice("Other", 2.5),
    ];
    let mut mixed_spec = sample_pie(mixed_slices);
    mixed_spec.slice_labels = SliceLabelMode::Percent;
    mixed_spec.label_placement = SliceLabelPlacement::Auto;
    mixed_spec.legend_loc = Some(PieLegendLoc::Right);

    let mixed_out = render_pie(&mixed_spec, vp, &theme, &shaper).unwrap();
    assert!(
        mixed_out.diagnostics.is_empty(),
        "expected zero diagnostics on mixed pie, got {:?}",
        mixed_out.diagnostics
    );
    let mixed_stats = mixed_out
        .scene
        .polar
        .expect("mixed pie sets polar")
        .slice_labels()
        .expect("Percent mode sets slice_labels");
    assert!(
        mixed_stats.inside() >= 2 && mixed_stats.outside() >= 2 && mixed_stats.total() == 6,
        "expected large slices inside and tail slices outside, got {mixed_stats:?}"
    );
    // Use {:.1%} so every slice label text maps 1:1 back to its exact slice value and verify
    // strict monotonicity directly from emitted slice text anchors (Middle = inside, Start/End = outside).
    let mut mixed_exact = mixed_spec;
    mixed_exact.percent_fmt = Some(ValueFormatSpec::parse("{:.1%}").unwrap());
    let exact_out = render_pie(&mixed_exact, vp, &theme, &shaper).unwrap();
    assert!(exact_out.diagnostics.is_empty());
    let exact_stats = exact_out
        .scene
        .polar
        .expect("exact mixed pie sets polar")
        .slice_labels()
        .unwrap();
    assert!(exact_stats.inside() >= 2 && exact_stats.outside() >= 2 && exact_stats.total() == 6);
    let exact_texts = collect_texts(&exact_out.scene.primitives);
    let label_values = [
        ("50.0%", 50.0_f64),
        ("35.0%", 35.0_f64),
        ("5.0%", 5.0_f64),
        ("4.0%", 4.0_f64),
        ("3.5%", 3.5_f64),
        ("2.5%", 2.5_f64),
    ];
    let mut min_inside = f64::INFINITY;
    let mut max_outside = f64::NEG_INFINITY;
    for (text, val) in label_values {
        let t = exact_texts
            .iter()
            .find(|t| t.content == text)
            .unwrap_or_else(|| panic!("missing slice label `{text}`"));
        if t.anchor == ChartTextAnchor::Middle {
            min_inside = min_inside.min(val);
        } else {
            max_outside = max_outside.max(val);
        }
    }
    assert!(
        min_inside > max_outside,
        "inside slice values (min={min_inside}) must be strictly greater than outside slice values (max={max_outside})"
    );

    // (b) Equal-share symmetry: `[50, 25 (long label failing inside), 25 (short label fitting inside)]`.
    // First confirm via `Inside` that the short `25` slice fits geometrically when its peer also fits.
    let mut control_inside = sample_pie(vec![
        slice("Core", 50.0),
        slice("Alt", 25.0),
        slice("Ops", 25.0),
    ]);
    control_inside.slice_labels = SliceLabelMode::NameAndPercent;
    control_inside.label_placement = SliceLabelPlacement::Inside;
    control_inside.legend_loc = Some(PieLegendLoc::None);
    let control_out = render_pie(&control_inside, vp, &theme, &shaper).unwrap();
    assert!(
        control_out.diagnostics.is_empty(),
        "control check: `Ops 25%` must geometrically fit inside its 25% quadrant, got {:?}",
        control_out.diagnostics
    );

    // Now make the first `25` slice fail inside fit with a long name; BOTH `25` slices must promote
    // outside while `50` stays inside (`1in/2out`, zero diagnostics).
    let mut equal_share = sample_pie(vec![
        slice("Core", 50.0),
        slice("VeryLongEnterprisePlatformSegment", 25.0),
        slice("Ops", 25.0),
    ]);
    equal_share.slice_labels = SliceLabelMode::NameAndPercent;
    equal_share.label_placement = SliceLabelPlacement::Auto;
    equal_share.legend_loc = Some(PieLegendLoc::None);
    let eq_out = render_pie(&equal_share, vp, &theme, &shaper).unwrap();
    assert!(
        eq_out.diagnostics.is_empty(),
        "expected zero diagnostics on equal-share pie, got {:?}",
        eq_out.diagnostics
    );
    assert_eq!(
        eq_out
            .scene
            .polar
            .expect("equal-share pie sets polar")
            .slice_labels(),
        Some(ChartSliceLabelStats::new(1, 2).unwrap()),
        "both 25% slices must promote outside while strictly larger 50% stays inside"
    );
    assert_eq!(collect_leader_paths(&eq_out.scene.primitives).len(), 2);

    let eq_texts = collect_texts(&eq_out.scene.primitives);
    let core_txt = eq_texts.iter().find(|t| t.content == "Core 50%").unwrap();
    let long_txt = eq_texts
        .iter()
        .find(|t| t.content == "VeryLongEnterprisePlatformSegment 25%")
        .unwrap();
    let ops_txt = eq_texts.iter().find(|t| t.content == "Ops 25%").unwrap();
    assert_eq!(core_txt.anchor, ChartTextAnchor::Middle);
    assert_ne!(long_txt.anchor, ChartTextAnchor::Middle);
    assert_ne!(ops_txt.anchor, ChartTextAnchor::Middle);
}

#[test]
fn polar_monotonic_scenario_5_step1_step2_cascade_margin_reservation_and_too_small() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // Construct a 4-slice pie where:
    // - Slice 0 (`2.0`, right hemisphere near 12:00) has a wide label that fails Step 0 alone.
    // - Slice 1 (`18.0`, right hemisphere) fits inside the unshrunk Step 0 circle, but fails
    //   after Step 1 reserves horizontal space for Slice 0.
    // - Slice 2 (`62.0`, bottom/left) stays large.
    // - Slice 3 (`18.0`, left hemisphere, short label `"LP"`) fits inside Step 1's shrunk circle
    //   geometrically, so ONLY monotonic promotion (`18.0 <= 18.0`) adds it outside on the left
    //   hemisphere—forcing Step 2 to reserve left-side callout width.
    let cascade_slices = vec![
        slice("RightStepZeroWideTriggerLabel", 2.0),
        slice("MidRight", 18.0),
        slice("Core", 62.0),
        slice("LP", 18.0),
    ];

    // Confirm Step 0 control: when Slice 0 is omitted (so full circle radius applies), the 18%
    // slices (`MidRight` and `LP`) fit inside with zero outside leaders.
    let readable_vp = ChartViewport::new(pt(310.0), pt(240.0)).unwrap();
    let mut step0_control = sample_pie(vec![
        slice("MidRight", 20.0),
        slice("Core", 62.0),
        slice("LP", 18.0),
    ]);
    step0_control.slice_labels = SliceLabelMode::NameAndPercent;
    step0_control.label_placement = SliceLabelPlacement::Inside;
    step0_control.legend_loc = Some(PieLegendLoc::None);
    let step0_ctrl_out = render_pie(&step0_control, readable_vp, &theme, &shaper).unwrap();
    assert!(
        step0_ctrl_out.diagnostics.is_empty(),
        "step-0 control must fit MidRight and LP inside full circle, got {:?}",
        step0_ctrl_out.diagnostics
    );

    // (a) Readable viewport: Step 1 shrink spills `MidRight`, monotonic promotion
    // pushes equal-share `LP` outside on the left hemisphere, and Step 2 reserves full margins
    // with zero diagnostics and strict viewport containment.
    let mut cascade_spec = sample_pie(cascade_slices);
    cascade_spec.slice_labels = SliceLabelMode::NameAndPercent;
    cascade_spec.label_placement = SliceLabelPlacement::Auto;
    cascade_spec.legend_loc = Some(PieLegendLoc::None);

    let readable_out = render_pie(&cascade_spec, readable_vp, &theme, &shaper).unwrap();
    assert!(
        readable_out.diagnostics.is_empty(),
        "readable monotonic cascade must emit zero diagnostics, got {:?}",
        readable_out.diagnostics
    );
    let readable_polar = readable_out
        .scene
        .polar
        .expect("readable cascade populates polar");
    assert!(readable_polar.radius().is_positive());
    let readable_stats = readable_polar.slice_labels().unwrap();
    assert_eq!(readable_stats.total(), 4);
    assert!(
        readable_stats.outside() >= 3,
        "expected monotonic cascade to place trigger + both 18% slices outside, got {readable_stats:?}"
    );
    assert_eq!(
        collect_leader_paths(&readable_out.scene.primitives).len(),
        readable_stats.outside()
    );
    let readable_texts = collect_texts(&readable_out.scene.primitives);
    let lp_txt = readable_texts
        .iter()
        .find(|t| t.content == "LP 18%")
        .expect("expected LP 18% label");
    assert_eq!(
        lp_txt.anchor,
        ChartTextAnchor::End,
        "monotonically promoted left-hemisphere LP must be placed outside (End-anchored)"
    );
    let vp_aabb = Aabb::from_viewport(readable_vp);
    for txt in &readable_texts {
        let box_aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, txt));
        assert!(
            !box_aabb.exceeds(vp_aabb),
            "cascade label `{}` exited viewport bounds: {box_aabb:?}",
            txt.content
        );
    }

    // (b) Tight viewport: Step 1 still clears `min_diameter` and fits `LP` geometrically—verified
    // by raising `LP` above `MidRight` (`20.0 > 18.0`, disabling monotonic promotion) so the same
    // viewport renders cleanly (`2in/2out`). With equal-share `LP` (`18.0 <= 18.0`), Step 1
    // monotonic promotion adds left-hemisphere reservation and drops diameter below `min_diameter`
    // -> emits CHART_TOO_SMALL (not OOB CHART_LABEL_COLLISION), empty primitives, and `polar == None`.
    let tight_vp = ChartViewport::new(pt(220.0), pt(220.0)).unwrap();
    let mut no_promo_tight = sample_pie(vec![
        slice("RightStepZeroWideTriggerLabel", 2.0),
        slice("MidRight", 18.0),
        slice("Core", 60.0),
        slice("LP", 20.0),
    ]);
    no_promo_tight.slice_labels = SliceLabelMode::NameAndPercent;
    no_promo_tight.label_placement = SliceLabelPlacement::Auto;
    no_promo_tight.legend_loc = Some(PieLegendLoc::None);
    let no_promo_out = render_pie(&no_promo_tight, tight_vp, &theme, &shaper).unwrap();
    assert!(
        no_promo_out.diagnostics.is_empty(),
        "control: without monotonic promotion, LP fits geometrically at tight_vp (got {:?})",
        no_promo_out.diagnostics
    );
    assert_eq!(
        no_promo_out
            .scene
            .polar
            .expect("control tight pie populates polar")
            .slice_labels(),
        Some(ChartSliceLabelStats::new(2, 2).unwrap())
    );

    let tight_out = render_pie(&cascade_spec, tight_vp, &theme, &shaper).unwrap();
    assert!(
        tight_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall && d.message.contains("diameter")),
        "tight monotonic cascade below diameter floor must emit CHART_TOO_SMALL, got {:?}",
        tight_out.diagnostics
    );
    assert!(
        !tight_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision),
        "tight monotonic cascade must not emit spurious OOB CHART_LABEL_COLLISION, got {:?}",
        tight_out.diagnostics
    );
    assert!(tight_out.scene.primitives.is_empty());
    assert_eq!(tight_out.scene.polar, None);
    assert_eq!(tight_out.scene.legend, None);
}

#[test]
fn telemetry_polar_legend_stats_and_named_collision_culprits() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();

    // 1. External legend stats match resolved loc and row count; None omits scene.legend.
    let mut pie = sample_pie(vec![
        slice("Equities", 55.0),
        slice("Bonds", 30.0),
        slice("Cash", 15.0),
    ]);
    pie.legend_loc = Some(PieLegendLoc::Right);
    let out_right = render_pie(&pie, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_right.scene.legend,
        Some(ChartLegendStats::External {
            loc: ChartExternalLegendLoc::Right,
            rows: NonZeroUsize::new(3).unwrap(),
        })
    );
    pie.legend_loc = Some(PieLegendLoc::None);
    let out_none = render_pie(&pie, vp, &theme, &shaper).unwrap();
    assert_eq!(out_none.scene.legend, None);

    // 2. Inside slice overflow & donut center overflow include exact quoted culprit labels.
    let mut inside_ov = sample_pie(vec![slice("Major", 97.0), slice("Tiny", 3.0)]);
    inside_ov.slice_labels = SliceLabelMode::Percent;
    inside_ov.label_placement = SliceLabelPlacement::Inside;
    inside_ov.legend_loc = Some(PieLegendLoc::None);
    let out_inside = render_pie(&inside_ov, vp, &theme, &shaper).unwrap();
    let inside_diag = out_inside
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected inside slice overflow collision");
    assert!(
        inside_diag
            .message
            .contains("1 inside slice label overflowing wedge [\"3%\"]"),
        "expected quoted slice culprit, got: {}",
        inside_diag.message
    );

    let donut_center_ov = DonutInput {
        slices: vec![slice("A", 60.0), slice("B", 40.0)],
        inner_radius_ratio: Some(0.25),
        center_value: Some("$999,999,999,999.00".to_owned()),
        center_label: Some("Consolidated Total Enterprise Value".to_owned()),
        value_fmt: None,
        percent_fmt: None,
        slice_labels: SliceLabelMode::None,
        label_placement: SliceLabelPlacement::Auto,
        legend_loc: Some(PieLegendLoc::None),
        legend_ncol: None,
    };
    let out_center = render_donut(
        &donut_center_ov,
        ChartViewport::new(pt(180.0), pt(140.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let center_diag = out_center
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected donut center overflow collision");
    assert!(
        center_diag
            .message
            .contains("donut center lines overflowing inner radius [\"$999,999,999,999.00\""),
        "expected quoted center culprits, got: {}",
        center_diag.message
    );

    // 3. Overflowing external polar legend entry reports its quoted entry label.
    let mut leg_ov = sample_pie(vec![
        slice(
            "Extremely Wide Polar Legend Series Label Exceeding Viewport",
            60.0,
        ),
        slice("Other", 40.0),
    ]);
    leg_ov.slice_labels = SliceLabelMode::None;
    leg_ov.legend_loc = Some(PieLegendLoc::Bottom);
    leg_ov.legend_ncol = Some(NonZeroUsize::new(1).unwrap());
    let out_leg = render_pie(
        &leg_ov,
        ChartViewport::new(pt(150.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let leg_diag = out_leg
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected overflowing polar legend diagnostic");
    assert!(
        leg_diag
            .message
            .contains("1 legend entry outside chart bounds [\"Extremely Wide Polar Leg...\"]"),
        "expected quoted legend culprit, got: {}",
        leg_diag.message
    );
}

#[test]
fn phase2_scenario_5_polar_unrepresentable_sweep_rejection_and_valid_arc_invariants() {
    use std::f64::consts::TAU;

    use crate::charts::polar::{
        PolarSliceAccum, PolarSliceAccumError, PolarSliceAccumErrorKind, accumulate_polar_slices,
    };
    use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(240.0)).unwrap();

    // 1. Empty input returns empty `PolarSliceAccum`.
    assert_eq!(
        accumulate_polar_slices(&[]),
        Ok(PolarSliceAccum {
            shares: Vec::new(),
            angles_cw: Vec::new(),
        })
    );

    // 2. Unrepresentable sweeps fail fast with exact offending `slice_idx` in `accumulate_polar_slices`,
    //    `render_pie`, and `render_donut`.
    let invalid_cases: &[(&[f64], usize)] = &[
        (&[1e17, 1.0], 1),
        (&[1.0, 1e17], 0),
        (&[1e16, 1.0], 1),
        (&[5e15, 5e15, 1.0], 2),
        (&[1e13, 1.0], 1),
        (&[1e-11, 1.591_579_008_406_408_3e-13, 1.0], 1),
    ];

    for &(values, expected_idx) in invalid_cases {
        assert_eq!(
            accumulate_polar_slices(values),
            Err(PolarSliceAccumError {
                slice_idx: expected_idx,
                kind: PolarSliceAccumErrorKind::SweepUnderflow,
            }),
            "expected SweepUnderflow at idx={expected_idx} for {values:?}"
        );

        let slices: Vec<PieSliceInput> = values
            .iter()
            .enumerate()
            .map(|(i, &v)| slice(&format!("S{i}"), v))
            .collect();
        let mut pie = sample_pie(slices.clone());
        pie.slice_labels = SliceLabelMode::None;
        pie.legend_loc = Some(PieLegendLoc::None);
        let pie_err = render_pie(&pie, vp, &theme, &shaper).unwrap_err();
        assert!(
            matches!(
                &pie_err,
                ChartError::InvalidInput { field: "slices", message }
                    if message.contains(&format!("slices[{expected_idx}]"))
            ),
            "unexpected render_pie error for {values:?}: {pie_err:?}"
        );

        let donut = DonutInput {
            slices,
            inner_radius_ratio: Some(0.58),
            center_value: None,
            center_label: None,
            value_fmt: None,
            percent_fmt: None,
            slice_labels: SliceLabelMode::None,
            label_placement: SliceLabelPlacement::Auto,
            legend_loc: Some(PieLegendLoc::None),
            legend_ncol: None,
        };
        let donut_err = render_donut(&donut, vp, &theme, &shaper).unwrap_err();
        assert!(
            matches!(
                &donut_err,
                ChartError::InvalidInput { field: "slices", message }
                    if message.contains(&format!("slices[{expected_idx}]"))
            ),
            "unexpected render_donut error for {values:?}: {donut_err:?}"
        );
    }

    // 3. Valid extreme ratios and N small equal slices succeed with exact seam parity and >= 1
    //    `CubicTo` arc segment per wedge on pie and >= 1 outer + >= 1 inner `CubicTo` on donut.
    let valid_cases: Vec<Vec<f64>> = vec![
        vec![1e12, 1.0],
        vec![1.0, 1e12],
        vec![1e-308, 1e-308],
        vec![5e-324, 5e-324],
        vec![1e-300; 16],
    ];

    fn slice_paths(primitives: &[ChartPrimitive]) -> Vec<&[PathCommand]> {
        let mut out = Vec::new();
        for prim in primitives {
            if let ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Slice { .. },
                        part: ChartPart::Shape,
                        ..
                    },
                children,
            } = prim
                && let Some(ChartPrimitive::Path { commands, .. }) = children.first()
            {
                out.push(commands.as_slice());
            }
        }
        out
    }

    for values in valid_cases {
        let accum = accumulate_polar_slices(&values).unwrap();
        assert_eq!(accum.angles_cw.first().map(|a| a.0), Some(0.0));
        assert_eq!(accum.angles_cw.last().map(|a| a.1), Some(TAU));
        for pair in accum.angles_cw.windows(2) {
            assert_eq!(
                pair[0].1.to_bits(),
                pair[1].0.to_bits(),
                "adjacent seam angles must be bit-identical"
            );
        }

        let slices: Vec<PieSliceInput> = values
            .iter()
            .enumerate()
            .map(|(i, &v)| slice(&format!("S{i}"), v))
            .collect();
        let mut pie = sample_pie(slices.clone());
        pie.slice_labels = SliceLabelMode::None;
        pie.legend_loc = Some(PieLegendLoc::None);
        let pie_out = render_pie(&pie, vp, &theme, &shaper).unwrap();
        assert!(pie_out.diagnostics.is_empty(), "{:?}", pie_out.diagnostics);
        let pie_wedges = slice_paths(&pie_out.scene.primitives);
        assert_eq!(pie_wedges.len(), values.len());
        for (idx, cmds) in pie_wedges.iter().enumerate() {
            let cubic_count = cmds
                .iter()
                .filter(|c| matches!(c, PathCommand::CubicTo { .. }))
                .count();
            assert!(
                cubic_count >= 1,
                "pie slice {idx} for {values:?} emitted degenerate 0-CubicTo spike: {cmds:?}"
            );
        }

        let donut = DonutInput {
            slices,
            inner_radius_ratio: Some(0.58),
            center_value: None,
            center_label: None,
            value_fmt: None,
            percent_fmt: None,
            slice_labels: SliceLabelMode::None,
            label_placement: SliceLabelPlacement::Auto,
            legend_loc: Some(PieLegendLoc::None),
            legend_ncol: None,
        };
        let donut_out = render_donut(&donut, vp, &theme, &shaper).unwrap();
        assert!(
            donut_out.diagnostics.is_empty(),
            "{:?}",
            donut_out.diagnostics
        );
        let donut_wedges = slice_paths(&donut_out.scene.primitives);
        assert_eq!(donut_wedges.len(), values.len());
        for (idx, cmds) in donut_wedges.iter().enumerate() {
            let line_pos = cmds
                .iter()
                .position(|c| matches!(c, PathCommand::LineTo(_)))
                .expect("donut wedge must contain inner LineTo");
            let outer_cubics = cmds[..line_pos]
                .iter()
                .filter(|c| matches!(c, PathCommand::CubicTo { .. }))
                .count();
            let inner_cubics = cmds[line_pos + 1..]
                .iter()
                .filter(|c| matches!(c, PathCommand::CubicTo { .. }))
                .count();
            assert!(
                outer_cubics >= 1 && inner_cubics >= 1,
                "donut slice {idx} for {values:?} missing outer/inner CubicTo arcs: {cmds:?}"
            );
        }
    }
}
