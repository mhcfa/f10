use super::super::{bundled_latin_fonts, clipped_children_for_plot, pt, rgb, sample_theme};
use crate::charts::marks::{Aabb, Segment2D, segment_intersects_aabb};
use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
use crate::charts::{
    CalloutMark, ChartClipState, ChartLegendLoc, ChartMark, ChartPrimitive, ChartTextAnchor,
    ChartTextBaseline, ChartViewport, EndLabelMode, HorizontalBarsInput, LineGapMode,
    LineSeriesInput, MultiScenarioLinesInput, ReferenceLineMark, SeriesMarker, TimelineBarsInput,
    ValueDomainMode, collect_mark_domain_values, render_horizontal_bars,
    render_multi_scenario_lines, render_timeline_bars,
};
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Pt};
use crate::spec::StrokeStyle;
use crate::text::{FontMeasurer, TextMeasureStyle, TextShaper};

#[test]
fn s21_scenario_5_mark_auto_domain_extents_reference_line_and_ylim_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    let marks_high = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 300.0,
            label: Some("Target 300".to_owned()),
            label_placement: None,
            color: Some(rgb(220, 38, 38)),
            line_style: Some(StrokeStyle::Dotted),
        }),
        ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 260.0,
            text: "Stretch".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }),
    ];
    assert_eq!(
        collect_mark_domain_values(&marks_high).unwrap(),
        vec![300.0, 260.0]
    );

    // 1. `timelineBars`: marks exceeding primary bar max (140 -> 300) expand auto-domain cleanly.
    let tb_input = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY22", "FY23", "FY24"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 120.0, 140.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: marks_high.clone(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_tb = render_timeline_bars(&tb_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_tb.diagnostics.is_empty(),
        "expected 0 diagnostics on timelineBars with marks, got {:?}",
        out_tb.diagnostics
    );
    // Tick "300" must appear because auto-domain expanded to enclose referenceLine(300.0)!
    assert!(
        out_tb
            .scene.iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "300" && t.anchor == ChartTextAnchor::End)),
        "expected value tick >= 300 from mark auto-domain extent"
    );
    // Reference line must live inside ClipRect with red Dotted 1.0pt stroke spanning full plot width.
    let tb_plot = out_tb.scene.plot_box;
    let tb_clipped = clipped_children_for_plot(&out_tb.scene.primitives, tb_plot);
    let ref_line = tb_clipped.iter().find(|p| {
        matches!(
            p,
            ChartPrimitive::Line { start, end, stroke }
            if stroke.color == rgb(220, 38, 38)
                && stroke.style == StrokeStyle::Dotted
                && (stroke.width.get() - 1.0).abs() < 1e-3
                && (start.x.get() - tb_plot.x().get()).abs() < 0.05
                && (end.x.get() - (tb_plot.x().get() + tb_plot.width().get())).abs() < 0.05
        )
    });
    assert!(
        ref_line.is_some(),
        "expected clipped Dotted red 1.0pt referenceLine"
    );
    // Because referenceLine is at y = plot_top (value == d_max == 300), its label must flip BELOW the line!
    let ref_lbl = out_tb
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Target 300" => Some(t),
            _ => None,
        })
        .expect("expected Target 300 label");
    assert_eq!(ref_lbl.baseline, ChartTextBaseline::Hanging);
    assert!(ref_lbl.position.y.get() > tb_plot.y().get());

    // 2. `multiScenarioLines`: marks below min (40 vs series 100..130) expand AutoFit domain down to <= 40,
    // and default referenceLine uses Dashed + theme.reference_line_color (`0.75pt` in compact viewport).
    let compact_vp = ChartViewport::new(pt(280.0), pt(175.0)).unwrap();
    let msl_input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Core".to_owned(),
            values: vec![Some(100.0), Some(115.0), Some(130.0)],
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
        domain_mode: Some(ValueDomainMode::AutoFit),
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 40.0,
            label: Some("Floor".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_msl = render_multi_scenario_lines(&msl_input, compact_vp, &theme, &shaper).unwrap();
    assert!(
        out_msl.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out_msl.diagnostics
    );
    let msl_clipped = clipped_children_for_plot(&out_msl.scene.primitives, out_msl.scene.plot_box);
    assert!(msl_clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Line { stroke, .. }
        if stroke.color == theme.reference_line_color
            && stroke.style == StrokeStyle::Dashed
            && (stroke.width.get() - 0.75).abs() < 1e-3
    )));
    // Minimum Y tick must be <= 40 (and strictly below series min 100) because auto-domain
    // expanded downward to enclose referenceLine(40.0).
    let min_msl_tick = out_msl
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::End && t.tnum => {
                t.content.parse::<f64>().ok()
            }
            _ => None,
        })
        .fold(f64::INFINITY, f64::min);
    assert!(
        min_msl_tick <= 40.0,
        "expected AutoFit domain min tick <= 40.0 from referenceLine extent, got {min_msl_tick}"
    );

    // 3. Under explicit `yLim: (0, 150)`, out-of-range marks (including 1e308 and -1e308) clip away
    // cleanly without error, clipped lines/dots, or disembodied labels.
    let clipped_marks_tb = TimelineBarsInput {
        y_lim: Some((0.0, 150.0)),
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 1e308,
                label: Some("Ghost High".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: -1e308,
                text: "Ghost Low".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        ..tb_input
    };
    let out_clipped = render_timeline_bars(&clipped_marks_tb, vp, &theme, &shaper).unwrap();
    assert!(
        out_clipped.diagnostics.is_empty(),
        "out-of-range marks under explicit yLim must clip cleanly, got {:?}",
        out_clipped.diagnostics
    );
    assert!(
        !out_clipped
            .scene.iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Ghost High" || t.content == "Ghost Low")),
        "out-of-range marks must not emit floating labels"
    );
    let out_clipped_plot =
        clipped_children_for_plot(&out_clipped.scene.primitives, out_clipped.scene.plot_box);
    assert!(
        !out_clipped_plot.iter().any(|p| matches!(
            p,
            ChartPrimitive::Line { .. } | ChartPrimitive::Circle { .. }
        )),
        "out-of-range marks must not emit clipped lines or dots"
    );
}

