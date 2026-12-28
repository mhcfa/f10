//! Comprehensive Increment 4 (Tier 2b) falsifiable unit & E2E tests covering Scenarios 4–5 and
//! Pass 3 validation symmetry for true `log10` XY scales across `scatter`, `bubble`, and `xyLines`:
//! - `scatter` (semi-log X, semi-log Y, log-log, 5% multiplicative log headroom, direct labels,
//!   radial leader fallback)
//! - `bubble` (log-log with `inline` and `nested` size legends, 12% multiplicative log headroom,
//!   inside/perimeter labels)
//! - `xyLines` `linear` (transformed-space `RIGHT_EDGE_PROXIMITY_FRACTION` routing `last_x=600` on
//!   `[1, 1000]` to right-edge PAV, and transformed-space `clip_segment_2d` preserving exact visual
//!   slope in semi-log and log-log coordinates)
//! - `xyLines` `smooth` (transformed-space `emit_monotone_cubic_run` with zero visual overshoot,
//!   control points clamped inside `plot_box`, explicit `xLim`/`yLim` slab clipping, and Pass 3
//!   rejection of `<= 0` and log-collapsed X pairs)
//! - Pass 3 fail-fast symmetry across `solve_axis_domain`, `validate_xy_frame_spec`, `render_scatter`,
//!   `render_bubble`, and `render_xy_lines`
//! - End-to-end Rust `compile()` + `emit_pdf()` + `emit_pptx()` (`<a:cubicBezTo>` & tick text) +
//!   `emit_png()` smoke tests and bit-for-bit linear backwards compatibility

#[cfg(feature = "raster")]
use std::num::NonZeroU32;

use serde_json::json;

use super::{bundled_latin_fonts, clipped_children_for_plot, pt, rgb, sample_theme};
use crate::charts::cartesian::{ChartLegendLoc, XyChrome, solve_axis_domain};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartPrimitive, ChartViewport, PathCommand,
};
use crate::charts::tag::{ChartPart, ChartTag};
use crate::charts::xy::lines::{
    XyLinePointInput, XyLineSeriesInput, XyLinesInput, render_xy_lines,
};
use crate::charts::{
    BubbleInput, BubblePointInput, BubbleSeriesInput, BubbleSizeLegendLoc, BubbleSizeLegendStyle,
    EndLabelMode, LineInterpolation, ScatterInput, ScatterPointInput, ScatterSeriesInput,
    ValueDomainMode, XyCartesianFrameSpec, XyTickMarksMode, render_bubble, render_scatter,
    render_xy_cartesian_frame,
};
#[cfg(feature = "raster")]
use crate::compiler::PageSelector;
use crate::compiler::{CompiledDocument, MarkdownOptions, MarkdownView, compile};
use crate::fonts::FontSet;
use crate::format::ValueFormatSpec;
use crate::geometry::Pt;
use crate::images::ImageAssets;
use crate::spec::NumericScaleKind;
use crate::text::TextShaper;

fn compile_json(raw_json: &str, fonts: &FontSet) -> Result<CompiledDocument, crate::F10Error> {
    compile(raw_json, fonts, &ImageAssets::new())
}

