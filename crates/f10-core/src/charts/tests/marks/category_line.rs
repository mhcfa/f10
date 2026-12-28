use super::super::{
    bundled_latin_fonts, clipped_children_for_plot, measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::marks::{Aabb, collect_fixed_mark_marker_obstacles};
use crate::charts::{
    BandMark, BandScale, BandSpan, CalloutMark, CategoryLineMark, CategoryLinePosition,
    ChartClipState, ChartLegendLoc, ChartMark, ChartMarkerShape, ChartPrimitive, ChartText,
    ChartTextAnchor, ChartTextBaseline, ChartViewport, EndLabelMode, FootballFieldInput,
    FootballFieldMode, FootballFieldRangeInput, GrowthArrowMark, HorizontalBarsInput, LegendEntry,
    LegendSwatch, LineGapMode, LineOverlayAxis, LineOverlayMark, LineSeriesInput,
    MarkLabelPlacement, MultiScenarioLinesInput, PointMarkerMark, ReferenceLineMark, SeriesMarker,
    TimelineBarsInput, VarianceBridgeInput, VarianceBridgeStepInput, collect_mark_legend_entries,
    render_football_field, render_horizontal_bars, render_multi_scenario_lines,
    render_timeline_bars, render_variance_bridge,
};
use crate::diagnostic::DiagnosticCode;
use crate::spec::{BridgeStepKind, Rgba, StrokeStyle};
use crate::text::TextShaper;

fn find_text<'a>(prims: &'a [ChartPrimitive], content: &str) -> &'a ChartText {
    ChartPrimitive::iter_leaves(prims)
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == content => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("expected ChartPrimitive::Text with content `{content}`"))
}

fn vertical_line_segments<'a>(
    clipped: impl AsRef<[&'a ChartPrimitive]>,
    color: Rgba,
) -> Vec<(f32, f32, f32, f32, StrokeStyle)> {
    clipped
        .as_ref()
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == color && (start.x.get() - end.x.get()).abs() < 1e-4 =>
            {
                Some((
                    start.x.get(),
                    start.y.get().min(end.y.get()),
                    start.y.get().max(end.y.get()),
                    stroke.width.get(),
                    stroke.style,
                ))
            }
            _ => None,
        })
        .collect()
}

