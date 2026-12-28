use super::super::{bundled_latin_fonts, clipped_children_for_plot, pt, rgb, sample_theme};
use crate::charts::marks::Aabb;
use crate::charts::{
    ChartClipState, ChartLegendLoc, ChartMark, ChartPrimitive, ChartTextAnchor, ChartTextBaseline,
    ChartViewport, HorizontalBarsInput, TimelineBarsInput, collect_mark_domain_values,
    render_horizontal_bars, render_timeline_bars,
};
use crate::geometry::Pt;
use crate::spec::StrokeStyle;
use crate::text::TextShaper;

#[test]
fn c05_scenario_3_value_band_vertical_and_horizontal_zorder_opacity_edges_and_labels() {
    use super::super::measure_chart_text_aabb;
    use crate::charts::marks::scale_rgba_alpha;
    use crate::charts::{
        BandMark, BandSpan, DEFAULT_BAND_OPACITY, FootballFieldInput, FootballFieldMode,
        FootballFieldRangeInput, render_football_field,
    };
    use crate::spec::Rgba;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let regular_vp = ChartViewport::new(pt(420.0), pt(260.0)).unwrap();
    let compact_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();

    // 1. Vertical timelineBars: auto-domain expands to enclose band [150, 260], default opacity 0.12,
    //    literal #RRGGBBAA scaled identically, opacity 0.0 omits fill Rect but retains edge lines,
    //    band fills + edges appear inside single ClipRect strictly BEFORE series bar rects.
    let base_alpha_color = Rgba {
        r: 37,
        g: 99,
        b: 235,
        a: 160,
    };
    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![40.0, 60.0, 80.0],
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
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 150.0,
                    end: 260.0,
                },
                label: Some("Wide Zone".to_owned()),
                label_placement: None,
                color: None,
                opacity: None,
                edge_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 110.0,
                    end: 114.0,
                },
                label: Some("Thin".to_owned()),
                label_placement: None,
                color: Some(base_alpha_color),
                opacity: Some(0.5),
                edge_style: None,
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 20.0,
                    end: 30.0,
                },
                label: None,
                label_placement: None,
                color: Some(rgb(220, 38, 38)),
                opacity: Some(0.0),
                edge_style: Some(StrokeStyle::Dotted),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out = render_timeline_bars(&tb, regular_vp, &theme, &shaper).unwrap();
    assert_eq!(out.scene.clip_state, ChartClipState::Unclipped);

    // Exactly one ClipRect wrapper for plot_box.
    let clip_count = out
        .scene
        .primitives
        .iter()
        .filter(
            |p| matches!(p, ChartPrimitive::ClipRect { rect, .. } if *rect == out.scene.plot_box),
        )
        .count();
    assert_eq!(clip_count, 1);

    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    // Expected prefix:
    //   [0] Wide Zone fill Rect (default reference_line_color @ 0.12 -> a=31)
    //   [1] Wide Zone start edge Line (0.75pt dashed, full reference_line_color)
    //   [2] Wide Zone end edge Line (0.75pt dashed, full reference_line_color)
    //   [3] Thin fill Rect (base_alpha_color @ 0.5 -> a=80)
    //   [4] Zero-opacity start edge Line (0.75pt dotted, rgb(220,38,38)) — NO fill Rect!
    //   [5] Zero-opacity end edge Line
    //   [6..] Series bar Rects (theme.actual_color)
    let first_bar_idx = clipped
        .iter()
        .position(
            |p| matches!(p, ChartPrimitive::Rect { fill, .. } if *fill == Some(theme.actual_color)),
        )
        .expect("expected series bar rect");
    assert_eq!(
        first_bar_idx,
        6,
        "clipped prefix was {:?}",
        &clipped[..first_bar_idx]
    );

    let expected_default_fill = scale_rgba_alpha(theme.actual_color, DEFAULT_BAND_OPACITY);
    let ChartPrimitive::Rect {
        rect: wide_rect,
        radius,
        fill,
        stroke,
    } = *clipped[0]
    else {
        panic!("expected Wide Zone fill rect at index 0");
    };
    assert_eq!(radius, Pt::ZERO);
    assert_eq!(fill, Some(expected_default_fill));
    assert!(stroke.is_none());
    assert_eq!(wide_rect.x(), out.scene.plot_box.x());
    assert_eq!(wide_rect.width(), out.scene.plot_box.width());

    for edge_idx in [1, 2] {
        let ChartPrimitive::Line { stroke, .. } = clipped[edge_idx] else {
            panic!("expected Wide Zone edge line at {edge_idx}");
        };
        assert_eq!(stroke.color, theme.actual_color);
        assert!((f64::from(stroke.width.get()) - 0.75).abs() < 1e-4);
        assert_eq!(stroke.style, StrokeStyle::Dashed);
    }

    let ChartPrimitive::Rect {
        rect: thin_rect,
        fill: thin_fill,
        ..
    } = *clipped[3]
    else {
        panic!("expected Thin band fill rect at index 3");
    };
    assert_eq!(thin_fill, Some(scale_rgba_alpha(base_alpha_color, 0.5)));
    assert_eq!(thin_fill.unwrap().a, 80);

    // No zero-alpha fill rect emitted for opacity == 0.0 band.
    assert!(!clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill: Some(c), .. } if c.r == 220 && c.g == 38 && c.b == 38
    )));

    // Wide Zone inline label is strictly inside wide_rect; Thin inline label is outside thin_rect.
    let wide_txt = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Wide Zone" => Some(t),
            _ => None,
        })
        .expect("expected Wide Zone inline label");
    assert_eq!(wide_txt.color, theme.actual_color);
    assert_eq!(wide_txt.weight, 500);
    let wide_lbl_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        wide_txt,
    ));
    let wide_band_aabb = Aabb::from_rect(wide_rect);
    assert!(
        wide_lbl_aabb.top >= wide_band_aabb.top - 1e-3
            && wide_lbl_aabb.bottom <= wide_band_aabb.bottom + 1e-3,
        "wide label {wide_lbl_aabb:?} should sit inside {wide_band_aabb:?}"
    );

    let thin_txt = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Thin" => Some(t),
            _ => None,
        })
        .expect("expected Thin inline label");
    let thin_lbl_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        thin_txt,
    ));
    let thin_band_aabb = Aabb::from_rect(thin_rect);
    assert!(
        thin_lbl_aabb.bottom <= thin_band_aabb.top || thin_lbl_aabb.top >= thin_band_aabb.bottom,
        "thin label {thin_lbl_aabb:?} should sit outside {thin_band_aabb:?}"
    );

    // Compact viewport uses 0.5pt band edge stroke width.
    let out_compact = render_timeline_bars(&tb, compact_vp, &theme, &shaper).unwrap();
    let clipped_compact =
        clipped_children_for_plot(&out_compact.scene.primitives, out_compact.scene.plot_box);
    let ChartPrimitive::Line {
        stroke: c_stroke, ..
    } = clipped_compact[1]
    else {
        panic!("expected compact edge line");
    };
    assert!((f64::from(c_stroke.width.get()) - 0.5).abs() < 1e-4);

    // 2. Backdrop pill emitted iff inline band label overlaps series bar.
    let tb_overlap = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        values: vec![100.0, 100.0],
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
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 10.0,
                end: 90.0,
            },
            label: Some("Overlapping Wide Label Text Across Bars".to_owned()),
            label_placement: None,
            color: Some(rgb(37, 99, 235)),
            opacity: Some(0.15),
            edge_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_ov = render_timeline_bars(&tb_overlap, regular_vp, &theme, &shaper).unwrap();
    assert!(
        crate::charts::tests::iter_unclipped_leaves(&out_ov.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill, stroke: None, radius, .. }
                if *fill == Some(theme.callout_fill) && radius.is_positive()
        )),
        "expected callout_fill backdrop pill behind series-overlapping band label"
    );
    // Clean Wide Zone / Thin band labels above bars emit zero backdrop pills.
    assert!(
        !crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill, stroke: None, radius, .. }
                if *fill == Some(theme.callout_fill) && radius.is_positive()
        )),
        "unexpected backdrop pill on non-overlapping band labels"
    );

    // 3. Horizontal chart (`footballField`) value band produces VerticalStrip behind range bars.
    let ff = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 80.0,
                    high: 120.0,
                    midpoint: Some(100.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Comps".to_owned(),
                    low: 90.0,
                    high: 115.0,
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
        x_lim: None,
        domain_mode: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 100.0,
                end: 160.0,
            },
            label: Some("Ask".to_owned()),
            label_placement: None,
            color: Some(rgb(16, 185, 129)),
            opacity: Some(0.2),
            edge_style: Some(StrokeStyle::Solid),
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let ff_out = render_football_field(&ff, regular_vp, &theme, &shaper).unwrap();
    let ff_clipped = clipped_children_for_plot(&ff_out.scene.primitives, ff_out.scene.plot_box);
    let ChartPrimitive::Rect { rect: ff_band, .. } = ff_clipped[0] else {
        panic!("expected vertical-strip band rect first in footballField");
    };
    assert_eq!(ff_band.y(), ff_out.scene.plot_box.y());
    assert_eq!(ff_band.height(), ff_out.scene.plot_box.height());
    // Tick label >= 160 proves auto-domain enclosed value band.
    assert!(ff_out.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "160"
    )));

    // Wide VerticalStrip inline label ("Ask") sits strictly inside [ff_band.left, ff_band.right]
    // at TopLeft (`Start` anchored at `band.left + 3.0pt`).
    let ff_band_aabb = Aabb::from_rect(*ff_band);
    let ask_txt = ff_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Ask" => Some(t),
            _ => None,
        })
        .expect("expected wide VerticalStrip inline label `Ask`");
    assert_eq!(ask_txt.anchor, ChartTextAnchor::Start);
    assert_eq!(ask_txt.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(ask_txt.position.x.get()) - (ff_band_aabb.left + 3.0)).abs() < 1e-3);
    let ask_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        ask_txt,
    ));
    assert!(
        ask_aabb.left >= ff_band_aabb.left && ask_aabb.right <= ff_band_aabb.right,
        "wide VerticalStrip label {ask_aabb:?} must lie strictly inside {ff_band_aabb:?}"
    );

    // Narrow/thin VerticalStrip inline labels sit strictly outside [band.left, band.right]:
    // interior thin strip chooses TopRight (`Start` at `band.right + 3.0pt`), while right-edge
    // thin strip flips to TopLeft (`End` at `band.left - 3.0pt`) to stay inside plot_box.
    let thin_ff = FootballFieldInput {
        x_lim: Some((80.0, 160.0)),
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 100.0,
                    end: 101.0,
                },
                label: Some("ThinAsk".to_owned()),
                label_placement: None,
                color: Some(rgb(37, 99, 235)),
                opacity: Some(0.2),
                edge_style: None,
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 159.0,
                    end: 160.0,
                },
                label: Some("EdgeAsk".to_owned()),
                label_placement: None,
                color: Some(rgb(16, 185, 129)),
                opacity: Some(0.2),
                edge_style: None,
            }),
        ],
        ..ff
    };
    let thin_ff_out = render_football_field(&thin_ff, regular_vp, &theme, &shaper).unwrap();
    let thin_ff_clipped =
        clipped_children_for_plot(&thin_ff_out.scene.primitives, thin_ff_out.scene.plot_box);
    let (
        ChartPrimitive::Rect {
            rect: mid_thin_rect,
            ..
        },
        ChartPrimitive::Rect {
            rect: edge_thin_rect,
            ..
        },
    ) = (thin_ff_clipped[0].clone(), thin_ff_clipped[1].clone())
    else {
        panic!("expected 2 narrow VerticalStrip band rects before series");
    };
    let mid_thin_aabb = Aabb::from_rect(mid_thin_rect);
    let thin_ask_txt = thin_ff_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "ThinAsk" => Some(t),
            _ => None,
        })
        .expect("expected thin VerticalStrip inline label `ThinAsk`");
    assert_eq!(thin_ask_txt.anchor, ChartTextAnchor::Start);
    assert_eq!(thin_ask_txt.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(thin_ask_txt.position.x.get()) - (mid_thin_aabb.right + 3.0)).abs() < 1e-3);
    let thin_ask_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        thin_ask_txt,
    ));
    assert!(
        thin_ask_aabb.left >= mid_thin_aabb.right,
        "interior thin VerticalStrip label {thin_ask_aabb:?} must sit right of {mid_thin_aabb:?}"
    );

    let edge_thin_aabb = Aabb::from_rect(edge_thin_rect);
    let edge_ask_txt = thin_ff_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "EdgeAsk" => Some(t),
            _ => None,
        })
        .expect("expected right-edge thin VerticalStrip inline label `EdgeAsk`");
    assert_eq!(edge_ask_txt.anchor, ChartTextAnchor::End);
    assert_eq!(edge_ask_txt.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(edge_ask_txt.position.x.get()) - (edge_thin_aabb.left - 3.0)).abs() < 1e-3);
    let edge_ask_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        edge_ask_txt,
    ));
    assert!(
        edge_ask_aabb.right <= edge_thin_aabb.left,
        "right-edge thin VerticalStrip label {edge_ask_aabb:?} must sit left of {edge_thin_aabb:?}"
    );
}

