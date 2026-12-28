//! Comprehensive unit tests for the `growthArrow` overlay mark (Scenarios 3–11).

use crate::charts::marks::{
    Aabb, BandMark, BandSpan, CalloutMark, ChartMark, GrowthArrowMark, GrowthArrowPrimaryLabels,
    LineOverlayAxis, LineOverlayMark, PointMarkerMark, ReferenceLineMark, Segment2D,
    apply_growth_arrow_frame_pads, collect_mark_legend_entries, segment_interior_overlap_length,
    segments_intersect,
};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartOutput, ChartPrimitive, ChartText, ChartViewport, PathCommand,
    TextBoxMetrics, chart_text_aabb,
};
use crate::charts::tests::{bundled_latin_fonts, pt, rgb, sample_theme};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport, resolve_legible_label_color};
use crate::charts::{
    BarSeriesInput, BridgeStepKind, CartesianFrameSpec, ChartLegendLoc, ChartOrientation,
    EndLabelMode, FootballFieldInput, FootballFieldMode, FootballFieldRangeInput, GroupedBarsInput,
    GroupedHorizontalBarsInput, HorizontalBarsInput, LineGapMode, LineSeriesInput,
    MarkLabelPlacement, MultiScenarioLinesInput, SeriesMarker, StackedTimelineBarsInput,
    TimelineBarsInput, ValueDomainMode, VarianceBridgeInput, VarianceBridgeStepInput,
    render_football_field, render_grouped_bars, render_grouped_horizontal_bars,
    render_horizontal_bars, render_multi_scenario_lines, render_stacked_timeline_bars,
    render_timeline_bars, render_variance_bridge,
};
use crate::diagnostic::DiagnosticCode;
use crate::geometry::{Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{FontMeasurer, TextMeasureStyle, TextShaper};

const TIP_GAP_REGULAR_PT: f64 = 4.5;
const TIP_GAP_COMPACT_PT: f64 = 3.75;
const CLEARANCE_EPS_PT: f64 = 0.05;

fn arrow(
    start_index: usize,
    end_index: usize,
    start_value: f64,
    end_value: f64,
    label: &str,
    color: Option<Rgba>,
) -> ChartMark {
    ChartMark::GrowthArrow(GrowthArrowMark {
        start_index,
        end_index,
        start_series_index: None,
        end_series_index: None,
        start_value,
        end_value,
        label: label.to_owned(),
        color,
        style: crate::spec::GrowthArrowStyle::Pill,
    })
}

fn timeline_spec(
    categories: &[&str],
    values: Vec<f64>,
    show_values: bool,
    y_lim: Option<(f64, f64)>,
    marks: Vec<ChartMark>,
) -> TimelineBarsInput {
    TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: categories.iter().map(|&s| s.to_owned()).collect(),
        values,
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim,
        value_label_mode: if show_values {
            crate::charts::ValueLabelMode::Outside
        } else {
            crate::charts::ValueLabelMode::None
        },
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    }
}

fn horizontal_spec(
    categories: &[&str],
    values: Vec<f64>,
    show_values: bool,
    x_lim: Option<(f64, f64)>,
    marks: Vec<ChartMark>,
) -> HorizontalBarsInput {
    HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: categories.iter().map(|&s| s.to_owned()).collect(),
        values,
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
        x_lim,
        value_label_mode: if show_values {
            crate::charts::ValueLabelMode::Outside
        } else {
            crate::charts::ValueLabelMode::None
        },
        value_labels: None,
        legend_loc: None,
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
    }
}

fn unclipped_after_clip_rect(primitives: &[ChartPrimitive]) -> Vec<&ChartPrimitive> {
    let slice = match primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
    {
        Some(idx) => &primitives[idx + 1..],
        None => primitives,
    };
    ChartPrimitive::iter_leaves(slice).collect()
}

fn find_pill_and_text<'a>(
    prims: &[&'a ChartPrimitive],
    label: &str,
) -> (usize, Rect, Rgba, &'a ChartText) {
    let text_idx = prims
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == label))
        .unwrap_or_else(|| panic!("missing pill text `{label}`"));
    let ChartPrimitive::Text(text) = prims[text_idx] else {
        unreachable!()
    };
    let ChartPrimitive::Rect {
        rect,
        stroke: Some(stroke),
        fill: Some(_),
        ..
    } = prims[text_idx - 1]
    else {
        panic!("expected bordered filled pill Rect immediately before text `{label}`");
    };
    (text_idx, *rect, stroke.color, text)
}

fn find_text<'a>(prims: &[&'a ChartPrimitive], content: &str) -> &'a ChartText {
    prims
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == content => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing text `{content}`"))
}

fn measure_value_label_aabb(
    prims: &[&ChartPrimitive],
    content: &str,
    expected_weight: u16,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    shaper: &TextShaper<'_>,
) -> Aabb {
    let text = find_text(prims, content);
    assert_eq!(text.weight, expected_weight, "label `{content}` weight");
    assert!(text.tnum, "label `{content}` must use tabular figures");
    assert_eq!(
        text.size, resolved_vp.typography.value_size,
        "label `{content}` font size"
    );
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let style = TextMeasureStyle {
        families: &families,
        size: resolved_vp.typography.value_size,
        weight: expected_weight,
        italic: text.italic,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let measured = shaper.measure_text(&text.content, &style);
    let rect = chart_text_aabb(
        text.position,
        text.anchor,
        text.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap();
    Aabb::from_rect(rect)
}

fn find_callout_card_and_leader(prims: &[&ChartPrimitive], label: &str) -> (Aabb, Segment2D) {
    let text_idx = prims
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == label))
        .unwrap_or_else(|| panic!("missing callout text `{label}`"));
    let ChartPrimitive::Rect { rect, .. } = *prims[text_idx - 1] else {
        panic!("expected callout card Rect before `{label}`");
    };
    let ChartPrimitive::Line { start, end, .. } = *prims[text_idx - 3] else {
        panic!("expected callout leader Line before `{label}`");
    };
    (
        Aabb::from_rect(rect),
        Segment2D {
            x1: f64::from(start.x.get()),
            y1: f64::from(start.y.get()),
            x2: f64::from(end.x.get()),
            y2: f64::from(end.y.get()),
        },
    )
}

fn path_segments(commands: &[PathCommand]) -> Vec<Segment2D> {
    let mut segs = Vec::new();
    let mut cur: Option<(f64, f64)> = None;
    for &cmd in commands {
        match cmd {
            PathCommand::MoveTo(p) => {
                cur = Some((f64::from(p.x.get()), f64::from(p.y.get())));
            }
            PathCommand::LineTo(p) => {
                let next = (f64::from(p.x.get()), f64::from(p.y.get()));
                if let Some(prev) = cur {
                    segs.push(Segment2D {
                        x1: prev.0,
                        y1: prev.1,
                        x2: next.0,
                        y2: next.1,
                    });
                }
                cur = Some(next);
            }
            PathCommand::CubicTo { .. } | PathCommand::Close => {}
        }
    }
    segs
}

#[test]
fn c06_scenario_3_semantic_default_colors_and_legible_pill_text() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // Positive (end > start), Negative (end < start), Flat (-0.0 vs +0.0), Explicit faint accent.
    let faint = rgb(230, 235, 240); // low contrast against white callout_fill -> falls back to label_color
    let cases = [
        (
            100.0,
            150.0,
            None,
            theme.positive_color,
            resolve_legible_label_color(
                theme.positive_color,
                theme.callout_fill,
                theme.label_color,
            ),
        ),
        (
            150.0,
            100.0,
            None,
            theme.negative_color,
            resolve_legible_label_color(
                theme.negative_color,
                theme.callout_fill,
                theme.label_color,
            ),
        ),
        (
            -0.0,
            0.0,
            None,
            theme.reference_line_color,
            resolve_legible_label_color(
                theme.reference_line_color,
                theme.callout_fill,
                theme.label_color,
            ),
        ),
        (100.0, 140.0, Some(faint), faint, theme.label_color),
    ];

    for (start_v, end_v, explicit, expected_accent, expected_text) in cases {
        let spec = timeline_spec(
            &["A", "B", "C"],
            vec![100.0, 120.0, 150.0],
            false,
            None,
            vec![arrow(0, 2, start_v, end_v, "+DELTA", explicit)],
        );
        let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

        let unclipped = unclipped_after_clip_rect(&out.scene.primitives);
        let (text_idx, _pill_rect, pill_stroke_color, text) =
            find_pill_and_text(&unclipped, "+DELTA");
        assert_eq!(pill_stroke_color, expected_accent);
        assert_eq!(text.color, expected_text);
        assert_eq!(text.weight, 600);
        assert!(text.tnum);

        // Arrowhead polygon immediately before pill rect uses matching accent and stroke: None.
        let ChartPrimitive::Polygon {
            points,
            fill,
            stroke,
        } = &unclipped[text_idx - 2]
        else {
            panic!("expected arrowhead Polygon before pill Rect");
        };
        assert_eq!(points.len(), 3);
        assert_eq!(*fill, Some(expected_accent));
        assert!(stroke.is_none());
    }
}

#[test]
fn c06_scenario_4_vertical_wide_straddle_vs_narrow_outside_and_reverse_span() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    // (a) Wide vertical span (both forward 0 -> 4 and reverse 4 -> 0) straddles pill with two L-shaped Path arms.
    for (s_idx, e_idx, s_val, e_val) in [(0, 4, 100.0, 180.0), (4, 0, 180.0, 100.0)] {
        let spec = timeline_spec(
            &["FY21", "FY22", "FY23", "FY24", "FY25"],
            vec![100.0, 115.0, 130.0, 155.0, 180.0],
            true,
            None,
            vec![arrow(s_idx, e_idx, s_val, e_val, "+16%", None)],
        );
        let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

        let unclipped = unclipped_after_clip_rect(&out.scene.primitives);
        let (text_idx, pill_rect, _color, _text) = find_pill_and_text(&unclipped, "+16%");
        let pill = Aabb::from_rect(pill_rect);

        let ChartPrimitive::Polygon {
            points: arrow_pts, ..
        } = &unclipped[text_idx - 2]
        else {
            panic!("expected arrowhead Polygon");
        };
        let ChartPrimitive::Path { commands: arm2, .. } = &unclipped[text_idx - 3] else {
            panic!("expected second L-arm Path for wide vertical straddle");
        };
        let ChartPrimitive::Path { commands: arm1, .. } = &unclipped[text_idx - 4] else {
            panic!("expected first L-arm Path for wide vertical straddle");
        };
        assert_eq!(arm1.len(), 3, "arm1 should be MoveTo + 2 LineTo");
        assert_eq!(arm2.len(), 3, "arm2 should be MoveTo + 2 LineTo");

        // Neither L-arm enters the interior of the straddling pill.
        for seg in path_segments(arm1).into_iter().chain(path_segments(arm2)) {
            assert_eq!(
                segment_interior_overlap_length(seg, pill),
                0.0,
                "straddle arm {seg:?} drew behind pill {pill:?}"
            );
        }

        // Arrowhead points downward (`tip.y > base.y`) and arm2 terminates at `arrow_base`.
        let tip = arrow_pts[0];
        let base_a = arrow_pts[1];
        let base_b = arrow_pts[2];
        assert!(tip.y > base_a.y && tip.y > base_b.y);
        assert_eq!(base_a.y, base_b.y);
        let PathCommand::LineTo(arm2_end) = arm2[2] else {
            panic!("expected LineTo at end of arm2");
        };
        assert_eq!(arm2_end.x, tip.x);
        assert_eq!(arm2_end.y, base_a.y);

        // Bridge `y` sits at the vertical center of the straddling pill.
        let PathCommand::LineTo(corner) = arm1[1] else {
            panic!("expected corner LineTo");
        };
        let pill_cy = 0.5 * (pill.top + pill.bottom);
        assert!((f64::from(corner.y.get()) - pill_cy).abs() < 0.05);

        // Endpoint stems and arrowhead clear full measured AABBs of bar value labels `"100"` and `"180"` by tip_gap.
        let resolved_vp = theme.resolve_viewport(vp).unwrap();
        let PathCommand::MoveTo(start_tip) = arm1[0] else {
            panic!("expected MoveTo at start of arm1");
        };
        let (start_lbl, end_lbl) = if s_idx == 0 {
            ("100", "180")
        } else {
            ("180", "100")
        };
        let start_lbl_aabb =
            measure_value_label_aabb(&unclipped, start_lbl, 500, resolved_vp, &theme, &shaper);
        let end_lbl_aabb =
            measure_value_label_aabb(&unclipped, end_lbl, 500, resolved_vp, &theme, &shaper);
        assert!(
            f64::from(start_tip.y.get())
                <= start_lbl_aabb.top - TIP_GAP_REGULAR_PT + CLEARANCE_EPS_PT,
            "start_tip.y ({}) must clear `{start_lbl}` top ({}) by tip_gap ({TIP_GAP_REGULAR_PT})",
            start_tip.y.get(),
            start_lbl_aabb.top
        );
        assert!(
            f64::from(tip.y.get()) <= end_lbl_aabb.top - TIP_GAP_REGULAR_PT + CLEARANCE_EPS_PT,
            "arrowhead tip.y ({}) must clear `{end_lbl}` top ({}) by tip_gap ({TIP_GAP_REGULAR_PT})",
            tip.y.get(),
            end_lbl_aabb.top
        );
    }

    // (b) Narrow span 0 -> 1 with long label emits single uninterrupted 3-segment Path and outside pill above bridge.
    let resolved_vp = theme.resolve_viewport(vp).unwrap();
    let narrow_label = "+20.0% YoY Revenue Growth Delta";
    let narrow_spec = timeline_spec(
        &["FY21", "FY22", "FY23", "FY24", "FY25"],
        vec![100.0, 120.0, 130.0, 140.0, 150.0],
        true,
        None,
        vec![arrow(0, 1, 100.0, 120.0, narrow_label, None)],
    );
    let narrow_out = render_timeline_bars(&narrow_spec, vp, &theme, &shaper).unwrap();
    assert!(
        narrow_out.diagnostics.is_empty(),
        "{:?}",
        narrow_out.diagnostics
    );
    let unclipped = unclipped_after_clip_rect(&narrow_out.scene.primitives);
    let (text_idx, pill_rect, _, _) = find_pill_and_text(&unclipped, narrow_label);
    let pill = Aabb::from_rect(pill_rect);
    let ChartPrimitive::Polygon {
        points: narrow_arrow_pts,
        ..
    } = &unclipped[text_idx - 2]
    else {
        panic!("expected arrowhead Polygon for narrow span");
    };
    let ChartPrimitive::Path { commands, .. } = &unclipped[text_idx - 3] else {
        panic!("expected single 3-segment Path for narrow span");
    };
    assert_eq!(commands.len(), 4, "expected MoveTo + 3 LineTo");
    let PathCommand::MoveTo(narrow_start_tip) = commands[0] else {
        panic!("expected MoveTo at start of narrow path");
    };
    let PathCommand::LineTo(c1) = commands[1] else {
        panic!();
    };
    let PathCommand::LineTo(narrow_end_base) = commands[3] else {
        panic!("expected LineTo at end of narrow path");
    };
    // Arrowhead points downward at endIndex (`tip.y > base.y`) and end stem stops at `arrow_base`.
    let narrow_tip = narrow_arrow_pts[0];
    let narrow_base_a = narrow_arrow_pts[1];
    let narrow_base_b = narrow_arrow_pts[2];
    assert!(narrow_tip.y > narrow_base_a.y && narrow_tip.y > narrow_base_b.y);
    assert_eq!(narrow_base_a.y, narrow_base_b.y);
    assert_eq!(narrow_end_base.x, narrow_tip.x);
    assert_eq!(narrow_end_base.y, narrow_base_a.y);
    assert!(
        narrow_tip.x > narrow_start_tip.x,
        "narrow forward span arrowhead should sit at endIndex 1 right of startIndex 0"
    );
    // Full measured AABB value-label clearance on `"100"` and `"120"`.
    let lbl_100 = measure_value_label_aabb(&unclipped, "100", 500, resolved_vp, &theme, &shaper);
    let lbl_120 = measure_value_label_aabb(&unclipped, "120", 500, resolved_vp, &theme, &shaper);
    assert!(
        f64::from(narrow_start_tip.y.get()) <= lbl_100.top - TIP_GAP_REGULAR_PT + CLEARANCE_EPS_PT,
        "narrow start_tip.y ({}) must clear `100` top ({}) by tip_gap",
        narrow_start_tip.y.get(),
        lbl_100.top
    );
    assert!(
        f64::from(narrow_tip.y.get()) <= lbl_120.top - TIP_GAP_REGULAR_PT + CLEARANCE_EPS_PT,
        "narrow arrowhead tip.y ({}) must clear `120` top ({}) by tip_gap",
        narrow_tip.y.get(),
        lbl_120.top
    );
    assert!(
        pill.bottom < f64::from(c1.y.get()),
        "narrow outside pill bottom ({}) must sit above bridge_y ({})",
        pill.bottom,
        c1.y.get()
    );
    // Ensure there is only 1 Path primitive in unclipped output.
    let path_count = unclipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Path { .. }))
        .count();
    assert_eq!(path_count, 1);

    // (c) Viewport-edge cross-axis shift keeps an edge-overhanging narrow pill inside viewport.
    let edge_spec = timeline_spec(
        &["A", "B", "C", "D", "E", "F"],
        vec![100.0, 110.0, 120.0, 130.0, 140.0, 150.0],
        false,
        None,
        vec![arrow(
            4,
            5,
            140.0,
            150.0,
            "+7.1% Very Long Edge Label",
            None,
        )],
    );
    let edge_vp = ChartViewport::new(pt(340.0), pt(220.0)).unwrap();
    let edge_out = render_timeline_bars(&edge_spec, edge_vp, &theme, &shaper).unwrap();
    assert!(
        edge_out.diagnostics.is_empty(),
        "{:?}",
        edge_out.diagnostics
    );
    let edge_unclipped = unclipped_after_clip_rect(&edge_out.scene.primitives);
    let (_, edge_pill_rect, _, _) =
        find_pill_and_text(&edge_unclipped, "+7.1% Very Long Edge Label");
    let edge_pill = Aabb::from_rect(edge_pill_rect);
    assert!(edge_pill.right <= 340.0 - 4.0 + 0.05);
    assert!(edge_pill.left >= 4.0 - 0.05);
}