fn horizontal_line_segments<'a>(
    clipped: impl AsRef<[&'a ChartPrimitive]>,
    color: Rgba,
) -> Vec<(f32, f32, f32, f32, StrokeStyle)> {
    clipped
        .as_ref()
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == color && (start.y.get() - end.y.get()).abs() < 1e-4 =>
            {
                Some((
                    start.y.get(),
                    start.x.get().min(end.x.get()),
                    start.x.get().max(end.x.get()),
                    stroke.width.get(),
                    stroke.style,
                ))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn category_line_scenario_3_vertical_and_horizontal_positions_outer_edges_and_density() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp_reg = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();
    let vp_cmp = ChartViewport::new(pt(240.0), pt(150.0)).unwrap();

    let c_start = rgb(220, 38, 38);
    let c_center = rgb(16, 185, 129);
    let c_end = rgb(124, 58, 237);

    // 1. Vertical timelineBars: start (outer left edge), center, end (outer right edge),
    //    plus default color/lineStyle/width and compact 0.75pt stroke width.
    let tb_input = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        values: vec![20.0, 35.0, 25.0],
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
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 0,
                position: CategoryLinePosition::Start,
                label: Some("Left Edge".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(c_start),
                line_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::Center,
                label: Some("Mid Slot".to_owned()),
                label_placement: None,
                color: None,      // defaults to theme.reference_line_color
                line_style: None, // defaults to StrokeStyle::Dashed
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 2,
                position: CategoryLinePosition::End,
                label: Some("Right Edge".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(c_end),
                line_style: Some(StrokeStyle::Dotted),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let tb_out = render_timeline_bars(&tb_input, vp_reg, &theme, &shaper).unwrap();
    assert!(tb_out.diagnostics.is_empty(), "{:?}", tb_out.diagnostics);
    let plot_box = tb_out.scene.plot_box;
    let plot_left = plot_box.x().get();
    let plot_right = plot_box.right().unwrap().get();
    let plot_top = plot_box.y().get();
    let plot_bottom = plot_box.bottom().unwrap().get();
    let band = BandScale::new(
        &tb_input.categories,
        (plot_box.x(), plot_box.right().unwrap()),
        crate::charts::TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();

    let clipped = clipped_children_for_plot(&tb_out.scene.primitives, plot_box);

    let start_segs = vertical_line_segments(&clipped, c_start);
    assert_eq!(start_segs.len(), 1);
    assert!((start_segs[0].0 - band.slot_start(0).unwrap().get()).abs() < 1e-4);
    assert!((start_segs[0].0 - plot_left).abs() < 1e-4);
    assert!((start_segs[0].1 - plot_top).abs() < 1e-4);
    assert!((start_segs[0].2 - plot_bottom).abs() < 1e-4);
    assert!((start_segs[0].3 - 1.0).abs() < 1e-4);
    assert_eq!(start_segs[0].4, StrokeStyle::Solid);

    let center_segs = vertical_line_segments(&clipped, theme.reference_line_color);
    assert_eq!(center_segs.len(), 1);
    assert!((center_segs[0].0 - band.center(1).unwrap().get()).abs() < 1e-4);
    assert!((center_segs[0].1 - plot_top).abs() < 1e-4);
    assert!((center_segs[0].2 - plot_bottom).abs() < 1e-4);
    assert!((center_segs[0].3 - 1.0).abs() < 1e-4);
    assert_eq!(center_segs[0].4, StrokeStyle::Dashed);

    let end_segs = vertical_line_segments(clipped, c_end);
    assert_eq!(end_segs.len(), 1);
    assert!((end_segs[0].0 - band.slot_end(2).unwrap().get()).abs() < 1e-4);
    assert!((end_segs[0].0 - plot_right).abs() < 1e-4);
    assert!((end_segs[0].1 - plot_top).abs() < 1e-4);
    assert!((end_segs[0].2 - plot_bottom).abs() < 1e-4);
    assert!((end_segs[0].3 - 1.0).abs() < 1e-4);
    assert_eq!(end_segs[0].4, StrokeStyle::Dotted);

    // Inline label typography parity (weight 500, value_size, tnum false) and inward boundary slot choice.
    let left_lbl = find_text(&tb_out.scene.primitives, "Left Edge");
    assert_eq!(left_lbl.weight, 500);
    assert_eq!(left_lbl.size, theme.typography.regular.value_size);
    assert!(!left_lbl.tnum);
    assert_eq!(left_lbl.color, c_start);
    assert_eq!(left_lbl.anchor, ChartTextAnchor::Start);
    let left_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        left_lbl,
    ));
    assert!(
        left_aabb.left >= f64::from(plot_left) && left_aabb.right <= f64::from(plot_right),
        "left boundary inline label must choose inward slot inside plot_box: {left_aabb:?}"
    );

    let right_lbl = find_text(&tb_out.scene.primitives, "Right Edge");
    assert_eq!(right_lbl.anchor, ChartTextAnchor::End);
    let right_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        right_lbl,
    ));
    assert!(
        right_aabb.left >= f64::from(plot_left) && right_aabb.right <= f64::from(plot_right),
        "right boundary inline label must choose inward slot inside plot_box: {right_aabb:?}"
    );

    // Compact density uses 0.75pt stroke width and compact value_size.
    let tb_cmp = render_timeline_bars(&tb_input, vp_cmp, &theme, &shaper).unwrap();
    let cmp_clipped = clipped_children_for_plot(&tb_cmp.scene.primitives, tb_cmp.scene.plot_box);
    let cmp_center = vertical_line_segments(cmp_clipped, theme.reference_line_color);
    assert_eq!(cmp_center.len(), 1);
    assert!((cmp_center[0].3 - 0.75).abs() < 1e-4);
    let cmp_lbl = find_text(&tb_cmp.scene.primitives, "Mid Slot");
    assert_eq!(cmp_lbl.size, theme.typography.compact.value_size);

    // 2. Vertical multiScenarioLines with interior slot_start(2) == slot_end(1) parity.
    let msl_input = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Y1".to_owned(), "Y2".to_owned(), "Y3".to_owned()],
        series: vec![LineSeriesInput {
            name: "Base".to_owned(),
            values: vec![Some(30.0), Some(45.0), Some(55.0)],
            color: None,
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
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::End,
                label: None,
                label_placement: None,
                color: Some(c_start),
                line_style: None,
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 2,
                position: CategoryLinePosition::Start,
                label: None,
                label_placement: None,
                color: Some(c_center),
                line_style: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let msl_out = render_multi_scenario_lines(&msl_input, vp_reg, &theme, &shaper).unwrap();
    assert!(msl_out.diagnostics.is_empty(), "{:?}", msl_out.diagnostics);
    let msl_clipped = clipped_children_for_plot(&msl_out.scene.primitives, msl_out.scene.plot_box);
    let end1 = vertical_line_segments(&msl_clipped, c_start);
    let start2 = vertical_line_segments(msl_clipped, c_center);
    assert_eq!(end1.len(), 1);
    assert_eq!(start2.len(), 1);
    assert_eq!(
        end1[0].0.to_bits(),
        start2[0].0.to_bits(),
        "interior slot_end(1) and slot_start(2) must align bit-for-bit"
    );

    // 3. Horizontal horizontalBars: start (outer top edge), center, end (outer bottom edge).
    let hb_input = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Alpha".to_owned(), "Beta".to_owned(), "Gamma".to_owned()],
        values: vec![20.0, 35.0, 25.0],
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
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 0,
                position: CategoryLinePosition::Start,
                label: Some("Top Edge".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(c_start),
                line_style: None,
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::Center,
                label: None,
                label_placement: None,
                color: Some(c_center),
                line_style: None,
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 2,
                position: CategoryLinePosition::End,
                label: Some("Bottom Edge".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(c_end),
                line_style: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let hb_out = render_horizontal_bars(&hb_input, vp_reg, &theme, &shaper).unwrap();
    assert!(hb_out.diagnostics.is_empty(), "{:?}", hb_out.diagnostics);
    let hplot = hb_out.scene.plot_box;
    let hleft = hplot.x().get();
    let hright = hplot.right().unwrap().get();
    let htop = hplot.y().get();
    let hbot = hplot.bottom().unwrap().get();
    let hband = BandScale::new(
        &hb_input.categories,
        (hplot.y(), hplot.bottom().unwrap()),
        crate::charts::HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let hclipped = clipped_children_for_plot(&hb_out.scene.primitives, hplot);

    let h_start = horizontal_line_segments(&hclipped, c_start);
    assert_eq!(h_start.len(), 1);
    assert!((h_start[0].0 - hband.slot_start(0).unwrap().get()).abs() < 1e-4);
    assert!((h_start[0].0 - htop).abs() < 1e-4);
    assert!((h_start[0].1 - hleft).abs() < 1e-4);
    assert!((h_start[0].2 - hright).abs() < 1e-4);

    let h_center = horizontal_line_segments(&hclipped, c_center);
    assert_eq!(h_center.len(), 1);
    assert!((h_center[0].0 - hband.center(1).unwrap().get()).abs() < 1e-4);
    assert!((h_center[0].1 - hleft).abs() < 1e-4);
    assert!((h_center[0].2 - hright).abs() < 1e-4);

    let h_end = horizontal_line_segments(hclipped, c_end);
    assert_eq!(h_end.len(), 1);
    assert!((h_end[0].0 - hband.slot_end(2).unwrap().get()).abs() < 1e-4);
    assert!((h_end[0].0 - hbot).abs() < 1e-4);
    assert!((h_end[0].1 - hleft).abs() < 1e-4);
    assert!((h_end[0].2 - hright).abs() < 1e-4);

    // Outer horizontal boundary labels pick inward slots inside plot_box.
    let top_lbl = find_text(&hb_out.scene.primitives, "Top Edge");
    assert_eq!(top_lbl.baseline, ChartTextBaseline::Hanging);
    let top_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        top_lbl,
    ));
    assert!(
        top_aabb.top >= f64::from(htop) && top_aabb.bottom <= f64::from(hbot),
        "top boundary inline label must choose inward slot inside plot_box: {top_aabb:?}"
    );

    let bot_lbl = find_text(&hb_out.scene.primitives, "Bottom Edge");
    assert_eq!(bot_lbl.baseline, ChartTextBaseline::Alphabetic);
    let bot_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        bot_lbl,
    ));
    assert!(
        bot_aabb.top >= f64::from(htop) && bot_aabb.bottom <= f64::from(hbot),
        "bottom boundary inline label must choose inward slot inside plot_box: {bot_aabb:?}"
    );

    // 4. Horizontal footballField divider between range rows (`position: Start` at row 1).
    let ff_input = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 40.0,
                    high: 65.0,
                    midpoint: Some(52.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Comps".to_owned(),
                    low: 35.0,
                    high: 55.0,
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
        x_lim: Some((20.0, 80.0)),
        domain_mode: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::CategoryLine(CategoryLineMark {
            category_index: 1,
            position: CategoryLinePosition::Start,
            label: Some("Market vs Intrinsic".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: Some(c_start),
            line_style: Some(StrokeStyle::Dashed),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let ff_out = render_football_field(&ff_input, vp_reg, &theme, &shaper).unwrap();
    assert!(ff_out.diagnostics.is_empty(), "{:?}", ff_out.diagnostics);
    let ff_plot = ff_out.scene.plot_box;
    let ff_band = BandScale::new(
        &["DCF".to_owned(), "Comps".to_owned()],
        (ff_plot.y(), ff_plot.bottom().unwrap()),
        crate::charts::FOOTBALL_FIELD_BAND_PADDING,
    )
    .unwrap();
    let ff_clipped = clipped_children_for_plot(&ff_out.scene.primitives, ff_plot);
    let ff_segs = horizontal_line_segments(ff_clipped, c_start);
    assert_eq!(ff_segs.len(), 1);
    assert!((ff_segs[0].0 - ff_band.slot_start(1).unwrap().get()).abs() < 1e-4);
    assert!((ff_segs[0].1 - ff_plot.x().get()).abs() < 1e-4);
    assert!((ff_segs[0].2 - ff_plot.right().unwrap().get()).abs() < 1e-4);
}

#[test]
fn category_line_scenario_4_auto_domain_and_explicit_limit_clipping_isolation() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let mark_color = rgb(220, 38, 38);
    let cat_mark = ChartMark::CategoryLine(CategoryLineMark {
        category_index: 1,
        position: CategoryLinePosition::Start,
        label: Some("Split".to_owned()),
        label_placement: Some(MarkLabelPlacement::Inline),
        color: Some(mark_color),
        line_style: None,
    });

    // 1. Vertical auto-domain: solved domains match bit-for-bit with vs without categoryLine.
    let tb_auto_base = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        values: vec![12.0, 27.0, 19.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let tb_auto_with = TimelineBarsInput {
        marks: vec![cat_mark.clone()],
        ..tb_auto_base.clone()
    };
    let tb_base_out = render_timeline_bars(&tb_auto_base, vp, &theme, &shaper).unwrap();
    let tb_with_out = render_timeline_bars(&tb_auto_with, vp, &theme, &shaper).unwrap();
    assert_eq!(tb_base_out.scene.domains, tb_with_out.scene.domains);
    assert_eq!(tb_with_out.scene.clip_state, ChartClipState::Unclipped);

    // 2. Vertical explicit yLim: categoryLine alone stays Unclipped; when series clips,
    //    clip_state is Clipped AND categoryLine still emits inside plot_box.
    let tb_unclipped = TimelineBarsInput {
        y_lim: Some((0.0, 50.0)),
        ..tb_auto_with.clone()
    };
    let tb_unclipped_out = render_timeline_bars(&tb_unclipped, vp, &theme, &shaper).unwrap();
    assert_eq!(tb_unclipped_out.scene.clip_state, ChartClipState::Unclipped);

    let tb_clipped = TimelineBarsInput {
        y_lim: Some((0.0, 20.0)), // clips value 27.0
        value_label_mode: crate::charts::ValueLabelMode::None,
        ..tb_auto_with
    };
    let tb_clipped_out = render_timeline_bars(&tb_clipped, vp, &theme, &shaper).unwrap();
    assert_eq!(tb_clipped_out.scene.clip_state, ChartClipState::Clipped);
    let tb_clipped_prims = clipped_children_for_plot(
        &tb_clipped_out.scene.primitives,
        tb_clipped_out.scene.plot_box,
    );
    assert_eq!(
        vertical_line_segments(tb_clipped_prims, mark_color).len(),
        1
    );

    // 3. Horizontal auto-domain & tight xLim parity.
    let hb_auto_base = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        values: vec![15.0, 42.0, 28.0],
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
        x_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let hb_auto_with = HorizontalBarsInput {
        marks: vec![cat_mark],
        ..hb_auto_base.clone()
    };
    let hb_base_out = render_horizontal_bars(&hb_auto_base, vp, &theme, &shaper).unwrap();
    let hb_with_out = render_horizontal_bars(&hb_auto_with, vp, &theme, &shaper).unwrap();
    assert_eq!(hb_base_out.scene.domains, hb_with_out.scene.domains);

    let hb_unclipped = HorizontalBarsInput {
        x_lim: Some((0.0, 50.0)),
        ..hb_auto_with.clone()
    };
    assert_eq!(
        render_horizontal_bars(&hb_unclipped, vp, &theme, &shaper)
            .unwrap()
            .scene
            .clip_state,
        ChartClipState::Unclipped
    );

    let hb_clipped = HorizontalBarsInput {
        x_lim: Some((0.0, 30.0)), // clips value 42.0
        value_label_mode: crate::charts::ValueLabelMode::None,
        ..hb_auto_with
    };
    let hb_clipped_out = render_horizontal_bars(&hb_clipped, vp, &theme, &shaper).unwrap();
    assert_eq!(hb_clipped_out.scene.clip_state, ChartClipState::Clipped);
    let hb_clipped_prims = clipped_children_for_plot(
        &hb_clipped_out.scene.primitives,
        hb_clipped_out.scene.plot_box,
    );
    assert_eq!(
        horizontal_line_segments(hb_clipped_prims, mark_color).len(),
        1
    );
}

#[test]
fn category_line_scenario_5_unified_order_z_order_obstacles_gap_breaking_backdrop_and_hb_isolation()
{
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    let ref_color = rgb(220, 38, 38);
    let cat_color = rgb(16, 185, 129);
    let band_color = rgb(37, 99, 235);
    let lo_color = rgb(124, 58, 237);
    let pm_color = rgb(217, 119, 6);

    // 1. Unified declaration-order label scoring between referenceLine and categoryLine:
    //    Both prefer top-right corner; whichever is declared first takes the top-right slot
    //    and the second moves to a non-overlapping slot.
    let rl_mark = ChartMark::ReferenceLine(ReferenceLineMark {
        value: 93.0,
        label: Some("Ref Target".to_owned()),
        label_placement: Some(MarkLabelPlacement::Inline),
        color: Some(ref_color),
        line_style: Some(StrokeStyle::Dashed),
    });
    let cl_mark = ChartMark::CategoryLine(CategoryLineMark {
        category_index: 3,
        position: CategoryLinePosition::Center,
        label: Some("Cat Split".to_owned()),
        label_placement: Some(MarkLabelPlacement::Inline),
        color: Some(cat_color),
        line_style: Some(StrokeStyle::Solid),
    });
    let make_order_chart = |marks: Vec<ChartMark>| TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec![
            "Q1".to_owned(),
            "Q2".to_owned(),
            "Q3".to_owned(),
            "Q4".to_owned(),
        ],
        values: vec![20.0, 25.0, 22.0, 28.0],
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
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };

    let ref_first = render_timeline_bars(
        &make_order_chart(vec![rl_mark.clone(), cl_mark.clone()]),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let cat_first = render_timeline_bars(
        &make_order_chart(vec![cl_mark, rl_mark]),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        ref_first.diagnostics.is_empty(),
        "{:?}",
        ref_first.diagnostics
    );
    assert!(
        cat_first.diagnostics.is_empty(),
        "{:?}",
        cat_first.diagnostics
    );

    let rf_ref = find_text(&ref_first.scene.primitives, "Ref Target");
    let rf_cat = find_text(&ref_first.scene.primitives, "Cat Split");
    let cf_ref = find_text(&cat_first.scene.primitives, "Ref Target");
    let cf_cat = find_text(&cat_first.scene.primitives, "Cat Split");

    // In ref-first, Ref Target takes RightAbove (End anchor at right edge) and Cat Split moves
    // away from TopRight (either TopLeft or BottomRight).
    assert_eq!(rf_ref.anchor, ChartTextAnchor::End);
    assert_eq!(rf_ref.baseline, ChartTextBaseline::Alphabetic);
    assert!(
        rf_cat.anchor != ChartTextAnchor::Start || rf_cat.baseline != ChartTextBaseline::Hanging,
        "when declared second, Cat Split must yield TopRight to Ref Target"
    );
    // In cat-first, Cat Split takes TopRight (Start + Hanging) and Ref Target yields RightAbove.
    assert_eq!(cf_cat.anchor, ChartTextAnchor::Start);
    assert_eq!(cf_cat.baseline, ChartTextBaseline::Hanging);
    assert!(
        cf_ref.anchor != ChartTextAnchor::End || cf_ref.baseline != ChartTextBaseline::Alphabetic,
        "when declared second, Ref Target must yield RightAbove to Cat Split"
    );

    // 2. Z-order at ref_line_insert_idx:
    //    band fill/edges < series bars < lineOverlay polyline & markers <
    //    [categoryLine, referenceLine] in declaration order < pointMarker shape.
    let z_chart = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec![
            "Q1".to_owned(),
            "Q2".to_owned(),
            "Q3".to_owned(),
            "Q4".to_owned(),
        ],
        values: vec![30.0, 45.0, 40.0, 55.0],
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
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 10.0,
                    end: 20.0,
                },
                label: None,
                label_placement: None,
                color: Some(band_color),
                opacity: Some(0.15),
                edge_style: Some(StrokeStyle::Dotted),
            }),
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(25.0), Some(35.0), Some(50.0), Some(65.0)],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: Some(lo_color),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
                show_values: false,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 2,
                position: CategoryLinePosition::Start,
                label: None,
                label_placement: None,
                color: Some(cat_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 75.0,
                label: None,
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 80.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: None,
                label_placement: None,
                color: Some(pm_color),
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 3,
                start_value: 30.0,
                end_value: 55.0,
                start_series_index: None,
                end_series_index: None,
                label: "+83%".to_owned(),
                color: None,
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let z_out = render_timeline_bars(&z_chart, vp, &theme, &shaper).unwrap();
    let z_clipped = clipped_children_for_plot(&z_out.scene.primitives, z_out.scene.plot_box);
    let band_edge_idx = z_clipped
        .iter()
        .rposition(
            |p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == band_color),
        )
        .expect("expected band edge");
    let series_bar_idx = z_clipped
        .iter()
        .rposition(
            |p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if *c == theme.actual_color),
        )
        .expect("expected series bar");
    let lo_marker_idx = z_clipped
        .iter()
        .rposition(|p| matches!(p, ChartPrimitive::Circle { fill: Some(c), .. } if *c == lo_color))
        .expect("expected lineOverlay marker");
    let cat_line_idx = z_clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == cat_color))
        .expect("expected categoryLine");
    let ref_line_idx = z_clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .expect("expected referenceLine");
    let pm_shape_idx = z_clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Polygon { fill: Some(c), .. } if *c == pm_color))
        .expect("expected pointMarker diamond");
    assert!(
        band_edge_idx < series_bar_idx
            && series_bar_idx < lo_marker_idx
            && lo_marker_idx < cat_line_idx
            && cat_line_idx < ref_line_idx
            && ref_line_idx < pm_shape_idx,
        "expected z-order band({band_edge_idx}) < bar({series_bar_idx}) < lo_marker({lo_marker_idx}) < catLine({cat_line_idx}) < refLine({ref_line_idx}) < pointMarker({pm_shape_idx})"
    );

    // 3. Unlabeled categoryLine registers active_obstacles.segments so a downstream callout
    //    relocates off the line rather than placing its card across it.
    let co_mark = ChartMark::Callout(CalloutMark {
        category_index: 1,
        value: 50.0,
        text: "Event".to_owned(),
        color: Some(ref_color),
        style: crate::spec::CalloutStyle::Card,
        leader_style: crate::spec::CalloutLeaderStyle::Straight,
        pointer: crate::spec::CalloutPointer::None,
    });
    let co_base = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
            values: vec![20.0, 50.0, 20.0],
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
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![co_mark.clone()],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let co_with_cl = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
            values: vec![20.0, 50.0, 20.0],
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
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![
                ChartMark::CategoryLine(CategoryLineMark {
                    category_index: 1,
                    position: CategoryLinePosition::Center,
                    label: None, // unlabeled: only active_obstacles.segments can move the callout
                    label_placement: None,
                    color: Some(cat_color),
                    line_style: None,
                }),
                co_mark,
            ],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        co_with_cl.diagnostics.is_empty(),
        "{:?}",
        co_with_cl.diagnostics
    );
    let base_co_txt = find_text(&co_base.scene.primitives, "Event");
    let shifted_co_txt = find_text(&co_with_cl.scene.primitives, "Event");
    let cl_x = f64::from(
        vertical_line_segments(
            clipped_children_for_plot(&co_with_cl.scene.primitives, co_with_cl.scene.plot_box),
            cat_color,
        )[0]
        .0,
    );
    // Baseline Tier-0 `N` centers horizontally directly over category 1 (`cl_x`).
    assert!((f64::from(base_co_txt.position.x.get()) - cl_x).abs() < 1.0);
    // With unlabeled categoryLine at `cl_x`, callout card relocates clear of `cl_x`.
    let card_aabb = crate::charts::tests::iter_unclipped_leaves(&co_with_cl.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                stroke: Some(s),
                ..
            } if s.color == ref_color => Some(Aabb::from_rect(*rect)),
            _ => None,
        })
        .expect("expected callout card rect");
    assert!(
        card_aabb.left > cl_x || card_aabb.right < cl_x,
        "callout card [{}, {}] must clear unlabeled categoryLine x={cl_x} (shifted text at {:?})",
        card_aabb.left,
        card_aabb.right,
        shifted_co_txt.position
    );

    // 4. Deferred gap-breaking around intersecting primary value labels & other mark labels,
    //    without breaking around own label.
    let gap_chart = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        values: vec![20.0, 53.0, 20.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None, // centered "53" label sits squarely across category 1 center line
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            // Reference line at y=86 puts its wide right-aligned inline label spanning across
            // category 2's center line so we verify categoryLine breaks around OTHER mark labels too.
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 86.0,
                label: Some("Long Target Benchmark Label".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(ref_color),
                line_style: None,
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::Center,
                label: Some("Mid".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(cat_color),
                line_style: None,
            }),
            // CategoryLine at slot 2 center crosses the referenceLine's inline label -> breaks.
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 2,
                position: CategoryLinePosition::Center,
                label: None,
                label_placement: None,
                color: Some(lo_color),
                line_style: None,
            }),
            // Standalone categoryLine at slot 0 start: no intersecting primary/other labels,
            // only its own inline label -> must NOT break (stays 1 segment).
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 0,
                position: CategoryLinePosition::Start,
                label: Some("Solo".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(pm_color),
                line_style: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let gap_out = render_timeline_bars(&gap_chart, vp, &theme, &shaper).unwrap();
    assert!(gap_out.diagnostics.is_empty(), "{:?}", gap_out.diagnostics);
    let gap_clipped = clipped_children_for_plot(&gap_out.scene.primitives, gap_out.scene.plot_box);
    let broken_segs = vertical_line_segments(&gap_clipped, cat_color);
    assert!(
        broken_segs.len() >= 2,
        "categoryLine crossing primary `53` label must break into >= 2 segments, got {broken_segs:?}"
    );
    let val53_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        find_text(&gap_out.scene.primitives, "53"),
    ));
    for (_, y0, y1, _, _) in &broken_segs {
        assert!(
            f64::from(*y1) <= val53_aabb.top + 1e-3 || f64::from(*y0) >= val53_aabb.bottom - 1e-3,
            "broken categoryLine segment [{y0}, {y1}] must not cross `53` label [{}, {}]",
            val53_aabb.top,
            val53_aabb.bottom
        );
    }
    let other_mark_broken = vertical_line_segments(&gap_clipped, lo_color);
    let ref_lbl_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        find_text(&gap_out.scene.primitives, "Long Target Benchmark Label"),
    ));
    assert!(
        other_mark_broken.len() >= 2,
        "categoryLine crossing referenceLine's inline label must break into >= 2 segments, got {other_mark_broken:?}"
    );
    for (_, y0, y1, _, _) in &other_mark_broken {
        assert!(
            f64::from(*y1) <= ref_lbl_aabb.top + 1e-3
                || f64::from(*y0) >= ref_lbl_aabb.bottom - 1e-3,
            "broken categoryLine segment [{y0}, {y1}] must not cross other mark label [{}, {}]",
            ref_lbl_aabb.top,
            ref_lbl_aabb.bottom
        );
    }
    let solo_segs = vertical_line_segments(gap_clipped, pm_color);
    assert_eq!(
        solo_segs.len(),
        1,
        "categoryLine with no intersecting other labels must not break around its own inline label"
    );

    // 5. Conditional `calloutFill` backdrop pill when inline label overlaps series bar obstacles,
    //    and absent when clear of series obstacles.
    let occluded_out = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
            values: vec![98.0, 98.0, 98.0],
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
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::Center,
                label: Some("Occluded Label".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(cat_color),
                line_style: None,
            })],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let occ_leaves: Vec<_> =
        crate::charts::tests::iter_unclipped_leaves(&occluded_out.scene.primitives).collect();
    let occ_txt_idx = occ_leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Occluded Label"))
        .expect("expected Occluded Label text");
    assert!(
        occ_txt_idx > 0
            && matches!(
                occ_leaves.get(occ_txt_idx - 1),
                Some(ChartPrimitive::Rect {
                    fill: Some(c),
                    stroke: None,
                    ..
                }) if *c == theme.callout_fill
            ),
        "categoryLine inline label overlapping tall bars must emit calloutFill backdrop pill directly before text"
    );

    let clear_out = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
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
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::Center,
                label: Some("Clear Label".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(cat_color),
                line_style: None,
            })],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let clr_leaves: Vec<_> =
        crate::charts::tests::iter_unclipped_leaves(&clear_out.scene.primitives).collect();
    let clr_txt_idx = clr_leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Clear Label"))
        .expect("expected Clear Label text");
    assert!(
        !matches!(
            clr_txt_idx
                .checked_sub(1)
                .and_then(|i| clr_leaves.get(i)),
            Some(ChartPrimitive::Rect {
                fill: Some(c),
                stroke: None,
                ..
            }) if *c == theme.callout_fill
        ),
        "unoccluded categoryLine inline label must not emit backdrop pill"
    );

    // 6. Horizontal bar-label crown relocation non-interference:
    //    Horizontal categoryLine at row center cuts through the outside value label, does NOT
    //    relocate the bar label inside the bar crown, and instead breaks around the outside label;
    //    meanwhile a vertical referenceLine still relocates its crossing row normally.
    let hb_out = render_horizontal_bars(
        &HorizontalBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Row A".to_owned(), "Row B".to_owned()],
            values: vec![61.0, 51.0],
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
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![
                // Vertical referenceLine at 64 crosses Row A's outside "61" label -> relocates "61" inside.
                ChartMark::ReferenceLine(ReferenceLineMark {
                    value: 64.0,
                    label: None,
                    label_placement: None,
                    color: Some(ref_color),
                    line_style: None,
                }),
                // Horizontal categoryLine at Row B center crosses Row B's outside "51" label ->
                // must NOT relocate "51" inside; must break around "51" instead.
                ChartMark::CategoryLine(CategoryLineMark {
                    category_index: 1,
                    position: CategoryLinePosition::Center,
                    label: None,
                    label_placement: None,
                    color: Some(cat_color),
                    line_style: None,
                }),
            ],
            chrome: crate::charts::CartesianChrome::default(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(hb_out.diagnostics.is_empty(), "{:?}", hb_out.diagnostics);
    let lbl_61 = find_text(&hb_out.scene.primitives, "61");
    let lbl_51 = find_text(&hb_out.scene.primitives, "51");
    assert_eq!(
        lbl_61.anchor,
        ChartTextAnchor::End,
        "vertical referenceLine must still relocate Row A outside label inside bar crown"
    );
    assert_eq!(
        lbl_51.anchor,
        ChartTextAnchor::Start,
        "horizontal categoryLine must leave Row B outside bar label un-relocated"
    );
    let hb_clipped = clipped_children_for_plot(&hb_out.scene.primitives, hb_out.scene.plot_box);
    let hb_cat_segs = horizontal_line_segments(hb_clipped, cat_color);
    assert!(
        hb_cat_segs.len() >= 2,
        "horizontal categoryLine crossing outside `51` label must break into >= 2 segments, got {hb_cat_segs:?}"
    );
}

#[test]
fn category_line_scenario_6_legend_integration_and_chart_too_small_missing_glyph_parity() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    let ref_color = rgb(220, 38, 38);
    let cat_color = rgb(16, 185, 129);

    // 1. Direct collect_mark_legend_entries order & swatch parity with referenceLine.
    let mixed_marks = vec![
        ChartMark::CategoryLine(CategoryLineMark {
            category_index: 1,
            position: CategoryLinePosition::Start,
            label: Some("Launch".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(cat_color),
            line_style: Some(StrokeStyle::Dotted),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: Some("Target".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Solid),
        }),
        ChartMark::CategoryLine(CategoryLineMark {
            category_index: 2,
            position: CategoryLinePosition::Center,
            label: Some("Default Cat".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
            line_style: None,
        }),
        ChartMark::CategoryLine(CategoryLineMark {
            category_index: 0,
            position: CategoryLinePosition::End,
            label: Some("Inline Only".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: None,
            line_style: None,
        }),
    ];
    let entries = collect_mark_legend_entries(&mixed_marks, &theme);
    assert_eq!(
        entries,
        vec![
            LegendEntry {
                label: "Launch".to_owned(),
                color: cat_color,
                swatch: LegendSwatch::Line {
                    style: StrokeStyle::Dotted,
                    marker: None,
                    stroke: crate::charts::LegendLineStroke::Fixed(
                        crate::charts::marks::REF_LINE_WIDTH_REGULAR,
                    ),
                },
            },
            LegendEntry {
                label: "Target".to_owned(),
                color: ref_color,
                swatch: LegendSwatch::Line {
                    style: StrokeStyle::Solid,
                    marker: None,
                    stroke: crate::charts::LegendLineStroke::Fixed(
                        crate::charts::marks::REF_LINE_WIDTH_REGULAR,
                    ),
                },
            },
            LegendEntry {
                label: "Default Cat".to_owned(),
                color: theme.reference_line_color,
                swatch: LegendSwatch::Line {
                    style: StrokeStyle::Dashed,
                    marker: None,
                    stroke: crate::charts::LegendLineStroke::Fixed(
                        crate::charts::marks::REF_LINE_WIDTH_REGULAR,
                    ),
                },
            },
        ]
    );

    let text_contents = |prims: &[ChartPrimitive]| -> Vec<String> {
        ChartPrimitive::iter_leaves(prims)
            .filter_map(|p| match p {
                ChartPrimitive::Text(t) => Some(t.content.clone()),
                _ => None,
            })
            .collect()
    };

    let legend_cat = ChartMark::CategoryLine(CategoryLineMark {
        category_index: 1,
        position: CategoryLinePosition::Start,
        label: Some("Policy Cut".to_owned()),
        label_placement: Some(MarkLabelPlacement::Legend),
        color: Some(cat_color),
        line_style: Some(StrokeStyle::Dotted),
    });

    // 2. Default-legend preset (timelineBars): appends in declaration order, zero inline label.
    let tb_out = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".to_owned(), "Q2".to_owned()],
            values: vec![40.0, 60.0],
            forecast_start: Some(1),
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
                legend_cat.clone(),
                ChartMark::ReferenceLine(ReferenceLineMark {
                    value: 50.0,
                    label: Some("Budget".to_owned()),
                    label_placement: Some(MarkLabelPlacement::Legend),
                    color: Some(ref_color),
                    line_style: None,
                }),
            ],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let tb_texts = text_contents(&tb_out.scene.primitives);
    for expected in ["Actual", "Forecast", "Policy Cut", "Budget"] {
        assert_eq!(
            tb_texts.iter().filter(|t| t.as_str() == expected).count(),
            1,
            "expected exactly one legend text `{expected}` (no inline duplicate)"
        );
    }
    let policy_x = find_text(&tb_out.scene.primitives, "Policy Cut").position.x;
    let budget_x = find_text(&tb_out.scene.primitives, "Budget").position.x;
    assert!(
        policy_x < budget_x,
        "legend entries must preserve marks declaration order (Policy Cut before Budget)"
    );

    // 3. Suppressed-legend preset (varianceBridge): auto-shows marks-only Top legend.
    let vb_out = render_variance_bridge(
        &VarianceBridgeInput {
            steps: vec![
                VarianceBridgeStepInput {
                    label: "Start".to_owned(),
                    kind: BridgeStepKind::Total,
                    value: 100.0,
                    color: None,
                    value_label: None,
                },
                VarianceBridgeStepInput {
                    label: "Gain".to_owned(),
                    kind: BridgeStepKind::Delta,
                    value: 25.0,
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
            value_label_mode: crate::charts::ValueLabelMode::None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![legend_cat.clone()],
            chrome: crate::charts::CartesianChrome::default(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let vb_texts = text_contents(&vb_out.scene.primitives);
    assert_eq!(
        vb_texts
            .iter()
            .filter(|t| t.as_str() == "Policy Cut")
            .count(),
        1
    );
    assert!(
        !vb_texts.contains(&"Total".to_owned()) && !vb_texts.contains(&"Positive".to_owned()),
        "varianceBridge with omitted legendLoc must auto-show marks-only Top legend"
    );
    assert!(
        find_text(&vb_out.scene.primitives, "Policy Cut").position.y < vb_out.scene.plot_box.y(),
        "varianceBridge marks-only legend must sit above plot_box (Top)"
    );

    // 4. Suppressed-legend preset (multiScenarioLines with endLabels: NameAndValue):
    //    auto-shows marks-only Top legend without duplicating series names.
    let msl_out = render_multi_scenario_lines(
        &MultiScenarioLinesInput {
            interpolation: crate::spec::LineInterpolation::Linear,
            categories: vec!["Y1".to_owned(), "Y2".to_owned()],
            series: vec![
                LineSeriesInput {
                    name: "Bull".to_owned(),
                    values: vec![Some(80.0), Some(100.0)],
                    color: None,
                    line_style: None,
                    marker: SeriesMarker::Auto,
                    emphasis: crate::spec::SeriesEmphasis::Secondary,
                    marker_placement: None,
                },
                LineSeriesInput {
                    name: "Base".to_owned(),
                    values: vec![Some(75.0), Some(90.0)],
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
            marks: vec![legend_cat],
            chrome: crate::charts::CartesianChrome::default(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(msl_out.diagnostics.is_empty(), "{:?}", msl_out.diagnostics);
    let msl_texts = text_contents(&msl_out.scene.primitives);
    assert_eq!(
        msl_texts
            .iter()
            .filter(|t| t.as_str() == "Policy Cut")
            .count(),
        1
    );
    assert!(!msl_texts.contains(&"Bull".to_owned()));
    assert!(!msl_texts.contains(&"Base".to_owned()));
    assert!(
        find_text(&msl_out.scene.primitives, "Policy Cut")
            .position
            .y
            < msl_out.scene.plot_box.y(),
        "multiScenarioLines marks-only legend must sit above plot_box (Top)"
    );

    // 5. MISSING_GLYPH parity on legend-placed categoryLine under CHART_TOO_SMALL,
    //    plus MISSING_GLYPH on inline categoryLine on readable viewport.
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();
    let tiny_out = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".to_owned(), "Q2".to_owned()],
            values: vec![10.0, 20.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 30.0)),
            value_label_mode: crate::charts::ValueLabelMode::None,
            value_labels: None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::Start,
                label: Some("Cut \u{6D4B}".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: None,
                line_style: None,
            })],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        },
        tiny_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        tiny_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall),
        "expected CHART_TOO_SMALL on tiny viewport"
    );
    let tiny_mg = tiny_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("expected MISSING_GLYPH parity for legend categoryLine under CHART_TOO_SMALL");
    assert!(tiny_mg.message.contains("U+6D4B"));

    let inline_mg_out = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".to_owned(), "Q2".to_owned()],
            values: vec![10.0, 20.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 30.0)),
            value_label_mode: crate::charts::ValueLabelMode::None,
            value_labels: None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::Center,
                label: Some("Event \u{4E2D}".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: None,
                line_style: None,
            })],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let inline_mg = inline_mg_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("expected MISSING_GLYPH on inline categoryLine label");
    assert!(inline_mg.message.contains("U+4E2D"));

    // 6. Zero-allocation check for collect_fixed_mark_marker_obstacles on CategoryLine-only marks.
    let frame_spec = crate::charts::CartesianFrameSpec {
        orientation: crate::charts::ChartOrientation::Vertical,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        domain_values: vec![0.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: crate::charts::ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((0.0, 100.0)),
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
        top_pad: crate::geometry::Pt::ZERO,
        bottom_pad: crate::geometry::Pt::ZERO,
        right_pad: crate::geometry::Pt::ZERO,
        left_pad: crate::geometry::Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    crate::charts::render_cartesian_frame_with(&frame_spec, vp, &theme, &shaper, |ctx| {
        let obs = collect_fixed_mark_marker_obstacles(
            ctx,
            &[ChartMark::CategoryLine(CategoryLineMark {
                category_index: 0,
                position: CategoryLinePosition::Center,
                label: None,
                label_placement: None,
                color: None,
                line_style: None,
            })],
        )?;
        assert!(obs.is_empty());
        assert_eq!(obs.capacity(), 0);
        Ok(())
    })
    .unwrap();
}