#[test]
fn s21_secondary_paths_ref_line_legend_card_flip_and_zero_anchored_domain_mode() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(240.0)).unwrap();

    // (a) `referenceLine` label strictly below `plot_top` whose `RightAbove` candidate overlaps
    // `UpperRight` `legend_card_box` shifts to open `LeftAbove` (`Start`, `Alphabetic`), and flips
    // to `RightBelow` (`End`, `Hanging`) when `LeftAbove` is also obstructed by series geometry.
    let base_ref_flip = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Series Alpha".to_owned(),
            values: vec![Some(20.0), Some(30.0), Some(40.0)],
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
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 83.0,
            label: Some("Threshold".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_flip = render_multi_scenario_lines(&base_ref_flip, vp, &theme, &shaper).unwrap();
    assert!(
        out_flip.diagnostics.is_empty(),
        "shifted referenceLine label avoiding UpperRight legend card must produce 0 collisions, got {:?}",
        out_flip.diagnostics
    );
    let plot_flip = out_flip.scene.plot_box;
    let ref_y = clipped_children_for_plot(&out_flip.scene.primitives, plot_flip)
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. }
                if stroke.color == theme.reference_line_color =>
            {
                Some(start.y.get())
            }
            _ => None,
        })
        .expect("expected clipped referenceLine");
    // Prove the referenceLine is strictly far enough below plot_top that `above` would NOT exceed plot_top!
    assert!(
        ref_y - plot_flip.y().get() > 20.0,
        "referenceLine (y={ref_y}) must sit well below plot_top ({}) so shift is driven strictly by UpperRight legend_card_box",
        plot_flip.y().get()
    );
    let ref_txt = out_flip
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Threshold" => Some(t),
            _ => None,
        })
        .expect("expected Threshold label");
    assert_eq!(
        (ref_txt.anchor, ref_txt.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::Alphabetic),
        "referenceLine label overlapping UpperRight legend card must shift to open LeftAbove"
    );
    assert!(ref_txt.position.y.get() < ref_y);

    // When `LeftAbove` is also obstructed by descending series geometry, falls back to `RightBelow` (`Hanging`)!
    let mut both_top_blocked = base_ref_flip.clone();
    both_top_blocked.categories = ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    both_top_blocked.series = vec![LineSeriesInput {
        name: "Series Alpha".to_owned(),
        values: vec![
            Some(87.0),
            Some(87.0),
            Some(87.0),
            Some(30.0),
            Some(30.0),
            Some(30.0),
        ],
        color: None,
        line_style: None,
        marker: SeriesMarker::Circle,
        emphasis: crate::spec::SeriesEmphasis::Secondary,
        marker_placement: None,
    }];
    let out_below = render_multi_scenario_lines(&both_top_blocked, vp, &theme, &shaper).unwrap();
    assert!(out_below.diagnostics.is_empty());
    let below_txt = out_below
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Threshold" => Some(t),
            _ => None,
        })
        .expect("expected Threshold label in both-top-blocked case");
    assert_eq!(
        (below_txt.anchor, below_txt.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Hanging),
        "when both RightAbove (legend) and LeftAbove (series) are obstructed, label must flip to RightBelow"
    );
    assert!(below_txt.position.y.get() > ref_y);

    // Control: with `legend_loc: None` at the exact same `value: 83.0`, label stays `RightAbove` (`End`, `Alphabetic`)!
    let mut no_legend_control = base_ref_flip;
    no_legend_control.legend_loc = Some(ChartLegendLoc::None);
    let out_ctrl = render_multi_scenario_lines(&no_legend_control, vp, &theme, &shaper).unwrap();
    assert!(out_ctrl.diagnostics.is_empty());
    let ctrl_txt = out_ctrl
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Threshold" => Some(t),
            _ => None,
        })
        .expect("expected control Threshold label");
    assert_eq!(
        (ctrl_txt.anchor, ctrl_txt.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Alphabetic),
        "without UpperRight legend card, referenceLine at 83.0 must stay RightAbove"
    );

    // (b) `multiScenarioLines` explicit `domain_mode: Some(ValueDomainMode::ZeroAnchored)` vs default `AutoFit`.
    let autofit_spec = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![LineSeriesInput {
            name: "Revenue".to_owned(),
            values: vec![Some(80.0), Some(95.0), Some(110.0)],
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
        domain_mode: None, // defaults to AutoFit
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let mut zero_anchored_spec = autofit_spec.clone();
    zero_anchored_spec.domain_mode = Some(ValueDomainMode::ZeroAnchored);

    let min_y_tick = |out: &crate::charts::ChartOutput| -> f64 {
        out.scene
            .iter_leaves()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::End && t.tnum => {
                    t.content.parse::<f64>().ok()
                }
                _ => None,
            })
            .fold(f64::INFINITY, f64::min)
    };

    let out_auto = render_multi_scenario_lines(&autofit_spec, vp, &theme, &shaper).unwrap();
    let out_zero = render_multi_scenario_lines(&zero_anchored_spec, vp, &theme, &shaper).unwrap();
    assert!(out_auto.diagnostics.is_empty());
    assert!(out_zero.diagnostics.is_empty());
    assert!(
        min_y_tick(&out_auto) >= 75.0,
        "default AutoFit on [80, 110] must not anchor at 0, got min tick {}",
        min_y_tick(&out_auto)
    );
    assert_eq!(
        min_y_tick(&out_zero),
        0.0,
        "explicit ZeroAnchored on [80, 110] must anchor minimum Y tick at 0"
    );
}