#[test]
fn c06_scenario_5_horizontal_orientation_and_reverse_span_with_compact_viewport() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    let base_hb = horizontal_spec(
        &["North", "South", "East", "West"],
        vec![80.0, 110.0, 140.0, 200.0],
        true,
        None,
        vec![],
    );
    let base_out = render_horizontal_bars(&base_hb, vp, &theme, &shaper).unwrap();

    for (s_idx, e_idx, s_val, e_val, label) in
        [(0, 3, 80.0, 200.0, "+150%"), (3, 0, 200.0, 80.0, "-60%")]
    {
        let spec = horizontal_spec(
            &["North", "South", "East", "West"],
            vec![80.0, 110.0, 140.0, 200.0],
            true,
            None,
            vec![arrow(s_idx, e_idx, s_val, e_val, label, None)],
        );
        let out = render_horizontal_bars(&spec, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert!(
            out.scene.plot_box.width() < base_out.scene.plot_box.width(),
            "expected right_pad reservation to shrink horizontal plot_box.width"
        );

        let unclipped = unclipped_after_clip_rect(&out.scene.primitives);
        let (text_idx, pill_rect, _, _) = find_pill_and_text(&unclipped, label);
        let pill = Aabb::from_rect(pill_rect);
        let ChartPrimitive::Polygon {
            points: arrow_pts, ..
        } = &unclipped[text_idx - 2]
        else {
            panic!("expected arrowhead Polygon");
        };
        let ChartPrimitive::Path { commands, .. } = &unclipped[text_idx - 3] else {
            panic!("expected uninterrupted 3-segment Path");
        };
        assert_eq!(commands.len(), 4);
        // Arrowhead points LEFT (`tip.x < base.x`) on High side of horizontal chart even when start > end.
        assert!(arrow_pts[0].x < arrow_pts[1].x);
        assert_eq!(arrow_pts[1].x, arrow_pts[2].x);
        let PathCommand::LineTo(end_base) = commands[3] else {
            panic!("expected LineTo at end of horizontal path");
        };
        assert_eq!(end_base.x, arrow_pts[1].x);
        assert_eq!(end_base.y, arrow_pts[0].y);
        // Pill sits strictly to the right of the vertical bridge.
        let PathCommand::LineTo(corner) = commands[1] else {
            panic!();
        };
        assert!(pill.left > f64::from(corner.x.get()));
        // Verify reverse span arrowhead lands on row 0 (smaller y than row 3).
        let PathCommand::MoveTo(start_pt) = commands[0] else {
            panic!();
        };
        if s_idx > e_idx {
            assert!(arrow_pts[0].y < start_pt.y);
        } else {
            assert!(arrow_pts[0].y > start_pt.y);
        }
        // Horizontal stems and arrowhead advance past full measured AABBs of `"80"` and `"200"` by tip_gap.
        let resolved_vp = theme.resolve_viewport(vp).unwrap();
        let (start_lbl, end_lbl) = if s_idx == 0 {
            ("80", "200")
        } else {
            ("200", "80")
        };
        let start_lbl_aabb =
            measure_value_label_aabb(&unclipped, start_lbl, 500, resolved_vp, &theme, &shaper);
        let end_lbl_aabb =
            measure_value_label_aabb(&unclipped, end_lbl, 500, resolved_vp, &theme, &shaper);
        assert!(
            f64::from(start_pt.x.get())
                >= start_lbl_aabb.right + TIP_GAP_REGULAR_PT - CLEARANCE_EPS_PT,
            "start_pt.x ({}) must clear `{start_lbl}` right ({}) by tip_gap",
            start_pt.x.get(),
            start_lbl_aabb.right
        );
        assert!(
            f64::from(arrow_pts[0].x.get())
                >= end_lbl_aabb.right + TIP_GAP_REGULAR_PT - CLEARANCE_EPS_PT,
            "arrowhead tip.x ({}) must clear `{end_lbl}` right ({}) by tip_gap",
            arrow_pts[0].x.get(),
            end_lbl_aabb.right
        );
    }

    // FootballField with reverse growthArrow + compact viewport.
    let ff = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 90.0,
                    high: 140.0,
                    midpoint: Some(115.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Comps".to_owned(),
                    low: 100.0,
                    high: 165.0,
                    midpoint: Some(132.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Precedents".to_owned(),
                    low: 110.0,
                    high: 185.0,
                    midpoint: Some(148.0),
                    color: None,
                },
            ],
            bar_color: None,
            range_label: Some("Range".to_owned()),
        },
        midpoint_color: None,
        midpoint_label: Some("Mid".to_owned()),
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        domain_mode: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![arrow(2, 0, 185.0, 140.0, "-24%", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let compact_vp = ChartViewport::new(pt(290.0), pt(175.0)).unwrap();
    let resolved_compact = theme.resolve_viewport(compact_vp).unwrap();
    let ff_out = render_football_field(&ff, compact_vp, &theme, &shaper).unwrap();
    assert!(ff_out.diagnostics.is_empty(), "{:?}", ff_out.diagnostics);
    let ff_unclipped = unclipped_after_clip_rect(&ff_out.scene.primitives);
    let (ff_text_idx, ff_pill_rect, _, _) = find_pill_and_text(&ff_unclipped, "-24%");
    let ChartPrimitive::Polygon {
        points: ff_arrow_pts,
        ..
    } = &ff_unclipped[ff_text_idx - 2]
    else {
        panic!("expected arrowhead Polygon on footballField");
    };
    let ChartPrimitive::Path {
        commands: ff_cmds,
        stroke: Some(s),
        ..
    } = &ff_unclipped[ff_text_idx - 3]
    else {
        panic!("expected Path stroke");
    };
    assert!((f64::from(s.width.get()) - 0.75).abs() < 1e-4);
    assert_eq!(ff_cmds.len(), 4);
    let PathCommand::MoveTo(ff_start_pt) = ff_cmds[0] else {
        panic!();
    };
    let PathCommand::LineTo(ff_corner) = ff_cmds[1] else {
        panic!();
    };
    let PathCommand::LineTo(ff_end_base) = ff_cmds[3] else {
        panic!();
    };
    // Reverse span 2 -> 0 arrowhead points LEFT at row 0 (above row 2), stem ends at arrow_base.
    assert!(ff_arrow_pts[0].x < ff_arrow_pts[1].x);
    assert_eq!(ff_arrow_pts[1].x, ff_arrow_pts[2].x);
    assert!(ff_arrow_pts[0].y < ff_start_pt.y);
    assert_eq!(ff_end_base.x, ff_arrow_pts[1].x);
    assert_eq!(ff_end_base.y, ff_arrow_pts[0].y);
    assert!(f64::from(ff_pill_rect.x().get()) > f64::from(ff_corner.x.get()));
    let ff_185_aabb =
        measure_value_label_aabb(&ff_unclipped, "185", 500, resolved_compact, &theme, &shaper);
    let ff_140_aabb =
        measure_value_label_aabb(&ff_unclipped, "140", 500, resolved_compact, &theme, &shaper);
    assert!(
        f64::from(ff_start_pt.x.get()) >= ff_185_aabb.right + TIP_GAP_COMPACT_PT - CLEARANCE_EPS_PT,
        "footballField start_pt.x ({}) must clear `185` right ({}) by compact tip_gap",
        ff_start_pt.x.get(),
        ff_185_aabb.right
    );
    assert!(
        f64::from(ff_arrow_pts[0].x.get())
            >= ff_140_aabb.right + TIP_GAP_COMPACT_PT - CLEARANCE_EPS_PT,
        "footballField tip.x ({}) must clear `140` right ({}) by compact tip_gap",
        ff_arrow_pts[0].x.get(),
        ff_140_aabb.right
    );
}

#[test]
fn c06_scenario_5_football_field_point_range_midpoint_diamond_tip_clearance() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    let ff = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "Spot".to_owned(),
                    low: 120.0,
                    high: 120.0,
                    midpoint: Some(120.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 100.0,
                    high: 160.0,
                    midpoint: Some(130.0),
                    color: None,
                },
            ],
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        domain_mode: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![arrow(0, 1, 120.0, 160.0, "+33%", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };

    for (vp, tip_gap) in [
        (
            ChartViewport::new(pt(460.0), pt(220.0)).unwrap(),
            TIP_GAP_REGULAR_PT,
        ),
        (
            ChartViewport::new(pt(290.0), pt(165.0)).unwrap(),
            TIP_GAP_COMPACT_PT,
        ),
    ] {
        let resolved = theme.resolve_viewport(vp).unwrap();
        let out = render_football_field(&ff, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let unclipped = unclipped_after_clip_rect(&out.scene.primitives);
        let (text_idx, pill_rect, _, _) = find_pill_and_text(&unclipped, "+33%");
        let ChartPrimitive::Polygon {
            points: arrow_pts, ..
        } = &unclipped[text_idx - 2]
        else {
            panic!("expected Polygon");
        };
        let ChartPrimitive::Path { commands, .. } = &unclipped[text_idx - 3] else {
            panic!("expected Path");
        };
        let PathCommand::MoveTo(start_pt) = commands[0] else {
            panic!();
        };
        let PathCommand::LineTo(corner) = commands[1] else {
            panic!();
        };
        // Stays on preferred High side (arrowhead points LEFT, pill right of vertical bridge).
        assert!(
            arrow_pts[0].x < arrow_pts[1].x,
            "arrow must stay on High side instead of flipping to Low"
        );
        assert!(f64::from(pill_rect.x().get()) > f64::from(corner.x.get()));

        // `Spot` point-range label `"120"` sits offset by midpoint diamond optical extent + bar_label_gap;
        // stem must still advance strictly past `"120"` right edge + tip_gap.
        let lbl_120 = measure_value_label_aabb(&unclipped, "120", 500, resolved, &theme, &shaper);
        let lbl_160 = measure_value_label_aabb(&unclipped, "160", 500, resolved, &theme, &shaper);
        assert!(
            f64::from(start_pt.x.get()) >= lbl_120.right + tip_gap - CLEARANCE_EPS_PT,
            "Spot start_pt.x ({}) must clear diamond-shifted `120` right ({}) by tip_gap ({tip_gap})",
            start_pt.x.get(),
            lbl_120.right
        );
        assert!(
            f64::from(arrow_pts[0].x.get()) >= lbl_160.right + tip_gap - CLEARANCE_EPS_PT,
            "DCF tip.x ({}) must clear `160` right ({}) by tip_gap ({tip_gap})",
            arrow_pts[0].x.get(),
            lbl_160.right
        );
    }
}

#[test]
fn c06_scenario_6_all_negative_preferred_low_side() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // Vertical all-negative -> bottom_pad reserved, bracket below bars, arrowhead pointing UP.
    let v_base = timeline_spec(
        &["Q1", "Q2", "Q3"],
        vec![-100.0, -120.0, -150.0],
        true,
        None,
        vec![],
    );
    let v_with = timeline_spec(
        &["Q1", "Q2", "Q3"],
        vec![-100.0, -120.0, -150.0],
        true,
        None,
        vec![arrow(0, 2, -100.0, -150.0, "-50%", None)],
    );
    let vb_out = render_timeline_bars(&v_base, vp, &theme, &shaper).unwrap();
    let vw_out = render_timeline_bars(&v_with, vp, &theme, &shaper).unwrap();
    assert!(vw_out.diagnostics.is_empty(), "{:?}", vw_out.diagnostics);
    assert_eq!(
        vw_out.scene.plot_box.y(),
        vb_out.scene.plot_box.y(),
        "vertical Low arrow must never shift plot_box.y"
    );
    // Auto-domain `[-200, 0]` provides 25% in-plot headroom below `-150`, so closed-form deficit
    // reservation reclaims unused `bottom_pad` cleanly while explicit `y_lim = (-150, 0)` shrinks.
    assert!(vw_out.scene.plot_box.height() <= vb_out.scene.plot_box.height());
    let v_tight_base = timeline_spec(
        &["Q1", "Q2", "Q3"],
        vec![-100.0, -120.0, -150.0],
        true,
        Some((-150.0, 0.0)),
        vec![],
    );
    let v_tight_with = timeline_spec(
        &["Q1", "Q2", "Q3"],
        vec![-100.0, -120.0, -150.0],
        true,
        Some((-150.0, 0.0)),
        vec![arrow(0, 2, -100.0, -150.0, "-50%", None)],
    );
    let vtb_out = render_timeline_bars(&v_tight_base, vp, &theme, &shaper).unwrap();
    let vtw_out = render_timeline_bars(&v_tight_with, vp, &theme, &shaper).unwrap();
    assert!(vtw_out.diagnostics.is_empty(), "{:?}", vtw_out.diagnostics);
    assert_eq!(vtw_out.scene.plot_box.y(), vtb_out.scene.plot_box.y());
    assert!(vtw_out.scene.plot_box.height() < vtb_out.scene.plot_box.height());
    let vw_unclipped = unclipped_after_clip_rect(&vw_out.scene.primitives);
    let (v_idx, v_pill, _, _) = find_pill_and_text(&vw_unclipped, "-50%");
    let ChartPrimitive::Polygon { points: v_pts, .. } = &vw_unclipped[v_idx - 2] else {
        panic!("expected Polygon");
    };
    assert!(
        v_pts[0].y < v_pts[1].y,
        "Low vertical arrowhead must point UP"
    );
    assert!(
        f64::from(v_pill.y().get())
            > f64::from(vw_out.scene.plot_box.y().get())
                + 0.5 * f64::from(vw_out.scene.plot_box.height().get()),
        "Low vertical pill should be near/below bottom of plot"
    );

    // Horizontal all-negative -> left_pad reserved, bracket left of bars, arrowhead pointing RIGHT.
    let h_base = horizontal_spec(
        &["R1", "R2", "R3"],
        vec![-100.0, -120.0, -150.0],
        true,
        None,
        vec![],
    );
    let h_with = horizontal_spec(
        &["R1", "R2", "R3"],
        vec![-100.0, -120.0, -150.0],
        true,
        None,
        vec![arrow(0, 2, -100.0, -150.0, "-50%", None)],
    );
    let hb_out = render_horizontal_bars(&h_base, vp, &theme, &shaper).unwrap();
    let hw_out = render_horizontal_bars(&h_with, vp, &theme, &shaper).unwrap();
    assert!(hw_out.diagnostics.is_empty(), "{:?}", hw_out.diagnostics);
    assert!(hw_out.scene.plot_box.x() > hb_out.scene.plot_box.x());
    let hw_unclipped = unclipped_after_clip_rect(&hw_out.scene.primitives);
    let (h_idx, h_pill, _, _) = find_pill_and_text(&hw_unclipped, "-50%");
    let ChartPrimitive::Polygon { points: h_pts, .. } = &hw_unclipped[h_idx - 2] else {
        panic!("expected Polygon");
    };
    assert!(
        h_pts[0].x > h_pts[1].x,
        "Low horizontal arrowhead must point RIGHT"
    );
    assert!(
        f64::from(h_pill.x().get()) < f64::from(hw_out.scene.plot_box.x().get()),
        "Low horizontal pill should be placed inside left_pad"
    );

    // Zero + negative (`0.0 -> -100.0`) chooses Low; all-zero (`0.0 -> 0.0`) stays High.
    let zero_neg = timeline_spec(
        &["Q1", "Q2"],
        vec![0.0, -100.0],
        false,
        None,
        vec![arrow(0, 1, 0.0, -100.0, "-100", None)],
    );
    let zn_out = render_timeline_bars(&zero_neg, vp, &theme, &shaper).unwrap();
    assert!(zn_out.diagnostics.is_empty(), "{:?}", zn_out.diagnostics);
    let zn_unclipped = unclipped_after_clip_rect(&zn_out.scene.primitives);
    let (zn_idx, _, _, _) = find_pill_and_text(&zn_unclipped, "-100");
    let ChartPrimitive::Polygon { points: zn_pts, .. } = &zn_unclipped[zn_idx - 2] else {
        panic!("expected Polygon");
    };
    assert!(
        zn_pts[0].y < zn_pts[1].y,
        "0 -> -100 must use Low side (arrowhead pointing UP)"
    );

    let all_zero = timeline_spec(
        &["Q1", "Q2"],
        vec![0.0, 0.0],
        false,
        None,
        vec![arrow(0, 1, -0.0, 0.0, "0", None)],
    );
    let az_out = render_timeline_bars(&all_zero, vp, &theme, &shaper).unwrap();
    assert!(az_out.diagnostics.is_empty(), "{:?}", az_out.diagnostics);
    let az_unclipped = unclipped_after_clip_rect(&az_out.scene.primitives);
    let (az_idx, _, _, _) = find_pill_and_text(&az_unclipped, "0");
    let ChartPrimitive::Polygon { points: az_pts, .. } = &az_unclipped[az_idx - 2] else {
        panic!("expected Polygon");
    };
    assert!(
        az_pts[0].y > az_pts[1].y,
        "0 -> 0 must stay on High side (arrowhead pointing DOWN)"
    );
}

#[test]
fn c06_scenario_7_obstacle_scored_in_plot_tall_middle_and_lane_packing() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    // (a) Low span 0 -> 2 alongside tall bar at slot 3 stays inside plotBox.
    let low_span = timeline_spec(
        &["A", "B", "C", "D"],
        vec![100.0, 110.0, 120.0, 250.0],
        true,
        None,
        vec![arrow(0, 2, 100.0, 120.0, "+20%", None)],
    );
    let low_out = render_timeline_bars(&low_span, vp, &theme, &shaper).unwrap();
    assert!(low_out.diagnostics.is_empty(), "{:?}", low_out.diagnostics);
    let plot_aabb = Aabb::from_rect(low_out.scene.plot_box);
    let (_, pill_rect, _, _) = find_pill_and_text(
        &unclipped_after_clip_rect(&low_out.scene.primitives),
        "+20%",
    );
    assert_eq!(Aabb::from_rect(pill_rect).outside_area(plot_aabb), 0.0);

    // (b) Tall intermediate bar `[100, 240, 120]`, span `0 -> 2`: bridge steps strictly above bar 1.
    let tall_mid = timeline_spec(
        &["A", "B", "C"],
        vec![100.0, 240.0, 120.0],
        true,
        None,
        vec![arrow(0, 2, 100.0, 120.0, "+20%", None)],
    );
    let mid_out = render_timeline_bars(&tall_mid, vp, &theme, &shaper).unwrap();
    assert!(mid_out.diagnostics.is_empty(), "{:?}", mid_out.diagnostics);
    let clipped_children: Vec<_> = mid_out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::ClipRect { children, .. } => {
                Some(ChartPrimitive::iter_leaves(children).collect())
            }
            _ => None,
        })
        .unwrap();
    let bar_rects: Vec<Aabb> = clipped_children
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect { rect, .. } => Some(Aabb::from_rect(*rect)),
            _ => None,
        })
        .collect();
    assert_eq!(bar_rects.len(), 3);
    let unclipped = unclipped_after_clip_rect(&mid_out.scene.primitives);
    let mut saw_horizontal_bridge = false;
    for prim in unclipped {
        if let ChartPrimitive::Path { commands, .. } = prim {
            for seg in path_segments(commands) {
                if (seg.y1 - seg.y2).abs() < 1e-4 && (seg.x2 - seg.x1).abs() > 1.0 {
                    saw_horizontal_bridge = true;
                    assert!(
                        seg.y1 < bar_rects[1].top,
                        "bridge_y ({}) must step strictly above tall middle bar top ({})",
                        seg.y1,
                        bar_rects[1].top
                    );
                }
                for &bar in &bar_rects {
                    assert_eq!(
                        segment_interior_overlap_length(seg, bar),
                        0.0,
                        "bracket segment {seg:?} crossed bar {bar:?}"
                    );
                }
            }
        }
    }
    assert!(saw_horizontal_bridge, "expected horizontal bridge segment");

    // (c) Disjoint (0->1, 2->3) shares 1 lane; shared-endpoint (0->2, 2->4) & overlapping (0->2, 0->4) reserve 2 lanes.
    let one_lane = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![100.0, 120.0, 140.0, 160.0, 180.0],
        false,
        None,
        vec![
            arrow(0, 1, 100.0, 120.0, "+20%", None),
            arrow(2, 3, 140.0, 160.0, "+14%", None),
        ],
    );
    let seq_two_lanes = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![100.0, 120.0, 140.0, 160.0, 180.0],
        false,
        None,
        vec![
            arrow(0, 2, 100.0, 140.0, "+40%", None),
            arrow(2, 4, 140.0, 180.0, "+29%", None),
        ],
    );
    let nested_two_lanes = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![100.0, 120.0, 140.0, 160.0, 180.0],
        true,
        None,
        vec![
            arrow(0, 2, 100.0, 140.0, "+40%", None),
            arrow(0, 4, 100.0, 180.0, "+80%", None),
        ],
    );
    let nested_two_lanes_same_domain = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![100.0, 120.0, 140.0, 160.0, 180.0],
        false,
        None,
        vec![
            arrow(0, 2, 100.0, 140.0, "+40%", None),
            arrow(0, 4, 100.0, 180.0, "+80%", None),
        ],
    );
    let r_one = render_timeline_bars(&one_lane, vp, &theme, &shaper).unwrap();
    let r_seq = render_timeline_bars(&seq_two_lanes, vp, &theme, &shaper).unwrap();
    let r_nest_same =
        render_timeline_bars(&nested_two_lanes_same_domain, vp, &theme, &shaper).unwrap();
    let r_nest = render_timeline_bars(&nested_two_lanes, vp, &theme, &shaper).unwrap();
    assert!(r_one.diagnostics.is_empty(), "{:?}", r_one.diagnostics);
    assert!(r_seq.diagnostics.is_empty(), "{:?}", r_seq.diagnostics);
    assert!(
        r_nest_same.diagnostics.is_empty(),
        "{:?}",
        r_nest_same.diagnostics
    );
    assert!(r_nest.diagnostics.is_empty(), "{:?}", r_nest.diagnostics);
    assert!(
        r_seq.scene.plot_box.y() > r_one.scene.plot_box.y(),
        "shared endpoint 0..=2 and 2..=4 must occupy 2 lanes"
    );
    assert_eq!(
        r_seq.scene.plot_box.y(),
        r_nest_same.scene.plot_box.y(),
        "identical domain + 2-lane pack must yield identical deficit top_pad"
    );
    // `nested_two_lanes` has `show_values: true` (12% headroom rounds domain to [0, 250]), so
    // deficit reservation reclaims part of the second lane's top_pad cleanly.
    assert!(r_nest.scene.plot_box.y() < r_seq.scene.plot_box.y());

    // Both nested arrows stay stacked on High side (arrowheads point down) with zero pill overlap.
    let nest_unclipped = unclipped_after_clip_rect(&r_nest.scene.primitives);
    let (i0, p0, _, _) = find_pill_and_text(&nest_unclipped, "+40%");
    let (i1, p1, _, _) = find_pill_and_text(&nest_unclipped, "+80%");
    assert!(!Aabb::from_rect(p0).overlaps(Aabb::from_rect(p1)));
    for idx in [i0, i1] {
        let ChartPrimitive::Polygon { points, .. } = &nest_unclipped[idx - 2] else {
            panic!();
        };
        assert!(
            points[0].y > points[1].y,
            "stacked arrow must stay on High side"
        );
    }
}