#[test]
fn c05_scenario_4_category_band_seamless_slot_adjacency_and_no_clip_vertical_horizontal() {
    use crate::charts::{
        BandMark, BandScale, BandSpan, HORIZONTAL_BARS_BAND_PADDING, TIMELINE_BARS_BAND_PADDING,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(413.0), pt(247.0)).unwrap();
    let cats: Vec<String> = ["C0", "C1", "C2", "C3"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let c_left = rgb(37, 99, 235);
    let c_right = rgb(16, 185, 129);
    let c_single = rgb(245, 158, 11);

    let marks = vec![
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 0,
                end_index: 1,
            },
            label: None,
            label_placement: None,
            color: Some(c_left),
            opacity: Some(0.2),
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 2,
                end_index: 3,
            },
            label: None,
            label_placement: None,
            color: Some(c_right),
            opacity: Some(0.2),
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 1,
                end_index: 1,
            },
            label: None,
            label_placement: None,
            color: Some(c_single),
            opacity: Some(0.2),
            edge_style: None,
        }),
    ];

    // Vertical: seamless x seam at slot_end(1) == slot_start(2), exact plot_box.right() at endIndex=3,
    // and never triggers Clipped under explicit yLim (in-range bars).
    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: cats.clone(),
        values: vec![10.0, 20.0, 30.0, 40.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 50.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: marks.clone(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let v_out = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    assert_eq!(v_out.scene.clip_state, ChartClipState::Unclipped);
    let v_plot = v_out.scene.plot_box;
    let v_scale = BandScale::new(
        &cats,
        (v_plot.x(), v_plot.right().unwrap()),
        TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let v_clipped = clipped_children_for_plot(&v_out.scene.primitives, v_plot);
    let (
        ChartPrimitive::Rect { rect: r01, .. },
        ChartPrimitive::Rect { rect: r23, .. },
        ChartPrimitive::Rect { rect: r11, .. },
    ) = (
        v_clipped[0].clone(),
        v_clipped[1].clone(),
        v_clipped[2].clone(),
    )
    else {
        panic!("expected 3 category band rects strictly before series bars");
    };
    assert_eq!(r01.x(), v_scale.slot_start(0).unwrap());
    assert_eq!(
        v_scale.slot_end(1).unwrap().get().to_bits(),
        v_scale.slot_start(2).unwrap().get().to_bits()
    );
    assert_eq!(r23.x(), v_scale.slot_start(2).unwrap());
    assert!(
        (f64::from(r01.x().get()) + f64::from(r01.width().get()) - f64::from(r23.x().get())).abs()
            < 1e-4
    );
    assert!(
        (f64::from(r23.x().get()) + f64::from(r23.width().get())
            - f64::from(v_plot.right().unwrap().get()))
        .abs()
            < 1e-4
    );
    assert_eq!(r11.x(), v_scale.slot_start(1).unwrap());
    assert_eq!(r01.height(), v_plot.height());

    // Zero contribution to auto-domain.
    assert!(collect_mark_domain_values(&marks).unwrap().is_empty());

    // Horizontal: HorizontalStrip spanning [slot_start(s), slot_end(e)] along Y.
    let hb = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: cats.clone(),
        values: vec![10.0, 20.0, 30.0, 40.0],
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
        x_lim: Some((0.0, 50.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        legend_loc: None,
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let h_out = render_horizontal_bars(&hb, vp, &theme, &shaper).unwrap();
    assert_eq!(h_out.scene.clip_state, ChartClipState::Unclipped);
    let h_plot = h_out.scene.plot_box;
    let h_scale = BandScale::new(
        &cats,
        (h_plot.y(), h_plot.bottom().unwrap()),
        HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let h_clipped = clipped_children_for_plot(&h_out.scene.primitives, h_plot);
    let (ChartPrimitive::Rect { rect: hr01, .. }, ChartPrimitive::Rect { rect: hr23, .. }) =
        (h_clipped[0].clone(), h_clipped[1].clone())
    else {
        panic!("expected horizontal category band rects before series");
    };
    assert_eq!(hr01.y(), h_scale.slot_start(0).unwrap());
    assert_eq!(hr23.y(), h_scale.slot_start(2).unwrap());
    assert_eq!(
        h_scale.slot_end(1).unwrap().get().to_bits(),
        h_scale.slot_start(2).unwrap().get().to_bits()
    );
    assert!(
        (f64::from(hr23.y().get()) + f64::from(hr23.height().get())
            - f64::from(h_plot.bottom().unwrap().get()))
        .abs()
            < 1e-4
    );
    assert_eq!(hr01.width(), h_plot.width());
}

#[test]
fn c05_scenario_5_explicit_limit_clipping_extreme_spans_and_zero_size_dedup() {
    use crate::charts::{BandMark, BandSpan, PointMarkerMark};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(400.0), pt(240.0)).unwrap();

    // 1. Extreme finite [-1e308, 1e308] value band clamps cleanly to full plot_box with zero edge lines.
    let extreme_color = rgb(16, 185, 129);
    let tb_extreme = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["A".to_owned(), "B".to_owned()],
        values: vec![20.0, 40.0],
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
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: -1.0e308,
                end: 1.0e308,
            },
            label: Some("Huge".to_owned()),
            label_placement: None,
            color: Some(extreme_color),
            opacity: Some(0.2),
            edge_style: Some(StrokeStyle::Solid),
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_ext = render_timeline_bars(&tb_extreme, vp, &theme, &shaper).unwrap();
    assert_eq!(out_ext.scene.clip_state, ChartClipState::Clipped);
    let clipped_ext = clipped_children_for_plot(&out_ext.scene.primitives, out_ext.scene.plot_box);
    let ChartPrimitive::Rect { rect: ext_rect, .. } = *clipped_ext[0] else {
        panic!("expected clamped band rect");
    };
    assert_eq!(ext_rect, out_ext.scene.plot_box);
    // Both endpoints were clamped outside [0, 100] -> zero edge lines emitted.
    assert!(!clipped_ext.iter().any(
        |p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == extreme_color)
    ));

    // 2. Partial one-sided clamps (both upper and lower bounds) emit only the un-clamped edge line.
    use crate::charts::LinearScale;
    let partial_color = rgb(37, 99, 235);
    let tb_partial = TimelineBarsInput {
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 60.0,
                end: 150.0,
            },
            label: None,
            label_placement: None,
            color: Some(partial_color),
            opacity: Some(0.2),
            edge_style: Some(StrokeStyle::Dashed),
        })],
        ..tb_extreme.clone()
    };
    let out_part = render_timeline_bars(&tb_partial, vp, &theme, &shaper).unwrap();
    assert_eq!(out_part.scene.clip_state, ChartClipState::Clipped);
    let part_scale = LinearScale::new(
        (0.0, 100.0),
        (
            out_part.scene.plot_box.bottom().unwrap(),
            out_part.scene.plot_box.y(),
        ),
    )
    .unwrap();
    let clipped_part =
        clipped_children_for_plot(&out_part.scene.primitives, out_part.scene.plot_box);
    let upper_edges: Vec<Pt> = clipped_part
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == partial_color => {
                Some(start.y)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        upper_edges,
        vec![part_scale.map(60.0).unwrap()],
        "only start=60 edge should be emitted on upper clamp"
    );

    // Lower-bound partial clamp: `!emit_start && emit_end` emits only end=40 edge line.
    let tb_partial_lo = TimelineBarsInput {
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: -20.0,
                end: 40.0,
            },
            label: None,
            label_placement: None,
            color: Some(partial_color),
            opacity: Some(0.2),
            edge_style: Some(StrokeStyle::Dashed),
        })],
        ..tb_extreme.clone()
    };
    let out_part_lo = render_timeline_bars(&tb_partial_lo, vp, &theme, &shaper).unwrap();
    assert_eq!(out_part_lo.scene.clip_state, ChartClipState::Clipped);
    let part_lo_scale = LinearScale::new(
        (0.0, 100.0),
        (
            out_part_lo.scene.plot_box.bottom().unwrap(),
            out_part_lo.scene.plot_box.y(),
        ),
    )
    .unwrap();
    let clipped_part_lo =
        clipped_children_for_plot(&out_part_lo.scene.primitives, out_part_lo.scene.plot_box);
    let lower_edges: Vec<Pt> = clipped_part_lo
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == partial_color => {
                Some(start.y)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        lower_edges,
        vec![part_lo_scale.map(40.0).unwrap()],
        "only end=40 edge should be emitted on lower clamp"
    );

    // Symmetric horizontal (`xLim`) lower-bound partial band clamp & lower-bound OOB pointMarker.
    let hb_lo_clip = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["A".to_owned(), "B".to_owned()],
        values: vec![20.0, 40.0],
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
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: -20.0,
                    end: 40.0,
                },
                label: None,
                label_placement: None,
                color: Some(partial_color),
                opacity: Some(0.2),
                edge_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: -10.0,
                shape: None,
                label: Some("HiddenHorizontalMarker".to_owned()),
                label_placement: None,
                color: Some(rgb(220, 38, 38)),
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let hb_lo_out = render_horizontal_bars(&hb_lo_clip, vp, &theme, &shaper).unwrap();
    assert_eq!(hb_lo_out.scene.clip_state, ChartClipState::Clipped);
    let hb_scale = LinearScale::new(
        (0.0, 100.0),
        (
            hb_lo_out.scene.plot_box.x(),
            hb_lo_out.scene.plot_box.right().unwrap(),
        ),
    )
    .unwrap();
    let hb_clipped =
        clipped_children_for_plot(&hb_lo_out.scene.primitives, hb_lo_out.scene.plot_box);
    let hb_edges: Vec<Pt> = hb_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == partial_color => {
                Some(start.x)
            }
            _ => None,
        })
        .collect();
    assert_eq!(hb_edges, vec![hb_scale.map(40.0).unwrap()]);
    assert!(!hb_clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Polygon { fill, .. } if *fill == Some(rgb(220, 38, 38))
    )));
    assert!(!hb_lo_out.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "HiddenHorizontalMarker"
    )));

    // 3. Wholly out-of-range & boundary-touching bands + out-of-range pointMarker omit primitives & labels.
    let oob_color = rgb(220, 38, 38);
    for bad_band in [
        BandSpan::Value {
            start: -50.0,
            end: -10.0,
        },
        BandSpan::Value {
            start: -50.0,
            end: 0.0,
        },
        BandSpan::Value {
            start: 100.0,
            end: 140.0,
        },
        BandSpan::Value {
            start: 120.0,
            end: 160.0,
        },
    ] {
        let tb_oob = TimelineBarsInput {
            marks: vec![ChartMark::Band(BandMark {
                span: bad_band,
                label: Some("HiddenBand".to_owned()),
                label_placement: None,
                color: Some(oob_color),
                opacity: Some(0.3),
                edge_style: Some(StrokeStyle::Solid),
            })],
            ..tb_extreme.clone()
        };
        let out_oob = render_timeline_bars(&tb_oob, vp, &theme, &shaper).unwrap();
        assert_eq!(out_oob.scene.clip_state, ChartClipState::Clipped);
        let clipped_oob =
            clipped_children_for_plot(&out_oob.scene.primitives, out_oob.scene.plot_box);
        assert!(!clipped_oob.iter().any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill: Some(c), .. } if c.r == 220 && c.g == 38 && c.b == 38
        )));
        assert!(!clipped_oob.iter().any(
            |p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == oob_color)
        ));
        assert!(
            !out_oob
                .scene
                .iter_leaves()
                .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "HiddenBand"))
        );
    }

    for oob_val in [-10.0, 150.0] {
        let tb_pm_oob = TimelineBarsInput {
            marks: vec![ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: oob_val,
                shape: None,
                label: Some("HiddenMarker".to_owned()),
                label_placement: None,
                color: Some(oob_color),
            })],
            ..tb_extreme.clone()
        };
        let out_pm_oob = render_timeline_bars(&tb_pm_oob, vp, &theme, &shaper).unwrap();
        assert_eq!(out_pm_oob.scene.clip_state, ChartClipState::Clipped);
        let clipped_pm_oob =
            clipped_children_for_plot(&out_pm_oob.scene.primitives, out_pm_oob.scene.plot_box);
        assert!(!clipped_pm_oob.iter().any(
            |p| matches!(p, ChartPrimitive::Polygon { fill, .. } if *fill == Some(oob_color))
        ));
        assert!(
            !out_pm_oob
                .scene
                .iter_leaves()
                .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "HiddenMarker"))
        );
    }

    // 4. Quantized zero-size value band omits fill Rect and deduplicates coincident edge Lines to 1.
    let tiny_color = rgb(147, 51, 234);
    let tb_tiny = TimelineBarsInput {
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 50.0,
                end: 50.0 + 1.0e-12,
            },
            label: None,
            label_placement: None,
            color: Some(tiny_color),
            opacity: Some(0.5),
            edge_style: Some(StrokeStyle::Solid),
        })],
        ..tb_extreme
    };
    let out_tiny = render_timeline_bars(&tb_tiny, vp, &theme, &shaper).unwrap();
    assert_eq!(out_tiny.scene.clip_state, ChartClipState::Unclipped);
    let clipped_tiny =
        clipped_children_for_plot(&out_tiny.scene.primitives, out_tiny.scene.plot_box);
    assert!(
        !clipped_tiny.iter().any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill: Some(c), .. } if c.r == 147 && c.g == 51 && c.b == 234
        )),
        "zero-size quantized band must skip fill Rect"
    );
    let tiny_edges = clipped_tiny
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == tiny_color))
        .count();
    assert_eq!(
        tiny_edges, 1,
        "coincident quantized band edges must deduplicate to a single Line"
    );
}