#[test]
fn reference_line_four_slot_auto_scoring_avoids_bars_lines_legends_and_prior_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();

    let find_label =
        |out: &crate::charts::ChartOutput, content: &str| -> crate::charts::ChartText {
            out.scene
                .iter_leaves()
                .find_map(|p| match p {
                    ChartPrimitive::Text(t) if t.content == content => Some(t.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("expected label `{content}`"))
        };

    // 1. Ascending timelineBars: right side of y=500 overlaps FY26E/FY27E bars and `$518M` label;
    // left side above FY21..FY24 is open -> chooses LeftAbove with 0 diagnostics.
    let ascending_bars = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25E", "FY26E", "FY27E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![148.0, 200.0, 258.0, 334.0, 426.0, 518.0, 635.0],
        forecast_start: Some(4),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_lim: Some((0.0, 740.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 500.0,
            label: Some("$500M Milestone".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_bars = render_timeline_bars(&ascending_bars, vp, &theme, &shaper).unwrap();
    assert!(
        out_bars.diagnostics.is_empty(),
        "expected 0 diagnostics when referenceLine shifts to open LeftAbove, got {:?}",
        out_bars.diagnostics
    );
    let bars_lbl = find_label(&out_bars, "$500M Milestone");
    assert_eq!(bars_lbl.anchor, ChartTextAnchor::Start);
    assert_eq!(bars_lbl.baseline, ChartTextBaseline::Alphabetic);

    // 2. Ascending multiScenarioLines: right side of y=700 crosses Bull/Base polylines;
    // left side is open -> chooses LeftAbove.
    let ascending_lines = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Bull".to_owned(),
                values: vec![
                    None,
                    None,
                    Some(342.0),
                    Some(462.0),
                    Some(598.0),
                    Some(742.0),
                    Some(865.0),
                ],
                color: None,
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::TriangleUp,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![
                    Some(204.0),
                    Some(266.0),
                    Some(342.0),
                    Some(438.0),
                    Some(536.0),
                    Some(634.0),
                    Some(720.0),
                ],
                color: None,
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("ARR ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_lim: None,
        domain_mode: Some(ValueDomainMode::ZeroAnchored),
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 700.0,
            label: Some("Board FY28 Target".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_lines = render_multi_scenario_lines(&ascending_lines, vp, &theme, &shaper).unwrap();
    assert!(out_lines.diagnostics.is_empty());
    let lines_lbl = find_label(&out_lines, "Board FY28 Target");
    assert_eq!(lines_lbl.anchor, ChartTextAnchor::Start);
    assert_eq!(lines_lbl.baseline, ChartTextBaseline::Alphabetic);

    // 3. Two unobstructed reference lines at the same value: first takes RightAbove,
    // second dodges first placed ref label into LeftAbove with 0 diagnostics.
    let dual_refs = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![20.0, 25.0, 22.0, 28.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 75.0,
                label: Some("Cap A".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 75.0,
                label: Some("Cap B".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_dual = render_timeline_bars(&dual_refs, vp, &theme, &shaper).unwrap();
    assert!(
        out_dual.diagnostics.is_empty(),
        "second referenceLine label must dodge first without collision, got {:?}",
        out_dual.diagnostics
    );
    let cap_a = find_label(&out_dual, "Cap A");
    let cap_b = find_label(&out_dual, "Cap B");
    assert_eq!(
        (cap_a.anchor, cap_a.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Alphabetic)
    );
    assert_eq!(
        (cap_b.anchor, cap_b.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::Alphabetic)
    );

    // 4. RightAbove blocked by single-row UpperRight legend AND LeftAbove blocked by tall left bar -> RightBelow.
    let right_below_bars = TimelineBarsInput {
        values: vec![95.0, 20.0, 20.0, 20.0],
        forecast_start: Some(2),
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: std::num::NonZeroUsize::new(2),
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 88.0,
            label: Some("Target Threshold".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })],
        ..dual_refs.clone()
    };
    let out_rb = render_timeline_bars(&right_below_bars, vp, &theme, &shaper).unwrap();
    assert!(out_rb.diagnostics.is_empty());
    let rb_lbl = find_label(&out_rb, "Target Threshold");
    assert_eq!(
        (rb_lbl.anchor, rb_lbl.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Hanging)
    );

    // 5. RightAbove + RightBelow blocked by tall right bar AND LeftAbove blocked by single-row UpperLeft legend -> LeftBelow.
    let left_below_bars = TimelineBarsInput {
        values: vec![20.0, 20.0, 20.0, 95.0],
        forecast_start: Some(2),
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: std::num::NonZeroUsize::new(2),
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 88.0,
            label: Some("Floor Threshold".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })],
        ..dual_refs
    };
    let out_lb = render_timeline_bars(&left_below_bars, vp, &theme, &shaper).unwrap();
    assert!(out_lb.diagnostics.is_empty());
    let lb_lbl = find_label(&out_lb, "Floor Threshold");
    assert_eq!(
        (lb_lbl.anchor, lb_lbl.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::Hanging)
    );
}

#[test]
fn reference_line_label_emits_callout_fill_backdrop_only_when_overlapping_series() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // Case A: Mid-height reference line across tall bars (reproduces portrait appendix exhibit).
    let occluded = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["2026E", "2027E", "2028E", "2029E", "2030E", "2031E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![145.0, 218.0, 304.0, 246.0, 358.0, 224.0],
        forecast_start: Some(0),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 165.0,
            label: Some("TLA maturity (2029)".to_owned()),
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let vp_wide_short = ChartViewport::new(pt(552.0), pt(120.0)).unwrap();
    let out_occ = render_timeline_bars(&occluded, vp_wide_short, &theme, &shaper).unwrap();
    assert!(
        out_occ.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out_occ.diagnostics
    );
    let occ_leaves: Vec<_> =
        crate::charts::tests::iter_unclipped_leaves(&out_occ.scene.primitives).collect();
    let label_idx = occ_leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "TLA maturity (2029)"))
        .expect("expected referenceLine label text");
    let ChartPrimitive::Text(ref_text) = occ_leaves[label_idx] else {
        unreachable!();
    };
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &ref_text.content,
        &TextMeasureStyle {
            families: &families,
            size: ref_text.size,
            weight: ref_text.weight,
            italic: ref_text.italic,
            letter_spacing: Pt::ZERO,
            tnum: ref_text.tnum,
        },
    );
    let text_rect = chart_text_aabb(
        ref_text.position,
        ref_text.anchor,
        ref_text.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap();
    assert!(
        label_idx > 0,
        "expected backdrop Rect immediately before occluded referenceLine label"
    );
    match occ_leaves[label_idx - 1] {
        ChartPrimitive::Rect {
            rect, fill, stroke, ..
        } => {
            assert_eq!(*fill, Some(theme.callout_fill));
            assert_eq!(*stroke, None);
            let pill = Aabb::from_rect(*rect);
            let txt = Aabb::from_rect(text_rect);
            assert!(
                pill.left < txt.left
                    && pill.right > txt.right
                    && pill.top < txt.top
                    && pill.bottom > txt.bottom,
                "expected backdrop pill {pill:?} to strictly enclose label {txt:?}"
            );
            // Reference line must skip its own backdrop pill when breaking segments (render.rs).
            let occ_clipped =
                clipped_children_for_plot(&out_occ.scene.primitives, out_occ.scene.plot_box);
            let spans_own_pill = occ_clipped.iter().any(|p| match p {
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.reference_line_color
                        && stroke.style == StrokeStyle::Dashed =>
                {
                    let seg_lo = f64::from(start.x.get()).min(f64::from(end.x.get()));
                    let seg_hi = f64::from(start.x.get()).max(f64::from(end.x.get()));
                    seg_lo <= pill.left + 1e-3 && seg_hi >= pill.right - 1e-3
                }
                _ => false,
            });
            assert!(
                spans_own_pill,
                "occluded referenceLine must not gap-break around its own backdrop pill {pill:?}"
            );
        }
        other => panic!(
            "expected callout_fill backdrop Rect before occluded referenceLine label, got {other:?}"
        ),
    }

    // Case B: Open-air reference line label must NOT emit a backdrop Rect.
    let open_air = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY22", "FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 120.0, 140.0, 420.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: Some((0.0, 500.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 350.0,
            label: Some("Open target".to_owned()),
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let vp_reg = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let out_open = render_timeline_bars(&open_air, vp_reg, &theme, &shaper).unwrap();
    assert!(out_open.diagnostics.is_empty());
    let open_leaves: Vec<_> =
        crate::charts::tests::iter_unclipped_leaves(&out_open.scene.primitives).collect();
    let open_idx = open_leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Open target"))
        .expect("expected open-air referenceLine label");
    let has_backdrop = open_idx > 0
        && matches!(
            open_leaves[open_idx - 1],
            ChartPrimitive::Rect { fill, stroke: None, .. } if *fill == Some(theme.callout_fill)
        );
    assert!(
        !has_backdrop,
        "open-air referenceLine label must stay unboxed without a backdrop Rect"
    );
}

#[test]
fn reference_line_stroke_breaks_around_intersecting_bar_value_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let ref_color = rgb(192, 57, 43);

    // Reproduces 4:5 revenue chart where y=750 reference line passes directly through `$718`.
    let spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY23", "FY24", "FY25", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![540.0, 592.0, 646.0, 718.0, 801.0, 892.0],
        forecast_start: Some(3),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: Some((0.0, 1000.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 750.0,
                label: Some("Prior plan".to_owned()),
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 300.0,
                label: None,
                label_placement: None,
                color: Some(rgb(15, 77, 146)),
                line_style: Some(StrokeStyle::Dotted),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let vp = ChartViewport::new(pt(468.0), pt(260.0)).unwrap();
    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out.diagnostics
    );

    let lbl_718 = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$718" => Some(t),
            _ => None,
        })
        .expect("expected `$718` bar value label");
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &lbl_718.content,
        &TextMeasureStyle {
            families: &families,
            size: lbl_718.size,
            weight: lbl_718.weight,
            italic: lbl_718.italic,
            letter_spacing: Pt::ZERO,
            tnum: lbl_718.tnum,
        },
    );
    let aabb_718 = Aabb::from_rect(
        chart_text_aabb(
            lbl_718.position,
            lbl_718.anchor,
            lbl_718.baseline,
            TextBoxMetrics::from_measured(&measured),
        )
        .unwrap(),
    );

    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let broken_segs: Vec<(Point, Point)> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == ref_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    assert!(
        broken_segs.len() >= 2,
        "expected referenceLine at 750 to split around `$718`, got {} segment(s): {broken_segs:?}",
        broken_segs.len()
    );
    for (s, e) in &broken_segs {
        let seg = crate::charts::marks::Segment2D {
            x1: f64::from(s.x.get()),
            y1: f64::from(s.y.get()),
            x2: f64::from(e.x.get()),
            y2: f64::from(e.y.get()),
        };
        assert!(
            !crate::charts::marks::segment_intersects_aabb(seg, aabb_718),
            "referenceLine segment {seg:?} must not intersect `$718` label {aabb_718:?}"
        );
    }

    // Non-intersecting reference line at y=300 stays a single contiguous segment.
    let unbroken_count = clipped
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { stroke, .. } if stroke.color == rgb(15, 77, 146)
            )
        })
        .count();
    assert_eq!(
        unbroken_count, 1,
        "unobstructed referenceLine must stay 1 segment"
    );
}