#[test]
fn c06_scenario_8_auto_domain_expansion_and_explicit_limit_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // (a) Omitted yLim expands auto-domain to include startValue / endValue above series range.
    let base_auto = timeline_spec(&["A", "B"], vec![10.0, 20.0], false, None, vec![]);
    let expanded_auto = timeline_spec(
        &["A", "B"],
        vec![10.0, 20.0],
        false,
        None,
        vec![arrow(0, 1, 10.0, 200.0, "+1900%", None)],
    );
    let out_base = render_timeline_bars(&base_auto, vp, &theme, &shaper).unwrap();
    let out_exp = render_timeline_bars(&expanded_auto, vp, &theme, &shaper).unwrap();
    assert!(out_exp.diagnostics.is_empty(), "{:?}", out_exp.diagnostics);
    assert_eq!(out_exp.scene.clip_state, ChartClipState::Unclipped);
    let has_200_tick = out_exp
        .scene
        .iter_leaves()
        .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "200"));
    assert!(has_200_tick, "expected expanded auto-domain tick `200`");
    let base_has_200 = out_base
        .scene
        .iter_leaves()
        .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "200"));
    assert!(!base_has_200);

    // (b) Explicit yLim omits arrow when either endpoint is out-of-range: zero pad, zero MissingGlyph, Clipped.
    let lim = Some((0.0, 100.0));
    let clean_lim = timeline_spec(&["A", "B"], vec![30.0, 60.0], false, lim, vec![]);
    let clean_out = render_timeline_bars(&clean_lim, vp, &theme, &shaper).unwrap();

    for (sv, ev) in [(30.0, 120.0), (-10.0, 60.0), (110.0, 150.0)] {
        let clipped_spec = timeline_spec(
            &["A", "B"],
            vec![30.0, 60.0],
            false,
            lim,
            vec![arrow(0, 1, sv, ev, "\u{4E2D}CLIP", None)],
        );
        let clipped_out = render_timeline_bars(&clipped_spec, vp, &theme, &shaper).unwrap();
        assert_eq!(clipped_out.scene.clip_state, ChartClipState::Clipped);
        assert_eq!(
            clipped_out.scene.plot_box, clean_out.scene.plot_box,
            "clipped growthArrow must reserve zero outer margin pad"
        );
        assert!(
            clipped_out.diagnostics.is_empty(),
            "clipped growthArrow must not record MissingGlyph: {:?}",
            clipped_out.diagnostics
        );
        assert_eq!(clipped_out.scene.primitives, clean_out.scene.primitives);
    }

    // Also verify horizontal explicit xLim clipping.
    let h_clean = horizontal_spec(&["A", "B"], vec![30.0, 60.0], false, lim, vec![]);
    let h_clipped = horizontal_spec(
        &["A", "B"],
        vec![30.0, 60.0],
        false,
        lim,
        vec![arrow(0, 1, 30.0, 150.0, "\u{4E2D}", None)],
    );
    let hc_out = render_horizontal_bars(&h_clean, vp, &theme, &shaper).unwrap();
    let hx_out = render_horizontal_bars(&h_clipped, vp, &theme, &shaper).unwrap();
    assert_eq!(hx_out.scene.clip_state, ChartClipState::Clipped);
    assert_eq!(hx_out.scene.plot_box, hc_out.scene.plot_box);
    assert!(hx_out.diagnostics.is_empty());
}