#[test]
fn polish_scenario_8_invisible_band_suppresses_inline_label() {
    use crate::charts::{BandMark, BandSpan};
    use crate::spec::Rgba;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(400.0), pt(220.0)).unwrap();
    let clear_blue = Rgba {
        r: 12,
        g: 95,
        b: 160,
        a: 0,
    };

    let render_with_band = |band: BandMark, y_lim: Option<(f64, f64)>| {
        let input = TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
            values: vec![20.0, 50.0, 80.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim,
            value_label_mode: crate::charts::ValueLabelMode::None,
            value_labels: None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![ChartMark::Band(band)],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        };
        render_timeline_bars(&input, vp, &theme, &shaper).unwrap()
    };
    let has_label = |out: &crate::charts::ChartOutput, text: &str| {
        out.scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == text))
    };

    // opacity == 0.0, edge_style == None -> suppressed.
    let ghost = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 30.0,
                end: 60.0,
            },
            label: Some("Ghost Band".to_owned()),
            label_placement: None,
            color: None,
            opacity: Some(0.0),
            edge_style: None,
        },
        None,
    );
    assert!(
        !has_label(&ghost, "Ghost Band"),
        "invisible opacity=0 edgeless band must suppress its inline label"
    );

    // Positive control: opacity == 0.0 with visible in-domain edge_style -> emitted (`emitted_edge`).
    let edged_zero_fill = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 30.0,
                end: 60.0,
            },
            label: Some("Edged Zero Fill".to_owned()),
            label_placement: None,
            color: None,
            opacity: Some(0.0),
            edge_style: Some(StrokeStyle::Solid),
        },
        None,
    );
    assert!(
        has_label(&edged_zero_fill, "Edged Zero Fill"),
        "opacity=0 band with visible boundary edges must emit its inline label"
    );

    // opacity == 0.0, edge_style == Some(Solid), both endpoints clamped outside y_lim -> suppressed.
    let clamped_edged = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 10.0,
                end: 120.0,
            },
            label: Some("Clamped Edged".to_owned()),
            label_placement: None,
            color: None,
            opacity: Some(0.0),
            edge_style: Some(StrokeStyle::Solid),
        },
        Some((20.0, 80.0)),
    );
    assert!(
        !has_label(&clamped_edged, "Clamped Edged"),
        "opacity=0 band whose edges are both clamped outside y_lim must suppress its inline label"
    );

    // Quantized zero-height edgeless band -> suppressed.
    let zero_height = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 50.0,
                end: 50.0 + 1e-12,
            },
            label: Some("Zero Height".to_owned()),
            label_placement: None,
            color: None,
            opacity: Some(0.25),
            edge_style: None,
        },
        Some((0.0, 100.0)),
    );
    assert!(
        !has_label(&zero_height, "Zero Height"),
        "quantized zero-height edgeless band must suppress its inline label"
    );

    // Transparent base color (#RRGGBB00) edgeless -> suppressed.
    let clear_edgeless = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 30.0,
                end: 60.0,
            },
            label: Some("Clear Edgeless".to_owned()),
            label_placement: None,
            color: Some(clear_blue),
            opacity: Some(0.5),
            edge_style: None,
        },
        None,
    );
    assert!(
        !has_label(&clear_edgeless, "Clear Edgeless"),
        "transparent base color edgeless band must suppress its inline label"
    );

    // Transparent base color (#RRGGBB00) with edge_style -> omits edges and suppresses inline label.
    let clear_edged = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 30.0,
                end: 60.0,
            },
            label: Some("Clear Edged".to_owned()),
            label_placement: None,
            color: Some(clear_blue),
            opacity: Some(0.5),
            edge_style: Some(StrokeStyle::Solid),
        },
        None,
    );
    assert!(
        !has_label(&clear_edged, "Clear Edged"),
        "transparent base color edged band must suppress its inline label"
    );
    let clear_clipped =
        clipped_children_for_plot(&clear_edged.scene.primitives, clear_edged.scene.plot_box);
    assert!(
        !clear_clipped.iter().any(
            |p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == clear_blue)
        ),
        "transparent base color edged band must omit alpha=0 edge lines"
    );
}