#[test]
fn c03_scenario_2_horizontal_reference_line_geometry_breaking_slots_and_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. In-range vertical referenceLine picks TopRight when clear, flips to TopLeft near plot_right,
    //    and omits out-of-range mark while setting ChartClipState::Clipped under explicit xLim.
    let ref_mid_color = rgb(220, 38, 38);
    let ref_edge_color = rgb(16, 185, 129);
    let hb = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Alpha", "Beta", "Gamma"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![30.0, 60.0, 40.0],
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
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("Mid".to_owned()),
                label_placement: None,
                color: Some(ref_mid_color),
                line_style: Some(StrokeStyle::Dotted),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 98.0,
                label: Some("Cap Target".to_owned()),
                label_placement: None,
                color: Some(ref_edge_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 140.0,
                label: Some("OOR".to_owned()),
                label_placement: None,
                color: Some(rgb(100, 100, 100)),
                line_style: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out = render_horizontal_bars(&hb, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert_eq!(out.scene.clip_state, ChartClipState::Clipped);

    let plot = out.scene.plot_box;
    let plot_top = f64::from(plot.y().get());
    let plot_bottom = plot_top + f64::from(plot.height().get());
    let plot_left = f64::from(plot.x().get());
    let plot_right = plot_left + f64::from(plot.width().get());
    let expected_mid_x = plot_left + 0.5 * f64::from(plot.width().get());

    let clipped = clipped_children_for_plot(&out.scene.primitives, plot);
    let mid_lines: Vec<_> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == ref_mid_color => {
                Some((*start, *end, *stroke))
            }
            _ => None,
        })
        .collect();
    assert_eq!(mid_lines.len(), 1);
    let (ms, me, mstroke) = mid_lines[0];
    assert_eq!(mstroke.style, StrokeStyle::Dotted);
    assert!((f64::from(mstroke.width.get()) - 1.0).abs() < 1e-4);
    assert!((f64::from(ms.x.get()) - expected_mid_x).abs() < 0.05);
    assert!((f64::from(me.x.get()) - expected_mid_x).abs() < 0.05);
    assert!((f64::from(ms.y.get()) - plot_top).abs() < 0.05);
    assert!((f64::from(me.y.get()) - plot_bottom).abs() < 0.05);

    // Mid label uses TopRight slot (Start anchor, Hanging baseline, y = plot_top + 4.0, x = mid_x + 3.0).
    let mid_lbl = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Mid" => Some(t),
            _ => None,
        })
        .expect("expected Mid ref label");
    assert_eq!(mid_lbl.anchor, ChartTextAnchor::Start);
    assert_eq!(mid_lbl.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(mid_lbl.position.x.get()) - (expected_mid_x + 3.0)).abs() < 0.05);
    assert!((f64::from(mid_lbl.position.y.get()) - (plot_top + 4.0)).abs() < 0.05);
    // Clear of bars => no callout_fill backdrop pill emitted before Mid.
    assert!(
        !crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill, radius, .. }
            if *fill == Some(theme.callout_fill) && (f64::from(radius.get()) - 1.5).abs() < 1e-3
        )),
        "clear horizontal referenceLine labels must not emit backdrop pills"
    );

    // Edge label near plot_right flips to TopLeft (End anchor, Hanging baseline, x = edge_x - 3.0).
    let expected_edge_x = plot_left + 0.98 * f64::from(plot.width().get());
    let edge_lbl = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Cap Target" => Some(t),
            _ => None,
        })
        .expect("expected Cap Target ref label");
    assert_eq!(edge_lbl.anchor, ChartTextAnchor::End);
    assert_eq!(edge_lbl.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(edge_lbl.position.x.get()) - (expected_edge_x - 3.0)).abs() < 0.05);
    assert!(f64::from(edge_lbl.position.x.get()) < plot_right);

    // Out-of-range mark is completely omitted.
    assert!(
        !out.scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "OOR"))
    );

    // 2. Vertical line breaks around intersecting bar value label AND prior ref label,
    //    checking exact 0.5pt horizontal / 1.5pt vertical pads.
    let break_color = rgb(185, 28, 28);
    let prior_color = rgb(37, 99, 235);
    let hb_break = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Top", "Middle", "Bottom"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![20.0, 50.0, 20.0],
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
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            // Prior label extends rightward from x(49) into x(54).
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 49.0,
                label: Some("PriorWideLabel".to_owned()),
                label_placement: None,
                color: Some(prior_color),
                line_style: Some(StrokeStyle::Solid),
            }),
            // Subsequent line at x(54) crosses both "PriorWideLabel" (near top) and "$50M" (middle bar label).
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 54.0,
                label: None,
                label_placement: None,
                color: Some(break_color),
                line_style: Some(StrokeStyle::Solid),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_break = render_horizontal_bars(&hb_break, vp, &theme, &shaper).unwrap();
    let break_plot = out_break.scene.plot_box;
    let break_clipped = clipped_children_for_plot(&out_break.scene.primitives, break_plot);
    let segs: Vec<(Point, Point)> = break_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == break_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    assert!(
        segs.len() >= 3,
        "expected vertical ref line at 54 to split around both prior ref label and `$50M`, got {segs:?}"
    );
    let lbl_50 = out_break
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$50M" => Some(t),
            _ => None,
        })
        .expect("expected $50M label");
    let aabb_50 = Aabb::from_rect(super::super::measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        lbl_50,
    ));
    let lbl_prior = out_break
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "PriorWideLabel" => Some(t),
            _ => None,
        })
        .expect("expected PriorWideLabel");
    let aabb_prior = Aabb::from_rect(super::super::measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        lbl_prior,
    ));
    for (s, e) in &segs {
        let seg = Segment2D {
            x1: f64::from(s.x.get()),
            y1: f64::from(s.y.get()),
            x2: f64::from(e.x.get()),
            y2: f64::from(e.y.get()),
        };
        assert!(!segment_intersects_aabb(seg, aabb_50));
        assert!(!segment_intersects_aabb(seg, aabb_prior));
    }
    // Check 1.5pt vertical break pad directly around `$50M`.
    let gap_before = segs
        .iter()
        .map(|(_, e)| f64::from(e.y.get()))
        .filter(|&y| y <= aabb_50.top)
        .fold(f64::NEG_INFINITY, f64::max);
    let gap_after = segs
        .iter()
        .map(|(s, _)| f64::from(s.y.get()))
        .filter(|&y| y >= aabb_50.bottom)
        .fold(f64::INFINITY, f64::min);
    assert!((aabb_50.top - gap_before - 1.5).abs() < 0.05);
    assert!((gap_after - aabb_50.bottom - 1.5).abs() < 0.05);

    // 3. When all 4 slots overlap wide bars, emits opaque callout_fill backdrop pill (`radius = 1.5pt`).
    //    Also covers fallback to BottomRight when top half is occupied by full-width bars.
    let hb_bottom_clear = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["TopFull", "BotShort"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 10.0],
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
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: Some("Avg".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let bot_vp = ChartViewport::new(pt(460.0), pt(105.0)).unwrap();
    let out_bot = render_horizontal_bars(&hb_bottom_clear, bot_vp, &theme, &shaper).unwrap();
    let avg_lbl = out_bot
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Avg" => Some(t),
            _ => None,
        })
        .expect("expected Avg label");
    assert_eq!(avg_lbl.baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(avg_lbl.anchor, ChartTextAnchor::Start);

    // All-full dense bars force series_overlap_score > 0 across all 4 slots -> backdrop pill emitted.
    let tight_vp = ChartViewport::new(pt(420.0), pt(105.0)).unwrap();
    let hb_all_full = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["R1", "R2", "R3", "R4", "R5"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0; 5],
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
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: Some("OverBar".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_full = render_horizontal_bars(&hb_all_full, tight_vp, &theme, &shaper).unwrap();
    let has_backdrop =
        crate::charts::tests::iter_unclipped_leaves(&out_full.scene.primitives).any(|p| {
            matches!(
                p,
                ChartPrimitive::Rect { fill, radius, stroke, .. }
                if *fill == Some(theme.callout_fill)
                    && stroke.is_none()
                    && (f64::from(radius.get()) - 1.5).abs() < 1e-3
            )
        });
    assert!(
        has_backdrop,
        "occluded horizontal referenceLine label must emit opaque callout_fill backdrop pill"
    );

    // 4. RefLabelSlot::BottomLeft fallback at regular viewport (ref_gap = 3.0pt):
    //    referenceLine near plot_right eliminates TopRight & BottomRight (plot_outside_area > 0),
    //    and a full-width top bar eliminates TopLeft (series_overlap > 0), leaving BottomLeft clear.
    let reg_bl_vp = ChartViewport::new(pt(460.0), pt(220.0)).unwrap();
    let hb_bl = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["R0", "R1", "R2", "R3", "R4", "R5"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 40.0, 40.0, 40.0, 40.0, 10.0],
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
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 98.0,
            label: Some("BLTarget".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_bl = render_horizontal_bars(&hb_bl, reg_bl_vp, &theme, &shaper).unwrap();
    assert!(out_bl.diagnostics.is_empty(), "{:?}", out_bl.diagnostics);
    let bl_plot = out_bl.scene.plot_box;
    let bl_edge_x = f64::from(bl_plot.x().get()) + 0.98 * f64::from(bl_plot.width().get());
    let bl_plot_bottom = f64::from(bl_plot.y().get()) + f64::from(bl_plot.height().get());
    let bl_lbl = out_bl
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "BLTarget" => Some(t),
            _ => None,
        })
        .expect("expected BLTarget label");
    assert_eq!(bl_lbl.anchor, ChartTextAnchor::End);
    assert_eq!(bl_lbl.baseline, ChartTextBaseline::Alphabetic);
    assert!((f64::from(bl_lbl.position.x.get()) - (bl_edge_x - 3.0)).abs() < 0.05);
    assert!((f64::from(bl_lbl.position.y.get()) - (bl_plot_bottom - 4.0)).abs() < 0.05);

    // 5. Bracket the 0.5pt horizontal (perpendicular) break pad around a bar value label's AABB
    //    (regular stroke_w = 1.0pt => band_half = 0.5 * 1.0 + 0.5 = 1.0pt) using a short bar
    //    (`3.0`, narrower than `"$3M"`) so inside-bar relocation cannot fit and fallback stroke
    //    gap breaking runs directly.
    let base_pad = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Top", "Mid", "Bot"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![10.0, 3.0, 10.0],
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
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_pad_base = render_horizontal_bars(&base_pad, reg_bl_vp, &theme, &shaper).unwrap();
    let pad_plot = out_pad_base.scene.plot_box;
    let pad_left = f64::from(pad_plot.x().get());
    let pad_w = f64::from(pad_plot.width().get());
    let pad_top = f64::from(pad_plot.y().get());
    let pad_bottom = pad_top + f64::from(pad_plot.height().get());
    let lbl_3 = out_pad_base
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$3M" && t.anchor == ChartTextAnchor::Start => {
                Some(t)
            }
            _ => None,
        })
        .expect("expected $3M bar value label");
    let aabb_3 = Aabb::from_rect(super::super::measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        lbl_3,
    ));
    let val_inside = ((aabb_3.right + 0.85 - pad_left) / pad_w) * 100.0;
    let val_outside = ((aabb_3.right + 1.15 - pad_left) / pad_w) * 100.0;
    let inside_color = rgb(220, 38, 38);
    let outside_color = rgb(37, 99, 235);
    let mut bracket = base_pad;
    bracket.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: val_inside,
            label: None,
            label_placement: None,
            color: Some(inside_color),
            line_style: Some(StrokeStyle::Solid),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: val_outside,
            label: None,
            label_placement: None,
            color: Some(outside_color),
            line_style: Some(StrokeStyle::Solid),
        }),
    ];
    let out_bracket = render_horizontal_bars(&bracket, reg_bl_vp, &theme, &shaper).unwrap();
    assert_eq!(out_bracket.scene.plot_box, pad_plot);
    let br_clipped = clipped_children_for_plot(&out_bracket.scene.primitives, pad_plot);
    let inside_segs: Vec<_> = br_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == inside_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    let outside_segs: Vec<_> = br_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == outside_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        inside_segs.len(),
        2,
        "vertical line at label.right + 0.85pt (< 1.0pt band_half) must break into 2 segments"
    );
    assert_eq!(
        outside_segs.len(),
        1,
        "vertical line at label.right + 1.15pt (> 1.0pt band_half) must remain 1 contiguous segment"
    );
    assert!((f64::from(outside_segs[0].0.y.get()) - pad_top).abs() < 0.05);
    assert!((f64::from(outside_segs[0].1.y.get()) - pad_bottom).abs() < 0.05);
}