#[test]
fn c06_scenario_9_z_order_deferred_ref_line_gap_break_callout_avoidance_and_legend_exclusion() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(280.0)).unwrap();

    // Place a referenceLine directly at the y-level where the in-plot growthArrow pill lands.
    let probe = timeline_spec(
        &["A", "B", "C", "D"],
        vec![80.0, 90.0, 100.0, 260.0],
        false,
        Some((0.0, 300.0)),
        vec![arrow(0, 2, 80.0, 100.0, "+25%", None)],
    );
    let probe_out = render_timeline_bars(&probe, vp, &theme, &shaper).unwrap();
    let (_, probe_pill, _, _) = find_pill_and_text(
        &unclipped_after_clip_rect(&probe_out.scene.primitives),
        "+25%",
    );
    let plot = probe_out.scene.plot_box;
    let pill_cy = f64::from(probe_pill.y().get()) + 0.5 * f64::from(probe_pill.height().get());
    let frac_from_top = (pill_cy - f64::from(plot.y().get())) / f64::from(plot.height().get());
    let intersecting_ref_val = 300.0 * (1.0 - frac_from_top);

    let marks = vec![
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 20.0,
                end: 50.0,
            },
            label: Some("Band".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: intersecting_ref_val,
            label: Some("Target".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(rgb(180, 30, 90)),
            line_style: Some(StrokeStyle::Solid),
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 3,
            value: 260.0,
            shape: None,
            label: Some("PM".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: None,
        }),
        arrow(0, 2, 80.0, 100.0, "+25%", None),
        ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 90.0,
            text: "Note".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }),
    ];

    // Legend excludes growthArrow and callout.
    let legend_entries = collect_mark_legend_entries(&marks, &theme);
    assert_eq!(legend_entries.len(), 2);
    assert_eq!(legend_entries[0].label, "Band");
    assert_eq!(legend_entries[1].label, "Target");

    let spec = timeline_spec(
        &["A", "B", "C", "D"],
        vec![80.0, 90.0, 100.0, 260.0],
        false,
        Some((0.0, 300.0)),
        marks,
    );
    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    // Z-order in unclipped primitives: pointMarker inline label < growthArrow (Path -> Polygon -> Rect -> Text) < callout (Line -> Circle -> Rect -> Text).
    let unclipped = unclipped_after_clip_rect(&out.scene.primitives);
    let pm_pos = unclipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "PM"))
        .unwrap();
    let (ga_text_pos, ga_pill, _, _) = find_pill_and_text(&unclipped, "+25%");
    let callout_text_pos = unclipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Note"))
        .unwrap();
    assert!(pm_pos < ga_text_pos - 2);
    assert!(ga_text_pos < callout_text_pos - 3);

    // Callout card does not overlap growthArrow pill.
    let ChartPrimitive::Rect {
        rect: callout_card, ..
    } = *unclipped[callout_text_pos - 1]
    else {
        panic!("expected callout card Rect");
    };
    assert!(!Aabb::from_rect(callout_card).overlaps(Aabb::from_rect(ga_pill)));

    // Deferred referenceLine segment gap-breaks into >= 2 segments around an intersecting
    // growthArrow pill (use hard primary_label_boxes above & below so the arrow pill stays at
    // base_bridge directly across the horizontal referenceLine).
    let ref_color = rgb(180, 30, 90);
    let gap_frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        domain_values: vec![0.0, 300.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: Some((0.0, 300.0)),
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let gap_out = crate::charts::cartesian::render_cartesian_frame_with(
        &gap_frame,
        vp,
        &theme,
        &shaper,
        |ctx| {
            let pb = ctx.plot_box;
            let anchor_y = f64::from(ctx.value_scale.map(100.0)?.get());
            // base_bridge for Vertical High with no near label = anchor_y - 4.5 (tip_gap) - 8.0 (min_stem_len).
            let bridge_y = anchor_y - 12.5;
            let ref_frac = (bridge_y - f64::from(pb.y().get())) / f64::from(pb.height().get());
            let ref_val = 300.0 * (1.0 - ref_frac);
            // Block space above the straddled pill and below the anchor so base_bridge is uniquely optimal.
            let upper_blocker = Rect::new(
                pb.x(),
                Pt::ZERO,
                pb.width(),
                pt((bridge_y - 10.0).max(1.0) as f32),
            )?;
            let lower_blocker =
                Rect::new(pb.x(), pt((anchor_y + 1.0) as f32), pb.width(), pt(120.0))?;
            let marks = vec![
                ChartMark::ReferenceLine(ReferenceLineMark {
                    value: ref_val,
                    label: None,
                    label_placement: None,
                    color: Some(ref_color),
                    line_style: Some(StrokeStyle::Solid),
                }),
                arrow(0, 2, 80.0, 100.0, "+25%", None),
            ];
            crate::charts::marks::finalize_overlay_marks_and_collisions(
                ctx,
                &marks,
                crate::charts::marks::AxisLimitKind::Explicit,
                "chart labels overlap",
                &mut [
                    crate::charts::marks::PrimaryLabelEntry::obstacle_only(upper_blocker),
                    crate::charts::marks::PrimaryLabelEntry::obstacle_only(lower_blocker),
                ],
                &crate::charts::marks::SeriesObstacles::default(),
                crate::charts::marks::PrimaryOverlayContext::default(),
            )
        },
    )
    .unwrap();
    let (_, gap_pill, _, _) = find_pill_and_text(
        &unclipped_after_clip_rect(&gap_out.scene.primitives),
        "+25%",
    );
    let gap_pill_aabb = Aabb::from_rect(gap_pill);
    let clipped: Vec<_> = gap_out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::ClipRect { children, .. } => {
                Some(ChartPrimitive::iter_leaves(children).collect())
            }
            _ => None,
        })
        .unwrap();
    let ref_segs: Vec<Segment2D> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == ref_color => {
                Some(Segment2D {
                    x1: f64::from(start.x.get()),
                    y1: f64::from(start.y.get()),
                    x2: f64::from(end.x.get()),
                    y2: f64::from(end.y.get()),
                })
            }
            _ => None,
        })
        .collect();
    assert!(
        ref_segs.len() >= 2,
        "expected referenceLine to gap-break around growthArrow pill (got {} segs)",
        ref_segs.len()
    );
    for seg in ref_segs {
        assert_eq!(segment_interior_overlap_length(seg, gap_pill_aabb), 0.0);
    }

    // Falsifiable callout avoidance against:
    // (a) a growthArrow horizontal bracket segment strictly away from the pill and arrowhead.
    let seg_frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["C0", "C1", "C2", "C3", "C4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        domain_values: vec![0.0, 300.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: Some((0.0, 300.0)),
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let seg_vp = ChartViewport::new(pt(520.0), pt(280.0)).unwrap();
    let render_seg_case = |include_arrow: bool| {
        crate::charts::cartesian::render_cartesian_frame_with(
            &seg_frame,
            seg_vp,
            &theme,
            &shaper,
            |ctx| {
                let pb = ctx.plot_box;
                let anchor_y = f64::from(ctx.value_scale.map(150.0)?.get());
                let bridge_y = anchor_y - 12.5;
                // Position callout anchor below bridge_y so its default N card (`bottom = ay - 14.0`)
                // straddles Arm 1's horizontal bridge segment at slot 1 (far left of the pill at slot 2).
                let callout_ay = bridge_y + 22.0;
                let callout_val = 300.0
                    * (1.0 - (callout_ay - f64::from(pb.y().get())) / f64::from(pb.height().get()));
                let mut marks = Vec::new();
                if include_arrow {
                    marks.push(arrow(0, 4, 150.0, 150.0, "+0%", None));
                }
                marks.push(ChartMark::Callout(CalloutMark {
                    category_index: 1,
                    value: callout_val,
                    text: "Hi".to_owned(),
                    color: None,
                    style: crate::spec::CalloutStyle::Card,
                    leader_style: crate::spec::CalloutLeaderStyle::Straight,
                    pointer: crate::spec::CalloutPointer::None,
                }));
                crate::charts::marks::finalize_overlay_marks_and_collisions(
                    ctx,
                    &marks,
                    crate::charts::marks::AxisLimitKind::Explicit,
                    "chart labels overlap",
                    &mut [],
                    &crate::charts::marks::SeriesObstacles::default(),
                    crate::charts::marks::PrimaryOverlayContext::default(),
                )
            },
        )
        .unwrap()
    };
    let seg_ctrl = render_seg_case(false);
    let seg_with = render_seg_case(true);
    assert!(
        seg_with.diagnostics.is_empty(),
        "{:?}",
        seg_with.diagnostics
    );
    let (ctrl_card, _) =
        find_callout_card_and_leader(&unclipped_after_clip_rect(&seg_ctrl.scene.primitives), "Hi");
    let seg_unclipped = unclipped_after_clip_rect(&seg_with.scene.primitives);
    let (ga_idx, seg_pill, _, _) = find_pill_and_text(&seg_unclipped, "+0%");
    let ChartPrimitive::Polygon {
        points: seg_ah_pts, ..
    } = &seg_unclipped[ga_idx - 2]
    else {
        panic!("expected Polygon");
    };
    let seg_ah_aabb = Aabb::from_ltrb(
        f64::from(seg_ah_pts[1].x.get()).min(f64::from(seg_ah_pts[2].x.get())),
        f64::from(seg_ah_pts[0].y.get()).min(f64::from(seg_ah_pts[1].y.get())),
        f64::from(seg_ah_pts[1].x.get()).max(f64::from(seg_ah_pts[2].x.get())),
        f64::from(seg_ah_pts[0].y.get()).max(f64::from(seg_ah_pts[1].y.get())),
    );
    let mut bracket_segs = Vec::new();
    for p in &seg_unclipped {
        if let ChartPrimitive::Path { commands, .. } = p {
            bracket_segs.extend(path_segments(commands));
        }
    }
    // Control card isolates the bracket segment: zero overlap with pill & arrowhead, positive overlap with bracket segment.
    assert!(!ctrl_card.overlaps(Aabb::from_rect(seg_pill)));
    assert!(!ctrl_card.overlaps(seg_ah_aabb));
    assert!(
        bracket_segs
            .iter()
            .any(|&s| segment_interior_overlap_length(s, ctrl_card) > 0.0),
        "control callout card {ctrl_card:?} must intersect a growthArrow bracket segment"
    );
    let (with_card, with_leader) = find_callout_card_and_leader(&seg_unclipped, "Hi");
    assert_ne!(
        with_card, ctrl_card,
        "callout must shift away from growthArrow bracket segment"
    );
    for &s in &bracket_segs {
        assert_eq!(segment_interior_overlap_length(s, with_card), 0.0);
        assert!(!segments_intersect(with_leader, s));
    }

    // (b) lateral wing of growthArrow arrowhead AABB strictly away from pill and ALL bracket segments
    //     (fails if `obs.rects.push(chosen.arrowhead_aabb)` is removed even when `obs.segments` remains).
    let wing_label = "K";
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let ah_vp_probe = ChartViewport::new(pt(360.0), pt(280.0)).unwrap();
    let ah_resolved = theme.resolve_viewport(ah_vp_probe).unwrap();
    let measured_wing = shaper.measure_text(
        wing_label,
        &TextMeasureStyle {
            families: &families,
            size: ah_resolved.typography.value_size,
            weight: 500,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: false,
        },
    );
    let wing_card_w = f64::from(measured_wing.width.get()) + 12.0; // 2 * CALLOUT_CARD_PAD_X_REGULAR_PT (6.0)
    let wing_asc =
        f64::from(measured_wing.ascent.get()).max(f64::from(measured_wing.cap_height.get()));
    let wing_card_h = (wing_asc + f64::from(measured_wing.descent.get()))
        .max(f64::from(measured_wing.cap_height.get()))
        + 7.0; // 2 * CALLOUT_CARD_PAD_Y_REGULAR_PT (3.5)
    // Choose slot step so slot 10's N card left edge lands ~1.25pt right of slot 9's center (inside the 2.75pt arrowhead wing,
    // strictly right of x = ec where all bracket segments terminate).
    let target_step = 0.5 * wing_card_w + 1.25;
    let slot_count = 32_usize;
    let ah_cats: Vec<String> = (0..slot_count).map(|i| format!("{i}")).collect();
    let ah_frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ah_cats,
        domain_values: vec![0.0, 300.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::AutoFit,
        explicit_lim: Some((0.0, 300.0)),
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: Some(std::num::NonZeroUsize::new(2).unwrap()),
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let probe_solved =
        crate::charts::cartesian::solve_plot_box(&ah_frame, ah_vp_probe, &theme, &shaper).unwrap();
    let chrome_w = 360.0 - f64::from(probe_solved.plot_box.width().get());
    let ah_vp = ChartViewport::new(
        pt((chrome_w + target_step * (slot_count as f64)) as f32),
        pt(280.0),
    )
    .unwrap();
    let render_ah_case = |include_arrow: bool| {
        crate::charts::cartesian::render_cartesian_frame_with(
            &ah_frame,
            ah_vp,
            &theme,
            &shaper,
            |ctx| {
                let pb = ctx.plot_box;
                let anchor_y = f64::from(ctx.value_scale.map(150.0)?.get());
                let end_tip_y = anchor_y - TIP_GAP_REGULAR_PT;
                // Set N card top inside `[arrow_base_y, end_tip_y]` (`end_tip_y - 3.5`), strictly below `bridge_y = end_tip_y - 8.0`.
                let callout_ay = (end_tip_y - 3.5) + wing_card_h + 14.0;
                let callout_val = 300.0
                    * (1.0 - (callout_ay - f64::from(pb.y().get())) / f64::from(pb.height().get()));
                let mut marks = Vec::new();
                if include_arrow {
                    marks.push(arrow(0, 9, 150.0, 150.0, "+0%", None));
                }
                marks.push(ChartMark::Callout(CalloutMark {
                    category_index: 10,
                    value: callout_val,
                    text: wing_label.to_owned(),
                    color: None,
                    style: crate::spec::CalloutStyle::Card,
                    leader_style: crate::spec::CalloutLeaderStyle::Straight,
                    pointer: crate::spec::CalloutPointer::None,
                }));
                crate::charts::marks::finalize_overlay_marks_and_collisions(
                    ctx,
                    &marks,
                    crate::charts::marks::AxisLimitKind::Explicit,
                    "chart labels overlap",
                    &mut [],
                    &crate::charts::marks::SeriesObstacles::default(),
                    crate::charts::marks::PrimaryOverlayContext::default(),
                )
            },
        )
        .unwrap()
    };
    let ah_ctrl = render_ah_case(false);
    let ah_with = render_ah_case(true);
    assert!(ah_with.diagnostics.is_empty(), "{:?}", ah_with.diagnostics);
    let (ah_ctrl_card, _) = find_callout_card_and_leader(
        &unclipped_after_clip_rect(&ah_ctrl.scene.primitives),
        wing_label,
    );
    let ah_unclipped = unclipped_after_clip_rect(&ah_with.scene.primitives);
    let (ah_ga_idx, ah_pill, _, _) = find_pill_and_text(&ah_unclipped, "+0%");
    let ChartPrimitive::Polygon { points: ah_pts, .. } = &ah_unclipped[ah_ga_idx - 2] else {
        panic!("expected Polygon");
    };
    let ah_aabb = Aabb::from_ltrb(
        f64::from(ah_pts[1].x.get()).min(f64::from(ah_pts[2].x.get())),
        f64::from(ah_pts[0].y.get()).min(f64::from(ah_pts[1].y.get())),
        f64::from(ah_pts[1].x.get()).max(f64::from(ah_pts[2].x.get())),
        f64::from(ah_pts[0].y.get()).max(f64::from(ah_pts[1].y.get())),
    );
    let mut ah_segs = Vec::new();
    for p in &ah_unclipped {
        if let ChartPrimitive::Path { commands, .. } = p {
            ah_segs.extend(path_segments(commands));
        }
    }
    // Also include end_corner -> end_tip centerline segment to verify strict isolation from `obs.segments`.
    let tip_x = f64::from(ah_pts[0].x.get());
    assert!(
        ah_ctrl_card.left > tip_x,
        "control card left ({}) must lie strictly right of arrowhead centerline x ({tip_x})",
        ah_ctrl_card.left
    );
    assert!(!ah_ctrl_card.overlaps(Aabb::from_rect(ah_pill)));
    for &s in &ah_segs {
        assert_eq!(segment_interior_overlap_length(s, ah_ctrl_card), 0.0);
    }
    assert!(
        ah_ctrl_card.overlap_area(ah_aabb) > 0.0,
        "control card {ah_ctrl_card:?} must overlap arrowhead lateral wing {ah_aabb:?}"
    );
    let (ah_with_card, _) = find_callout_card_and_leader(&ah_unclipped, wing_label);
    assert_ne!(
        ah_with_card, ah_ctrl_card,
        "callout must shift away from growthArrow arrowhead AABB"
    );
    assert_eq!(ah_with_card.overlap_area(ah_aabb), 0.0);
}

#[test]
fn c06_scenario_10_chart_too_small_missing_glyph_parity_invalid_lim_and_collision() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // (a) MISSING_GLYPH parity across readable and CHART_TOO_SMALL viewports.
    let mg_spec = timeline_spec(
        &["A", "B", "C"],
        vec![50.0, 80.0, 120.0],
        false,
        None,
        vec![arrow(0, 2, 50.0, 120.0, "+\u{4E2D}\u{6587}", None)],
    );
    let readable = render_timeline_bars(
        &mg_spec,
        ChartViewport::new(pt(420.0), pt(240.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let tiny = render_timeline_bars(
        &mg_spec,
        ChartViewport::new(pt(90.0), pt(70.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        tiny.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let readable_mg: Vec<&str> = readable
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::MissingGlyph)
        .map(|d| d.message.as_str())
        .collect();
    let tiny_mg: Vec<&str> = tiny
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::MissingGlyph)
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(readable_mg, vec!["missing glyphs: U+4E2D, U+6587"]);
    assert_eq!(tiny_mg, readable_mg);

    // Invalid explicit_lim passthrough leaves frame_spec pads and missing_glyphs untouched, and
    // render_timeline_bars surfaces the canonical explicit_lim ChartError.
    let resolved_vp = theme
        .resolve_viewport(ChartViewport::new(pt(420.0), pt(240.0)).unwrap())
        .unwrap();
    for bad_lim in [
        (100.0, 100.0),
        (120.0, 50.0),
        (f64::NAN, 10.0),
        (0.0, f64::INFINITY),
        (-1e308, 1e308),
    ] {
        let mut frame = CartesianFrameSpec {
            orientation: ChartOrientation::Vertical,
            categories: vec!["A".to_owned(), "B".to_owned()],
            domain_values: vec![10.0, 20.0],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::ZeroAnchored,
            explicit_lim: Some(bad_lim),
            band_padding: 0.34,
            axis_label: None,
            value_fmt: None,
            secondary_axis: None,
            forecast_start: None,
            forecast_tick_color: None,
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: pt(3.0),
            bottom_pad: pt(2.0),
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
            chrome: crate::charts::CartesianChrome::default(),
        };
        let mut mg = Vec::new();
        apply_growth_arrow_frame_pads(
            &mut frame,
            &mg_spec.marks,
            crate::charts::marks::GrowthArrowPadOptions {
                primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
                clustered_series_count: None,
            },
            resolved_vp,
            &theme,
            &shaper,
            &mut mg,
        )
        .unwrap();
        assert_eq!(frame.top_pad, pt(3.0));
        assert_eq!(frame.bottom_pad, pt(2.0));
        assert!(mg.is_empty());

        let bad_spec = timeline_spec(
            &["A", "B", "C"],
            vec![50.0, 80.0, 120.0],
            false,
            Some(bad_lim),
            mg_spec.marks.clone(),
        );
        assert!(matches!(
            render_timeline_bars(
                &bad_spec,
                ChartViewport::new(pt(420.0), pt(240.0)).unwrap(),
                &theme,
                &shaper
            ),
            Err(ChartError::InvalidInput {
                field: "explicit_lim" | "min_val" | "max_val",
                ..
            })
        ));
    }

    // (b) Tight viewport where pill label is wider than entire viewport triggers ChartLabelCollision.
    let tight_spec = timeline_spec(
        &["A", "B"],
        vec![50.0, 80.0],
        false,
        None,
        vec![arrow(
            0,
            1,
            50.0,
            80.0,
            "EXTREMELY LONG GROWTH ARROW LABEL THAT EXCEEDS CHART VIEWPORT WIDTH BY FAR",
            None,
        )],
    );
    let tight_out = render_timeline_bars(
        &tight_spec,
        ChartViewport::new(pt(160.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        tight_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision),
        "expected ChartLabelCollision, got {:?}",
        tight_out.diagnostics
    );
}

#[test]
fn c06_scenario_11_all_eight_cartesian_presets_and_arrow_free_regression() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    let assert_preset_clean_and_deterministic =
        |name: &str, label: &str, render: &dyn Fn() -> Result<ChartOutput, ChartError>| {
            let out_a = render().unwrap();
            let out_b = render().unwrap();
            assert!(
                out_a.diagnostics.is_empty(),
                "{name}: {:?}",
                out_a.diagnostics
            );
            assert_eq!(out_a, out_b, "{name} output must be deterministic");
            let unclipped = unclipped_after_clip_rect(&out_a.scene.primitives);
            let _ = find_pill_and_text(&unclipped, label);
        };

    // 1. timelineBars
    let tb_no = timeline_spec(
        &["A", "B", "C"],
        vec![100.0, 130.0, 160.0],
        true,
        None,
        vec![],
    );
    let mut tb_yes = tb_no.clone();
    tb_yes.marks.push(arrow(0, 2, 100.0, 160.0, "+60%", None));
    assert_preset_clean_and_deterministic("timelineBars", "+60%", &|| {
        render_timeline_bars(&tb_yes, vp, &theme, &shaper)
    });
    assert_eq!(
        render_timeline_bars(&tb_no, vp, &theme, &shaper).unwrap(),
        render_timeline_bars(&tb_no, vp, &theme, &shaper).unwrap()
    );

    // 2. stackedTimelineBars
    let stb_yes = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![60.0, 75.0, 90.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![40.0, 55.0, 70.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: true,
        segment_labels: crate::spec::SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![arrow(0, 2, 100.0, 160.0, "+60%", None)],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    assert_preset_clean_and_deterministic("stackedTimelineBars", "+60%", &|| {
        render_stacked_timeline_bars(&stb_yes, vp, &theme, &shaper)
    });

    // 3. groupedBars
    let gb_yes = GroupedBarsInput {
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![80.0, 100.0, 120.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![90.0, 110.0, 140.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![arrow(0, 2, 90.0, 140.0, "+56%", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert_preset_clean_and_deterministic("groupedBars", "+56%", &|| {
        render_grouped_bars(&gb_yes, vp, &theme, &shaper)
    });

    // 4. varianceBridge
    let vb_yes = VarianceBridgeInput {
        steps: vec![
            VarianceBridgeStepInput {
                label: "FY24".to_owned(),
                kind: BridgeStepKind::Total,
                value: 100.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "Vol".to_owned(),
                kind: BridgeStepKind::Delta,
                value: 25.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "FX".to_owned(),
                kind: BridgeStepKind::Delta,
                value: -10.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "FY25".to_owned(),
                kind: BridgeStepKind::Total,
                value: 115.0,
                color: None,
                value_label: None,
            },
        ],
        total_color: None,
        positive_color: None,
        negative_color: None,
        total_label: None,
        positive_label: None,
        negative_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![arrow(0, 3, 100.0, 115.0, "+15%", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert_preset_clean_and_deterministic("varianceBridge", "+15%", &|| {
        render_variance_bridge(&vb_yes, vp, &theme, &shaper)
    });

    // 5. multiScenarioLines
    let msl_yes = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec![
            "Q1".to_owned(),
            "Q2".to_owned(),
            "Q3".to_owned(),
            "Q4".to_owned(),
        ],
        series: vec![LineSeriesInput {
            name: "Base".to_owned(),
            values: vec![Some(100.0), Some(115.0), Some(130.0), Some(150.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![arrow(0, 3, 100.0, 150.0, "+50%", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert_preset_clean_and_deterministic("multiScenarioLines", "+50%", &|| {
        render_multi_scenario_lines(&msl_yes, vp, &theme, &shaper)
    });

    // 6. horizontalBars
    let hb_yes = horizontal_spec(
        &["A", "B", "C"],
        vec![90.0, 120.0, 150.0],
        true,
        None,
        vec![arrow(0, 2, 90.0, 150.0, "+67%", None)],
    );
    assert_preset_clean_and_deterministic("horizontalBars", "+67%", &|| {
        render_horizontal_bars(&hb_yes, vp, &theme, &shaper)
    });

    // 7. groupedHorizontalBars
    let ghb_yes = GroupedHorizontalBarsInput {
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "FY24".to_owned(),
                values: vec![70.0, 95.0, 120.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "FY25".to_owned(),
                values: vec![85.0, 110.0, 145.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![arrow(0, 2, 85.0, 145.0, "+71%", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert_preset_clean_and_deterministic("groupedHorizontalBars", "+71%", &|| {
        render_grouped_horizontal_bars(&ghb_yes, vp, &theme, &shaper)
    });

    // 8. footballField
    let ff_yes = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 80.0,
                    high: 130.0,
                    midpoint: Some(105.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Comps".to_owned(),
                    low: 95.0,
                    high: 160.0,
                    midpoint: Some(128.0),
                    color: None,
                },
            ],
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        domain_mode: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![arrow(0, 1, 130.0, 160.0, "+23%", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert_preset_clean_and_deterministic("footballField", "+23%", &|| {
        render_football_field(&ff_yes, vp, &theme, &shaper)
    });

    // Arrow-free apply_growth_arrow_frame_pads leaves all 4 pads bit-identical.
    let resolved_vp = theme.resolve_viewport(vp).unwrap();
    let mut frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: vec!["A".to_owned(), "B".to_owned()],
        domain_values: vec![10.0, 20.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: None,
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        top_pad: pt(1.25),
        bottom_pad: pt(2.5),
        right_pad: pt(3.75),
        left_pad: pt(4.0),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let before = frame.clone();
    let mut mg = Vec::new();
    apply_growth_arrow_frame_pads(
        &mut frame,
        &[ChartMark::ReferenceLine(ReferenceLineMark {
            value: 15.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        })],
        crate::charts::marks::GrowthArrowPadOptions {
            primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
            clustered_series_count: None,
        },
        resolved_vp,
        &theme,
        &shaper,
        &mut mg,
    )
    .unwrap();
    assert_eq!(frame, before);
    assert!(mg.is_empty());
}

#[test]
fn overlay_polish_scenario_1_vertical_stem_breaks_around_inline_line_overlay_label() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(433.0), pt(271.8)).unwrap();

    // Positive bars where start slot 0's secondary lineOverlay `show_values` label sits directly
    // on slot 0's upward growthArrow stem.
    let spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY22", "FY23", "FY24", "FY25", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![150.0, 200.0, 250.0, 300.0, 350.0, 400.0, 750.0],
        forecast_start: Some(4),
        actual_color: None,
        forecast_color: None,
        actual_label: Some("Actual".to_owned()),
        forecast_label: Some("Forecast".to_owned()),
        axis_label: Some("USD Millions".to_owned()),
        value_fmt: Some(crate::format::ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            arrow(0, 6, 150.0, 750.0, "+30.8% CAGR", None),
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![
                    Some(0.32),
                    Some(0.34),
                    Some(0.36),
                    Some(0.40),
                    Some(0.45),
                    Some(0.50),
                    Some(0.55),
                ],
                axis: LineOverlayAxis::Secondary {
                    axis_label: Some("Gross Margin".to_owned()),
                    value_fmt: Some(crate::format::ValueFormatSpec::parse("{:.0%}").unwrap()),
                    y_lim: Some((0.0, 0.80)),
                    domain_mode: None,
                },
                label: Some("Gross Margin %".to_owned()),
                color: None,
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
                show_values: true,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };

    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let unclipped = unclipped_after_clip_rect(&out.scene.primitives);
    let (pill_idx, pill_rect, _, _) = find_pill_and_text(&unclipped, "+30.8% CAGR");
    let ChartPrimitive::Polygon { points, .. } = &unclipped[pill_idx - 2] else {
        panic!("expected arrowhead Polygon");
    };
    assert!(
        points[0].y > points[1].y,
        "vertical growthArrow must stay on preferred High side (arrowhead pointing DOWN)"
    );

    let clipped: Vec<_> = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::ClipRect { children, .. } => {
                Some(ChartPrimitive::iter_leaves(children).collect())
            }
            _ => None,
        })
        .unwrap();
    let bar_rects: Vec<Aabb> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect { rect, .. } => Some(Aabb::from_rect(*rect)),
            _ => None,
        })
        .collect();
    let min_bar_top = bar_rects
        .iter()
        .map(|b| b.top)
        .fold(f64::INFINITY, f64::min);
    assert!(
        f64::from(pill_rect.bottom().unwrap().get()) < min_bar_top,
        "pill must stay above all bars"
    );

    let resolved_vp = theme.resolve_viewport(vp).unwrap();
    let label_32_box =
        measure_value_label_aabb(&unclipped, "32%", 500, resolved_vp, &theme, &shaper);
    // Locate the bracket Path(s) right before the arrowhead Polygon.
    let mut bracket_paths: Vec<&[PathCommand]> = Vec::new();
    let mut k = pill_idx - 2;
    while k > 0 {
        k -= 1;
        if let ChartPrimitive::Path { commands, .. } = &unclipped[k] {
            bracket_paths.push(commands.as_slice());
        } else {
            break;
        }
    }
    bracket_paths.reverse();
    assert!(!bracket_paths.is_empty(), "expected bracket Path(s)");

    // Confirm the horizontal bridge stays clear of bars and left stem breaks cleanly around "32%".
    let left_cmds = bracket_paths[0];
    let left_segs = path_segments(left_cmds);
    let stem_x = left_segs[0].x1;
    let vertical_stem_pieces: Vec<Segment2D> = left_segs
        .iter()
        .copied()
        .filter(|s| (s.x1 - stem_x).abs() < 1e-4 && (s.x2 - stem_x).abs() < 1e-4)
        .collect();
    assert!(
        vertical_stem_pieces.len() >= 2,
        "expected left stem at x={stem_x} to break around inline '32%' label {label_32_box:?}, got {vertical_stem_pieces:?}"
    );
    for seg in &vertical_stem_pieces {
        let seg_top = seg.y1.min(seg.y2);
        let seg_bot = seg.y1.max(seg.y2);
        assert!(
            seg_bot <= label_32_box.top - 1.5 + CLEARANCE_EPS_PT
                || seg_top >= label_32_box.bottom + 1.5 - CLEARANCE_EPS_PT,
            "left stem piece {seg:?} violated >= 1.5pt clearance around '32%' box {label_32_box:?}"
        );
    }
    // Mitered elbow join preserved: last vertical stem LineTo followed directly by horizontal LineTo.
    let has_mitered_elbow = left_cmds.windows(2).any(|w| {
        matches!(
            w,
            [PathCommand::LineTo(corner), PathCommand::LineTo(next)]
                if (f64::from(corner.x.get()) - stem_x).abs() < 1e-4
                    && (f64::from(next.y.get()) - f64::from(corner.y.get())).abs() < 1e-4
                    && (f64::from(next.x.get()) - f64::from(corner.x.get())).abs() > 1.0
        )
    });
    assert!(
        has_mitered_elbow,
        "expected mitered elbow LineTo->LineTo in left bracket arm: {left_cmds:?}"
    );

    // Bridge segments must have zero interior overlap with any bar rect.
    for cmds in &bracket_paths {
        for seg in path_segments(cmds) {
            if (seg.y1 - seg.y2).abs() < 1e-4 {
                for &bar in &bar_rects {
                    assert_eq!(
                        segment_interior_overlap_length(seg, bar),
                        0.0,
                        "horizontal bridge {seg:?} crossed bar {bar:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn overlay_polish_scenario_2_horizontal_football_field_inner_anchor_stays_high_and_breaks_stem() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(583.0), pt(310.0)).unwrap();

    let spec = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "52-Week Trading".to_owned(),
                    low: 52.0,
                    high: 91.0,
                    midpoint: Some(84.5),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "DCF (Perpetuity)".to_owned(),
                    low: 98.0,
                    high: 134.0,
                    midpoint: Some(116.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "EV / EBITDA Comps".to_owned(),
                    low: 90.0,
                    high: 126.0,
                    midpoint: Some(108.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Street Target".to_owned(),
                    low: 102.0,
                    high: 132.0,
                    midpoint: Some(118.0),
                    color: None,
                },
            ],
            bar_color: None,
            range_label: Some("Implied Range".to_owned()),
        },
        midpoint_color: None,
        midpoint_label: Some("Midpoint".to_owned()),
        axis_label: Some("USD per Share".to_owned()),
        value_fmt: Some(crate::format::ValueFormatSpec::parse("${:,.0f}").unwrap()),
        x_lim: None,
        domain_mode: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![arrow(0, 3, 84.5, 118.0, "+$33.50 (+39.6%)", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };

    let out = render_football_field(&spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let unclipped = unclipped_after_clip_rect(&out.scene.primitives);
    let (pill_idx, pill_rect, _, _) = find_pill_and_text(&unclipped, "+$33.50 (+39.6%)");
    let ChartPrimitive::Polygon { points, .. } = &unclipped[pill_idx - 2] else {
        panic!("expected arrowhead Polygon");
    };
    assert!(
        points[0].x < points[1].x,
        "horizontal growthArrow must stay on High (right) side (arrowhead pointing LEFT)"
    );
    let ChartPrimitive::Path { commands, .. } = &unclipped[pill_idx - 3] else {
        panic!("expected bracket Path");
    };
    let segs = path_segments(commands);
    let bridge_seg = segs
        .iter()
        .copied()
        .find(|s| (s.x1 - s.x2).abs() < 1e-4 && (s.y2 - s.y1).abs() > 1.0)
        .expect("expected vertical bridge segment");
    assert!(
        f64::from(pill_rect.x().get()) > bridge_seg.x1,
        "pill must sit to the right of the vertical bridge"
    );

    let clipped: Vec<_> = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::ClipRect { children, .. } => {
                Some(ChartPrimitive::iter_leaves(children).collect())
            }
            _ => None,
        })
        .unwrap();
    let bar_rects: Vec<Aabb> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect { rect, .. } => Some(Aabb::from_rect(*rect)),
            _ => None,
        })
        .collect();
    for &bar in &bar_rects {
        assert_eq!(
            segment_interior_overlap_length(bridge_seg, bar),
            0.0,
            "vertical bridge {bridge_seg:?} cut intermediate bar {bar:?}"
        );
    }

    let resolved_vp = theme.resolve_viewport(vp).unwrap();
    let label_91_box =
        measure_value_label_aabb(&unclipped, "$91", 500, resolved_vp, &theme, &shaper);
    let row0_y = segs[0].y1;
    let row0_pieces: Vec<Segment2D> = segs
        .iter()
        .copied()
        .filter(|s| (s.y1 - row0_y).abs() < 1e-4 && (s.y2 - row0_y).abs() < 1e-4)
        .collect();
    assert!(
        row0_pieces.len() >= 2,
        "expected row 0 rightward stem to break around '$91' box {label_91_box:?}, got {row0_pieces:?}"
    );
    for seg in &row0_pieces {
        let seg_l = seg.x1.min(seg.x2);
        let seg_r = seg.x1.max(seg.x2);
        assert!(
            seg_r <= label_91_box.left - 1.5 + CLEARANCE_EPS_PT
                || seg_l >= label_91_box.right + 1.5 - CLEARANCE_EPS_PT,
            "row 0 stem piece {seg:?} violated >= 1.5pt clearance around '$91' {label_91_box:?}"
        );
    }
}

#[test]
fn overlay_polish_scenario_3_opposite_side_fallback_when_preferred_overflows_viewport() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();

    // Unpadded top (`top_pad: ZERO`) with anchors pinned near `y_max = 100.0`: `High` overflows
    // top of viewport (`viewport_overflow_area > 0`), while `Low` fits cleanly inside `plot_box`.
    let frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        domain_values: vec![0.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((0.0, 100.0)),
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let marks = vec![arrow(0, 2, 98.0, 99.0, "+1%", None)];
    let out = crate::charts::render_cartesian_frame_with(&frame, vp, &theme, &shaper, |ctx| {
        crate::charts::marks::finalize_overlay_marks_and_collisions(
            ctx,
            &marks,
            crate::charts::marks::AxisLimitKind::Explicit,
            "chart labels overlap",
            &mut [],
            &crate::charts::marks::SeriesObstacles::default(),
            crate::charts::marks::PrimaryOverlayContext::default(),
        )
    })
    .unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let u_low = unclipped_after_clip_rect(&out.scene.primitives);
    let (pill_idx, _, _, _) = find_pill_and_text(&u_low, "+1%");
    let ChartPrimitive::Polygon { points, .. } = u_low[pill_idx - 2] else {
        panic!("expected arrowhead Polygon");
    };
    assert!(
        points[0].y < points[1].y,
        "bracket must fall back to Low side (arrowhead pointing UP) when High overflows viewport"
    );
}

#[test]
fn overlay_polish_scenario_4_deferred_mutual_gap_break_and_unoccluded_parity() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // (a1) Unoccluded VerticalStraddle emits two 3-command [MoveTo, LineTo, LineTo] arms flush to pill.
    let wide = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![80.0, 90.0, 100.0, 110.0, 120.0],
        false,
        Some((0.0, 200.0)),
        vec![arrow(0, 4, 80.0, 120.0, "+50%", None)],
    );
    let wide_out = render_timeline_bars(&wide, vp, &theme, &shaper).unwrap();
    assert!(
        wide_out.diagnostics.is_empty(),
        "{:?}",
        wide_out.diagnostics
    );
    let wu = unclipped_after_clip_rect(&wide_out.scene.primitives);
    let (wp_idx, wp_rect, _, _) = find_pill_and_text(&wu, "+50%");
    let ChartPrimitive::Path {
        commands: left_arm, ..
    } = &wu[wp_idx - 4]
    else {
        panic!("expected left straddle Path");
    };
    let ChartPrimitive::Path {
        commands: right_arm,
        ..
    } = &wu[wp_idx - 3]
    else {
        panic!("expected right straddle Path");
    };
    assert_eq!(left_arm.len(), 3);
    assert_eq!(right_arm.len(), 3);
    let [
        PathCommand::MoveTo(_),
        PathCommand::LineTo(_),
        PathCommand::LineTo(lp),
    ] = left_arm.as_slice()
    else {
        panic!("unexpected left straddle commands: {left_arm:?}");
    };
    let [
        PathCommand::MoveTo(rp),
        PathCommand::LineTo(_),
        PathCommand::LineTo(_),
    ] = right_arm.as_slice()
    else {
        panic!("unexpected right straddle commands: {right_arm:?}");
    };
    assert!((f64::from(lp.x.get()) - f64::from(wp_rect.x().get())).abs() < 1e-4);
    assert!((f64::from(rp.x.get()) - f64::from(wp_rect.right().unwrap().get())).abs() < 1e-4);

    // (a2) Unoccluded Continuous emits one 4-command [MoveTo, LineTo, LineTo, LineTo] path.
    let narrow = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![80.0, 120.0, 90.0, 90.0, 90.0],
        false,
        Some((0.0, 200.0)),
        vec![arrow(0, 1, 80.0, 120.0, "+50.0% YoY expansion", None)],
    );
    let narrow_out = render_timeline_bars(&narrow, vp, &theme, &shaper).unwrap();
    assert!(
        narrow_out.diagnostics.is_empty(),
        "{:?}",
        narrow_out.diagnostics
    );
    let nu = unclipped_after_clip_rect(&narrow_out.scene.primitives);
    let (np_idx, _, _, _) = find_pill_and_text(&nu, "+50.0% YoY expansion");
    let ChartPrimitive::Path { commands: cont, .. } = &nu[np_idx - 3] else {
        panic!("expected Continuous Path");
    };
    assert!(matches!(
        cont.as_slice(),
        [
            PathCommand::MoveTo(_),
            PathCommand::LineTo(_),
            PathCommand::LineTo(_),
            PathCommand::LineTo(_)
        ]
    ));

    // (b) Two arrows where the SECOND arrow's placed pill straddles across the FIRST arrow's left stem:
    // Arrow 1's bridge sits right near the top viewport edge (`top_pad = 30pt`, `end_value = 195`)
    // leaving no room above it, so Arrow 2 (`0 -> 2, 50 -> 50`) stays inside the plot and its pill
    // straddles directly across Arrow 1's vertical stem at slot 1.
    let mutual_frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        domain_values: vec![0.0, 200.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((0.0, 200.0)),
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        top_pad: pt(18.0),
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let mutual_marks = vec![
        arrow(1, 3, 0.0, 200.0, "+200", None),
        arrow(0, 2, 100.0, 100.0, "FLAT", None),
    ];
    let m_out =
        crate::charts::render_cartesian_frame_with(&mutual_frame, vp, &theme, &shaper, |ctx| {
            let block_low = crate::charts::marks::SeriesObstacles {
                rects: vec![Aabb::from_ltrb(0.0, 215.0, 460.0, 260.0)],
                segments: Vec::new(),
                areas: Vec::new(),
            };
            crate::charts::marks::finalize_overlay_marks_and_collisions(
                ctx,
                &mutual_marks,
                crate::charts::marks::AxisLimitKind::Explicit,
                "overlap",
                &mut [],
                &block_low,
                crate::charts::marks::PrimaryOverlayContext::default(),
            )
        })
        .unwrap();
    assert!(m_out.diagnostics.is_empty(), "{:?}", m_out.diagnostics);
    let mu = unclipped_after_clip_rect(&m_out.scene.primitives);
    for p in &mu {
        if let ChartPrimitive::Path { commands, .. } = p {
            assert!(!commands.is_empty(), "must never emit empty Path");
        }
    }
    let (p1_idx, _, _, _) = find_pill_and_text(&mu, "+200");
    let (_, p2_rect, _, _) = find_pill_and_text(&mu, "FLAT");
    let p2_aabb = Aabb::from_rect(p2_rect);
    let mut a1_paths = Vec::new();
    let mut k = p1_idx - 2;
    while k > 0 {
        k -= 1;
        if let ChartPrimitive::Path { commands, .. } = &mu[k] {
            a1_paths.push(commands.as_slice());
        } else {
            break;
        }
    }
    a1_paths.reverse();
    let a1_left_segs = path_segments(a1_paths[0]);
    let stem_x = a1_left_segs[0].x1;
    assert!(
        stem_x > p2_aabb.left && stem_x < p2_aabb.right,
        "expected arrow 2 pill {p2_aabb:?} to straddle arrow 1 stem x={stem_x}"
    );
    let stem_pieces: Vec<Segment2D> = a1_left_segs
        .iter()
        .copied()
        .filter(|s| (s.x1 - stem_x).abs() < 1e-4 && (s.x2 - stem_x).abs() < 1e-4)
        .collect();
    assert!(
        stem_pieces.len() >= 2,
        "arrow 1 stem must defer-break around arrow 2 pill {p2_aabb:?}, got {stem_pieces:?}"
    );
    for seg in stem_pieces {
        let top = seg.y1.min(seg.y2);
        let bot = seg.y1.max(seg.y2);
        assert!(
            bot <= p2_aabb.top - 1.5 + CLEARANCE_EPS_PT
                || top >= p2_aabb.bottom + 1.5 - CLEARANCE_EPS_PT,
            "arrow 1 stem piece {seg:?} violated >= 1.5pt clearance around arrow 2 pill {p2_aabb:?}"
        );
    }

    // (c) Direct API: a giant hard obstacle consuming an entire bracket emits zero empty Paths.
    let frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["A", "B"].into_iter().map(str::to_owned).collect(),
        domain_values: vec![0.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((0.0, 100.0)),
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        top_pad: pt(40.0),
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let giant = Rect::new(pt(0.0), pt(0.0), pt(460.0), pt(260.0)).unwrap();
    let marks = vec![arrow(0, 1, 50.0, 50.0, "0%", None)];
    let g_out = crate::charts::render_cartesian_frame_with(&frame, vp, &theme, &shaper, |ctx| {
        crate::charts::marks::finalize_overlay_marks_and_collisions(
            ctx,
            &marks,
            crate::charts::marks::AxisLimitKind::Explicit,
            "overlap",
            &mut [crate::charts::marks::PrimaryLabelEntry::obstacle_only(
                giant,
            )],
            &crate::charts::marks::SeriesObstacles::default(),
            crate::charts::marks::PrimaryOverlayContext::default(),
        )
    })
    .unwrap();
    let path_count = crate::charts::tests::iter_unclipped_leaves(&g_out.scene.primitives)
        .filter(|p| matches!(p, ChartPrimitive::Path { .. }))
        .count();
    assert_eq!(
        path_count, 0,
        "fully occluded bracket arm must be omitted instead of emitting an empty Path"
    );
}

#[test]
fn overlay_polish_scenario_7_closed_form_deficit_pad_reservation() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(433.0), pt(271.8)).unwrap();

    // (a) Generous tick-rounded headroom `[204, 306, 432, 576, 742]` (auto domain [0, 1000]) -> top_pad == 0pt.
    let base_a = timeline_spec(
        &["Y1", "Y2", "Y3", "Y4", "Y5"],
        vec![204.0, 306.0, 432.0, 576.0, 742.0],
        true,
        None,
        vec![],
    );
    let arrow_a = timeline_spec(
        &["Y1", "Y2", "Y3", "Y4", "Y5"],
        vec![204.0, 306.0, 432.0, 576.0, 742.0],
        true,
        None,
        vec![arrow(0, 4, 204.0, 742.0, "+38% CAGR", None)],
    );
    let out_base_a = render_timeline_bars(&base_a, vp, &theme, &shaper).unwrap();
    let out_arrow_a = render_timeline_bars(&arrow_a, vp, &theme, &shaper).unwrap();
    assert!(
        out_arrow_a.diagnostics.is_empty(),
        "{:?}",
        out_arrow_a.diagnostics
    );
    assert_eq!(
        out_arrow_a.scene.plot_box.height(),
        out_base_a.scene.plot_box.height(),
        "ample in-plot headroom must reclaim full top_pad"
    );
    assert_eq!(
        out_arrow_a.scene.plot_box.y(),
        out_base_a.scene.plot_box.y()
    );

    // (b) Wide vertical `Straddle` at 180/200 fits cleanly in headroom with 0pt pad, while
    // tighter 185/200 reserves strictly positive top_pad with zero collisions.
    let base_b = timeline_spec(
        &["A", "B", "C"],
        vec![100.0, 140.0, 180.0],
        false,
        None,
        vec![],
    );
    let arrow_b = timeline_spec(
        &["A", "B", "C"],
        vec![100.0, 140.0, 180.0],
        false,
        None,
        vec![arrow(0, 2, 100.0, 180.0, "+80%", None)],
    );
    let ob_base = render_timeline_bars(&base_b, vp, &theme, &shaper).unwrap();
    let ob_arrow = render_timeline_bars(&arrow_b, vp, &theme, &shaper).unwrap();
    assert!(
        ob_arrow.diagnostics.is_empty(),
        "{:?}",
        ob_arrow.diagnostics
    );
    assert_eq!(
        ob_arrow.scene.plot_box.y(),
        ob_base.scene.plot_box.y(),
        "180/200 wide Straddle bracket must fit with 0pt top_pad"
    );

    let base_b_tight = timeline_spec(
        &["A", "B", "C"],
        vec![100.0, 140.0, 185.0],
        false,
        None,
        vec![],
    );
    let arrow_b_tight = timeline_spec(
        &["A", "B", "C"],
        vec![100.0, 140.0, 185.0],
        false,
        None,
        vec![arrow(0, 2, 100.0, 185.0, "+85%", None)],
    );
    let obt_base = render_timeline_bars(&base_b_tight, vp, &theme, &shaper).unwrap();
    let obt_arrow = render_timeline_bars(&arrow_b_tight, vp, &theme, &shaper).unwrap();
    assert!(
        obt_arrow.diagnostics.is_empty(),
        "{:?}",
        obt_arrow.diagnostics
    );
    // Check direct frame pad reservation on 180/200 (`0pt`) vs 185/200 (`> 0pt`, even when small
    // enough to sit under `0.5 * tick_h` overhang), plus visible `plot_box.y()` shift at 188/200.
    let resolved_vp = theme.resolve_viewport(vp).unwrap();
    let probe_pad = |peak: f64, label: &str| -> Pt {
        let mut f = CartesianFrameSpec {
            orientation: ChartOrientation::Vertical,
            categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
            domain_values: vec![100.0, 140.0, peak],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::ZeroAnchored,
            explicit_lim: None,
            band_padding: crate::charts::TIMELINE_BARS_BAND_PADDING,
            axis_label: None,
            value_fmt: None,
            secondary_axis: None,
            forecast_start: None,
            forecast_tick_color: None,
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
            chrome: crate::charts::CartesianChrome::default(),
        };
        let mut mg = Vec::new();
        apply_growth_arrow_frame_pads(
            &mut f,
            &[arrow(0, 2, 100.0, peak, label, None)],
            crate::charts::marks::GrowthArrowPadOptions {
                primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
                clustered_series_count: None,
            },
            resolved_vp,
            &theme,
            &shaper,
            &mut mg,
        )
        .unwrap();
        f.top_pad
    };
    assert_eq!(probe_pad(180.0, "+80%"), Pt::ZERO);
    let pad_185 = probe_pad(185.0, "+85%");
    assert!(
        pad_185 > Pt::ZERO,
        "tighter 185/200 Straddle bracket must reserve positive top_pad (got {pad_185:?}; plot_y {} vs {})",
        obt_arrow.scene.plot_box.y().get(),
        obt_base.scene.plot_box.y().get()
    );
    let arrow_b_188 = timeline_spec(
        &["A", "B", "C"],
        vec![100.0, 140.0, 188.0],
        false,
        None,
        vec![arrow(0, 2, 100.0, 188.0, "+88%", None)],
    );
    let ob188_arrow = render_timeline_bars(&arrow_b_188, vp, &theme, &shaper).unwrap();
    assert!(
        ob188_arrow.diagnostics.is_empty(),
        "{:?}",
        ob188_arrow.diagnostics
    );
    assert!(
        ob188_arrow.scene.plot_box.y() > obt_base.scene.plot_box.y(),
        "188/200 Straddle bracket must exceed 0.5*tick_h overhang and shift plot_box.y()"
    );

    let explicit_b_base = timeline_spec(
        &["A", "B", "C"],
        vec![100.0, 150.0, 200.0],
        true,
        Some((0.0, 200.0)),
        vec![],
    );
    let explicit_b_arrow = timeline_spec(
        &["A", "B", "C"],
        vec![100.0, 150.0, 200.0],
        true,
        Some((0.0, 200.0)),
        vec![arrow(0, 2, 100.0, 200.0, "+100%", None)],
    );
    let oeb_base = render_timeline_bars(&explicit_b_base, vp, &theme, &shaper).unwrap();
    let oeb_arrow = render_timeline_bars(&explicit_b_arrow, vp, &theme, &shaper).unwrap();
    assert!(
        oeb_arrow.diagnostics.is_empty(),
        "{:?}",
        oeb_arrow.diagnostics
    );
    assert!(oeb_arrow.scene.plot_box.y() > oeb_base.scene.plot_box.y());

    // (c) Matching corner legend (`UpperRight` for vertical `High`) preserves `full_pad`.
    let mut corner_spec = arrow_a.clone();
    corner_spec.forecast_start = Some(3);
    corner_spec.actual_label = Some("Actual".to_owned());
    corner_spec.forecast_label = Some("Forecast".to_owned());
    corner_spec.legend_loc = Some(ChartLegendLoc::UpperRight);
    let out_corner = render_timeline_bars(&corner_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_corner.diagnostics.is_empty(),
        "{:?}",
        out_corner.diagnostics
    );
    assert!(
        out_corner.scene.plot_box.y() > out_arrow_a.scene.plot_box.y(),
        "UpperRight corner legend must keep full top_pad even with generous headroom"
    );

    // (d) Simultaneous High and Low arrows starting with `bottom_pad == 0` (`max_cat_above_cap` engages).
    let dual = timeline_spec(
        &["Q1", "Q2", "Q3", "Q4"],
        vec![-180.0, 180.0, -190.0, 190.0],
        false,
        Some((-200.0, 200.0)),
        vec![
            arrow(1, 3, 180.0, 190.0, "+10", None),
            arrow(0, 2, -180.0, -190.0, "-10", None),
        ],
    );
    let dual_base = timeline_spec(
        &["Q1", "Q2", "Q3", "Q4"],
        vec![-180.0, 180.0, -190.0, 190.0],
        false,
        Some((-200.0, 200.0)),
        vec![],
    );
    let out_dual_base = render_timeline_bars(&dual_base, vp, &theme, &shaper).unwrap();
    let out_dual = render_timeline_bars(&dual, vp, &theme, &shaper).unwrap();
    assert!(
        out_dual.diagnostics.is_empty(),
        "{:?}",
        out_dual.diagnostics
    );
    assert!(out_dual.scene.plot_box.y() > out_dual_base.scene.plot_box.y());
    assert!(
        out_dual.scene.plot_box.bottom().unwrap() < out_dual_base.scene.plot_box.bottom().unwrap()
    );

    // (e) Extreme finite span `[-5e307, 5e307]` avoids overflow/NaN and computes valid deficit.
    let extreme_vp = ChartViewport::new(pt(4000.0), pt(271.8)).unwrap();
    let extreme_base = timeline_spec(
        &["A", "B", "C"],
        vec![-3e307, 1e307, 4.5e307],
        false,
        Some((-5e307, 5e307)),
        vec![],
    );
    let extreme = timeline_spec(
        &["A", "B", "C"],
        vec![-3e307, 1e307, 4.5e307],
        false,
        Some((-5e307, 5e307)),
        vec![arrow(1, 2, 1e307, 4.5e307, "+3.5x", None)],
    );
    let out_extreme_base =
        render_timeline_bars(&extreme_base, extreme_vp, &theme, &shaper).unwrap();
    let out_extreme = render_timeline_bars(&extreme, extreme_vp, &theme, &shaper).unwrap();
    assert!(
        out_extreme.diagnostics.is_empty(),
        "{:?}",
        out_extreme.diagnostics
    );
    assert!(out_extreme.scene.plot_box.y() > out_extreme_base.scene.plot_box.y());
    assert!(out_extreme.scene.plot_box.height() < out_extreme_base.scene.plot_box.height());

    // (f) Primary and Secondary `lineOverlay` with `show_values: true` near peak.
    let make_ov_chart = |axis: LineOverlayAxis, ov_vals: Vec<Option<f64>>, show_ov: bool| {
        timeline_spec(
            &["A", "B", "C", "D"],
            vec![200.0, 220.0, 240.0, 260.0],
            false,
            Some((0.0, 1000.0)),
            vec![
                arrow(0, 3, 200.0, 260.0, "+30%", None),
                ChartMark::LineOverlay(LineOverlayMark {
                    interpolation: crate::spec::LineInterpolation::Linear,
                    values: ov_vals,
                    axis,
                    label: None,
                    color: None,
                    line_style: Some(StrokeStyle::Solid),
                    marker: SeriesMarker::Circle,
                    show_values: show_ov,
                    emphasis: crate::spec::SeriesEmphasis::Secondary,
                    marker_placement: None,
                }),
            ],
        )
    };
    let prim_no = render_timeline_bars(
        &make_ov_chart(
            LineOverlayAxis::Primary,
            vec![Some(860.0), Some(890.0), Some(870.0), Some(880.0)],
            false,
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let prim_yes = render_timeline_bars(
        &make_ov_chart(
            LineOverlayAxis::Primary,
            vec![Some(860.0), Some(890.0), Some(870.0), Some(880.0)],
            true,
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        prim_yes.diagnostics.is_empty(),
        "{:?}",
        prim_yes.diagnostics
    );
    assert!(
        prim_yes.scene.plot_box.y() > prim_no.scene.plot_box.y(),
        "primary lineOverlay show_values near peak must account for overlay label clearance"
    );

    let sec_axis = LineOverlayAxis::Secondary {
        axis_label: Some("Ratio".to_owned()),
        value_fmt: Some(crate::format::ValueFormatSpec::parse("{:.0%}").unwrap()),
        y_lim: Some((0.0, 1.0)),
        domain_mode: None,
    };
    let sec_no = render_timeline_bars(
        &make_ov_chart(
            sec_axis.clone(),
            vec![Some(0.86), Some(0.89), Some(0.87), Some(0.88)],
            false,
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let sec_yes = render_timeline_bars(
        &make_ov_chart(
            sec_axis,
            vec![Some(0.86), Some(0.89), Some(0.87), Some(0.88)],
            true,
        ),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(sec_yes.diagnostics.is_empty(), "{:?}", sec_yes.diagnostics);
    assert!(
        sec_yes.scene.plot_box.y() > sec_no.scene.plot_box.y(),
        "secondary lineOverlay show_values near peak must account for overlay label clearance"
    );

    // (g) `multiScenarioLines` with an early-ending series near peak + High growthArrow.
    let msl = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Y1", "Y2", "Y3", "Y4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Early".to_owned(),
                values: vec![Some(70.0), Some(90.0), None, None],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Full".to_owned(),
                values: vec![Some(40.0), Some(50.0), Some(60.0), Some(72.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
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
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![arrow(0, 3, 40.0, 72.0, "+80%", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let msl_no_labels = MultiScenarioLinesInput {
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        ..msl.clone()
    };
    let out_msl = render_multi_scenario_lines(&msl, vp, &theme, &shaper).unwrap();
    let out_msl_none = render_multi_scenario_lines(&msl_no_labels, vp, &theme, &shaper).unwrap();
    assert!(out_msl.diagnostics.is_empty(), "{:?}", out_msl.diagnostics);
    assert!(
        out_msl.scene.plot_box.y() > out_msl_none.scene.plot_box.y(),
        "multiScenarioLines early-ending label near peak must use Unreserved primary label clearance"
    );
}

#[test]
fn overlay_polish_scenario_8_invalid_lim_probe_err_and_too_small_missing_glyph_parity() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let resolved_vp = theme.resolve_viewport(vp).unwrap();

    // Overflowing `(-1e308, 1e308)` leaves frame pads untouched and surfaces upstream ChartError.
    let overflow_spec = timeline_spec(
        &["A", "B", "C"],
        vec![10.0, 20.0, 30.0],
        false,
        Some((-1e308, 1e308)),
        vec![arrow(0, 2, 10.0, 30.0, "+20", None)],
    );
    assert!(matches!(
        render_timeline_bars(&overflow_spec, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { .. })
    ));

    // Probe `Err(_)` (empty `domain_values` with `explicit_lim: None`) propagates `ChartError`
    // immediately while leaving `frame_spec` pads unchanged.
    let mut broken_frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["A", "B"].into_iter().map(str::to_owned).collect(),
        domain_values: Vec::new(),
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: None,
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        top_pad: pt(5.0),
        bottom_pad: pt(4.0),
        right_pad: pt(3.0),
        left_pad: pt(2.0),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let mut mg = Vec::new();
    let probe_err = apply_growth_arrow_frame_pads(
        &mut broken_frame,
        &[arrow(0, 1, 10.0, 20.0, "+10", None)],
        crate::charts::marks::GrowthArrowPadOptions {
            primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
            clustered_series_count: None,
        },
        resolved_vp,
        &theme,
        &shaper,
        &mut mg,
    );
    assert!(
        matches!(
            probe_err,
            Err(ChartError::InvalidInput {
                field: "domain_values",
                ..
            })
        ),
        "expected empty domain_values probe error to propagate, got {probe_err:?}"
    );
    assert_eq!(broken_frame.top_pad, pt(5.0));
    assert_eq!(broken_frame.bottom_pad, pt(4.0));
    assert_eq!(broken_frame.right_pad, pt(3.0));
    assert_eq!(broken_frame.left_pad, pt(2.0));

    // Undersized viewport with unmapped glyph in `growthArrow.label` preserves MissingGlyph parity.
    let tiny_vp = ChartViewport::new(pt(40.0), pt(30.0)).unwrap();
    let tiny_spec = timeline_spec(
        &["A", "B"],
        vec![10.0, 20.0],
        false,
        None,
        vec![arrow(0, 1, 10.0, 20.0, "+\u{E000}%", None)],
    );
    let tiny_out = render_timeline_bars(&tiny_spec, tiny_vp, &theme, &shaper).unwrap();
    assert!(
        tiny_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall),
        "expected ChartTooSmall: {:?}",
        tiny_out.diagnostics
    );
    assert!(
        tiny_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph && d.message.contains("U+E000")),
        "expected MissingGlyph for U+E000 under CHART_TOO_SMALL: {:?}",
        tiny_out.diagnostics
    );
}

#[test]
fn growth_arrow_series_anchors_render_and_validate_scenarios_5_and_6() {
    use crate::charts::bars::compute_cluster_slot_layout;
    use crate::charts::grouped_bars::{GROUPED_BARS_BAND_PADDING, GROUPED_BARS_INNER_FILL_RATIO};
    use crate::charts::grouped_horizontal_bars::{
        GROUPED_HORIZONTAL_BARS_BAND_PADDING, GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO,
    };
    use crate::charts::marks::validate_marks;
    use crate::charts::scales::BandScale;
    use crate::charts::{
        BarSeriesInput, GroupedBarsInput, GroupedHorizontalBarsInput, render_grouped_bars,
        render_grouped_horizontal_bars,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(520.0), pt(300.0)).unwrap();

    let series_arrow = |si, ei, ss, es, sv, ev, lbl: &str| {
        ChartMark::GrowthArrow(GrowthArrowMark {
            start_index: si,
            end_index: ei,
            start_series_index: ss,
            end_series_index: es,
            start_value: sv,
            end_value: ev,
            label: lbl.to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        })
    };

    let cats = vec!["FY24".to_owned(), "FY25".to_owned(), "FY26".to_owned()];
    let bar_series = vec![
        BarSeriesInput {
            name: "GP".to_owned(),
            values: vec![100.0, 140.0, 180.0],
            color: None,
            value_labels: None,
        },
        BarSeriesInput {
            name: "EBITDA".to_owned(),
            values: vec![60.0, 85.0, 120.0],
            color: None,
            value_labels: None,
        },
        BarSeriesInput {
            name: "FCF".to_owned(),
            values: vec![40.0, 55.0, 80.0],
            color: None,
            value_labels: None,
        },
    ];

    // (a) Vertical groupedBars: cross-category same series, intra-category cross-series, mixed Some/None.
    for (mark, lbl, expected_start_s, expected_end_s) in [
        (
            series_arrow(0, 2, Some(0), Some(0), 100.0, 180.0, "+80 GP"),
            "+80 GP",
            Some(0_usize),
            Some(0_usize),
        ),
        (
            series_arrow(1, 1, Some(0), Some(2), 140.0, 55.0, "-85 FCF"),
            "-85 FCF",
            Some(0),
            Some(2),
        ),
        (
            series_arrow(0, 2, Some(0), None, 100.0, 120.0, "Mix"),
            "Mix",
            Some(0),
            None,
        ),
    ] {
        let ChartMark::GrowthArrow(ref ga) = mark else {
            unreachable!();
        };
        let (si, ei) = (ga.start_index, ga.end_index);
        let gb = GroupedBarsInput {
            categories: cats.clone(),
            series: bar_series.clone(),
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            value_label_mode: crate::charts::ValueLabelMode::None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::Top),
            legend_ncol: None,
            marks: vec![mark],
            chrome: crate::charts::CartesianChrome::default(),
        };
        let out = render_grouped_bars(&gb, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{lbl}: {:?}", out.diagnostics);

        let pb = out.scene.plot_box;
        let band = BandScale::new(
            &cats,
            (pb.x(), pb.right().unwrap()),
            GROUPED_BARS_BAND_PADDING,
        )
        .unwrap();
        let slot_layout = compute_cluster_slot_layout(
            band.band_width(),
            bar_series.len(),
            GROUPED_BARS_INNER_FILL_RATIO,
            "bar.width",
        )
        .unwrap();
        let expected_x = |cat_idx: usize, s_opt: Option<usize>| -> f64 {
            match s_opt {
                Some(s) => f64::from(
                    slot_layout
                        .bar_center(f64::from(band.start(cat_idx).unwrap().get()), s, "x")
                        .unwrap()
                        .get(),
                ),
                None => f64::from(band.center(cat_idx).unwrap().get()),
            }
        };
        let exp_sx = expected_x(si, expected_start_s);
        let exp_ex = expected_x(ei, expected_end_s);

        let unclipped = unclipped_after_clip_rect(&out.scene.primitives);
        let (pill_idx, _, _, _) = find_pill_and_text(&unclipped, lbl);
        let ChartPrimitive::Polygon { points, .. } = &unclipped[pill_idx - 2] else {
            panic!("{lbl}: expected arrowhead polygon");
        };
        assert!(
            (f64::from(points[0].x.get()) - exp_ex).abs() < 1e-3,
            "{lbl}: arrow tip x={} expected {exp_ex}",
            points[0].x.get()
        );
        // First path command before the arrowhead polygon begins at start stem x.
        let mut first_path_idx = pill_idx - 3;
        while first_path_idx > 0
            && matches!(unclipped[first_path_idx - 1], ChartPrimitive::Path { .. })
        {
            first_path_idx -= 1;
        }
        let ChartPrimitive::Path { commands, .. } = &unclipped[first_path_idx] else {
            panic!("{lbl}: expected bracket path");
        };
        let PathCommand::MoveTo(start_pt) = commands[0] else {
            panic!("{lbl}: expected MoveTo");
        };
        assert!(
            (f64::from(start_pt.x.get()) - exp_sx).abs() < 1e-3,
            "{lbl}: start stem x={} expected {exp_sx}",
            start_pt.x.get()
        );
    }

    // Two intra-category arrows in the same category occupy distinct lanes with zero diagnostics.
    let dual_intra = GroupedBarsInput {
        categories: cats.clone(),
        series: bar_series.clone(),
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            series_arrow(1, 1, Some(0), Some(1), 140.0, 85.0, "A1"),
            series_arrow(1, 1, Some(1), Some(2), 85.0, 55.0, "A2"),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let dual_out = render_grouped_bars(&dual_intra, vp, &theme, &shaper).unwrap();
    assert!(
        dual_out.diagnostics.is_empty(),
        "{:?}",
        dual_out.diagnostics
    );
    let dual_u = unclipped_after_clip_rect(&dual_out.scene.primitives);
    let (_, p1, _, _) = find_pill_and_text(&dual_u, "A1");
    let (_, p2, _, _) = find_pill_and_text(&dual_u, "A2");
    assert!(!Aabb::from_rect(p1).overlaps(Aabb::from_rect(p2)));

    // (b) Horizontal groupedHorizontalBars: cross-category, intra-category, and mixed Some/None.
    for (mark, lbl, expected_start_s, expected_end_s) in [
        (
            series_arrow(0, 2, Some(0), Some(0), 100.0, 180.0, "+80H"),
            "+80H",
            Some(0_usize),
            Some(0_usize),
        ),
        (
            series_arrow(1, 1, Some(0), Some(2), 140.0, 55.0, "-85H"),
            "-85H",
            Some(0),
            Some(2),
        ),
        (
            series_arrow(0, 2, None, Some(2), 60.0, 80.0, "MixH"),
            "MixH",
            None,
            Some(2),
        ),
    ] {
        let ChartMark::GrowthArrow(ref ga) = mark else {
            unreachable!();
        };
        let (si, ei) = (ga.start_index, ga.end_index);
        let ghb = GroupedHorizontalBarsInput {
            categories: cats.clone(),
            series: bar_series.clone(),
            axis_label: None,
            value_fmt: None,
            x_lim: None,
            value_label_mode: crate::charts::ValueLabelMode::None,
            legend_loc: Some(ChartLegendLoc::Top),
            legend_ncol: None,
            marks: vec![mark],
            chrome: crate::charts::CartesianChrome::default(),
        };
        let out = render_grouped_horizontal_bars(&ghb, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{lbl}: {:?}", out.diagnostics);

        let pb = out.scene.plot_box;
        let band = BandScale::new(
            &cats,
            (pb.y(), pb.bottom().unwrap()),
            GROUPED_HORIZONTAL_BARS_BAND_PADDING,
        )
        .unwrap();
        let slot_layout = compute_cluster_slot_layout(
            band.band_width(),
            bar_series.len(),
            GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO,
            "bar.height",
        )
        .unwrap();
        let expected_y = |cat_idx: usize, s_opt: Option<usize>| -> f64 {
            match s_opt {
                Some(s) => f64::from(
                    slot_layout
                        .bar_center(f64::from(band.start(cat_idx).unwrap().get()), s, "y")
                        .unwrap()
                        .get(),
                ),
                None => f64::from(band.center(cat_idx).unwrap().get()),
            }
        };
        let exp_sy = expected_y(si, expected_start_s);
        let exp_ey = expected_y(ei, expected_end_s);

        let unclipped = unclipped_after_clip_rect(&out.scene.primitives);
        let (pill_idx, _, _, _) = find_pill_and_text(&unclipped, lbl);
        let ChartPrimitive::Polygon { points, .. } = &unclipped[pill_idx - 2] else {
            panic!("{lbl}: expected arrowhead polygon");
        };
        assert!(
            (f64::from(points[0].y.get()) - exp_ey).abs() < 1e-3,
            "{lbl}: arrow tip y={} expected {exp_ey}",
            points[0].y.get()
        );
        let ChartPrimitive::Path { commands, .. } = &unclipped[pill_idx - 3] else {
            panic!("{lbl}: expected bracket path");
        };
        let PathCommand::MoveTo(start_pt) = commands[0] else {
            panic!("{lbl}: expected MoveTo");
        };
        assert!(
            (f64::from(start_pt.y.get()) - exp_sy).abs() < 1e-3,
            "{lbl}: start stem y={} expected {exp_sy}",
            start_pt.y.get()
        );
    }

    // (c) Direct `validate_marks` errors (Scenario 6).
    for (bad, clustered) in [
        (series_arrow(0, 1, Some(0), None, 10.0, 20.0, "x"), None),
        (series_arrow(0, 1, None, Some(0), 10.0, 20.0, "x"), None),
        (
            series_arrow(0, 1, Some(2), Some(0), 10.0, 20.0, "x"),
            Some(2),
        ),
        (
            series_arrow(0, 1, Some(0), Some(2), 10.0, 20.0, "x"),
            Some(2),
        ),
        (
            series_arrow(1, 1, Some(0), Some(0), 10.0, 20.0, "x"),
            Some(2),
        ),
        (series_arrow(1, 1, Some(0), None, 10.0, 20.0, "x"), Some(2)),
        (series_arrow(1, 1, None, Some(1), 10.0, 20.0, "x"), Some(2)),
    ] {
        assert!(matches!(
            validate_marks(&[bad], 3, ChartOrientation::Vertical, clustered),
            Err(ChartError::InvalidInput { field: "marks", .. })
        ));
    }
}

#[test]
fn scenario_4_straddle_pad_overlay_demand_and_explicit_ylim_deficit() {
    use crate::charts::{
        BarSeriesInput, GroupedBarsInput, StackedTimelineBarsInput, VarianceBridgeInput,
        VarianceBridgeStepInput, render_grouped_bars, render_stacked_timeline_bars,
        render_variance_bridge,
    };
    use crate::spec::BridgeStepKind;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(433.0), pt(271.8)).unwrap();

    // 1. Wide vertical Straddle reserves strictly less top_pad than narrow vertical Outside on identical peak bar.
    let straddle_spec = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![100.0, 120.0, 140.0, 160.0, 195.0],
        false,
        Some((0.0, 200.0)),
        vec![arrow(0, 4, 100.0, 195.0, "+95%", None)],
    );
    let outside_spec = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![100.0, 120.0, 140.0, 160.0, 195.0],
        false,
        Some((0.0, 200.0)),
        vec![arrow(3, 4, 160.0, 195.0, "+95.0% YoY expansion", None)],
    );
    let out_straddle = render_timeline_bars(&straddle_spec, vp, &theme, &shaper).unwrap();
    let out_outside = render_timeline_bars(&outside_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_straddle.diagnostics.is_empty(),
        "{:?}",
        out_straddle.diagnostics
    );
    assert!(
        out_outside.diagnostics.is_empty(),
        "{:?}",
        out_outside.diagnostics
    );
    assert!(
        out_straddle.scene.plot_box.y() < out_outside.scene.plot_box.y(),
        "Straddle top_pad (plot_y={}) must be strictly smaller than Outside (plot_y={})",
        out_straddle.scene.plot_box.y().get(),
        out_outside.scene.plot_box.y().get()
    );

    // 2. Secondary `lineOverlay` with `showValues: false` does NOT charge primary bar-label height
    // on top of the secondary line's peak when primary bars sit well below y_max.
    let make_sec_combo = |primary_show_values: bool, overlay_show_values: bool| {
        timeline_spec(
            &["FY22", "FY23", "FY24", "FY25"],
            vec![100.0, 120.0, 140.0, 160.0],
            primary_show_values,
            Some((0.0, 1000.0)),
            vec![
                arrow(0, 3, 100.0, 160.0, "+60%", None),
                ChartMark::LineOverlay(LineOverlayMark {
                    interpolation: crate::spec::LineInterpolation::Linear,
                    values: vec![Some(0.84), Some(0.88), Some(0.86), Some(0.87)],
                    axis: LineOverlayAxis::Secondary {
                        axis_label: Some("Margin".to_owned()),
                        value_fmt: Some(crate::format::ValueFormatSpec::parse("{:.0%}").unwrap()),
                        y_lim: Some((0.0, 1.0)),
                        domain_mode: None,
                    },
                    label: None,
                    color: None,
                    line_style: Some(StrokeStyle::Solid),
                    marker: SeriesMarker::Circle,
                    show_values: overlay_show_values,
                    emphasis: crate::spec::SeriesEmphasis::Secondary,
                    marker_placement: None,
                }),
            ],
        )
    };
    let out_prim_off_ov_off =
        render_timeline_bars(&make_sec_combo(false, false), vp, &theme, &shaper).unwrap();
    let out_prim_on_ov_off =
        render_timeline_bars(&make_sec_combo(true, false), vp, &theme, &shaper).unwrap();
    let out_prim_on_ov_on =
        render_timeline_bars(&make_sec_combo(true, true), vp, &theme, &shaper).unwrap();
    assert!(
        out_prim_on_ov_off.diagnostics.is_empty(),
        "{:?}",
        out_prim_on_ov_off.diagnostics
    );
    assert!(
        out_prim_on_ov_on.diagnostics.is_empty(),
        "{:?}",
        out_prim_on_ov_on.diagnostics
    );
    assert_eq!(
        out_prim_on_ov_off.scene.plot_box.y(),
        out_prim_off_ov_off.scene.plot_box.y(),
        "primary bar-label height must not be charged against secondary lineOverlay when overlay showValues=false"
    );
    assert!(
        out_prim_on_ov_on.scene.plot_box.y() > out_prim_on_ov_off.scene.plot_box.y(),
        "secondary lineOverlay showValues=true must reserve strictly more top_pad than showValues=false"
    );

    // 3. Explicit yLim with ample headroom reserves 0pt bar-label top_pad across all 4 vertical bar presets.
    let tb_on = timeline_spec(
        &["A", "B"],
        vec![50.0, 80.0],
        true,
        Some((0.0, 200.0)),
        vec![],
    );
    let tb_off = timeline_spec(
        &["A", "B"],
        vec![50.0, 80.0],
        false,
        Some((0.0, 200.0)),
        vec![],
    );
    assert_eq!(
        render_timeline_bars(&tb_on, vp, &theme, &shaper)
            .unwrap()
            .scene
            .plot_box
            .y(),
        render_timeline_bars(&tb_off, vp, &theme, &shaper)
            .unwrap()
            .scene
            .plot_box
            .y(),
    );

    let stb_base = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["A".to_owned(), "B".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![20.0, 30.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![25.0, 35.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 200.0)),
        show_totals: true,
        segment_labels: crate::spec::SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    assert_eq!(
        render_stacked_timeline_bars(&stb_base, vp, &theme, &shaper)
            .unwrap()
            .scene
            .plot_box
            .y(),
        render_stacked_timeline_bars(
            &StackedTimelineBarsInput {
                show_totals: false,
                ..stb_base
            },
            vp,
            &theme,
            &shaper,
        )
        .unwrap()
        .scene
        .plot_box
        .y(),
    );

    let gb_base = GroupedBarsInput {
        categories: vec!["A".to_owned(), "B".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![40.0, 60.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![30.0, 50.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 200.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert_eq!(
        render_grouped_bars(&gb_base, vp, &theme, &shaper)
            .unwrap()
            .scene
            .plot_box
            .y(),
        render_grouped_bars(
            &GroupedBarsInput {
                value_label_mode: crate::charts::ValueLabelMode::None,
                ..gb_base
            },
            vp,
            &theme,
            &shaper,
        )
        .unwrap()
        .scene
        .plot_box
        .y(),
    );

    let vb_base = VarianceBridgeInput {
        steps: vec![
            VarianceBridgeStepInput {
                label: "Start".to_owned(),
                kind: BridgeStepKind::Total,
                value: 60.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "Up".to_owned(),
                kind: BridgeStepKind::Delta,
                value: 20.0,
                color: None,
                value_label: None,
            },
        ],
        total_color: None,
        positive_color: None,
        negative_color: None,
        total_label: None,
        positive_label: None,
        negative_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 200.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert_eq!(
        render_variance_bridge(&vb_base, vp, &theme, &shaper)
            .unwrap()
            .scene
            .plot_box
            .y(),
        render_variance_bridge(
            &VarianceBridgeInput {
                value_label_mode: crate::charts::ValueLabelMode::None,
                ..vb_base
            },
            vp,
            &theme,
            &shaper,
        )
        .unwrap()
        .scene
        .plot_box
        .y(),
    );

    // 4. Multi-lane Straddle + Outside combination near y_max stays collision-free (0 diagnostics).
    let multi_lane = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![100.0, 120.0, 150.0, 180.0, 195.0],
        true,
        Some((0.0, 200.0)),
        vec![
            arrow(0, 4, 100.0, 195.0, "+95%", None),
            arrow(3, 4, 180.0, 195.0, "+8.3% YoY step", None),
            arrow(0, 2, 100.0, 150.0, "+50%", None),
        ],
    );
    let out_multi = render_timeline_bars(&multi_lane, vp, &theme, &shaper).unwrap();
    assert!(
        out_multi.diagnostics.is_empty(),
        "{:?}",
        out_multi.diagnostics
    );

    // 5. Explicit yLim with unmapped glyph under CHART_TOO_SMALL preserves MISSING_GLYPH parity.
    let tiny_vp = ChartViewport::new(pt(40.0), pt(30.0)).unwrap();
    let mut mg_explicit = timeline_spec(
        &["A", "B"],
        vec![20.0, 40.0],
        true,
        Some((0.0, 200.0)),
        vec![],
    );
    mg_explicit.value_fmt = Some(crate::format::ValueFormatSpec::parse("{:.0f}\u{E001}").unwrap());
    let out_mg = render_timeline_bars(&mg_explicit, tiny_vp, &theme, &shaper).unwrap();
    assert!(
        out_mg
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert!(
        out_mg
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph && d.message.contains("U+E001")),
        "{:?}",
        out_mg.diagnostics
    );

    // 6. Explicit yLim with anchor == y_max preserves exact full `label_gap + max_ascent` top_pad,
    // and bar below y_max with growthArrow still uses Unreserved primary_labels cleanly.
    let tb_at_max = timeline_spec(
        &["A", "B"],
        vec![50.0, 200.0],
        true,
        Some((0.0, 200.0)),
        vec![],
    );
    let out_at_max = render_timeline_bars(&tb_at_max, vp, &theme, &shaper).unwrap();
    assert!(
        out_at_max.diagnostics.is_empty(),
        "{:?}",
        out_at_max.diagnostics
    );
    assert!(
        out_at_max.scene.plot_box.y()
            > render_timeline_bars(&tb_off, vp, &theme, &shaper)
                .unwrap()
                .scene
                .plot_box
                .y()
    );
    let tb_near_max_arrow = timeline_spec(
        &["A", "B", "C", "D"],
        vec![100.0, 120.0, 140.0, 175.0],
        true,
        Some((0.0, 200.0)),
        vec![arrow(0, 3, 100.0, 175.0, "+75%", None)],
    );
    let out_near_arrow = render_timeline_bars(&tb_near_max_arrow, vp, &theme, &shaper).unwrap();
    assert!(
        out_near_arrow.diagnostics.is_empty(),
        "{:?}",
        out_near_arrow.diagnostics
    );
}

#[test]
fn scenario_9_growth_arrow_stems_break_around_point_markers_never_bar_rects() {
    use crate::charts::{
        FootballFieldInput, FootballFieldMode, FootballFieldRangeInput, PointMarkerMark,
        render_football_field,
    };
    use crate::spec::ChartMarkerShape;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    let collect_bracket_paths = |out: &crate::charts::ChartOutput, pill_lbl: &str| {
        let u = unclipped_after_clip_rect(&out.scene.primitives);
        let (text_idx, _, _, _) = find_pill_and_text(&u, pill_lbl);
        assert!(
            text_idx >= 3,
            "expected bracket path, arrowhead, and pill before text"
        );
        let mut paths = Vec::new();
        let mut k = text_idx - 2;
        while k > 0 {
            k -= 1;
            if let ChartPrimitive::Path { commands, .. } = &u[k] {
                paths.push(commands.clone());
            } else {
                break;
            }
        }
        paths.reverse();
        paths
    };

    let count_stem_pieces = |paths: &[Vec<PathCommand>], stem_x: f64| -> usize {
        paths
            .iter()
            .flat_map(|cmds| path_segments(cmds))
            .filter(|seg| (seg.x1 - stem_x).abs() < 0.25 && (seg.x2 - stem_x).abs() < 0.25)
            .count()
    };

    let has_mitered_elbow = |cmds: &[PathCommand]| -> bool {
        cmds.windows(2)
            .any(|w| matches!(w, [PathCommand::LineTo(_), PathCommand::LineTo(_)]))
    };

    // 1. lineOverlay marker right on start stem (slot 0, value 85 between start_value=30 and end_value=140).
    let lo_spec = timeline_spec(
        &["A", "B", "C", "D"],
        vec![30.0, 50.0, 70.0, 140.0],
        false,
        Some((0.0, 200.0)),
        vec![
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(85.0), Some(85.0), Some(85.0), Some(85.0)],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: None,
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
                show_values: false,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
            arrow(0, 3, 30.0, 140.0, "+110", None),
        ],
    );
    let lo_out = render_timeline_bars(&lo_spec, vp, &theme, &shaper).unwrap();
    assert!(lo_out.diagnostics.is_empty(), "{:?}", lo_out.diagnostics);
    let lo_paths = collect_bracket_paths(&lo_out, "+110");
    let PathCommand::MoveTo(lo_start) = lo_paths[0][0] else {
        panic!("expected MoveTo");
    };
    let lo_pieces = count_stem_pieces(&lo_paths, f64::from(lo_start.x.get()));
    assert!(
        lo_pieces >= 2,
        "growthArrow stem crossing lineOverlay marker must break into >= 2 vertical pieces (got {lo_pieces})"
    );
    assert!(
        has_mitered_elbow(&lo_paths[0]),
        "broken start arm must preserve mitered elbow at bridge corner: {:?}",
        lo_paths[0]
    );

    // 2. pointMarker right on start stem (slot 0, value 85).
    let pm_spec = timeline_spec(
        &["A", "B", "C", "D"],
        vec![30.0, 50.0, 70.0, 140.0],
        false,
        Some((0.0, 200.0)),
        vec![
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: 85.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: None,
                label_placement: None,
                color: None,
            }),
            arrow(0, 3, 30.0, 140.0, "+110", None),
        ],
    );
    let pm_out = render_timeline_bars(&pm_spec, vp, &theme, &shaper).unwrap();
    assert!(pm_out.diagnostics.is_empty(), "{:?}", pm_out.diagnostics);
    let pm_paths = collect_bracket_paths(&pm_out, "+110");
    let pm_pieces = count_stem_pieces(&pm_paths, f64::from(lo_start.x.get()));
    assert!(
        pm_pieces >= 2,
        "growthArrow stem crossing pointMarker must break into >= 2 vertical pieces (got {pm_pieces})"
    );
    assert!(has_mitered_elbow(&pm_paths[0]));

    // 3. multiScenarioLines series marker right on start stem (slot 0, value 85).
    let msl_spec = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Low".to_owned(),
                values: vec![Some(30.0), Some(60.0), Some(100.0), Some(140.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "High".to_owned(),
                values: vec![Some(85.0), Some(90.0), Some(95.0), Some(100.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 200.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![arrow(0, 3, 30.0, 140.0, "+110", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let msl_out = render_multi_scenario_lines(&msl_spec, vp, &theme, &shaper).unwrap();
    assert!(msl_out.diagnostics.is_empty(), "{:?}", msl_out.diagnostics);
    let msl_paths = collect_bracket_paths(&msl_out, "+110");
    let PathCommand::MoveTo(msl_start) = msl_paths[0][0] else {
        panic!("expected MoveTo");
    };
    let msl_pieces = count_stem_pieces(&msl_paths, f64::from(msl_start.x.get()));
    assert!(
        msl_pieces >= 2,
        "growthArrow stem crossing multiScenarioLines series marker must break into >= 2 vertical pieces (got {msl_pieces})"
    );
    assert!(has_mitered_elbow(&msl_paths[0]));

    // 4. Horizontal footballField growthArrow anchored inside a wide range bar rect:
    // stem MUST NOT break against bar rect (single continuous 4-command [MoveTo, LineTo, LineTo, LineTo] path).
    let ff_spec = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 60.0,
                    high: 160.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Comps".to_owned(),
                    low: 70.0,
                    high: 140.0,
                    midpoint: None,
                    color: None,
                },
            ],
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((40.0, 200.0)),
        domain_mode: None,
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![arrow(0, 1, 90.0, 110.0, "+20", None)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let ff_out = render_football_field(&ff_spec, vp, &theme, &shaper).unwrap();
    assert!(ff_out.diagnostics.is_empty(), "{:?}", ff_out.diagnostics);
    let ff_paths = collect_bracket_paths(&ff_out, "+20");
    assert_eq!(ff_paths.len(), 1);
    let ff_cmds = &ff_paths[0];
    assert!(
        matches!(
            ff_cmds.as_slice(),
            [
                PathCommand::MoveTo(_),
                PathCommand::LineTo(_),
                PathCommand::LineTo(_),
                PathCommand::LineTo(_)
            ]
        ),
        "footballField growthArrow stem must NOT break against bar rects: {ff_cmds:?}"
    );
}

#[test]
fn regression_explicit_ylim_growth_arrow_full_pad_and_bottom_cap_jump() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);

    // (a) Blocker regression: tightening explicit-yLim bar pads leaves `unreserved_high_bar_ext > 0`;
    // clamping `apply_growth_arrow_frame_pads` at `high_pad_full` drops `(1 - f) * high_pad_full`
    // clearance and ejects `L0` / `L1` into opposite-side collisions even though `peak == y_max` fits.
    let mut big_theme = sample_theme();
    big_theme.compact_thresholds.narrow_width = pt(100.0);
    big_theme.compact_thresholds.short_height = pt(50.0);
    big_theme.min_plot_size.width = pt(40.0);
    big_theme.min_plot_size.height = pt(20.0);
    big_theme.typography.regular.value_size = pt(14.0);
    big_theme.typography.compact.value_size = pt(14.0);

    let find_pill_y = |out: &ChartOutput, label: &str| -> f32 {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == label => Some(t.position.y.get()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected pill text {label:?}"))
    };

    let vp_1l = ChartViewport::new(pt(320.0), pt(105.0)).unwrap();
    for pk in [140.0, 155.0, 165.0, 200.0] {
        let spec = timeline_spec(
            &["A", "B", "C", "D", "E"],
            vec![pk; 5],
            true,
            Some((0.0, 200.0)),
            vec![arrow(0, 1, pk, pk, "L0 +100% CAGR", None)],
        );
        let out = render_timeline_bars(&spec, vp_1l, &big_theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "1-lane explicit yLim pk={pk} must not regress into collision: {:?}",
            out.diagnostics
        );
        assert!(
            find_pill_y(&out, "L0 +100% CAGR") < out.scene.plot_box.y().get(),
            "1-lane explicit yLim pk={pk} must keep L0 on preferred High side"
        );
    }

    let vp_2l = ChartViewport::new(pt(320.0), pt(136.0)).unwrap();
    for pk in [160.0, 170.0, 175.0, 180.0, 200.0] {
        let spec = timeline_spec(
            &["A", "B", "C", "D", "E"],
            vec![pk; 5],
            true,
            Some((0.0, 200.0)),
            vec![
                arrow(0, 1, pk, pk, "L0 +100% CAGR", None),
                arrow(0, 1, pk, pk, "L1 +100% CAGR", None),
            ],
        );
        let out = render_timeline_bars(&spec, vp_2l, &big_theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "2-lane explicit yLim pk={pk} must not regress into collision: {:?}",
            out.diagnostics
        );
        assert!(
            find_pill_y(&out, "L1 +100% CAGR") < out.scene.plot_box.y().get(),
            "2-lane explicit yLim pk={pk} must keep L1 on preferred High side"
        );
    }

    // Symmetric negative `Low` side + arrowless `High` side stays at `top_pad == 0`.
    let vp_1l_low = ChartViewport::new(pt(320.0), pt(115.0)).unwrap();
    for tr in [-140.0, -155.0, -170.0, -200.0] {
        let low_spec = timeline_spec(
            &["A", "B", "C", "D", "E"],
            vec![tr; 5],
            true,
            Some((-200.0, 0.0)),
            vec![arrow(0, 1, tr, tr, "L0 -100% CAGR", None)],
        );
        let low_out = render_timeline_bars(&low_spec, vp_1l_low, &big_theme, &shaper).unwrap();
        assert!(
            low_out.diagnostics.is_empty(),
            "1-lane negative explicit yLim tr={tr} must not collide: {:?}",
            low_out.diagnostics
        );
        assert!(
            find_pill_y(&low_out, "L0 -100% CAGR") > low_out.scene.plot_box.bottom().unwrap().get(),
            "negative Low arrow tr={tr} must stay below plot_box.bottom()"
        );
    }
    let mut arrowless_high_frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        domain_values: vec![-155.0, 155.0, -155.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((-200.0, 200.0)),
        band_padding: crate::charts::TIMELINE_BARS_BAND_PADDING,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let mut mg = Vec::new();
    apply_growth_arrow_frame_pads(
        &mut arrowless_high_frame,
        &[arrow(0, 2, -155.0, -155.0, "-0%", None)],
        crate::charts::marks::GrowthArrowPadOptions {
            primary_labels: GrowthArrowPrimaryLabels::Unreserved,
            clustered_series_count: None,
        },
        big_theme.resolve_viewport(vp_2l).unwrap(),
        &big_theme,
        &shaper,
        &mut mg,
    )
    .unwrap();
    assert_eq!(
        arrowless_high_frame.top_pad,
        Pt::ZERO,
        "Low-only growthArrow must not add top_pad on arrowless High side"
    );

    // Matching corner legend (`UpperRight`) also reserves enough headroom when `unreserved_high_bar_ext > 0`.
    let mut corner_spec = timeline_spec(
        &["A", "B", "C", "D", "E"],
        vec![155.0; 5],
        true,
        Some((0.0, 200.0)),
        vec![arrow(0, 1, 155.0, 155.0, "L0 +100% CAGR", None)],
    );
    corner_spec.actual_label = Some("Rev".to_owned());
    corner_spec.legend_loc = Some(ChartLegendLoc::UpperRight);
    let corner_out = render_timeline_bars(&corner_spec, vp_1l, &big_theme, &shaper).unwrap();
    assert!(
        corner_out.diagnostics.is_empty(),
        "corner-legend explicit yLim pk=155 must stay collision-free: {:?}",
        corner_out.diagnostics
    );
    assert!(
        find_pill_y(&corner_out, "L0 +100% CAGR") < corner_out.scene.plot_box.y().get(),
        "corner-legend explicit yLim pk=155 must keep L0 on preferred High side"
    );

    // (b) Minor regression: unified `solve_coupled_axis_pads` accounts for `bottom_cap_jump`
    // in `h_eff_low` whenever `bottom_pad > 0`, preserving full `tick_gap` clearance vs `-100`.
    let mut neg_theme = sample_theme();
    neg_theme.compact_thresholds.narrow_width = pt(100.0);
    neg_theme.compact_thresholds.short_height = pt(50.0);
    neg_theme.min_plot_size.width = pt(40.0);
    neg_theme.min_plot_size.height = pt(20.0);
    neg_theme.typography.regular.value_size = pt(12.0);
    neg_theme.typography.regular.tick_size = pt(20.0);
    let neg_vp = ChartViewport::new(pt(320.0), pt(100.0)).unwrap();
    let measure_gap = |tr: f64| -> (f32, f64) {
        let spec = timeline_spec(
            &["Ág", "Ég", "Q3", "Q4"],
            vec![tr; 4],
            true,
            Some((-100.0, 0.0)),
            vec![],
        );
        let out = render_timeline_bars(&spec, neg_vp, &neg_theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "tr={tr}: {:?}", out.diagnostics);
        let clip_idx = out
            .scene
            .primitives
            .iter()
            .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
            .unwrap();
        let tr_str = format!("{}", tr as i64);
        let lbl = ChartPrimitive::iter_leaves(&out.scene.primitives[clip_idx + 1..])
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == tr_str => Some(t),
                _ => None,
            })
            .expect("expected bar label");
        let cat = ChartPrimitive::iter_leaves(&out.scene.primitives[..clip_idx])
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "Ág" => Some(t),
                _ => None,
            })
            .expect("expected Ág category tick");
        let fam: Vec<&str> = neg_theme.font_families.iter().map(String::as_str).collect();
        let measure_rect = |t: &ChartText| {
            let m = shaper.measure_text(
                &t.content,
                &TextMeasureStyle {
                    families: &fam,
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
                    TextBoxMetrics {
                        width: m.width,
                        ascent: m.ascent,
                        descent: m.descent,
                        cap_height: m.cap_height,
                    },
                )
                .unwrap(),
            )
        };
        let lbl_box = measure_rect(lbl);
        let cat_box = measure_rect(cat);
        (
            out.scene.plot_box.height().get(),
            cat_box.top - lbl_box.bottom,
        )
    };
    let (h_unpadded, _) = measure_gap(-60.0);
    let (h_full, full_gap) = measure_gap(-100.0);
    assert!(h_full < h_unpadded);
    for tr in [-70.0, -75.0, -80.0, -90.0] {
        let (h_cur, gap) = measure_gap(tr);
        assert!(h_cur < h_unpadded, "tr={tr} must have bottom_pad > 0");
        assert!(
            gap >= full_gap - 0.1,
            "tr={tr} lost bottom clearance below plot_box.bottom + bottom_pad: gap={gap:.3} < full_gap={full_gap:.3}"
        );
    }

    // (c) Minor regression: `probe_band` uses `(plot_box.x(), plot_box.right())` matching render's f32 span.
    let theme = sample_theme();
    let cats: Vec<String> = ["A", "B", "C"].into_iter().map(str::to_owned).collect();
    let base_frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: cats.clone(),
        domain_values: vec![100.0, 100.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((0.0, 100.0)),
        band_padding: crate::charts::TIMELINE_BARS_BAND_PADDING,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    // Find a viewport width where `(0..raw_w)` and `(plot_x..plot_right)` yield distinct f32 center spans.
    let (diff_vp, zero_span, actual_span) = (360..=440)
        .find_map(|w_int| {
            let vp = ChartViewport::new(pt(w_int as f32 + 0.13), pt(220.0)).unwrap();
            let (solved, _) = crate::charts::cartesian::solve_plot_box_for_growth_arrows(
                &base_frame,
                vp,
                &theme,
                &shaper,
            )
            .unwrap();
            let w_pt = Pt::new("w", solved.raw_plot_width as f32).unwrap();
            let b_zero = crate::charts::scales::BandScale::new(
                &cats,
                (Pt::ZERO, w_pt),
                base_frame.band_padding,
            )
            .unwrap();
            let b_actual = crate::charts::scales::BandScale::new(
                &cats,
                (solved.plot_box.x(), solved.plot_box.right().unwrap()),
                base_frame.band_padding,
            )
            .unwrap();
            let zs = f64::from(b_zero.center(1).unwrap().get())
                - f64::from(b_zero.center(0).unwrap().get());
            let ac = f64::from(b_actual.center(1).unwrap().get())
                - f64::from(b_actual.center(0).unwrap().get());
            (zs > ac).then_some((vp, zs, ac))
        })
        .expect("expected a viewport width with zero_span > actual_span by >= 1 ULP");

    struct BoundaryWidthMeasurer<'a> {
        inner: &'a dyn FontMeasurer,
        pill_text_w: f32,
    }
    impl FontMeasurer for BoundaryWidthMeasurer<'_> {
        fn measure_text(
            &self,
            text: &str,
            style: &TextMeasureStyle<'_>,
        ) -> crate::text::MeasuredText {
            let mut m = self.inner.measure_text(text, style);
            if text == "EDGE" {
                m.width = Pt::new("w", self.pill_text_w).unwrap();
            }
            m
        }
        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            self.inner.cap_height_pt(style)
        }
    }
    // Regular mode: pill_w = text_w + 2*5.0, cutoff = pill_w + 2*4.0 = text_w + 18.0.
    let mid_cutoff = 0.5 * (zero_span + actual_span);
    let edge_measurer = BoundaryWidthMeasurer {
        inner: &shaper,
        pill_text_w: (mid_cutoff - 18.0) as f32,
    };
    let resolved_diff = theme.resolve_viewport(diff_vp).unwrap();
    let mut f_edge = base_frame.clone();
    let mut f_outside = base_frame;
    let wide_measurer = BoundaryWidthMeasurer {
        inner: &shaper,
        pill_text_w: (zero_span - 18.0 + 4.0) as f32,
    };
    let edge_mark = [arrow(0, 1, 100.0, 100.0, "EDGE", None)];
    let mut mg_e = Vec::new();
    let mut mg_o = Vec::new();
    apply_growth_arrow_frame_pads(
        &mut f_edge,
        &edge_mark,
        crate::charts::marks::GrowthArrowPadOptions {
            primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
            clustered_series_count: None,
        },
        resolved_diff,
        &theme,
        &edge_measurer,
        &mut mg_e,
    )
    .unwrap();
    apply_growth_arrow_frame_pads(
        &mut f_outside,
        &edge_mark,
        crate::charts::marks::GrowthArrowPadOptions {
            primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
            clustered_series_count: None,
        },
        resolved_diff,
        &theme,
        &wide_measurer,
        &mut mg_o,
    )
    .unwrap();
    assert_eq!(
        f_edge.top_pad, f_outside.top_pad,
        "probe_band must match actual render BandScale (Outside when actual_span < cutoff < zero_span)"
    );
}

#[test]
fn regression_cross_side_explicit_ylim_bar_label_growth_arrow_coupling() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    let high_marks = vec![
        arrow(0, 2, 60.0, 95.0, "+35", None),
        arrow(0, 1, 60.0, 80.0, "+20", None),
        arrow(1, 2, 80.0, 95.0, "+15", None),
    ];
    let cats: Vec<String> = ["FY23", "FY24", "FY25", "FY26E"]
        .into_iter()
        .map(str::to_owned)
        .collect();

    // (a) High-only growthArrows shrinking plot_box must preserve explicit-yLim Below bar label
    // clearance across all four vertical bar presets (both compact and regular viewports).
    for h in [150.0_f32, 160.0, 170.0] {
        let vp = ChartViewport::new(pt(360.0), pt(h)).unwrap();
        for trough in (-100..=-76).step_by(2).map(f64::from) {
            let tb = timeline_spec(
                &["FY23", "FY24", "FY25", "FY26E"],
                vec![60.0, 80.0, 95.0, trough],
                true,
                Some((-100.0, 100.0)),
                high_marks.clone(),
            );
            let out_tb = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
            assert!(
                out_tb.diagnostics.is_empty(),
                "timelineBars h={h} trough={trough} must stay collision-free: {:?}",
                out_tb.diagnostics
            );

            let sb = StackedTimelineBarsInput {
                end_labels: crate::spec::EndLabelMode::None,
                categories: cats.clone(),
                series: vec![BarSeriesInput {
                    name: "S0".to_owned(),
                    values: vec![60.0, 80.0, 95.0, trough],
                    color: None,
                    value_labels: None,
                }],
                forecast_start: None,
                axis_label: None,
                value_fmt: None,
                y_lim: Some((-100.0, 100.0)),
                show_totals: true,
                segment_labels: crate::spec::SegmentLabelMode::None,
                category_tick_step: None,
                legend_loc: Some(ChartLegendLoc::None),
                legend_ncol: None,
                marks: high_marks.clone(),
                chrome: crate::charts::CartesianChrome::default(),
                total_labels: None,
            };
            let out_sb = render_stacked_timeline_bars(&sb, vp, &theme, &shaper).unwrap();
            assert!(
                out_sb.diagnostics.is_empty(),
                "stackedTimelineBars h={h} trough={trough} must stay collision-free: {:?}",
                out_sb.diagnostics
            );

            let gb = GroupedBarsInput {
                categories: cats.clone(),
                series: vec![
                    BarSeriesInput {
                        name: "S0".to_owned(),
                        values: vec![60.0, 80.0, 95.0, trough],
                        color: None,
                        value_labels: None,
                    },
                    BarSeriesInput {
                        name: "S1".to_owned(),
                        values: vec![20.0, 30.0, 40.0, -10.0],
                        color: None,
                        value_labels: None,
                    },
                ],
                axis_label: None,
                value_fmt: None,
                y_lim: Some((-100.0, 100.0)),
                value_label_mode: crate::charts::ValueLabelMode::Outside,
                category_tick_step: None,
                legend_loc: Some(ChartLegendLoc::None),
                legend_ncol: None,
                marks: high_marks.clone(),
                chrome: crate::charts::CartesianChrome::default(),
            };
            let out_gb = render_grouped_bars(&gb, vp, &theme, &shaper).unwrap();
            assert!(
                out_gb.diagnostics.is_empty(),
                "groupedBars h={h} trough={trough} must stay collision-free: {:?}",
                out_gb.diagnostics
            );

            let vb = VarianceBridgeInput {
                steps: vec![
                    VarianceBridgeStepInput {
                        label: "FY23".to_owned(),
                        kind: BridgeStepKind::Total,
                        value: 60.0,
                        color: None,
                        value_label: None,
                    },
                    VarianceBridgeStepInput {
                        label: "FY24".to_owned(),
                        kind: BridgeStepKind::Delta,
                        value: 20.0,
                        color: None,
                        value_label: None,
                    },
                    VarianceBridgeStepInput {
                        label: "FY25".to_owned(),
                        kind: BridgeStepKind::Delta,
                        value: 15.0,
                        color: None,
                        value_label: None,
                    },
                    VarianceBridgeStepInput {
                        label: "FY26E".to_owned(),
                        kind: BridgeStepKind::Total,
                        value: trough,
                        color: None,
                        value_label: None,
                    },
                ],
                total_color: None,
                positive_color: None,
                negative_color: None,
                total_label: None,
                positive_label: None,
                negative_label: None,
                axis_label: None,
                value_fmt: None,
                y_lim: Some((-100.0, 100.0)),
                value_label_mode: crate::charts::ValueLabelMode::Outside,
                category_tick_step: None,
                legend_loc: Some(ChartLegendLoc::None),
                legend_ncol: None,
                marks: high_marks.clone(),
                chrome: crate::charts::CartesianChrome::default(),
            };
            let out_vb = render_variance_bridge(&vb, vp, &theme, &shaper).unwrap();
            assert!(
                out_vb.diagnostics.is_empty(),
                "varianceBridge h={h} trough={trough} must stay collision-free: {:?}",
                out_vb.diagnostics
            );
        }
    }

    // (b) Regular (non-compact) viewport sweep with 4 High arrows.
    let reg_high_marks = vec![
        arrow(0, 1, 70.0, 95.0, "+35.7%", None),
        arrow(1, 2, 95.0, 80.0, "-15.8%", None),
        arrow(0, 2, 70.0, 80.0, "+14.3%", None),
        arrow(1, 3, 95.0, 98.0, "+3.2%", None),
    ];
    for h in [190.0_f32, 200.0, 220.0] {
        let vp = ChartViewport::new(pt(360.0), pt(h)).unwrap();
        for trough in (-100..=-76).step_by(2).map(f64::from) {
            let tb = timeline_spec(
                &["FY22", "FY23", "FY24", "FY25", "FY26E"],
                vec![70.0, 95.0, 80.0, 98.0, trough],
                true,
                Some((-100.0, 100.0)),
                reg_high_marks.clone(),
            );
            let out = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
            assert!(
                out.diagnostics.is_empty(),
                "regular timelineBars h={h} trough={trough} must stay collision-free: {:?}",
                out.diagnostics
            );
        }
    }

    // (c) Symmetric Low-only growthArrows shrinking plot_box must preserve explicit-yLim Above
    // bar label clearance (even with taller value font and axis label directly above plot_box).
    let mut tall_val_theme = sample_theme();
    tall_val_theme.typography.regular.value_size = pt(14.0);
    tall_val_theme.typography.compact.value_size = pt(14.0);
    let low_marks = vec![
        arrow(1, 3, -60.0, -95.0, "-35", None),
        arrow(1, 2, -60.0, -80.0, "-20", None),
        arrow(2, 3, -80.0, -95.0, "-15", None),
    ];
    let fam: Vec<&str> = tall_val_theme
        .font_families
        .iter()
        .map(String::as_str)
        .collect();
    let measure_top = |out: &ChartOutput, text: &str| -> f64 {
        let clip_idx = out
            .scene
            .primitives
            .iter()
            .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
            .unwrap();
        let lbl = ChartPrimitive::iter_leaves(&out.scene.primitives[clip_idx + 1..])
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == text => Some(t),
                _ => None,
            })
            .expect("expected peak label");
        let m = shaper.measure_text(
            &lbl.content,
            &TextMeasureStyle {
                families: &fam,
                size: lbl.size,
                weight: lbl.weight,
                italic: lbl.italic,
                letter_spacing: Pt::ZERO,
                tnum: lbl.tnum,
            },
        );
        f64::from(
            chart_text_aabb(
                lbl.position,
                lbl.anchor,
                lbl.baseline,
                TextBoxMetrics {
                    width: m.width,
                    ascent: m.ascent,
                    descent: m.descent,
                    cap_height: m.cap_height,
                },
            )
            .unwrap()
            .y()
            .get(),
        )
    };
    let low_vp = ChartViewport::new(pt(360.0), pt(230.0)).unwrap();
    let mut full_ref = timeline_spec(
        &["FY23", "FY24", "FY25", "FY26E"],
        vec![100.0, -60.0, -80.0, -95.0],
        true,
        Some((-100.0, 100.0)),
        low_marks.clone(),
    );
    full_ref.axis_label = Some("Revenue ($M, Consolidated)".to_owned());
    let ref_out = render_timeline_bars(&full_ref, low_vp, &tall_val_theme, &shaper).unwrap();
    assert!(ref_out.diagnostics.is_empty(), "{:?}", ref_out.diagnostics);
    let min_allowed_top = measure_top(&ref_out, "100") - 0.1;
    let mut saw_tightened_top = false;
    for peak in (60..=100).step_by(2).map(f64::from) {
        let mut tb = timeline_spec(
            &["FY23", "FY24", "FY25", "FY26E"],
            vec![peak, -60.0, -80.0, -95.0],
            true,
            Some((-100.0, 100.0)),
            low_marks.clone(),
        );
        tb.axis_label = Some("Revenue ($M, Consolidated)".to_owned());
        let out = render_timeline_bars(&tb, low_vp, &tall_val_theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "Low->Above peak={peak} must stay collision-free: {:?}",
            out.diagnostics
        );
        if out.scene.plot_box.y() < ref_out.scene.plot_box.y() {
            saw_tightened_top = true;
        }
        let top = measure_top(&out, &format!("{}", peak as i64));
        assert!(
            top >= min_allowed_top,
            "Low->Above peak={peak} label top ({top:.2}) rose above full-pad boundary ({min_allowed_top:.2})"
        );
    }
    assert!(
        saw_tightened_top,
        "expected lower peak in Low->Above sweep to tighten top_pad below full pad"
    );

    // (d) Out-of-domain growthArrow under explicit yLim must still tighten explicit bar label pads
    // and record zero MissingGlyphs for the skipped arrow.
    let oob_vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();
    let base_no_arrow = timeline_spec(
        &["A", "B", "C"],
        vec![40.0, 50.0, 60.0],
        true,
        Some((0.0, 200.0)),
        vec![],
    );
    let with_oob_arrow = timeline_spec(
        &["A", "B", "C"],
        vec![40.0, 50.0, 60.0],
        true,
        Some((0.0, 200.0)),
        vec![arrow(0, 2, 40.0, 250.0, "+525% \u{2603}", None)],
    );
    let out_base = render_timeline_bars(&base_no_arrow, oob_vp, &theme, &shaper).unwrap();
    let out_oob = render_timeline_bars(&with_oob_arrow, oob_vp, &theme, &shaper).unwrap();
    assert_eq!(out_oob.scene.plot_box, out_base.scene.plot_box);
    assert!(out_oob.diagnostics.is_empty(), "{:?}", out_oob.diagnostics);
}

#[test]
fn growth_arrow_frame_pad_probe_propagates_frame_validation_errors() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();
    let resolved_vp = theme.resolve_viewport(vp).unwrap();
    let mut invalid_frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: vec!["FY24".to_owned(), "FY25".to_owned()],
        domain_values: vec![0.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: None,
        band_padding: 1.5,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let marks = vec![arrow(0, 1, 40.0, 80.0, "+100%", None)];
    let mut missing_glyphs = Vec::new();
    let res = crate::charts::marks::apply_growth_arrow_frame_pads(
        &mut invalid_frame,
        &marks,
        crate::charts::marks::GrowthArrowPadOptions {
            clustered_series_count: None,
            primary_labels: crate::charts::marks::GrowthArrowPrimaryLabels::ReservedOrAbsent,
        },
        resolved_vp,
        &theme,
        &shaper,
        &mut missing_glyphs,
    );
    assert!(
        matches!(
            res,
            Err(ChartError::InvalidInput {
                field: "band_padding",
                ..
            })
        ),
        "expected invalid frame_spec error to propagate immediately, got {res:?}"
    );
}

#[test]
fn growth_arrow_overlay_clearance_tracks_custom_theme_line_widths() {
    use crate::charts::{
        ChartLineWidthScale, ChartLineWidths, LineOverlayAxis, LineOverlayMark, SeriesEmphasis,
        SeriesMarker,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();

    let mut thin_theme = sample_theme();
    thin_theme.line_widths = ChartLineWidths {
        regular: ChartLineWidthScale {
            primary: pt(1.0),
            secondary: pt(1.0),
            muted: pt(1.0),
        },
        compact: ChartLineWidthScale {
            primary: pt(1.0),
            secondary: pt(1.0),
            muted: pt(1.0),
        },
    };
    let mut thick_theme = sample_theme();
    thick_theme.line_widths = ChartLineWidths {
        regular: ChartLineWidthScale {
            primary: pt(8.0),
            secondary: pt(8.0),
            muted: pt(8.0),
        },
        compact: ChartLineWidthScale {
            primary: pt(8.0),
            secondary: pt(8.0),
            muted: pt(8.0),
        },
    };

    for (show_values, peak) in [(false, 90.0_f64), (true, 82.0_f64)] {
        let make_frame = || CartesianFrameSpec {
            orientation: ChartOrientation::Vertical,
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
            domain_values: vec![0.0, 40.0, 60.0],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::ZeroAnchored,
            explicit_lim: Some((0.0, 100.0)),
            band_padding: 0.25,
            axis_label: None,
            value_fmt: None,
            secondary_axis: None,
            forecast_start: None,
            forecast_tick_color: None,
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
            chrome: crate::charts::CartesianChrome::default(),
        };
        let marks = vec![
            ChartMark::LineOverlay(LineOverlayMark {
                values: vec![Some(peak - 5.0), Some(peak), Some(peak - 5.0)],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Primary,
                marker_placement: None,
                interpolation: crate::spec::LineInterpolation::Linear,
                show_values,
            }),
            arrow(0, 2, 40.0, 60.0, "+50%", None),
        ];

        let mut thin_frame = make_frame();
        let mut thick_frame = make_frame();
        let mut missing = Vec::new();
        crate::charts::marks::apply_growth_arrow_frame_pads(
            &mut thin_frame,
            &marks,
            crate::charts::marks::GrowthArrowPadOptions {
                clustered_series_count: None,
                primary_labels: crate::charts::marks::GrowthArrowPrimaryLabels::ReservedOrAbsent,
            },
            thin_theme.resolve_viewport(vp).unwrap(),
            &thin_theme,
            &shaper,
            &mut missing,
        )
        .unwrap();
        crate::charts::marks::apply_growth_arrow_frame_pads(
            &mut thick_frame,
            &marks,
            crate::charts::marks::GrowthArrowPadOptions {
                clustered_series_count: None,
                primary_labels: crate::charts::marks::GrowthArrowPrimaryLabels::ReservedOrAbsent,
            },
            thick_theme.resolve_viewport(vp).unwrap(),
            &thick_theme,
            &shaper,
            &mut missing,
        )
        .unwrap();
        assert!(
            thick_frame.top_pad > thin_frame.top_pad,
            "show_values={show_values}: thicker custom lineWidths must reserve strictly more top_pad (thick={}, thin={})",
            thick_frame.top_pad.get(),
            thin_frame.top_pad.get()
        );

        // Marked overlay points (`SeriesMarker::Circle` at `Muted` emphasis: marker extent = 2.625pt)
        // must also expand top_pad when custom `half_stroke` (`0.5 * 8.0 = 4.0pt`) exceeds marker extent.
        let marked_marks = vec![
            ChartMark::LineOverlay(LineOverlayMark {
                values: vec![Some(peak - 5.0), Some(peak), Some(peak - 5.0)],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: SeriesEmphasis::Muted,
                marker_placement: None,
                interpolation: crate::spec::LineInterpolation::Linear,
                show_values,
            }),
            arrow(0, 2, 40.0, 60.0, "+50%", None),
        ];
        let mut marked_thin_frame = make_frame();
        let mut marked_thick_frame = make_frame();
        crate::charts::marks::apply_growth_arrow_frame_pads(
            &mut marked_thin_frame,
            &marked_marks,
            crate::charts::marks::GrowthArrowPadOptions {
                clustered_series_count: None,
                primary_labels: crate::charts::marks::GrowthArrowPrimaryLabels::ReservedOrAbsent,
            },
            thin_theme.resolve_viewport(vp).unwrap(),
            &thin_theme,
            &shaper,
            &mut missing,
        )
        .unwrap();
        crate::charts::marks::apply_growth_arrow_frame_pads(
            &mut marked_thick_frame,
            &marked_marks,
            crate::charts::marks::GrowthArrowPadOptions {
                clustered_series_count: None,
                primary_labels: crate::charts::marks::GrowthArrowPrimaryLabels::ReservedOrAbsent,
            },
            thick_theme.resolve_viewport(vp).unwrap(),
            &thick_theme,
            &shaper,
            &mut missing,
        )
        .unwrap();
        assert!(
            marked_thick_frame.top_pad > marked_thin_frame.top_pad,
            "show_values={show_values}: marked overlay with half_stroke > marker_extent must reserve strictly more top_pad (thick={}, thin={})",
            marked_thick_frame.top_pad.get(),
            marked_thin_frame.top_pad.get()
        );
    }
}