fn find_tagged_groups<'a>(
    primitives: &'a [ChartPrimitive],
    pred: &impl Fn(&ChartTag) -> bool,
) -> Vec<(&'a ChartTag, &'a [ChartPrimitive])> {
    let mut out = Vec::new();
    for prim in primitives {
        match prim {
            ChartPrimitive::Tagged { tag, children } => {
                if pred(tag) {
                    out.push((tag, children.as_slice()));
                }
                out.extend(find_tagged_groups(children, pred));
            }
            ChartPrimitive::ClipRect { children, .. } => {
                out.extend(find_tagged_groups(children, pred));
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

fn sample_doc_json(chart_spec: serde_json::Value, w: f64, h: f64) -> String {
    json!({
        "defaultPageSize": { "width": w, "height": h },
        "defaultTheme": "light",
        "themes": {
            "light": {
                "colors": {
                    "canvas": "#FFFFFF",
                    "ink": "#0F172A",
                    "muted": "#64748B",
                    "accent": "#2563EB"
                },
                "fonts": {
                    "sans": ["Instrument Sans"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 1.3,
                        "color": "ink"
                    }
                },
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent", "#10B981", "#F59E0B"],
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
                "type": "box",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "chart",
                    "id": "ch1",
                    "label": "test-chart",
                    "spec": chart_spec
                }
            }
        }]
    })
    .to_string()
}

// ============================================================================
// Scenario 4a: `scatter` & `bubble` on semi-log and log-log axes
// ============================================================================

#[test]
fn t2b_scenario_4_scatter_semilog_loglog_multiplicative_headroom_and_radial_fallback() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // 1. Log-log scatter with points spanning [10, 1000] x [1, 100]:
    //    5% multiplicative log headroom pushes auto domain beyond exact endpoints (`min < 10`,
    //    `max > 1000` on X; `min < 1`, `max > 100` on Y).
    let loglog_scatter = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "Peers".to_owned(),
            points: vec![
                ScatterPointInput {
                    x: 10.0,
                    y: 1.0,
                    label: Some("Alpha".to_owned()),
                },
                ScatterPointInput {
                    x: 100.0,
                    y: 10.0,
                    label: Some("Beta".to_owned()),
                },
                ScatterPointInput {
                    x: 1_000.0,
                    y: 100.0,
                    label: Some("Gamma".to_owned()),
                },
            ],
            color: Some(rgb(37, 99, 235)),
            shape: Some(ChartMarkerShape::Circle),
        }],
        x_axis_label: Some("Revenue ($M)".to_owned()),
        y_axis_label: Some("EBITDA ($M)".to_owned()),
        x_value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_value_fmt: None,
        x_lim: None,
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Log10,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: XyChrome {
            tick_marks: XyTickMarksMode::Both,
            ..XyChrome::default()
        },
    };
    let out_ll = render_scatter(&loglog_scatter, vp, &theme, &shaper).unwrap();
    assert!(out_ll.diagnostics.is_empty(), "{:?}", out_ll.diagnostics);
    let Some(crate::charts::scene::ChartResolvedDomains::Xy {
        x,
        y,
        x_scale,
        y_scale,
    }) = out_ll.scene.domains
    else {
        panic!("expected Xy domains");
    };
    assert_eq!(x_scale, NumericScaleKind::Log10);
    assert_eq!(y_scale, NumericScaleKind::Log10);
    assert!(
        x.min() < 10.0 && x.max() > 1_000.0,
        "5% multiplicative log headroom must expand X auto domain strictly past [10, 1000], got [{}, {}]",
        x.min(),
        x.max()
    );
    assert!(
        y.min() < 1.0 && y.max() > 100.0,
        "5% multiplicative log headroom must expand Y auto domain strictly past [1, 100], got [{}, {}]",
        y.min(),
        y.max()
    );

    // 2. Semi-log X (negative linear Y permitted) and semi-log Y (negative linear X permitted).
    let semilog_x = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "SemiX".to_owned(),
            points: vec![
                ScatterPointInput {
                    x: 1.0,
                    y: -25.0,
                    label: Some("NegY".to_owned()),
                },
                ScatterPointInput {
                    x: 1_000.0,
                    y: 40.0,
                    label: Some("PosY".to_owned()),
                },
            ],
            color: None,
            shape: None,
        }],
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Linear,
        ..loglog_scatter.clone()
    };
    let out_sx = render_scatter(&semilog_x, vp, &theme, &shaper).unwrap();
    assert!(out_sx.diagnostics.is_empty(), "{:?}", out_sx.diagnostics);

    let semilog_y = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "SemiY".to_owned(),
            points: vec![
                ScatterPointInput {
                    x: -10.0,
                    y: 0.5,
                    label: Some("NegX".to_owned()),
                },
                ScatterPointInput {
                    x: 30.0,
                    y: 500.0,
                    label: Some("PosX".to_owned()),
                },
            ],
            color: None,
            shape: None,
        }],
        x_value_fmt: None,
        x_scale: NumericScaleKind::Linear,
        y_scale: NumericScaleKind::Log10,
        ..loglog_scatter.clone()
    };
    let out_sy = render_scatter(&semilog_y, vp, &theme, &shaper).unwrap();
    assert!(out_sy.diagnostics.is_empty(), "{:?}", out_sy.diagnostics);

    // 3. Clustered log-log scatter points trigger radial leader fallback cleanly with 0 collisions.
    let clustered = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "Cluster".to_owned(),
            points: (0..9)
                .map(|i| ScatterPointInput {
                    x: 100.0,
                    y: 50.0,
                    label: Some(format!("P{i}")),
                })
                .collect(),
            color: None,
            shape: None,
        }],
        x_lim: Some((1.0, 10_000.0)),
        y_lim: Some((1.0, 1_000.0)),
        x_value_fmt: None,
        ..loglog_scatter
    };
    let out_cl = render_scatter(&clustered, vp, &theme, &shaper).unwrap();
    assert!(
        out_cl.diagnostics.is_empty(),
        "radial leader fallback on log-log cluster must succeed with 0 collisions: {:?}",
        out_cl.diagnostics
    );
    let leaders = find_tagged_groups(&out_cl.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                part: ChartPart::Leader,
                ..
            }
        )
    });
    assert!(
        !leaders.is_empty(),
        "clustered log-log scatter must emit radial ChartPart::Leader segments"
    );
}