#[test]
fn polish_scenario_10_ref_line_obstacles_and_deferred_gap_breaking() {
    use crate::charts::{ChartMarkerShape, PointMarkerMark};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let ref_color = rgb(180, 40, 40);
    let pm_color = rgb(20, 120, 90);

    // Place a pointMarker anchored at y=50 on a referenceLine at y=50 so its inline label crosses
    // adjacent reference lines, verifying deferred gap-breaking AND z-order before pointMarker shape.
    let input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![LineSeriesInput {
            name: "S".to_owned(),
            values: vec![Some(10.0), Some(15.0), Some(12.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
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
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("Target".to_owned()),
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 52.0,
                label: Some("Second".to_owned()),
                label_placement: None,
                color: Some(rgb(90, 90, 200)),
                line_style: Some(StrokeStyle::Solid),
            }),
            // Horizontal cluster right on top of y=50 so inline label must either move away from y=50
            // or break the ref line & emit a backdrop.
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 50.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("Cross".to_owned()),
                label_placement: None,
                color: Some(pm_color),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out = render_multi_scenario_lines(
        &input,
        ChartViewport::new(pt(400.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let series_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Path { .. }))
        .expect("expected polyline path");
    let ref_indices: Vec<usize> = clipped
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color)
                .then_some(i)
        })
        .collect();
    let pm_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Polygon { fill: Some(c), .. } if *c == pm_color))
        .expect("expected pointMarker polygon");
    assert!(!ref_indices.is_empty());
    assert!(ref_indices.iter().all(|&i| i > series_idx && i < pm_idx));

    // With two dense ref lines at y=50 and y=52, force a label directly across y=50 by placing
    // vertical chart pointMarker at y=46 with dense bar-free gap and assert either no overlap or broken line.
    let mut forced = input;
    forced.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 56.0,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 44.0,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 1,
            value: 50.0,
            shape: Some(ChartMarkerShape::Circle),
            label: Some("ForcedCross".to_owned()),
            label_placement: None,
            color: Some(pm_color),
        }),
    ];
    let out_forced = render_multi_scenario_lines(
        &forced,
        ChartViewport::new(pt(360.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let forced_leaves: Vec<_> =
        crate::charts::tests::iter_unclipped_leaves(&out_forced.scene.primitives).collect();
    let pm_label_idx = forced_leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "ForcedCross"))
        .expect("expected ForcedCross label");
    assert!(
        pm_label_idx > 0
            && matches!(
                forced_leaves[pm_label_idx - 1],
                ChartPrimitive::Rect { fill: Some(c), stroke: None, .. } if *c == theme.callout_fill
            ),
        "pointMarker label crossing referenceLine must emit callout_fill backdrop"
    );
    let forced_clipped =
        clipped_children_for_plot(&out_forced.scene.primitives, out_forced.scene.plot_box);
    let broken_segs = forced_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .count();
    assert!(
        broken_segs > 3,
        "referenceLine strokes must defer gap-breaking around pointMarker inline labels (got {broken_segs} segments for 3 ref lines)"
    );

    // Band inline label and second referenceLine inline label intersecting prior referenceLines
    // score against them (emit callout_fill backdrop) and defer-break EACH intersected line individually.
    let ref_top = rgb(190, 30, 30);
    let ref_bot = rgb(160, 70, 20);
    let ref_b = rgb(30, 90, 190);
    let band_ref_input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![LineSeriesInput {
            name: "S".to_owned(),
            values: vec![Some(5.0), Some(8.0), Some(6.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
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
        marks: vec![
            // Prior reference lines with distinct colors straddling ref_b (60) and BandMid (50..70).
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 66.0,
                label: None,
                label_placement: None,
                color: Some(ref_top),
                line_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 54.0,
                label: None,
                label_placement: None,
                color: Some(ref_bot),
                line_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 60.0,
                label: Some("RefB".to_owned()),
                label_placement: None,
                color: Some(ref_b),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Band(crate::charts::BandMark {
                span: crate::charts::BandSpan::Value {
                    start: 50.0,
                    end: 70.0,
                },
                label: Some("BandMid".to_owned()),
                label_placement: None,
                color: Some(rgb(16, 120, 180)),
                opacity: Some(0.15),
                edge_style: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let br_vp = ChartViewport::new(pt(360.0), pt(140.0)).unwrap();
    let out_br = render_multi_scenario_lines(&band_ref_input, br_vp, &theme, &shaper).unwrap();
    let br_resolved_vp = theme.resolve_viewport(br_vp).unwrap();
    let br_band_half = 0.5 * crate::charts::marks::ref_line_stroke_width_pt(br_resolved_vp) + 0.5;
    let br_clipped = clipped_children_for_plot(&out_br.scene.primitives, out_br.scene.plot_box);
    let br_leaves: Vec<_> =
        crate::charts::tests::iter_unclipped_leaves(&out_br.scene.primitives).collect();
    let mut label_pills: Vec<(&str, Aabb)> = Vec::new();
    for label_text in ["RefB", "BandMid"] {
        let idx = br_leaves
            .iter()
            .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == label_text))
            .unwrap_or_else(|| panic!("expected `{label_text}` label"));
        assert!(
            idx > 0,
            "`{label_text}` overlapping prior referenceLine must emit callout_fill backdrop"
        );
        let ChartPrimitive::Rect {
            rect: pill_rect,
            fill: Some(c),
            stroke: None,
            ..
        } = *br_leaves[idx - 1]
        else {
            panic!("`{label_text}` must be preceded by an unstroked callout_fill backdrop Rect");
        };
        assert_eq!(c, theme.callout_fill);
        label_pills.push((label_text, Aabb::from_rect(pill_rect)));
    }
    struct RefLineSegments {
        name: &'static str,
        y: f64,
        spans: Vec<(f64, f64)>,
    }
    let ref_line_segs: Vec<RefLineSegments> = [("ref_top", ref_top), ("ref_bot", ref_bot)]
        .into_iter()
        .map(|(name, line_color)| {
            let segs: Vec<(f64, f64, f64)> = br_clipped
                .iter()
                .filter_map(|p| match p {
                    ChartPrimitive::Line { start, end, stroke } if stroke.color == line_color => {
                        let x0 = f64::from(start.x.get()).min(f64::from(end.x.get()));
                        let x1 = f64::from(start.x.get()).max(f64::from(end.x.get()));
                        Some((f64::from(start.y.get()), x0, x1))
                    }
                    _ => None,
                })
                .collect();
            assert!(!segs.is_empty(), "expected segments for `{name}`");
            let y = segs[0].0;
            RefLineSegments {
                name,
                y,
                spans: segs.into_iter().map(|(_, x0, x1)| (x0, x1)).collect(),
            }
        })
        .collect();
    for &(label_text, pill) in &label_pills {
        let mut crossed_lines = 0_usize;
        for line in &ref_line_segs {
            if pill.bottom > line.y - br_band_half && pill.top < line.y + br_band_half {
                crossed_lines += 1;
                for &(x0, x1) in &line.spans {
                    assert!(
                        x1 <= pill.left + 1e-3 || x0 >= pill.right - 1e-3,
                        "`{}` segment [{x0:.2}, {x1:.2}] must break clear of `{label_text}` backdrop [{:.2}, {:.2}]",
                        line.name,
                        pill.left,
                        pill.right
                    );
                }
            }
        }
        assert!(
            crossed_lines >= 1,
            "expected `{label_text}` backdrop {pill:?} to intersect at least one prior referenceLine band (band_half={br_band_half})"
        );
    }

    // Horizontal orientation (`horizontalBars`): vertical referenceLine defers gap-breaking around
    // a pointMarker inline label and keeps z-order between bar rects and pointMarker shapes.
    let h_ref_color = rgb(185, 35, 35);
    let h_pm_color = rgb(20, 120, 90);
    let h_input = crate::charts::HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["R1".to_owned(), "R2".to_owned(), "R3".to_owned()],
        values: vec![10.0, 12.0, 8.0],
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
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 46.0,
                label: None,
                label_placement: None,
                color: Some(h_ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: None,
                label_placement: None,
                color: Some(h_ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 54.0,
                label: None,
                label_placement: None,
                color: Some(h_ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 50.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("HCross".to_owned()),
                label_placement: None,
                color: Some(h_pm_color),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let h_out = crate::charts::render_horizontal_bars(
        &h_input,
        ChartViewport::new(pt(320.0), pt(180.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let h_leaves: Vec<_> =
        crate::charts::tests::iter_unclipped_leaves(&h_out.scene.primitives).collect();
    let h_lbl_idx = h_leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "HCross"))
        .expect("expected HCross horizontal pointMarker label");
    assert!(
        h_lbl_idx > 0
            && matches!(
                h_leaves[h_lbl_idx - 1],
                ChartPrimitive::Rect { fill: Some(c), stroke: None, .. } if *c == theme.callout_fill
            ),
        "horizontal pointMarker label crossing vertical referenceLine must emit callout_fill backdrop"
    );
    let h_clipped = clipped_children_for_plot(&h_out.scene.primitives, h_out.scene.plot_box);
    let h_last_bar = h_clipped
        .iter()
        .rposition(|p| matches!(p, ChartPrimitive::Rect { .. }))
        .expect("expected horizontal bar rect");
    let h_pm_idx = h_clipped
        .iter()
        .position(
            |p| matches!(p, ChartPrimitive::Polygon { fill: Some(c), .. } if *c == h_pm_color),
        )
        .expect("expected horizontal pointMarker polygon");
    let h_ref_entries: Vec<(usize, Point, Point)> = h_clipped
        .iter()
        .enumerate()
        .filter_map(|(i, p)| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == h_ref_color => {
                Some((i, *start, *end))
            }
            _ => None,
        })
        .collect();
    assert!(
        h_ref_entries
            .iter()
            .all(|(i, _, _)| *i > h_last_bar && *i < h_pm_idx)
    );
    assert!(
        h_ref_entries.len() > 3,
        "horizontal vertical-stroke referenceLines must defer gap-breaking around pointMarker label (got {} segments for 3 lines)",
        h_ref_entries.len()
    );

    // Combined clipped z-order when all three clipped mark layers coexist:
    // band fill/edges (prepended at 0..0) < series bars < deferred refLine < pointMarker shape.
    let z_band = rgb(20, 90, 170);
    let z_bar = rgb(50, 70, 90);
    let z_ref = rgb(190, 35, 35);
    let z_pm = rgb(20, 130, 80);
    let z_out = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
            values: vec![30.0, 60.0, 45.0],
            forecast_start: None,
            actual_color: Some(z_bar),
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            value_label_mode: crate::charts::ValueLabelMode::None,
            value_labels: None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![
                ChartMark::PointMarker(PointMarkerMark {
                    category_index: 1,
                    value: 60.0,
                    shape: Some(ChartMarkerShape::Diamond),
                    label: None,
                    label_placement: None,
                    color: Some(z_pm),
                }),
                ChartMark::ReferenceLine(ReferenceLineMark {
                    value: 50.0,
                    label: None,
                    label_placement: None,
                    color: Some(z_ref),
                    line_style: Some(StrokeStyle::Solid),
                }),
                ChartMark::Band(crate::charts::BandMark {
                    span: crate::charts::BandSpan::Value {
                        start: 20.0,
                        end: 80.0,
                    },
                    label: None,
                    label_placement: None,
                    color: Some(z_band),
                    opacity: Some(0.2),
                    edge_style: Some(StrokeStyle::Dashed),
                }),
            ],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        },
        ChartViewport::new(pt(360.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let z_clipped = clipped_children_for_plot(&z_out.scene.primitives, z_out.scene.plot_box);
    let last_band_idx = z_clipped
        .iter()
        .rposition(|p| {
            matches!(
                p,
                ChartPrimitive::Rect { fill: Some(c), .. }
                    if c.r == z_band.r && c.g == z_band.g && c.b == z_band.b
            ) || matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == z_band)
        })
        .expect("expected band fill/edges");
    let first_bar_idx = z_clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if *c == z_bar))
        .expect("expected first bar rect");
    let last_bar_idx = z_clipped
        .iter()
        .rposition(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if *c == z_bar))
        .expect("expected last bar rect");
    let ref_idx = z_clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == z_ref))
        .expect("expected deferred referenceLine segment");
    let pm_idx = z_clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Polygon { fill: Some(c), .. } if *c == z_pm))
        .expect("expected pointMarker polygon");
    assert!(
        last_band_idx < first_bar_idx && last_bar_idx < ref_idx && ref_idx < pm_idx,
        "expected band ({last_band_idx}) < bars ({first_bar_idx}..={last_bar_idx}) < refLine ({ref_idx}) < pointMarker ({pm_idx})"
    );
}

#[test]
fn fb008_horizontal_bar_labels_relocate_inside_bar_off_vertical_reference_line() {
    use crate::charts::{
        BarColorMode, BarSeriesInput, GroupedHorizontalBarsInput, PointMarkerMark,
        render_grouped_horizontal_bars,
    };
    use crate::spec::ChartMarkerShape;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(220.0)).unwrap();
    let ref_color = rgb(185, 28, 28);
    let dark_green = rgb(22, 101, 52);

    // 1. Positive highlighted horizontalBars (`6.00%`) crossing vertical `referenceLine(0.065)`
    //    with inline label `"Comm 6.50%"`: `"6.00%"` relocates inside bar (`End` anchor, weight
    //    600, WCAG contrasting ink), leaving `0.065` 1 unbroken segment and zero collisions.
    let hb_pos = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Buy CHC Ind", "Build Small", "Build Large", "Resi BTR"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![0.0600, 0.0491, 0.0452, 0.0315],
        color_mode: BarColorMode::Uniform,
        highlight_index: Some(0),
        bar_color: Some(rgb(30, 58, 138)),
        positive_color: None,
        negative_color: None,
        highlight_color: Some(dark_green),
        bar_label: None,
        positive_label: None,
        negative_label: None,
        highlight_label: None,
        axis_label: Some("Net Yield (%)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.2%}").unwrap()),
        x_lim: Some((0.0, 0.080)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 0.0650,
            label: Some("Comm 6.50%".to_owned()),
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_pos = render_horizontal_bars(&hb_pos, vp, &theme, &shaper).unwrap();
    assert!(
        out_pos.diagnostics.is_empty(),
        "relocating 6.00% inside bar must clear Comm 6.50% with 0 diagnostics, got {:?}",
        out_pos.diagnostics
    );
    fn find_bar_val_label<'a>(
        out: &'a crate::charts::ChartOutput,
        content: &str,
    ) -> &'a crate::charts::ChartText {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.content == content && t.baseline == ChartTextBaseline::CapCenter =>
                {
                    Some(t)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected bar value label `{content}`"))
    }
    let lbl_6 = find_bar_val_label(&out_pos, "6.00%");
    assert_eq!(
        lbl_6.anchor,
        ChartTextAnchor::End,
        "positive bar label crossing vertical refLine must flip inside with End anchor"
    );
    assert_eq!(
        lbl_6.weight, 600,
        "highlighted bar label must keep weight 600"
    );
    assert_eq!(
        lbl_6.color, theme.marker_halo_color,
        "dark green bar must pick contrasting marker_halo_color for inside text"
    );
    // Unaffected peer bar (`3.15%`) stays outside with Start anchor and theme.label_color.
    let lbl_315 = find_bar_val_label(&out_pos, "3.15%");
    assert_eq!(lbl_315.anchor, ChartTextAnchor::Start);
    assert_eq!(lbl_315.color, theme.label_color);
    // Vertical referenceLine stays 1 unbroken full-height segment.
    let pos_clipped = clipped_children_for_plot(&out_pos.scene.primitives, out_pos.scene.plot_box);
    let pos_ref_segs: Vec<_> = pos_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .collect();
    assert_eq!(
        pos_ref_segs.len(),
        1,
        "vertical referenceLine must stay 1 unbroken segment after label moves inside bar"
    );

    // 2. Symmetric negative bar (`-6.00%`) crossing vertical `referenceLine(-0.065)` flips inside
    //    with `ChartTextAnchor::Start`, contrasting ink, and unbroken reference line.
    let hb_neg = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Auckland", "Wellington", "Hamilton"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![-0.0600, -0.0320, -0.0100],
        color_mode: BarColorMode::BySign,
        highlight_index: None,
        bar_color: None,
        positive_color: None,
        negative_color: Some(rgb(153, 27, 27)),
        highlight_color: None,
        bar_label: None,
        positive_label: None,
        negative_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:+.2%}").unwrap()),
        x_lim: Some((-0.080, 0.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: -0.0650,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_neg = render_horizontal_bars(&hb_neg, vp, &theme, &shaper).unwrap();
    assert!(out_neg.diagnostics.is_empty(), "{:?}", out_neg.diagnostics);
    let lbl_neg6 = find_bar_val_label(&out_neg, "-6.00%");
    assert_eq!(lbl_neg6.anchor, ChartTextAnchor::Start);
    assert_eq!(lbl_neg6.color, theme.marker_halo_color);
    let neg_clipped = clipped_children_for_plot(&out_neg.scene.primitives, out_neg.scene.plot_box);
    let neg_ref_segs = neg_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .count();
    assert_eq!(neg_ref_segs, 1);

    // 3. `groupedHorizontalBars`: crossing sub-bar relocates inside (`End`, contrasting color)
    //    while peer sub-bar stays outside (`Start`), leaving reference line unbroken.
    let ghb = GroupedHorizontalBarsInput {
        categories: ["Region A", "Region B"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "FY25".to_owned(),
                values: vec![60.0, 30.0],
                color: Some(rgb(30, 58, 138)),
                value_labels: None,
            },
            BarSeriesInput {
                name: "FY26".to_owned(),
                values: vec![35.0, 25.0],
                color: Some(rgb(15, 118, 110)),
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.1f}%").unwrap()),
        x_lim: Some((0.0, 80.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 63.0,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ghb = render_grouped_horizontal_bars(&ghb, vp, &theme, &shaper).unwrap();
    assert!(out_ghb.diagnostics.is_empty(), "{:?}", out_ghb.diagnostics);
    let ghb_60 = find_bar_val_label(&out_ghb, "60.0%");
    assert_eq!(ghb_60.anchor, ChartTextAnchor::End);
    assert_eq!(ghb_60.color, theme.marker_halo_color);
    let ghb_35 = find_bar_val_label(&out_ghb, "35.0%");
    assert_eq!(ghb_35.anchor, ChartTextAnchor::Start);
    assert_eq!(ghb_35.color, theme.label_color);
    let ghb_clipped = clipped_children_for_plot(&out_ghb.scene.primitives, out_ghb.scene.plot_box);
    let ghb_ref_segs = ghb_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .count();
    assert_eq!(ghb_ref_segs, 1);

    // 4. Non-improving sandwich (`in_crossings == out_crossings == 1`): keeps label outside and
    //    falls back to vertical stroke gap breaking cleanly without relocating onto inner line.
    let inner_color = rgb(180, 83, 9);
    let mut hb_sandwiched = hb_pos.clone();
    hb_sandwiched.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 0.0580,
            label: None,
            label_placement: None,
            color: Some(inner_color),
            line_style: Some(StrokeStyle::Dotted),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 0.0620,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        }),
    ];
    let out_sand = render_horizontal_bars(&hb_sandwiched, vp, &theme, &shaper).unwrap();
    assert!(
        out_sand.diagnostics.is_empty(),
        "{:?}",
        out_sand.diagnostics
    );
    let sand_lbl = find_bar_val_label(&out_sand, "6.00%");
    assert_eq!(
        sand_lbl.anchor,
        ChartTextAnchor::Start,
        "must not flip inside when inside position also crosses another referenceLine"
    );
    let sand_clipped =
        clipped_children_for_plot(&out_sand.scene.primitives, out_sand.scene.plot_box);
    let sand_outer_segs = sand_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .count();
    assert!(
        sand_outer_segs >= 2,
        "fallback outside label must break the outer vertical referenceLine"
    );

    // 5. Combined vertical `referenceLine` + `callout` on the same horizontal bar tip:
    //    label relocated inside bar by `referenceLine` leaves bar tip open for callout cleanly.
    let mut hb_with_callout = hb_pos.clone();
    hb_with_callout.marks.push(ChartMark::Callout(CalloutMark {
        category_index: 0,
        value: 0.0600,
        text: "Buy stabilized".to_owned(),
        color: Some(rgb(217, 119, 6)),
        style: crate::spec::CalloutStyle::Card,
        leader_style: crate::spec::CalloutLeaderStyle::Straight,
        pointer: crate::spec::CalloutPointer::None,
    }));
    let out_co = render_horizontal_bars(&hb_with_callout, vp, &theme, &shaper).unwrap();
    assert!(
        out_co.diagnostics.is_empty(),
        "combined referenceLine + callout on relocated horizontal bar must produce 0 diagnostics, got {:?}",
        out_co.diagnostics
    );
    let co_lbl = find_bar_val_label(&out_co, "6.00%");
    assert_eq!(co_lbl.anchor, ChartTextAnchor::End);

    // 6. Inside-bar `pointMarker` in the crown zone blocks relocation so the bar label stays
    //    outside (`Start`) and falls back to vertical stroke gap breaking instead of overwriting
    //    the marker.
    let mut hb_with_pm = hb_pos;
    hb_with_pm.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 0.0650,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 0.0560,
            shape: Some(ChartMarkerShape::Diamond),
            label: None,
            label_placement: None,
            color: Some(rgb(217, 119, 6)),
        }),
    ];
    let out_pm = render_horizontal_bars(&hb_with_pm, vp, &theme, &shaper).unwrap();
    assert!(out_pm.diagnostics.is_empty(), "{:?}", out_pm.diagnostics);
    let pm_lbl = find_bar_val_label(&out_pm, "6.00%");
    assert_eq!(
        pm_lbl.anchor,
        ChartTextAnchor::Start,
        "inside-bar pointMarker must block crown relocation"
    );
    assert_eq!(pm_lbl.color, theme.label_color);
    let pm_clipped = clipped_children_for_plot(&out_pm.scene.primitives, out_pm.scene.plot_box);
    let pm_ref_segs = pm_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .count();
    assert!(
        pm_ref_segs >= 2,
        "fallback outside label blocked by pointMarker must break the vertical referenceLine"
    );
}