#[test]
fn scenario_7_deferred_band_edge_gap_breaking_and_z_order() {
    use crate::charts::{
        BandMark, BandSpan, HorizontalBarsInput, PointMarkerMark, render_horizontal_bars,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();
    let edge_color = rgb(16, 120, 90);
    let edge_color_2 = rgb(180, 60, 20);

    // 1. Vertical timelineBars: compute exact value passing through slot 1's bar value label ("50").
    let base_tb = TimelineBarsInput {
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let base_out = render_timeline_bars(&base_tb, vp, &theme, &shaper).unwrap();
    let clip_idx = base_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let lbl_50 = ChartPrimitive::iter_leaves(&base_out.scene.primitives[clip_idx + 1..])
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "50" => Some(t),
            _ => None,
        })
        .expect("expected label 50");
    let pb = base_out.scene.plot_box;
    let lbl_mid_y = f64::from(lbl_50.position.y.get()) - 2.5;
    let hit_val =
        100.0 * (f64::from(pb.bottom().unwrap().get()) - lbl_mid_y) / f64::from(pb.height().get());

    for style in [StrokeStyle::Dotted, StrokeStyle::Dashed, StrokeStyle::Solid] {
        let tb = TimelineBarsInput {
            marks: vec![
                ChartMark::Band(BandMark {
                    span: BandSpan::Value {
                        start: hit_val - 20.0,
                        end: hit_val,
                    },
                    label: Some("Zone A".to_owned()),
                    label_placement: None,
                    color: Some(edge_color),
                    opacity: Some(0.15),
                    edge_style: Some(style),
                }),
                ChartMark::Band(BandMark {
                    span: BandSpan::Value {
                        start: 75.0,
                        end: 90.0,
                    },
                    label: None,
                    label_placement: None,
                    color: Some(edge_color_2),
                    opacity: Some(0.15),
                    edge_style: Some(StrokeStyle::Solid),
                }),
            ],
            ..base_tb.clone()
        };
        let out = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);

        // Top edge of band 0 at `hit_val` must split around "50" (>= 2 Line segments at that y).
        let hit_y_pt = clipped
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Line { start, stroke, .. }
                    if stroke.color == edge_color
                        && (f64::from(start.y.get()) - lbl_mid_y).abs() < 1.0 =>
                {
                    Some(start.y)
                }
                _ => None,
            })
            .next()
            .expect("expected band 0 top edge near hit_val");
        let split_count = clipped
            .iter()
            .filter(|p| {
                matches!(
                    p,
                    ChartPrimitive::Line { start, stroke, .. }
                        if stroke.color == edge_color && start.y == hit_y_pt
                )
            })
            .count();
        assert!(
            split_count >= 2,
            "band edge ({style:?}) crossing primary bar label must split into >= 2 segments (got {split_count})"
        );

        // Exact z-order: [fill_0, edges_0..., fill_1, edges_1..., bar rects...].
        let fill_0_idx = clipped
            .iter()
            .position(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if c.r == 16 && c.g == 120 && c.b == 90))
            .unwrap();
        let fill_1_idx = clipped
            .iter()
            .position(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if c.r == 180 && c.g == 60 && c.b == 20))
            .unwrap();
        let first_bar_idx = clipped
            .iter()
            .position(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if *c == theme.actual_color))
            .unwrap();
        assert_eq!(fill_0_idx, 0);
        assert!(fill_0_idx < fill_1_idx && fill_1_idx < first_bar_idx);
        for (idx, prim) in clipped.iter().enumerate() {
            if let ChartPrimitive::Line { stroke, .. } = prim {
                if stroke.color == edge_color {
                    assert!(
                        idx > fill_0_idx && idx < fill_1_idx,
                        "band 0 edge at {idx} must lie strictly between fill_0 ({fill_0_idx}) and fill_1 ({fill_1_idx})"
                    );
                } else if stroke.color == edge_color_2 {
                    assert!(
                        idx > fill_1_idx && idx < first_bar_idx,
                        "band 1 edge at {idx} must lie strictly between fill_1 ({fill_1_idx}) and first bar ({first_bar_idx})"
                    );
                }
            }
        }
    }

    // 2. Band edge skips its own inline label (even when descender + backdrop enters stroke break
    //    band) while breaking around another mark's inline label.
    let probe_pm = TimelineBarsInput {
        values: vec![20.0, 20.0, 60.0],
        value_label_mode: crate::charts::ValueLabelMode::None,
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 1,
            value: 35.0,
            shape: None,
            label: Some("OtherMark".to_owned()),
            label_placement: None,
            color: Some(edge_color_2),
        })],
        ..base_tb.clone()
    };
    let probe_pm_out = render_timeline_bars(&probe_pm, vp, &theme, &shaper).unwrap();
    let probe_ci = probe_pm_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let other_lbl = ChartPrimitive::iter_leaves(&probe_pm_out.scene.primitives[probe_ci + 1..])
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "OtherMark" => Some(t),
            _ => None,
        })
        .expect("expected OtherMark label");
    let other_mid_y = f64::from(other_lbl.position.y.get()) - 2.5;
    let probe_pb = probe_pm_out.scene.plot_box;
    let other_hit_val = 100.0 * (f64::from(probe_pb.bottom().unwrap().get()) - other_mid_y)
        / f64::from(probe_pb.height().get());

    let thin_band = TimelineBarsInput {
        values: vec![80.0, 20.0, 80.0],
        value_label_mode: crate::charts::ValueLabelMode::None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: other_hit_val - 2.0,
                    end: other_hit_val,
                },
                label: Some("OwnLabel pgyq".to_owned()),
                label_placement: None,
                color: Some(edge_color),
                opacity: Some(0.15),
                edge_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 35.0,
                shape: None,
                label: Some("OtherMark".to_owned()),
                label_placement: None,
                color: Some(edge_color_2),
            }),
        ],
        ..base_tb.clone()
    };
    let out_thin = render_timeline_bars(&thin_band, vp, &theme, &shaper).unwrap();
    assert!(
        out_thin.diagnostics.is_empty(),
        "{:?}",
        out_thin.diagnostics
    );
    let thin_ci = out_thin
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let thin_unclipped: Vec<_> =
        ChartPrimitive::iter_leaves(&out_thin.scene.primitives[thin_ci + 1..]).collect();
    let own_text_idx = thin_unclipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "OwnLabel pgyq"))
        .expect("expected OwnLabel pgyq text");
    // Confirm OwnLabel pgyq was backed with a calloutFill pill over bar 2 whose bottom enters the
    // stroke break band (`0.5 * 0.75 + 0.5 = 0.875pt`), making own_label_idx skipping falsifiable.
    let ChartPrimitive::Rect {
        rect: own_pill,
        fill: Some(pill_fill),
        ..
    } = thin_unclipped[own_text_idx - 1]
    else {
        panic!("expected OwnLabel pgyq backdrop pill before text");
    };
    assert_eq!(*pill_fill, theme.callout_fill);
    let thin_clipped =
        clipped_children_for_plot(&out_thin.scene.primitives, out_thin.scene.plot_box);
    let thin_pb = out_thin.scene.plot_box;
    let top_edge_y = thin_clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. }
                if stroke.color == edge_color
                    && (f64::from(start.y.get()) - other_mid_y).abs() < 1.0 =>
            {
                Some(f64::from(start.y.get()))
            }
            _ => None,
        })
        .expect("expected top band edge");
    let own_pill_bottom = f64::from(own_pill.bottom().unwrap().get());
    assert!(
        (top_edge_y - own_pill_bottom) <= 0.5 * 0.75 + 0.5,
        "OwnLabel pgyq pill bottom ({own_pill_bottom}) must enter top band edge break band at {top_edge_y}"
    );
    let top_edge_segs: Vec<(f32, f32)> = thin_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == edge_color
                    && (f64::from(start.y.get()) - other_mid_y).abs() < 1.0 =>
            {
                Some((start.x.get(), end.x.get()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        top_edge_segs.len(),
        2,
        "band edge must split around OtherMark (2 segments) and NOT around OwnLabel pgyq (got {top_edge_segs:?})"
    );
    // Rightmost segment reaches all the way to plot_box.right (unbroken under OwnLabel pgyq).
    let last_end = top_edge_segs.last().expect("two segments").1;
    assert!(
        (last_end - thin_pb.right().unwrap().get()).abs() < 0.1,
        "band edge must stay unbroken at right edge under own inline label: last_end={last_end}, plot_right={}",
        thin_pb.right().unwrap().get()
    );
    // Unoccluded band parity: start edge emitted before end edge (single Line each).
    let unocc = TimelineBarsInput {
        value_label_mode: crate::charts::ValueLabelMode::None,
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 30.0,
                end: 70.0,
            },
            label: None,
            label_placement: None,
            color: Some(edge_color),
            opacity: Some(0.15),
            edge_style: Some(StrokeStyle::Dashed),
        })],
        ..base_tb
    };
    let out_unocc = render_timeline_bars(&unocc, vp, &theme, &shaper).unwrap();
    let unocc_clipped =
        clipped_children_for_plot(&out_unocc.scene.primitives, out_unocc.scene.plot_box);
    let edge_ys: Vec<f32> = unocc_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == edge_color => {
                Some(start.y.get())
            }
            _ => None,
        })
        .collect();
    assert_eq!(edge_ys.len(), 2);
    // On vertical chart, start=30 has larger y than end=70; start edge precedes end edge.
    assert!(edge_ys[0] > edge_ys[1]);

    // 3. Horizontal chart: vertical value-band edge splits around horizontal bar value label ("50").
    let hb_base = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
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
        value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let hb_base_out = render_horizontal_bars(&hb_base, vp, &theme, &shaper).unwrap();
    let hci = hb_base_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let h_lbl_50 = ChartPrimitive::iter_leaves(&hb_base_out.scene.primitives[hci + 1..])
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "50" => Some(t),
            _ => None,
        })
        .expect("expected horizontal label 50");
    let hpb = hb_base_out.scene.plot_box;
    let h_mid_x = f64::from(h_lbl_50.position.x.get()) + 4.0;
    let h_hit_val = 100.0 * (h_mid_x - f64::from(hpb.x().get())) / f64::from(hpb.width().get());
    let hb = HorizontalBarsInput {
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: h_hit_val,
                end: h_hit_val + 20.0,
            },
            label: None,
            label_placement: None,
            color: Some(edge_color),
            opacity: Some(0.15),
            edge_style: Some(StrokeStyle::Dotted),
        })],
        ..hb_base
    };
    let hb_out = render_horizontal_bars(&hb, vp, &theme, &shaper).unwrap();
    assert!(hb_out.diagnostics.is_empty(), "{:?}", hb_out.diagnostics);
    let hb_clipped = clipped_children_for_plot(&hb_out.scene.primitives, hb_out.scene.plot_box);
    let h_split = hb_clipped
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, stroke, .. }
                    if stroke.color == edge_color
                        && (f64::from(start.x.get()) - h_mid_x).abs() < 1.0
            )
        })
        .count();
    assert!(
        h_split >= 2,
        "horizontal chart band edge crossing bar label must split into >= 2 vertical segments (got {h_split})"
    );
}