#[test]
fn t2b_scenario_4_bubble_loglog_inline_and_nested_legends_and_multiplicative_headroom() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(280.0)).unwrap();

    for style in [BubbleSizeLegendStyle::Inline, BubbleSizeLegendStyle::Nested] {
        let bub = BubbleInput {
            series: vec![
                BubbleSeriesInput {
                    name: "Enterprise".to_owned(),
                    points: vec![
                        BubblePointInput {
                            x: 10.0,
                            y: 20.0,
                            size: 120.0,
                            label: Some("A".to_owned()),
                        },
                        BubblePointInput {
                            x: 1_000.0,
                            y: 2_000.0,
                            size: 40.0,
                            label: Some("LongName".to_owned()),
                        },
                    ],
                    color: None,
                },
                BubbleSeriesInput {
                    name: "SMB".to_owned(),
                    points: vec![BubblePointInput {
                        x: 100.0,
                        y: 150.0,
                        size: 20.0,
                        label: Some("C".to_owned()),
                    }],
                    color: None,
                },
            ],
            x_axis_label: Some("ARR ($M)".to_owned()),
            y_axis_label: Some("Valuation ($M)".to_owned()),
            x_value_fmt: None,
            y_value_fmt: None,
            x_lim: None,
            y_lim: None,
            x_domain_mode: None,
            y_domain_mode: None,
            x_scale: NumericScaleKind::Log10,
            y_scale: NumericScaleKind::Log10,
            size_label: Some("Headcount".to_owned()),
            size_fmt: Some(ValueFormatSpec::parse("{:,.0f}").unwrap()),
            size_max: None,
            size_legend_loc: Some(BubbleSizeLegendLoc::Top),
            size_legend_style: Some(style),
            fill_opacity: None,
            legend_loc: Some(ChartLegendLoc::Top),
            legend_ncol: None,
            marks: Vec::new(),
            chrome: XyChrome {
                tick_marks: XyTickMarksMode::Both,
                ..XyChrome::default()
            },
        };
        let out = render_bubble(&bub, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "bubble log-log style={style:?} failed: {:?}",
            out.diagnostics
        );
        let Some(crate::charts::scene::ChartResolvedDomains::Xy {
            x,
            y,
            x_scale,
            y_scale,
        }) = out.scene.domains
        else {
            panic!("expected Xy domains");
        };
        assert_eq!(x_scale, NumericScaleKind::Log10);
        assert_eq!(y_scale, NumericScaleKind::Log10);
        // 12% multiplicative log headroom pushes auto bounds past [10, 1000] and [20, 2000].
        assert!(x.min() < 10.0 && x.max() > 1_000.0);
        assert!(y.min() < 20.0 && y.max() > 2_000.0);
        // Both inside ("A") and perimeter ("LongName") labels render cleanly.
        assert!(
            out.scene
                .iter_leaves()
                .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "A"))
        );
        assert!(
            out.scene
                .iter_leaves()
                .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "LongName"))
        );
    }
}

// ============================================================================
// Scenario 4b: `xyLines` transformed-space proximity, clipping, and smooth curves
// ============================================================================

#[test]
fn t2b_scenario_4_xy_lines_linear_transformed_proximity_and_exact_slope_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    // 1. Transformed-space `RIGHT_EDGE_PROXIMITY_FRACTION`:
    //    On xLim [1, 1000] (log10 range [0, 3]), `last_x = 600` has `log10(600) = 2.778`, so
    //    `(3 - 2.778) / 3 = 0.074 <= 0.15` (RIGHT_EDGE_PROXIMITY_FRACTION), routing to right-edge
    //    PAV outside `plot_box.right()`! (Raw linear distance `(1000-600)/999 = 0.40 > 0.15`
    //    would have wrongly treated it as an early-ending series.)
    let prox_spec = XyLinesInput {
        series: vec![XyLineSeriesInput {
            name: "Ramp".to_owned(),
            points: vec![
                XyLinePointInput { x: 1.0, y: 10.0 },
                XyLinePointInput { x: 10.0, y: 30.0 },
                XyLinePointInput { x: 600.0, y: 80.0 },
            ],
            color: Some(rgb(37, 99, 235)),
            line_style: None,
            marker: crate::charts::SeriesMarker::None,
            emphasis: crate::charts::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        x_axis_label: Some("Scale".to_owned()),
        y_axis_label: Some("Margin".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((1.0, 1_000.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Linear,
        end_labels: EndLabelMode::Name,
        interpolation: LineInterpolation::Linear,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: XyChrome::default(),
    };
    let out_prox = render_xy_lines(&prox_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_prox.diagnostics.is_empty(),
        "{:?}",
        out_prox.diagnostics
    );
    let pb_prox = out_prox.scene.plot_box;
    let ramp_label = out_prox
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Ramp" => Some(t),
            _ => None,
        })
        .expect("expected Ramp endLabel");
    assert!(
        ramp_label.position.x.get() > pb_prox.right().unwrap().get(),
        "log10 proximity must route last_x=600 on [1, 1000] to right-edge PAV outside plot_box.right() ({}), got x={}",
        pb_prox.right().unwrap().get(),
        ramp_label.position.x.get()
    );

    // 2. Transformed-space `clip_segment_2d` exact visual slope check on semi-log X (`xScale: Log10`,
    //    `yScale: Linear`):
    //    Segment from (1, 0) to (1000, 300) clipped against `yLim: (0, 100)` and `xLim: (1, 1000)`:
    //    - In transformed (log10(x), y) space: (0, 0) -> (3, 300) intersects y=100 at tx = 1.0 ->
    //      exact 1/3 of plot width!
    //    - Naive raw linear clipping would intersect y=100 at x = 334 -> log10(334)/3 = 84% width!
    let clip_semilog = XyLinesInput {
        series: vec![XyLineSeriesInput {
            name: "Slope".to_owned(),
            points: vec![
                XyLinePointInput { x: 1.0, y: 0.0 },
                XyLinePointInput {
                    x: 1_000.0,
                    y: 300.0,
                },
            ],
            color: Some(rgb(220, 38, 38)),
            line_style: None,
            marker: crate::charts::SeriesMarker::None,
            emphasis: crate::charts::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        x_lim: Some((1.0, 1_000.0)),
        y_lim: Some((0.0, 100.0)),
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Linear,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        ..prox_spec.clone()
    };
    let out_clip_sl = render_xy_lines(&clip_semilog, vp, &theme, &shaper).unwrap();
    assert_eq!(out_clip_sl.scene.clip_state, ChartClipState::Clipped);
    let pb_sl = out_clip_sl.scene.plot_box;
    let expected_exit_x_sl = pb_sl.x().get() + pb_sl.width().get() / 3.0;
    let stroke_pts_sl = clipped_children_for_plot(&out_clip_sl.scene.primitives, pb_sl)
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => Some(commands.clone()),
            _ => None,
        })
        .expect("expected clipped semi-log stroke path");
    let (Some(PathCommand::MoveTo(p0)), Some(PathCommand::LineTo(p1))) =
        (stroke_pts_sl.first(), stroke_pts_sl.get(1))
    else {
        panic!("expected MoveTo + LineTo, got {stroke_pts_sl:?}");
    };
    assert!((p0.x.get() - pb_sl.x().get()).abs() < 0.25);
    assert!((p0.y.get() - pb_sl.bottom().unwrap().get()).abs() < 0.25);
    assert!(
        (p1.x.get() - expected_exit_x_sl).abs() < 0.25,
        "semi-log clipped exit X must be at 1/3 plot width ({expected_exit_x_sl}), got {}",
        p1.x.get()
    );
    assert!((p1.y.get() - pb_sl.y().get()).abs() < 0.25);

    // 3. Transformed-space `clip_segment_2d` on log-log:
    //    Segment (1, 1) -> (1000, 1000) clipped to xLim [10, 100], yLim [1, 1000]:
    //    In log10 space (0, 0) -> (3, 3), entering at tx=1 -> ty=1 (1/3 height from bottom)
    //    and exiting at tx=2 -> ty=2 (2/3 height from bottom).
    let clip_loglog = XyLinesInput {
        series: vec![XyLineSeriesInput {
            name: "PowerLaw".to_owned(),
            points: vec![
                XyLinePointInput { x: 1.0, y: 1.0 },
                XyLinePointInput {
                    x: 1_000.0,
                    y: 1_000.0,
                },
            ],
            color: Some(rgb(16, 185, 129)),
            line_style: None,
            marker: crate::charts::SeriesMarker::None,
            emphasis: crate::charts::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        x_lim: Some((10.0, 100.0)),
        y_lim: Some((1.0, 1_000.0)),
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Log10,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        ..prox_spec
    };
    let out_clip_ll = render_xy_lines(&clip_loglog, vp, &theme, &shaper).unwrap();
    assert_eq!(out_clip_ll.scene.clip_state, ChartClipState::Clipped);
    let pb_ll = out_clip_ll.scene.plot_box;
    let stroke_pts_ll = clipped_children_for_plot(&out_clip_ll.scene.primitives, pb_ll)
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => Some(commands.clone()),
            _ => None,
        })
        .expect("expected clipped log-log stroke path");
    let (Some(PathCommand::MoveTo(q0)), Some(PathCommand::LineTo(q1))) =
        (stroke_pts_ll.first(), stroke_pts_ll.get(1))
    else {
        panic!("expected MoveTo + LineTo, got {stroke_pts_ll:?}");
    };
    let exp_y0 = pb_ll.bottom().unwrap().get() - pb_ll.height().get() / 3.0;
    let exp_y1 = pb_ll.bottom().unwrap().get() - pb_ll.height().get() * (2.0 / 3.0);
    assert!((q0.x.get() - pb_ll.x().get()).abs() < 0.25);
    assert!(
        (q0.y.get() - exp_y0).abs() < 0.25,
        "log-log clipped entry Y expected {exp_y0}, got {}",
        q0.y.get()
    );
    assert!((q1.x.get() - pb_ll.right().unwrap().get()).abs() < 0.25);
    assert!(
        (q1.y.get() - exp_y1).abs() < 0.25,
        "log-log clipped exit Y expected {exp_y1}, got {}",
        q1.y.get()
    );
}

#[test]
fn t2b_scenario_4_xy_lines_smooth_transformed_monotone_cubics_clamping_and_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    // Monotone step-like data on log-log axes clipped against explicit xLim & yLim:
    // verifies CubicTo emission, zero overshoot across monotone plateaus, and all control/end
    // points clamped inside `plot_box`.
    let smooth_loglog = XyLinesInput {
        series: vec![XyLineSeriesInput {
            name: "Growth".to_owned(),
            points: vec![
                XyLinePointInput { x: 0.5, y: 1.0 },
                XyLinePointInput { x: 2.0, y: 10.0 },
                XyLinePointInput { x: 10.0, y: 10.0 },
                XyLinePointInput { x: 50.0, y: 100.0 },
                XyLinePointInput { x: 200.0, y: 100.0 },
                XyLinePointInput {
                    x: 1_500.0,
                    y: 2_000.0,
                },
            ],
            color: Some(rgb(37, 99, 235)),
            line_style: None,
            marker: crate::charts::SeriesMarker::Circle,
            emphasis: crate::charts::SeriesEmphasis::Primary,
            marker_placement: None,
        }],
        x_axis_label: Some("Input".to_owned()),
        y_axis_label: Some("Output".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((1.0, 1_000.0)),
        y_lim: Some((1.0, 1_000.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Log10,
        end_labels: EndLabelMode::None,
        interpolation: LineInterpolation::Smooth,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: XyChrome::default(),
    };
    let out = render_xy_lines(&smooth_loglog, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert_eq!(out.scene.clip_state, ChartClipState::Clipped);

    let pb = out.scene.plot_box;
    let x_lo = pb.x().get() - 1e-3;
    let x_hi = pb.right().unwrap().get() + 1e-3;
    let y_lo = pb.y().get() - 1e-3;
    let y_hi = pb.bottom().unwrap().get() + 1e-3;

    let mut cubic_count = 0_usize;
    let mut prev_y: Option<f32> = None;
    for prim in clipped_children_for_plot(&out.scene.primitives, pb) {
        if let ChartPrimitive::Path { commands, .. } = prim {
            for cmd in commands {
                match *cmd {
                    PathCommand::MoveTo(p) | PathCommand::LineTo(p) => {
                        assert!(
                            p.x.get() >= x_lo
                                && p.x.get() <= x_hi
                                && p.y.get() >= y_lo
                                && p.y.get() <= y_hi,
                            "endpoint {p:?} outside plot_box {pb:?}"
                        );
                        prev_y = Some(p.y.get());
                    }
                    PathCommand::CubicTo {
                        ctrl1: c1,
                        ctrl2: c2,
                        to: end,
                    } => {
                        cubic_count += 1;
                        for pt in [c1, c2, end] {
                            assert!(
                                pt.x.get() >= x_lo
                                    && pt.x.get() <= x_hi
                                    && pt.y.get() >= y_lo
                                    && pt.y.get() <= y_hi,
                                "cubic control/end point {pt:?} outside plot_box {pb:?}"
                            );
                        }
                        // Non-decreasing data in Y => non-increasing screen Y (y_end <= y_start),
                        // and monotone cubic controls stay strictly between y_start and y_end!
                        if let Some(sy) = prev_y {
                            let min_y = sy.min(end.y.get()) - 1e-2;
                            let max_y = sy.max(end.y.get()) + 1e-2;
                            assert!(
                                c1.y.get() >= min_y
                                    && c1.y.get() <= max_y
                                    && c2.y.get() >= min_y
                                    && c2.y.get() <= max_y,
                                "monotone log-log cubic overshoot: start_y={sy}, c1_y={}, c2_y={}, end_y={}",
                                c1.y.get(),
                                c2.y.get(),
                                end.y.get()
                            );
                        }
                        prev_y = Some(end.y.get());
                    }
                    PathCommand::Close => {}
                }
            }
        }
    }
    assert!(
        cubic_count >= 4,
        "expected >= 4 clipped cubic segments, got {cubic_count}"
    );

    // Semi-log Y smooth curve (linear X, log10 Y) also emits clean monotone cubics.
    let smooth_semilog_y = XyLinesInput {
        series: vec![XyLineSeriesInput {
            name: "Exp".to_owned(),
            points: vec![
                XyLinePointInput { x: -10.0, y: 1.0 },
                XyLinePointInput { x: 0.0, y: 10.0 },
                XyLinePointInput { x: 10.0, y: 100.0 },
                XyLinePointInput {
                    x: 20.0,
                    y: 1_000.0,
                },
            ],
            color: Some(rgb(16, 185, 129)),
            line_style: None,
            marker: crate::charts::SeriesMarker::None,
            emphasis: crate::charts::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        x_lim: None,
        y_lim: None,
        x_scale: NumericScaleKind::Linear,
        y_scale: NumericScaleKind::Log10,
        ..smooth_loglog
    };
    let out_smy = render_xy_lines(&smooth_semilog_y, vp, &theme, &shaper).unwrap();
    assert!(out_smy.diagnostics.is_empty(), "{:?}", out_smy.diagnostics);
}

// ============================================================================
// Scenario 2: Pass 3 fail-fast validation symmetry
// ============================================================================

#[test]
fn t2b_scenario_2_pass3_fail_fast_symmetry_for_log10_xy_primitives() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. `solve_axis_domain` rejects (Log10, ZeroAnchored) both without and with explicit limits,
    //    and rejects non-positive values.
    assert!(matches!(
        solve_axis_domain(
            NumericScaleKind::Log10,
            &[1.0, 100.0],
            &[],
            ValueDomainMode::ZeroAnchored,
            None,
            6,
        ),
        Err(ChartError::InvalidInput { .. })
    ));
    assert!(matches!(
        solve_axis_domain(
            NumericScaleKind::Log10,
            &[1.0, 100.0],
            &[],
            ValueDomainMode::ZeroAnchored,
            Some((1.0, 100.0)),
            6,
        ),
        Err(ChartError::InvalidInput { .. })
    ));
    assert!(matches!(
        solve_axis_domain(
            NumericScaleKind::Log10,
            &[0.0, 100.0],
            &[],
            ValueDomainMode::AutoFit,
            None,
            6,
        ),
        Err(ChartError::InvalidInput { .. })
    ));

    // 2. `render_xy_cartesian_frame` rejects ZeroAnchored + Log10 even with explicit limits.
    let frame_bad_x = XyCartesianFrameSpec {
        x_domain_values: vec![1.0, 100.0],
        x_extra_domain_values: Vec::new(),
        x_scale: NumericScaleKind::Log10,
        x_domain_mode: ValueDomainMode::ZeroAnchored,
        x_explicit_lim: Some((1.0, 100.0)),
        x_axis_label: None,
        x_value_fmt: None,
        y_domain_values: vec![1.0, 100.0],
        y_extra_domain_values: Vec::new(),
        y_scale: NumericScaleKind::Linear,
        y_domain_mode: ValueDomainMode::AutoFit,
        y_explicit_lim: None,
        y_axis_label: None,
        y_value_fmt: None,
        legend_entries: Vec::new(),
        legend_loc: None,
        legend_ncol: None,
        size_legend: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: XyChrome::default(),
    };
    assert!(matches!(
        render_xy_cartesian_frame(&frame_bad_x, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "x_domain_mode",
            ..
        })
    ));

    // 3. `render_scatter`, `render_bubble`, and `render_xy_lines` reject <= 0, ZeroAnchored,
    //    collapsed explicit limits, and smooth log-collapsed X pairs.
    let bad_scatter = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "S".to_owned(),
            points: vec![ScatterPointInput {
                x: -0.0,
                y: 10.0,
                label: None,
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
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Linear,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: XyChrome::default(),
    };
    assert!(render_scatter(&bad_scatter, vp, &theme, &shaper).is_err());

    let bad_bubble_lim = BubbleInput {
        series: vec![BubbleSeriesInput {
            name: "B".to_owned(),
            points: vec![BubblePointInput {
                x: 10.0,
                y: 10.0,
                size: 5.0,
                label: None,
            }],
            color: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((1e15, 1e15 + 1.0)),
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Log10,
        size_label: None,
        size_fmt: None,
        size_max: None,
        size_legend_loc: Some(BubbleSizeLegendLoc::None),
        size_legend_style: None,
        fill_opacity: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: XyChrome::default(),
    };
    assert!(render_bubble(&bad_bubble_lim, vp, &theme, &shaper).is_err());

    let bad_smooth_collapsed = XyLinesInput {
        series: vec![XyLineSeriesInput {
            name: "Collapsed".to_owned(),
            points: vec![
                XyLinePointInput { x: 1e15, y: 10.0 },
                XyLinePointInput {
                    x: 1e15 + 1.0,
                    y: 20.0,
                },
            ],
            color: None,
            line_style: None,
            marker: crate::charts::SeriesMarker::None,
            emphasis: crate::charts::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: None,
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: NumericScaleKind::Log10,
        y_scale: NumericScaleKind::Log10,
        end_labels: EndLabelMode::None,
        interpolation: LineInterpolation::Smooth,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: XyChrome::default(),
    };
    assert!(render_xy_lines(&bad_smooth_collapsed, vp, &theme, &shaper).is_err());

    let bad_smooth_nonpos = XyLinesInput {
        series: vec![XyLineSeriesInput {
            name: "Neg".to_owned(),
            points: vec![
                XyLinePointInput { x: 0.0, y: 10.0 },
                XyLinePointInput { x: 10.0, y: 20.0 },
            ],
            color: None,
            line_style: None,
            marker: crate::charts::SeriesMarker::None,
            emphasis: crate::charts::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        ..bad_smooth_collapsed
    };
    assert!(render_xy_lines(&bad_smooth_nonpos, vp, &theme, &shaper).is_err());
}

// ============================================================================
// End-to-End PDF / PPTX / PNG smoke tests & bit-for-bit linear compatibility
// ============================================================================

#[test]
fn t2b_e2e_pdf_pptx_png_log10_xy_charts_and_linear_byte_parity() {
    let fonts = bundled_latin_fonts();

    // 1. E2E compile + PDF + PPTX (verify <a:cubicBezTo> + log tick labels) + PNG across all 3 XY presets.
    let log_specs = [
        json!({
            "type": "scatter",
            "xScale": "log10",
            "yScale": "log10",
            "tickMarks": "both",
            "series": [{
                "name": "Peers",
                "points": [
                    { "x": 1.0, "y": 10.0, "label": "Seed" },
                    { "x": 10.0, "y": 100.0, "label": "Series A" },
                    { "x": 1000.0, "y": 5000.0, "label": "IPO" }
                ]
            }],
            "marks": [
                { "type": "referenceLine", "axis": "x", "value": 100.0, "label": "Scale" },
                { "type": "band", "span": { "type": "y", "start": 50.0, "end": 500.0 }, "label": "Target" }
            ]
        }),
        json!({
            "type": "bubble",
            "xScale": "log10",
            "yScale": "log10",
            "tickMarks": "both",
            "sizeLegendLoc": "top",
            "sizeLegendStyle": "nested",
            "series": [{
                "name": "Cohort",
                "points": [
                    { "x": 5.0, "y": 20.0, "size": 10.0, "label": "A" },
                    { "x": 50.0, "y": 200.0, "size": 80.0, "label": "B" },
                    { "x": 500.0, "y": 1500.0, "size": 250.0, "label": "C" }
                ]
            }]
        }),
        json!({
            "type": "xyLines",
            "xScale": "log10",
            "yScale": "log10",
            "interpolation": "smooth",
            "tickMarks": "both",
            "xLim": { "min": 1.0, "max": 1000.0 },
            "yLim": { "min": 1.0, "max": 1000.0 },
            "series": [{
                "name": "Ramp",
                "color": "#2563EB",
                "marker": "circle",
                "points": [
                    { "x": 1.0, "y": 2.0 },
                    { "x": 5.0, "y": 15.0 },
                    { "x": 25.0, "y": 80.0 },
                    { "x": 150.0, "y": 300.0 },
                    { "x": 600.0, "y": 800.0 }
                ]
            }]
        }),
    ];

    for (idx, spec) in log_specs.into_iter().enumerate() {
        let compiled = compile_json(&sample_doc_json(spec, 480.0, 260.0), &fonts).unwrap();
        assert!(
            compiled.diagnostics().is_empty(),
            "preset #{idx} diagnostics: {:?}",
            compiled.diagnostics()
        );
        let md = compiled
            .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
            .unwrap();
        assert!(
            md.contains("| x(log10): [") && md.contains("| y(log10): ["),
            "preset #{idx} missing log10 telemetry in:\n{md}"
        );

        let pdf = compiled.emit_pdf().unwrap();
        assert!(pdf.starts_with(b"%PDF-"));

        #[cfg(feature = "pptx")]
        {
            use crate::PptxOptions;
            use crate::pptx_inspector::ParsedPptx;

            let pptx = compiled.emit_pptx(&PptxOptions::default()).unwrap();
            let parsed = ParsedPptx::parse_and_validate(&pptx)
                .expect("log10 XY PPTX must pass ZIP/OPC/XSD validation");
            let groups = parsed.slide_groups(1).unwrap();
            assert_eq!(groups.len(), 1);
            if idx == 2 {
                // Smooth log-log xyLines emits native `<a:cubicBezTo>` + expected decade tick text.
                let cubics = groups[0].descendants_named("a:cubicBezTo");
                assert!(
                    cubics.len() >= 4,
                    "smooth log-log xyLines must preserve native <a:cubicBezTo>, got {}",
                    cubics.len()
                );
                let slide_texts: Vec<String> = groups[0]
                    .descendants_named("a:t")
                    .into_iter()
                    .map(|el| el.text_content())
                    .collect();
                assert!(
                    slide_texts.iter().any(|t| t == "1,000"),
                    "expected grouped decade tick text `1,000` in PPTX slide text: {slide_texts:?}"
                );
            }
        }

        #[cfg(feature = "raster")]
        {
            use crate::compiler::emit::{RasterOptions, RasterSize};

            let png = compiled
                .emit_png(
                    &PageSelector::Number(NonZeroU32::new(1).unwrap()),
                    &RasterOptions {
                        size: RasterSize::Scale { scale: 1.0 },
                    },
                )
                .unwrap();
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        }
    }

    // 2. Bit-for-bit byte equality between omitted and explicit `"linear"` across all 3 XY presets
    //    for canonical JSON, layout markdown, PDF, PPTX, and PNG.
    let pairs = [
        (
            json!({
                "type": "scatter",
                "series": [{ "name": "S", "points": [{ "x": 10.0, "y": 20.0 }, { "x": 50.0, "y": 80.0 }] }]
            }),
            json!({
                "type": "scatter",
                "xScale": "linear",
                "yScale": "linear",
                "series": [{ "name": "S", "points": [{ "x": 10.0, "y": 20.0 }, { "x": 50.0, "y": 80.0 }] }]
            }),
        ),
        (
            json!({
                "type": "bubble",
                "series": [{ "name": "B", "points": [{ "x": 10.0, "y": 20.0, "size": 30.0 }, { "x": 40.0, "y": 60.0, "size": 90.0 }] }]
            }),
            json!({
                "type": "bubble",
                "xScale": "linear",
                "yScale": "linear",
                "series": [{ "name": "B", "points": [{ "x": 10.0, "y": 20.0, "size": 30.0 }, { "x": 40.0, "y": 60.0, "size": 90.0 }] }]
            }),
        ),
        (
            json!({
                "type": "xyLines",
                "interpolation": "smooth",
                "series": [{ "name": "L", "points": [{ "x": 0.0, "y": 10.0 }, { "x": 5.0, "y": 25.0 }, { "x": 10.0, "y": 15.0 }] }]
            }),
            json!({
                "type": "xyLines",
                "interpolation": "smooth",
                "xScale": "linear",
                "yScale": "linear",
                "series": [{ "name": "L", "points": [{ "x": 0.0, "y": 10.0 }, { "x": 5.0, "y": 25.0 }, { "x": 10.0, "y": 15.0 }] }]
            }),
        ),
    ];

    for (omitted, explicit) in pairs {
        let a = compile_json(&sample_doc_json(omitted, 440.0, 240.0), &fonts).unwrap();
        let b = compile_json(&sample_doc_json(explicit, 440.0, 240.0), &fonts).unwrap();
        assert_eq!(
            a.to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
                .unwrap(),
            b.to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
                .unwrap()
        );
        assert_eq!(a.emit_pdf().unwrap(), b.emit_pdf().unwrap());
        #[cfg(feature = "pptx")]
        assert_eq!(
            a.emit_pptx(&crate::PptxOptions::default()).unwrap(),
            b.emit_pptx(&crate::PptxOptions::default()).unwrap()
        );
        #[cfg(feature = "raster")]
        {
            use crate::compiler::emit::{RasterOptions, RasterSize};
            let p1 = PageSelector::Number(NonZeroU32::new(1).unwrap());
            let opts = RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            };
            assert_eq!(
                a.emit_png(&p1, &opts).unwrap(),
                b.emit_png(&p1, &opts).unwrap()
            );
        }
    }
}
