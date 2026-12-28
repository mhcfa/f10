use std::num::NonZeroUsize;

use super::{
    RecordingMeasurer, bundled_latin_fonts, extract_clipped_bar_rects, iter_unclipped_leaves,
    measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::marks::Aabb;
use crate::charts::{
    BandMark, BandScale, BandSpan, BarColorMode, BarStyle, CalloutMark, CartesianFrameSpec,
    ChartClipState, ChartError, ChartLegendLoc, ChartMark, ChartOrientation, ChartPrimitive,
    ChartRenderSpec, ChartTextAnchor, ChartTextBaseline, ChartViewport, GrowthArrowMark,
    HORIZONTAL_BARS_BAND_PADDING, HorizontalBarsInput, LinearScale, ReferenceLineMark,
    ValueDomainMode, ValueLabelMode, XAxisPosition, render_chart, render_horizontal_bars,
    solve_plot_box,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::Pt;
use crate::text::{FontMeasurer, TextMeasureStyle, TextShaper};

fn base_horizontal_bars(categories: &[&str], values: Vec<f64>) -> HorizontalBarsInput {
    HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: categories.iter().map(|s| (*s).to_owned()).collect(),
        values,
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
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    }
}

#[test]
fn c03_scenario_4_horizontal_bars_geometry_highlight_colors_and_explicit_legends() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. Without highlightIndex: all bars use theme.actual_color; no legend when labels absent.
    let plain = base_horizontal_bars(&["North", "South", "East"], vec![90.0, 60.0, 30.0]);
    let wrapped = ChartRenderSpec::HorizontalBars(plain.clone());
    assert_eq!(wrapped.preset_name(), "horizontalBars");
    let out_plain = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
    let out_plain_b = render_horizontal_bars(&plain, vp, &theme, &shaper).unwrap();
    assert_eq!(out_plain, out_plain_b, "determinism & dispatch parity");
    assert!(out_plain.diagnostics.is_empty());

    let plot = out_plain.scene.plot_box;
    let band = BandScale::new(
        &plain.categories,
        (plot.y(), plot.bottom().unwrap()),
        HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let bars = extract_clipped_bar_rects(&out_plain.scene.primitives, plot);
    assert_eq!(bars.len(), 3);
    for (idx, (rect, fill)) in bars.iter().enumerate() {
        assert_eq!(*fill, Some(theme.actual_color));
        assert_eq!(rect.y(), band.start(idx).unwrap());
        assert_eq!(rect.height(), band.band_width());
    }
    assert!(bars[0].0.y() < bars[1].0.y() && bars[1].0.y() < bars[2].0.y());

    // Value labels render uniformly at weight 500, tnum = true, CapCenter baseline, Start anchor.
    let val_labels: Vec<_> = out_plain
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::Start && t.tnum => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(val_labels.len(), 3);
    for (idx, lbl) in val_labels.iter().enumerate() {
        assert_eq!(lbl.weight, 500);
        assert!(lbl.tnum);
        assert_eq!(lbl.baseline, ChartTextBaseline::CapCenter);
        assert_eq!(lbl.color, theme.label_color);
        assert_eq!(lbl.position.y, band.center(idx).unwrap());
    }

    // 2. With highlightIndex = Some(1): default colors actual_color (highlighted) + muted_bar_color (others).
    let mut highlighted = plain.clone();
    highlighted.highlight_index = Some(1);
    highlighted.bar_label = Some("Peer Median".to_owned());
    highlighted.highlight_label = Some("Subject".to_owned());
    let out_hl = render_horizontal_bars(&highlighted, vp, &theme, &shaper).unwrap();
    assert!(out_hl.diagnostics.is_empty());
    let hl_bars = extract_clipped_bar_rects(&out_hl.scene.primitives, out_hl.scene.plot_box);
    assert_eq!(hl_bars[0].1, Some(theme.muted_bar_color));
    assert_eq!(hl_bars[1].1, Some(theme.actual_color));
    assert_eq!(hl_bars[2].1, Some(theme.muted_bar_color));

    // Legend emits in [highlightLabel, barLabel] order, defaulting to Top (y < plot_box.y).
    let legend_texts: Vec<_> = out_hl
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Subject" || t.content == "Peer Median" => {
                Some(t)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        legend_texts
            .iter()
            .map(|t| t.content.as_str())
            .collect::<Vec<_>>(),
        vec!["Subject", "Peer Median"]
    );
    assert!(legend_texts[0].position.y < out_hl.scene.plot_box.y());
    // Legend swatches use [actual_color, muted_bar_color] with radius = 1pt (Box).
    let swatch_fills: Vec<_> = iter_unclipped_leaves(&out_hl.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                fill,
                radius,
                stroke,
                ..
            } if stroke.is_none() && (f64::from(radius.get()) - 1.0).abs() < 1e-3 => *fill,
            _ => None,
        })
        .collect();
    assert_eq!(
        swatch_fills,
        vec![theme.actual_color, theme.muted_bar_color]
    );

    // Value label weight remains uniformly 500 even on highlighted bar.
    let hl_val_lbl = out_hl
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "60" && t.anchor == ChartTextAnchor::Start => {
                Some(t)
            }
            _ => None,
        })
        .expect("expected 60 value label");
    assert_eq!(hl_val_lbl.weight, 600);

    // 3. Custom barColor / highlightColor override defaults.
    let custom_bar = rgb(120, 130, 140);
    let custom_hl = rgb(220, 38, 38);
    let mut custom = highlighted.clone();
    custom.bar_color = Some(custom_bar);
    custom.highlight_color = Some(custom_hl);
    let out_custom = render_horizontal_bars(&custom, vp, &theme, &shaper).unwrap();
    let custom_bars =
        extract_clipped_bar_rects(&out_custom.scene.primitives, out_custom.scene.plot_box);
    assert_eq!(custom_bars[0].1, Some(custom_bar));
    assert_eq!(custom_bars[1].1, Some(custom_hl));
    assert_eq!(custom_bars[2].1, Some(custom_bar));

    // 4. highlightLabel WITHOUT highlightIndex is ignored in legend (even with unmapped CJK glyph),
    //    while barLabel uses barColor ?? actual_color.
    let mut no_hl_labels = plain.clone();
    no_hl_labels.highlight_label = Some("隐藏图例".to_owned());
    no_hl_labels.bar_label = Some("All Bars".to_owned());
    let out_no_hl = render_horizontal_bars(&no_hl_labels, vp, &theme, &shaper).unwrap();
    assert!(
        out_no_hl.diagnostics.is_empty(),
        "{:?}",
        out_no_hl.diagnostics
    );
    assert!(
        !out_no_hl
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "隐藏图例"))
    );
    let no_hl_swatches: Vec<_> = iter_unclipped_leaves(&out_no_hl.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect { fill, radius, .. }
                if (f64::from(radius.get()) - 1.0).abs() < 1e-3 =>
            {
                *fill
            }
            _ => None,
        })
        .collect();
    assert_eq!(no_hl_swatches, vec![theme.actual_color]);

    // 5. Single category with highlightIndex = Some(0) and both labels emits BOTH legend entries.
    let mut single = base_horizontal_bars(&["Solo"], vec![42.0]);
    single.highlight_index = Some(0);
    single.highlight_label = Some("Solo Focus".to_owned());
    single.bar_label = Some("Peers".to_owned());
    let out_single = render_horizontal_bars(&single, vp, &theme, &shaper).unwrap();
    let single_legends: Vec<_> = out_single
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Solo Focus" || t.content == "Peers" => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(single_legends, vec!["Solo Focus", "Peers"]);

    // 6. Explicit legendLoc: None suppresses legend even when labels are provided.
    let mut hidden_legend = highlighted;
    hidden_legend.legend_loc = Some(ChartLegendLoc::None);
    let out_hidden = render_horizontal_bars(&hidden_legend, vp, &theme, &shaper).unwrap();
    assert!(
        !out_hidden
            .scene.iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Subject" || t.content == "Peer Median"))
    );
    assert_eq!(out_hidden.scene.plot_box.y(), out_plain.scene.plot_box.y());
}

#[test]
fn c03_scenario_5_horizontal_bars_font_measurer_pads_no_headroom_negatives_and_zeros() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(240.0)).unwrap();
    let families = ["Instrument Sans"];

    // 1. Positive-only [100, 40] with wide formatted label: domain stays tight [0, 100] (no 12% jump to 120),
    //    left_pad == 0pt, right_pad == label_gap + max_label_w, each value label measured once with tnum=true.
    let mut pos = base_horizontal_bars(&["Enterprise", "SMB"], vec![100.0, 40.0]);
    pos.value_fmt = Some(ValueFormatSpec::parse("${:,.1f}M USD").unwrap());
    let recorder = RecordingMeasurer::new(&shaper);
    let out_pos = render_horizontal_bars(&pos, vp, &theme, &recorder).unwrap();
    assert!(out_pos.diagnostics.is_empty(), "{:?}", out_pos.diagnostics);

    let tick_100 = out_pos.scene.iter_leaves().any(|p| {
        matches!(
            p,
            ChartPrimitive::Text(t) if t.content == "$100.0M USD" && t.anchor == ChartTextAnchor::Middle
        )
    });
    let tick_120 = out_pos.scene.iter_leaves().any(|p| {
        matches!(
            p,
            ChartPrimitive::Text(t) if t.content == "$120.0M USD" && t.anchor == ChartTextAnchor::Middle
        )
    });
    assert!(tick_100, "expected tight upper tick $100.0M USD");
    assert!(!tick_120, "must NOT add 12% X-domain headroom");

    // Verify "$40.0M USD" (not on axis ticks [0, 20, 40, 60, 80, 100]? Wait: 40 is on ticks, so test 43.0 for exact 1x query!).
    let mut pos_unique = base_horizontal_bars(&["Enterprise", "SMB"], vec![100.0, 43.0]);
    pos_unique.value_fmt = Some(ValueFormatSpec::parse("${:,.1f}M USD").unwrap());
    let rec_unique = RecordingMeasurer::new(&shaper);
    let out_unique = render_horizontal_bars(&pos_unique, vp, &theme, &rec_unique).unwrap();
    assert!(out_unique.diagnostics.is_empty());
    let queries_43: Vec<_> = rec_unique
        .queries
        .borrow()
        .iter()
        .filter(|(txt, _)| txt == "$43.0M USD")
        .cloned()
        .collect();
    assert_eq!(
        queries_43,
        vec![("$43.0M USD".to_owned(), true)],
        "value label must be measured strictly once with tnum=true"
    );

    let val_style = TextMeasureStyle {
        families: &families,
        size: theme.typography.regular.value_size,
        weight: 500,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let expected_right_pad = Pt::non_negative(
        "rp",
        3.5 + shaper.measure_text("$100.0M USD", &val_style).width.get(),
    )
    .unwrap();
    let expected_frame = solve_plot_box(
        &CartesianFrameSpec {
            orientation: ChartOrientation::Horizontal,
            categories: pos.categories.clone(),
            domain_values: pos.values.clone(),
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::ZeroAnchored,
            explicit_lim: None,
            band_padding: HORIZONTAL_BARS_BAND_PADDING,
            axis_label: None,
            value_fmt: pos.value_fmt.clone(),
            secondary_axis: None,
            forecast_start: None,
            forecast_tick_color: None,
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: expected_right_pad,
            left_pad: Pt::ZERO,
            chrome: crate::charts::CartesianChrome::default(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out_pos.scene.plot_box, expected_frame.plot_box);

    // showValues: false sets both left_pad and right_pad to 0pt, expanding plot width.
    let mut pos_hidden = pos.clone();
    pos_hidden.value_label_mode = crate::charts::ValueLabelMode::None;
    let out_hidden = render_horizontal_bars(&pos_hidden, vp, &theme, &shaper).unwrap();
    assert!(out_hidden.scene.plot_box.width() > out_pos.scene.plot_box.width());
    assert_eq!(out_hidden.scene.plot_box.x(), out_pos.scene.plot_box.x());

    // 2. Diverging [-40, 100]: negative label stays strictly right of Y category labels (zero collision).
    let mut div = base_horizontal_bars(&["Contraction", "Expansion"], vec![-40.0, 100.0]);
    div.value_fmt = Some(ValueFormatSpec::parse("${:,.1f}M").unwrap());
    let out_div = render_horizontal_bars(&div, vp, &theme, &shaper).unwrap();
    assert!(out_div.diagnostics.is_empty(), "{:?}", out_div.diagnostics);
    let neg_lbl = out_div
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "-$40.0M" && t.anchor == ChartTextAnchor::End =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected -$40.0M left-side label");
    let cat_lbl = out_div
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Contraction" => Some(t),
            _ => None,
        })
        .expect("expected Contraction category label");
    let neg_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        neg_lbl,
    ));
    let cat_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        cat_lbl,
    ));
    assert!(
        cat_aabb.right + 5.9 < neg_aabb.left,
        "negative value label ({neg_aabb:?}) must clear category label ({cat_aabb:?}) by tick_gap"
    );

    // 3. All-negative [-40, -10]: left_pad > 0, right_pad == 0pt.
    let mut all_neg = base_horizontal_bars(&["Loss A", "Loss B"], vec![-40.0, -10.0]);
    all_neg.value_fmt = Some(ValueFormatSpec::parse("${:,.1f}M USD").unwrap());
    let out_neg = render_horizontal_bars(&all_neg, vp, &theme, &shaper).unwrap();
    assert!(out_neg.diagnostics.is_empty(), "{:?}", out_neg.diagnostics);
    let expected_neg_left = Pt::non_negative(
        "lp",
        3.5 + shaper.measure_text("-$40.0M USD", &val_style).width.get(),
    )
    .unwrap();
    let expected_neg_frame = solve_plot_box(
        &CartesianFrameSpec {
            orientation: ChartOrientation::Horizontal,
            categories: all_neg.categories.clone(),
            domain_values: all_neg.values.clone(),
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::ZeroAnchored,
            explicit_lim: None,
            band_padding: HORIZONTAL_BARS_BAND_PADDING,
            axis_label: None,
            value_fmt: all_neg.value_fmt.clone(),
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
            left_pad: expected_neg_left,
            chrome: crate::charts::CartesianChrome::default(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out_neg.scene.plot_box, expected_neg_frame.plot_box);

    // 4. All-zero [0, -0.0] and sub-f32 zero-width bars omit Rect primitives while emitting direct labels.
    let zeros = base_horizontal_bars(&["Z1", "Z2"], vec![0.0, -0.0]);
    let out_zeros = render_horizontal_bars(&zeros, vp, &theme, &shaper).unwrap();
    assert!(out_zeros.diagnostics.is_empty());
    assert!(
        extract_clipped_bar_rects(&out_zeros.scene.primitives, out_zeros.scene.plot_box).is_empty()
    );
    let zero_labels: Vec<_> = out_zeros
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "0" && t.anchor == ChartTextAnchor::Start => {
                Some(t)
            }
            _ => None,
        })
        .collect();
    assert_eq!(zero_labels.len(), 2);

    let sub_f32 = base_horizontal_bars(&["Big", "Tiny"], vec![100.0, 1.0e-18]);
    let out_sub = render_horizontal_bars(&sub_f32, vp, &theme, &shaper).unwrap();
    assert_eq!(
        extract_clipped_bar_rects(&out_sub.scene.primitives, out_sub.scene.plot_box).len(),
        1,
        "sub-f32 zero-width bar must be omitted"
    );
    assert_eq!(
        out_sub
            .scene.iter_leaves()
            .filter(|p| matches!(p, ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::Start && t.tnum))
            .count(),
        2
    );

    // 5. Narrow viewport (< narrowWidth = 300pt) drops max_ticks from 6 to 5.
    let narrow_vp = ChartViewport::new(pt(280.0), pt(220.0)).unwrap();
    let narrow_in = base_horizontal_bars(&["A", "B"], vec![100.0, 40.0]);
    let out_narrow = render_horizontal_bars(&narrow_in, narrow_vp, &theme, &shaper).unwrap();
    let tick_count = out_narrow
        .scene.iter_leaves()
        .filter(|p| matches!(p, ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::Middle && t.tnum))
        .count();
    assert!(
        tick_count <= 5,
        "narrow horizontal chart must use max_ticks=5, got {tick_count}"
    );
}

#[test]
fn c03_scenario_7_horizontal_bars_xlim_clipping_too_small_glyph_parity_and_errors() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. Exact boundary values stay Unclipped.
    let mut exact = base_horizontal_bars(&["Low", "High"], vec![0.0, 100.0]);
    exact.x_lim = Some((0.0, 100.0));
    exact.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 100.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    let out_exact = render_horizontal_bars(&exact, vp, &theme, &shaper).unwrap();
    assert_eq!(out_exact.scene.clip_state, ChartClipState::Unclipped);

    // 1b. Isolated 0.0-baseline-only clipping: every bar value lies strictly inside x_lim and marks
    //     is empty, so `val < d_min || val > d_max` cannot mask the baseline check.
    let mut pos_baseline_only = base_horizontal_bars(&["A", "B"], vec![40.0, 80.0]);
    pos_baseline_only.x_lim = Some((20.0, 100.0));
    let out_pos_base = render_horizontal_bars(&pos_baseline_only, vp, &theme, &shaper).unwrap();
    assert!(
        out_pos_base.diagnostics.is_empty(),
        "{:?}",
        out_pos_base.diagnostics
    );
    assert_eq!(out_pos_base.scene.clip_state, ChartClipState::Clipped);

    let mut neg_baseline_only = base_horizontal_bars(&["A", "B"], vec![-80.0, -40.0]);
    neg_baseline_only.x_lim = Some((-100.0, -20.0));
    let out_neg_base = render_horizontal_bars(&neg_baseline_only, vp, &theme, &shaper).unwrap();
    assert!(
        out_neg_base.diagnostics.is_empty(),
        "{:?}",
        out_neg_base.diagnostics
    );
    assert_eq!(out_neg_base.scene.clip_state, ChartClipState::Clipped);

    // 2. Positive-shifted xLim (20, 100) clips 0.0 baseline, omits wholly out-of-range bar (10.0),
    //    clamps bar 150.0 symmetrically to [plot_left - clip_pad, plot_right + clip_pad],
    //    and places clamped label for 10.0 cleanly inside left_pad without collision.
    let mut shifted = base_horizontal_bars(&["Below", "Inside", "Above"], vec![10.0, 60.0, 150.0]);
    shifted.x_lim = Some((20.0, 100.0));
    let out_shifted = render_horizontal_bars(&shifted, vp, &theme, &shaper).unwrap();
    assert!(
        out_shifted.diagnostics.is_empty(),
        "{:?}",
        out_shifted.diagnostics
    );
    assert_eq!(out_shifted.scene.clip_state, ChartClipState::Clipped);

    let plot = out_shifted.scene.plot_box;
    let plot_left = f64::from(plot.x().get());
    let plot_right = plot_left + f64::from(plot.width().get());
    let clip_pad = f64::from(plot.width().get()).min(1.0);
    let bars = extract_clipped_bar_rects(&out_shifted.scene.primitives, plot);
    assert_eq!(
        bars.len(),
        2,
        "wholly out-of-range bar 10.0 must be omitted"
    );
    let scale = LinearScale::new((20.0, 100.0), (plot.x(), plot.right().unwrap())).unwrap();
    // Inside bar [0, 60] clamped at left edge.
    assert!((f64::from(bars[0].0.x().get()) - (plot_left - clip_pad)).abs() < 1e-3);
    assert!(
        (f64::from(bars[0].0.right().unwrap().get()) - f64::from(scale.map(60.0).unwrap().get()))
            .abs()
            < 1e-2
    );
    // Above bar [0, 150] clamped at both edges symmetrically.
    assert!((f64::from(bars[1].0.x().get()) - (plot_left - clip_pad)).abs() < 1e-3);
    assert!((f64::from(bars[1].0.right().unwrap().get()) - (plot_right + clip_pad)).abs() < 1e-3);
    // Label "10" placed Left (End anchor) at plot_left - 3.5.
    let lbl_10 = out_shifted
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "10" => Some(t),
            _ => None,
        })
        .expect("expected clamped label 10");
    assert_eq!(lbl_10.anchor, ChartTextAnchor::End);
    assert!((f64::from(lbl_10.position.x.get()) - (plot_left - 3.5)).abs() < 1e-2);

    // 3. Negative-shifted xLim (-100, -20): clips 0.0 baseline; val = -20 places Left; val = -10 places Right.
    let mut neg_shifted =
        base_horizontal_bars(&["Deep", "Edge", "Right"], vec![-120.0, -20.0, -10.0]);
    neg_shifted.x_lim = Some((-100.0, -20.0));
    let out_neg = render_horizontal_bars(&neg_shifted, vp, &theme, &shaper).unwrap();
    assert!(out_neg.diagnostics.is_empty(), "{:?}", out_neg.diagnostics);
    assert_eq!(out_neg.scene.clip_state, ChartClipState::Clipped);
    let lbl_edge = out_neg
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "-20" && t.baseline == ChartTextBaseline::CapCenter =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected -20 label");
    assert_eq!(lbl_edge.anchor, ChartTextAnchor::End);
    let lbl_right = out_neg
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "-10" => Some(t),
            _ => None,
        })
        .expect("expected -10 label");
    assert_eq!(lbl_right.anchor, ChartTextAnchor::Start);

    // 4. CHART_TOO_SMALL forwards deduplicated pre-measured value-label MISSING_GLYPH in emission
    //    order under both auto-domain and explicit xLim modes, clears primitives, and reports Unclipped.
    struct ValueOnlyMissingMeasurer<'a>(&'a dyn FontMeasurer);
    impl FontMeasurer for ValueOnlyMissingMeasurer<'_> {
        fn measure_text(
            &self,
            text: &str,
            style: &TextMeasureStyle<'_>,
        ) -> crate::text::MeasuredText {
            let mut m = self.0.measure_text(text, style);
            if style.weight == 500 && style.tnum {
                match text {
                    "13" => m.missing_glyphs.push(crate::text::MissingGlyph {
                        run_index: 0,
                        byte_offset: 0,
                        codepoint: '\u{E001}',
                    }),
                    "47" => {
                        m.missing_glyphs.push(crate::text::MissingGlyph {
                            run_index: 0,
                            byte_offset: 0,
                            codepoint: '\u{E002}',
                        });
                        m.missing_glyphs.push(crate::text::MissingGlyph {
                            run_index: 0,
                            byte_offset: 1,
                            codepoint: '\u{E001}',
                        });
                    }
                    _ => {}
                }
            }
            m
        }
        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            self.0.cap_height_pt(style)
        }
    }
    let tiny_vp = ChartViewport::new(pt(90.0), pt(60.0)).unwrap();
    let value_only_measurer = ValueOnlyMissingMeasurer(&shaper);
    for x_lim in [None, Some((0.0, 40.0))] {
        let mut unmapped = base_horizontal_bars(&["A", "B"], vec![13.0, 47.0]);
        unmapped.x_lim = x_lim;
        let out_tiny =
            render_horizontal_bars(&unmapped, tiny_vp, &theme, &value_only_measurer).unwrap();
        assert!(out_tiny.scene.primitives.is_empty());
        assert_eq!(out_tiny.scene.clip_state, ChartClipState::Unclipped);
        assert!(
            out_tiny
                .diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::ChartTooSmall && d.severity == Severity::Error)
        );
        let mg = out_tiny
            .diagnostics
            .iter()
            .find(|d| d.code == DiagnosticCode::MissingGlyph)
            .expect("expected pre-measured value-label MISSING_GLYPH under CHART_TOO_SMALL");
        let pos_1 = mg
            .message
            .find("U+E001")
            .expect("expected U+E001 from first value label");
        let pos_2 = mg
            .message
            .find("U+E002")
            .expect("expected U+E002 from second value label");
        assert!(pos_1 < pos_2, "expected emission order in `{}`", mg.message);
        assert_eq!(mg.message.matches("U+E001").count(), 1, "must deduplicate");
    }

    // 5. Invalid direct Rust inputs return structured ChartError.
    let bad_xlim = HorizontalBarsInput {
        x_lim: Some((100.0, 100.0)),
        ..base_horizontal_bars(&["A"], vec![10.0])
    };
    assert!(matches!(
        render_horizontal_bars(&bad_xlim, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "explicit_lim",
            ..
        })
    ));

    let nan_xlim = HorizontalBarsInput {
        x_lim: Some((f64::NAN, 100.0)),
        ..base_horizontal_bars(&["A"], vec![10.0])
    };
    assert!(matches!(
        render_horizontal_bars(&nan_xlim, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "min_val",
            ..
        })
    ));

    let bad_hl = HorizontalBarsInput {
        highlight_index: Some(1),
        ..base_horizontal_bars(&["A"], vec![10.0])
    };
    assert!(matches!(
        render_horizontal_bars(&bad_hl, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "highlight_index",
            ..
        })
    ));

    let bad_len = base_horizontal_bars(&["A", "B"], vec![10.0]);
    assert!(matches!(
        render_horizontal_bars(&bad_len, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "values",
            ..
        })
    ));

    let bad_ctrl = HorizontalBarsInput {
        highlight_label: Some("Hi\nThere".to_owned()),
        ..base_horizontal_bars(&["A"], vec![10.0])
    };
    assert!(matches!(
        render_horizontal_bars(&bad_ctrl, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "highlight_label",
            ..
        })
    ));

    let bad_blank = HorizontalBarsInput {
        bar_label: Some("   ".to_owned()),
        ..base_horizontal_bars(&["A"], vec![10.0])
    };
    assert!(matches!(
        render_horizontal_bars(&bad_blank, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "bar_label",
            ..
        })
    ));

    let bad_mark = HorizontalBarsInput {
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 2,
            value: 5.0,
            text: "Bad".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        legend_ncol: NonZeroUsize::new(1),
        ..base_horizontal_bars(&["A"], vec![10.0])
    };
    assert!(matches!(
        render_horizontal_bars(&bad_mark, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
}

#[test]
fn polish_scenario_5_highlighted_bar_label_weight_600_measured_and_emitted() {
    use std::cell::RefCell;

    struct WeightSpy<'a> {
        inner: &'a dyn FontMeasurer,
        calls: RefCell<Vec<(String, u16, bool)>>,
    }
    impl FontMeasurer for WeightSpy<'_> {
        fn measure_text(
            &self,
            text: &str,
            style: &TextMeasureStyle<'_>,
        ) -> crate::text::MeasuredText {
            self.calls
                .borrow_mut()
                .push((text.to_owned(), style.weight, style.tnum));
            self.inner.measure_text(text, style)
        }
        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            self.inner.cap_height_pt(style)
        }
    }

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let mut spec = base_horizontal_bars(&["Peer A", "Focus", "Peer B"], vec![20.0, 85.0, 40.0]);
    spec.highlight_index = Some(1);
    spec.value_fmt = Some(ValueFormatSpec::parse("{:.0f}").unwrap());

    let spy = WeightSpy {
        inner: &shaper,
        calls: RefCell::new(Vec::new()),
    };
    let out = render_horizontal_bars(
        &spec,
        ChartViewport::new(pt(400.0), pt(220.0)).unwrap(),
        &theme,
        &spy,
    )
    .unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let calls = spy.calls.borrow();
    assert!(calls.contains(&("20".to_owned(), 500, true)));
    assert!(calls.contains(&("85".to_owned(), 600, true)));
    assert!(calls.contains(&("40".to_owned(), 500, true)));
    assert!(!calls.contains(&("85".to_owned(), 500, true)));

    for (txt, expected_w) in [("20", 500), ("85", 600), ("40", 500)] {
        let emitted = out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == txt && t.tnum && t.weight >= 500 => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing emitted `{txt}` label"));
        assert_eq!(emitted.weight, expected_w);
    }
}

#[test]
fn fb007_horizontal_bars_color_mode_by_sign_fills_highlights_legends_and_errors() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. Default theme positiveColor/negativeColor on mixed-sign bars (zero bar emits no rect),
    //    explicit-only legend (absent when labels omitted), and uniform label_color ink.
    let mut sign_default = base_horizontal_bars(
        &["Queenstown", "Christchurch", "Flat", "Hamilton", "Auckland"],
        vec![0.03, 0.025, 0.0, -0.01, -0.047],
    );
    sign_default.color_mode = BarColorMode::BySign;
    sign_default.value_fmt = Some(ValueFormatSpec::parse("{:+.1%}").unwrap());
    let out_def = render_horizontal_bars(&sign_default, vp, &theme, &shaper).unwrap();
    assert!(out_def.diagnostics.is_empty(), "{:?}", out_def.diagnostics);
    let def_bars = extract_clipped_bar_rects(&out_def.scene.primitives, out_def.scene.plot_box);
    assert_eq!(def_bars.len(), 4, "zero value must omit bar rect");
    assert_eq!(def_bars[0].1, Some(theme.positive_color));
    assert_eq!(def_bars[1].1, Some(theme.positive_color));
    assert_eq!(def_bars[2].1, Some(theme.negative_color));
    assert_eq!(def_bars[3].1, Some(theme.negative_color));
    // No legend swatches emitted when all labels are omitted.
    assert!(
        !iter_unclipped_leaves(&out_def.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { radius, stroke: None, .. }
            if (f64::from(radius.get()) - 1.0).abs() < 1e-3
        ))
    );
    // Value labels stay `theme.label_color`.
    for txt in ["+3.0%", "+2.5%", "0.0%", "-1.0%", "-4.7%"] {
        let lbl = out_def
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.content == txt && t.baseline == ChartTextBaseline::CapCenter =>
                {
                    Some(t)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected value label `{txt}`"));
        assert_eq!(lbl.color, theme.label_color);
        assert_eq!(lbl.weight, 500);
    }

    // 2. Custom positive_color/negative_color + highlight_index WITHOUT highlight_color:
    //    highlighted negative bar preserves negative_color fill, gets weight 600, and legend
    //    emits `[highlightLabel, positiveLabel, negativeLabel]` with matching swatches.
    let custom_pos = rgb(21, 128, 61);
    let custom_neg = rgb(185, 28, 28);
    let mut sign_hl_same = sign_default.clone();
    sign_hl_same.positive_color = Some(custom_pos);
    sign_hl_same.negative_color = Some(custom_neg);
    sign_hl_same.highlight_index = Some(4);
    sign_hl_same.highlight_label = Some("Auckland".to_owned());
    sign_hl_same.positive_label = Some("YoY Gain".to_owned());
    sign_hl_same.negative_label = Some("YoY Decline".to_owned());
    let out_hl_same = render_horizontal_bars(&sign_hl_same, vp, &theme, &shaper).unwrap();
    assert!(
        out_hl_same.diagnostics.is_empty(),
        "{:?}",
        out_hl_same.diagnostics
    );
    let hl_same_bars =
        extract_clipped_bar_rects(&out_hl_same.scene.primitives, out_hl_same.scene.plot_box);
    assert_eq!(hl_same_bars[0].1, Some(custom_pos));
    assert_eq!(hl_same_bars[3].1, Some(custom_neg));
    let akl_lbl = out_hl_same
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "-4.7%" => Some(t),
            _ => None,
        })
        .expect("expected -4.7% label");
    assert_eq!(akl_lbl.weight, 600);
    let legend_order: Vec<&str> = out_hl_same
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.position.y < out_hl_same.scene.plot_box.y()
                    && matches!(t.content.as_str(), "Auckland" | "YoY Gain" | "YoY Decline") =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_order, vec!["Auckland", "YoY Gain", "YoY Decline"]);
    let swatches: Vec<_> = iter_unclipped_leaves(&out_hl_same.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                fill,
                radius,
                stroke: None,
                ..
            } if (f64::from(radius.get()) - 1.0).abs() < 1e-3 => *fill,
            _ => None,
        })
        .collect();
    assert_eq!(swatches, vec![custom_neg, custom_pos, custom_neg]);

    // 3. Highlighted positive bar without highlight_color resolves positive_color; explicit
    //    highlight_color overrides highlighted bar fill and swatch.
    let mut sign_hl_pos = sign_hl_same.clone();
    sign_hl_pos.highlight_index = Some(0);
    let out_hl_pos = render_horizontal_bars(&sign_hl_pos, vp, &theme, &shaper).unwrap();
    let pos_swatches: Vec<_> = iter_unclipped_leaves(&out_hl_pos.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                fill,
                radius,
                stroke: None,
                ..
            } if (f64::from(radius.get()) - 1.0).abs() < 1e-3 => *fill,
            _ => None,
        })
        .collect();
    assert_eq!(pos_swatches, vec![custom_pos, custom_pos, custom_neg]);

    let custom_hl = rgb(30, 58, 138);
    let mut sign_hl_explicit = sign_hl_same.clone();
    sign_hl_explicit.highlight_color = Some(custom_hl);
    let out_hl_exp = render_horizontal_bars(&sign_hl_explicit, vp, &theme, &shaper).unwrap();
    let exp_bars =
        extract_clipped_bar_rects(&out_hl_exp.scene.primitives, out_hl_exp.scene.plot_box);
    assert_eq!(exp_bars[3].1, Some(custom_hl));
    let exp_swatches: Vec<_> = iter_unclipped_leaves(&out_hl_exp.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                fill,
                radius,
                stroke: None,
                ..
            } if (f64::from(radius.get()) - 1.0).abs() < 1e-3 => *fill,
            _ => None,
        })
        .collect();
    assert_eq!(exp_swatches, vec![custom_hl, custom_pos, custom_neg]);

    // 4. Sign-presence legend filtering: all-positive omits negativeLabel, all-negative omits
    //    positiveLabel, all-zero omits both.
    let mut all_pos = base_horizontal_bars(&["A", "B"], vec![10.0, 20.0]);
    all_pos.color_mode = BarColorMode::BySign;
    all_pos.positive_label = Some("Pos".to_owned());
    all_pos.negative_label = Some("Neg".to_owned());
    let out_pos = render_horizontal_bars(&all_pos, vp, &theme, &shaper).unwrap();
    assert!(
        out_pos
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Pos"))
    );
    assert!(
        !out_pos
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Neg"))
    );

    let mut all_neg = all_pos.clone();
    all_neg.values = vec![-10.0, -20.0];
    let out_neg = render_horizontal_bars(&all_neg, vp, &theme, &shaper).unwrap();
    assert!(
        !out_neg
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Pos"))
    );
    assert!(
        out_neg
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Neg"))
    );

    let mut all_zero = all_pos;
    all_zero.values = vec![0.0, 0.0];
    let out_zero = render_horizontal_bars(&all_zero, vp, &theme, &shaper).unwrap();
    assert!(
        !out_zero.scene.iter_leaves().any(
            |p| matches!(p, ChartPrimitive::Text(t) if t.content == "Pos" || t.content == "Neg")
        )
    );

    // 5. Direct Rust mode-conflict & label validation errors.
    for (bad_spec, expected_field) in [
        (
            HorizontalBarsInput {
                positive_color: Some(custom_pos),
                ..base_horizontal_bars(&["A"], vec![1.0])
            },
            "positive_color",
        ),
        (
            HorizontalBarsInput {
                negative_color: Some(custom_neg),
                ..base_horizontal_bars(&["A"], vec![1.0])
            },
            "negative_color",
        ),
        (
            HorizontalBarsInput {
                positive_label: Some("Pos".to_owned()),
                ..base_horizontal_bars(&["A"], vec![1.0])
            },
            "positive_label",
        ),
        (
            HorizontalBarsInput {
                negative_label: Some("Neg".to_owned()),
                ..base_horizontal_bars(&["A"], vec![1.0])
            },
            "negative_label",
        ),
        (
            HorizontalBarsInput {
                color_mode: BarColorMode::BySign,
                bar_color: Some(custom_hl),
                ..base_horizontal_bars(&["A"], vec![1.0])
            },
            "bar_color",
        ),
        (
            HorizontalBarsInput {
                color_mode: BarColorMode::BySign,
                bar_label: Some("All".to_owned()),
                ..base_horizontal_bars(&["A"], vec![1.0])
            },
            "bar_label",
        ),
        (
            HorizontalBarsInput {
                color_mode: BarColorMode::BySign,
                positive_label: Some("   ".to_owned()),
                ..base_horizontal_bars(&["A"], vec![1.0])
            },
            "positive_label",
        ),
        (
            HorizontalBarsInput {
                color_mode: BarColorMode::BySign,
                negative_label: Some("Bad\nNeg".to_owned()),
                ..base_horizontal_bars(&["A"], vec![1.0])
            },
            "negative_label",
        ),
    ] {
        assert!(
            matches!(
                render_horizontal_bars(&bad_spec, vp, &theme, &shaper),
                Err(ChartError::InvalidInput { field, .. }) if field == expected_field
            ),
            "expected InvalidInput on `{expected_field}`"
        );
    }
}

#[test]
fn lollipop_scenario_3_horizontal_bars_colors_headroom_coupled_pads_clipping_legends_and_marks() {
    use crate::charts::bars::{
        DOT_RADIUS_REGULAR_PT, DOT_STROKE_WIDTH_PT, STEM_WIDTH_REGULAR,
        max_stem_dot_outer_radius_pt,
    };
    use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
    use crate::spec::{
        CalloutLeaderStyle, CalloutPointer, CalloutStyle, GrowthArrowStyle, StrokeStyle,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(240.0)).unwrap();
    let dot_outer = max_stem_dot_outer_radius_pt(false);

    // 1. Pass 3 defensive rejection of `BarStyle::Lollipop` with `InsideCenter` / `InsideEnd`.
    for bad_mode in [ValueLabelMode::InsideCenter, ValueLabelMode::InsideEnd] {
        let mut bad = base_horizontal_bars(&["North", "South"], vec![50.0, 30.0]);
        bad.style = BarStyle::Lollipop;
        bad.value_label_mode = bad_mode;
        assert!(matches!(
            render_horizontal_bars(&bad, vp, &theme, &shaper),
            Err(ChartError::InvalidInput {
                field: "value_label_mode",
                ..
            })
        ));
    }

    // 2. `bySign` coloring with `val == 0.0` (unhighlighted -> `muted_bar_color`, highlighted -> `highlight_color`),
    //    degenerate `1e-12` omitting stem, strict `v > 0` / `v < 0` legend filters, and Circle legend swatches.
    let mut by_sign = base_horizontal_bars(
        &["Pos", "ZeroMuted", "TinyDegen", "Neg"],
        vec![100.0, 0.0, 1e-12, -40.0],
    );
    by_sign.style = BarStyle::Lollipop;
    by_sign.color_mode = BarColorMode::BySign;
    by_sign.positive_label = Some("Gain".to_owned());
    by_sign.negative_label = Some("Loss".to_owned());
    let out_bs = render_horizontal_bars(&by_sign, vp, &theme, &shaper).unwrap();
    assert!(
        out_bs.diagnostics.is_empty(),
        "unexpected diagnostics on bySign lollipop: {:?}",
        out_bs.diagnostics
    );

    // Check 12% auto-domain headroom: max value 100.0 sits strictly inside plot_box (domain.max > 100).
    let mut bs_stems = Vec::new();
    let mut bs_dots = std::collections::BTreeMap::new();
    for prim in &out_bs.scene.primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                for c in children {
                    if let ChartPrimitive::Tagged {
                        tag:
                            ChartTag::Target {
                                target: ChartTarget::Bar { category_index },
                                part: ChartPart::Shape,
                                anchor: Some(ChartGeometryAnchor::BaselineX(_)),
                            },
                        children: lines,
                    } = c
                    {
                        let ChartPrimitive::Line { start, end, stroke } = &lines[0] else {
                            panic!("expected Line stem");
                        };
                        assert_eq!(stroke.width, STEM_WIDTH_REGULAR);
                        assert_ne!(start.x, end.x);
                        bs_stems.push((*category_index, stroke.color));
                    }
                }
            }
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index },
                        part: ChartPart::Marker,
                        anchor: Some(ChartGeometryAnchor::Center(anchor_pt)),
                    },
                children,
            } => {
                let ChartPrimitive::Circle {
                    center,
                    radius,
                    fill,
                    stroke,
                } = &children[0]
                else {
                    panic!("expected Circle dot");
                };
                assert_eq!(*center, *anchor_pt);
                assert!((f64::from(radius.get()) - DOT_RADIUS_REGULAR_PT).abs() < 1e-3);
                let dot_stroke = stroke.expect("expected halo stroke on lollipop dot");
                assert_eq!(dot_stroke.color, theme.marker_halo_color);
                assert!((f64::from(dot_stroke.width.get()) - DOT_STROKE_WIDTH_PT).abs() < 1e-3);
                bs_dots.insert(*category_index, (*center, fill.unwrap()));
            }
            _ => {}
        }
    }
    // Only indices 0 (100.0) and 3 (-40.0) emit stems; 1 (0.0) and 2 (1e-12) omit stems.
    assert_eq!(
        bs_stems,
        vec![(0, theme.positive_color), (3, theme.negative_color)]
    );
    // All 4 emit dots; unhighlighted `val == 0.0` -> `theme.muted_bar_color`!
    assert_eq!(bs_dots.len(), 4);
    assert_eq!(bs_dots[&0].1, theme.positive_color);
    assert_eq!(bs_dots[&1].1, theme.muted_bar_color);
    assert_eq!(bs_dots[&2].1, theme.positive_color);
    assert_eq!(bs_dots[&3].1, theme.negative_color);
    assert!(
        f64::from(bs_dots[&0].0.x.get()) + dot_outer
            < f64::from(out_bs.scene.plot_box.right().unwrap().get()),
        "12% headroom must keep max dot (100.0) strictly inside plot_box"
    );

    // Highlighted `val == 0.0` under `bySign` receives `highlight_color` instead of `muted_bar_color`.
    let custom_hl = rgb(217, 119, 6);
    let mut by_sign_hl_zero = by_sign.clone();
    by_sign_hl_zero.highlight_index = Some(1);
    by_sign_hl_zero.highlight_color = Some(custom_hl);
    by_sign_hl_zero.highlight_label = Some("ZeroFocus".to_owned());
    let out_bs_hl = render_horizontal_bars(&by_sign_hl_zero, vp, &theme, &shaper).unwrap();
    let zero_dot_fill = out_bs_hl
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index: 1 },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => match children.first() {
                Some(ChartPrimitive::Circle { fill, .. }) => *fill,
                _ => None,
            },
            _ => None,
        })
        .expect("expected highlighted zero dot");
    assert_eq!(zero_dot_fill, custom_hl);

    // Legend swatches use Circle with marker_halo_color stroke.
    let legend_circles: Vec<_> = iter_unclipped_leaves(&out_bs_hl.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Circle {
                center,
                fill: Some(c),
                stroke: Some(s),
                ..
            } if center.y < out_bs_hl.scene.plot_box.y() && s.color == theme.marker_halo_color => {
                Some(*c)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        legend_circles,
        vec![custom_hl, theme.positive_color, theme.negative_color]
    );

    // Strict `v > 0` / `v < 0` legend presence under `bySign` lollipop with `val == 0.0`.
    let mut pos_and_zero = base_horizontal_bars(&["Pos", "Zero"], vec![30.0, 0.0]);
    pos_and_zero.style = BarStyle::Lollipop;
    pos_and_zero.color_mode = BarColorMode::BySign;
    pos_and_zero.positive_label = Some("Gain".to_owned());
    pos_and_zero.negative_label = Some("Loss".to_owned());
    let out_pz = render_horizontal_bars(&pos_and_zero, vp, &theme, &shaper).unwrap();
    assert!(
        out_pz
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Gain"))
    );
    assert!(
        !out_pz
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Loss"))
    );

    let mut all_zero = pos_and_zero;
    all_zero.values = vec![0.0, 0.0];
    let out_az = render_horizontal_bars(&all_zero, vp, &theme, &shaper).unwrap();
    assert!(!out_az.scene.iter_leaves().any(
        |p| matches!(p, ChartPrimitive::Text(t) if t.content == "Gain" || t.content == "Loss")
    ));

    // 3. `uniform` coloring + `xAxisPosition: Top` + omitted `xLim` with `showValues: false` still gets 12% headroom.
    let mut uniform_top = base_horizontal_bars(&["North", "South", "Zero"], vec![100.0, 60.0, 0.0]);
    uniform_top.style = BarStyle::Lollipop;
    uniform_top.highlight_index = Some(0);
    uniform_top.bar_label = Some("Peers".to_owned());
    uniform_top.highlight_label = Some("Leader".to_owned());
    uniform_top.value_label_mode = ValueLabelMode::None;
    uniform_top.chrome.x_axis_position = XAxisPosition::Top;
    let out_ut = render_horizontal_bars(&uniform_top, vp, &theme, &shaper).unwrap();
    assert!(out_ut.diagnostics.is_empty(), "{:?}", out_ut.diagnostics);
    let mut ut_dots = std::collections::BTreeMap::new();
    for prim in &out_ut.scene.primitives {
        if let ChartPrimitive::Tagged {
            tag:
                ChartTag::Target {
                    target: ChartTarget::Bar { category_index },
                    part: ChartPart::Marker,
                    ..
                },
            children,
        } = prim
            && let Some(ChartPrimitive::Circle {
                center,
                fill: Some(fill),
                ..
            }) = children.first()
        {
            ut_dots.insert(*category_index, (*center, *fill));
        }
    }
    assert_eq!(ut_dots.len(), 3);
    assert_eq!(ut_dots[&0].1, theme.actual_color);
    assert_eq!(ut_dots[&1].1, theme.muted_bar_color);
    assert_eq!(ut_dots[&2].1, theme.muted_bar_color);
    assert!(
        f64::from(ut_dots[&0].0.x.get()) + dot_outer
            < f64::from(out_ut.scene.plot_box.right().unwrap().get()),
        "12% headroom must apply to horizontal lollipop even when showValues=false"
    );
    let ut_legend_circles: Vec<_> = iter_unclipped_leaves(&out_ut.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Circle {
                center,
                fill: Some(c),
                stroke: Some(s),
                ..
            } if center.y < out_ut.scene.plot_box.y() && s.color == theme.marker_halo_color => {
                Some(*c)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        ut_legend_circles,
        vec![theme.actual_color, theme.muted_bar_color]
    );

    // Unhighlighted `uniform` `val == 0.0` dot uses `bar_color` (default `theme.actual_color`).
    let mut uniform_zero = base_horizontal_bars(&["A", "Zero"], vec![50.0, 0.0]);
    uniform_zero.style = BarStyle::Lollipop;
    let out_uz = render_horizontal_bars(&uniform_zero, vp, &theme, &shaper).unwrap();
    let uz_zero_fill = out_uz
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index: 1 },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => match children.first() {
                Some(ChartPrimitive::Circle { fill, .. }) => *fill,
                _ => None,
            },
            _ => None,
        })
        .expect("expected uniform zero dot");
    assert_eq!(uz_zero_fill, theme.actual_color);

    // 4. Coupled horizontal deficit padding (`HorizontalBarDemands`):
    //    (a) Wide viewport with short labels: zero double-margin waste (`plot_box.right()` matches no-label baseline).
    let wide_vp = ChartViewport::new(pt(560.0), pt(220.0)).unwrap();
    let mut wide_with_labels = base_horizontal_bars(&["A", "B"], vec![100.0, 60.0]);
    wide_with_labels.style = BarStyle::Lollipop;
    let mut wide_no_labels = wide_with_labels.clone();
    wide_no_labels.value_label_mode = ValueLabelMode::None;
    let out_wide_lbl = render_horizontal_bars(&wide_with_labels, wide_vp, &theme, &shaper).unwrap();
    let out_wide_nolbl = render_horizontal_bars(&wide_no_labels, wide_vp, &theme, &shaper).unwrap();
    assert!(out_wide_lbl.diagnostics.is_empty());
    assert!(
        (out_wide_lbl.scene.plot_box.right().unwrap().get()
            - out_wide_nolbl.scene.plot_box.right().unwrap().get())
        .abs()
            < 0.5,
        "wide horizontal lollipop must have zero double-margin waste: with_labels right={} vs no_labels right={}",
        out_wide_lbl.scene.plot_box.right().unwrap().get(),
        out_wide_nolbl.scene.plot_box.right().unwrap().get()
    );

    //    (b) Narrow viewport / long formatted labels / explicit xLim / all-negative with val == 0.0 /
    //        combined with GrowthArrow: exact deficit padding reserves clearance with zero collisions.
    let narrow_vp = ChartViewport::new(pt(245.0), pt(180.0)).unwrap();
    let mut long_lbl = base_horizontal_bars(&["A", "B"], vec![100.0, 50.0]);
    long_lbl.style = BarStyle::Lollipop;
    long_lbl.value_fmt = Some(ValueFormatSpec::parse("${:,.2f}M").unwrap());
    let out_long = render_horizontal_bars(&long_lbl, narrow_vp, &theme, &shaper).unwrap();
    assert!(
        out_long.diagnostics.is_empty(),
        "narrow viewport long-label lollipop failed: {:?}",
        out_long.diagnostics
    );

    let mut explicit_max = base_horizontal_bars(&["A", "B"], vec![100.0, 40.0]);
    explicit_max.style = BarStyle::Lollipop;
    explicit_max.x_lim = Some((0.0, 100.0));
    explicit_max.marks = vec![ChartMark::GrowthArrow(GrowthArrowMark {
        start_index: 1,
        end_index: 0,
        start_series_index: None,
        end_series_index: None,
        start_value: 40.0,
        end_value: 100.0,
        label: "+150%".to_owned(),
        color: None,
        style: GrowthArrowStyle::Pill,
    })];
    let out_exp_ga = render_horizontal_bars(&explicit_max, vp, &theme, &shaper).unwrap();
    assert!(
        out_exp_ga.diagnostics.is_empty(),
        "explicit xLim + growthArrow lollipop failed: {:?}",
        out_exp_ga.diagnostics
    );

    let mut all_neg_zero = base_horizontal_bars(&["Loss", "Flat"], vec![-80.0, 0.0]);
    all_neg_zero.style = BarStyle::Lollipop;
    all_neg_zero.color_mode = BarColorMode::BySign;
    let out_neg_zero = render_horizontal_bars(&all_neg_zero, narrow_vp, &theme, &shaper).unwrap();
    assert!(
        out_neg_zero.diagnostics.is_empty(),
        "all-negative with val == 0.0 lollipop failed: {:?}",
        out_neg_zero.diagnostics
    );

    // Explicit negative boundary `x_lim = (-100, 0)` exercises `HorizontalLabelPlacement::Left`
    // and `Right` with `dot_pad > 0`, expanding both `left_pad` (`plot_box.x()`) and `right_pad`
    // (`plot_box.right()`) by `dot_outer` relative to `BarStyle::Bar`.
    let mut neg_bound_bar = base_horizontal_bars(&["Loss", "Zero"], vec![-100.0, 0.0]);
    neg_bound_bar.x_lim = Some((-100.0, 0.0));
    let mut neg_bound_lolli = neg_bound_bar.clone();
    neg_bound_lolli.style = BarStyle::Lollipop;
    let out_nb_bar = render_horizontal_bars(&neg_bound_bar, vp, &theme, &shaper).unwrap();
    let out_nb_lolli = render_horizontal_bars(&neg_bound_lolli, vp, &theme, &shaper).unwrap();
    assert!(
        out_nb_lolli.diagnostics.is_empty(),
        "negative boundary lollipop failed: {:?}",
        out_nb_lolli.diagnostics
    );
    let left_delta = f64::from(out_nb_lolli.scene.plot_box.x().get())
        - f64::from(out_nb_bar.scene.plot_box.x().get());
    let right_delta = f64::from(out_nb_bar.scene.plot_box.right().unwrap().get())
        - f64::from(out_nb_lolli.scene.plot_box.right().unwrap().get());
    assert!(
        (left_delta - dot_outer).abs() < 0.05,
        "negative boundary lollipop must expand left_pad by dot_outer ({dot_outer}pt); got {left_delta:.3}pt"
    );
    assert!(
        (right_delta - dot_outer).abs() < 0.05,
        "negative boundary lollipop must expand right_pad by dot_outer ({dot_outer}pt); got {right_delta:.3}pt"
    );

    // 5. Explicit `xLim` clipping: clamped stem, omitted dot, un-offset clamped label, boundary zero dot.
    let mut clipped = base_horizontal_bars(
        &["In", "ClipHi", "Zero", "ClipLo"],
        vec![50.0, 140.0, 0.0, -20.0],
    );
    clipped.style = BarStyle::Lollipop;
    clipped.x_lim = Some((0.0, 100.0));
    let out_clip = render_horizontal_bars(&clipped, vp, &theme, &shaper).unwrap();
    assert!(out_clip.diagnostics.is_empty());
    assert_eq!(out_clip.scene.clip_state, ChartClipState::Clipped);

    let mut clip_stems = Vec::new();
    let mut clip_dots = Vec::new();
    let mut clip_labels = std::collections::BTreeMap::new();
    for prim in &out_clip.scene.primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                for c in children {
                    if let ChartPrimitive::Tagged {
                        tag:
                            ChartTag::Target {
                                target: ChartTarget::Bar { category_index },
                                part: ChartPart::Shape,
                                ..
                            },
                        children: lines,
                    } = c
                        && let Some(ChartPrimitive::Line { end, .. }) = lines.first()
                    {
                        clip_stems.push((*category_index, end.x.get()));
                    }
                }
            }
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => {
                if let Some(ChartPrimitive::Circle { center, .. }) = children.first() {
                    clip_dots.push((*category_index, center.x.get()));
                }
            }
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index },
                        part: ChartPart::Label,
                        ..
                    },
                children,
            } => {
                if let Some(ChartPrimitive::Text(t)) = children.first() {
                    clip_labels.insert(*category_index, t.position.x.get());
                }
            }
            _ => {}
        }
    }
    assert_eq!(
        clip_stems.iter().map(|s| s.0).collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert!(
        (clip_stems[1].1 - out_clip.scene.plot_box.right().unwrap().get()).abs() < 1e-2,
        "clipped stem must clamp to plot_box.right()"
    );
    assert_eq!(
        clip_dots.iter().map(|d| d.0).collect::<Vec<_>>(),
        vec![0, 2]
    );
    assert!(
        (clip_dots[1].1 - out_clip.scene.plot_box.x().get()).abs() < 1e-2,
        "boundary val == 0.0 dot must sit unclipped at plot_box.x()"
    );
    let gap_right_of_plot =
        f64::from(clip_labels[&1] - out_clip.scene.plot_box.right().unwrap().get());
    assert!(
        gap_right_of_plot < dot_outer,
        "clipped horizontal bar label must NOT include dot_outer_r offset; got gap={gap_right_of_plot}"
    );

    // 6. Marks (`Band` below dots, `ReferenceLine` above dots & gap-breaking across outside value
    //    label without inside-bar relocation, `Callout` routing cleanly).
    let mut marked = base_horizontal_bars(&["North", "South", "West"], vec![80.0, 50.0, 30.0]);
    marked.style = BarStyle::Lollipop;
    marked.marks = vec![
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 20.0,
                end: 45.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 53.5,
            label: Some("Ref".to_owned()),
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::Callout(CalloutMark {
            category_index: 0,
            value: 80.0,
            text: "Top".to_owned(),
            color: None,
            style: CalloutStyle::Card,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::None,
        }),
    ];
    let out_marked = render_horizontal_bars(&marked, vp, &theme, &shaper).unwrap();
    assert!(
        out_marked.diagnostics.is_empty(),
        "marked horizontal lollipop failed: {:?}",
        out_marked.diagnostics
    );

    // Verify z-order: ClipRect[0] has Band (mark 0) + stems, dots sit between ClipRect[0] & ClipRect[1],
    // ClipRect[1] has ReferenceLine (mark 1) with gap-broken segments around bar 1's label.
    let clip_idxs: Vec<usize> = out_marked
        .scene
        .primitives
        .iter()
        .enumerate()
        .filter_map(|(i, p)| matches!(p, ChartPrimitive::ClipRect { .. }).then_some(i))
        .collect();
    assert_eq!(clip_idxs.len(), 2);
    let ChartPrimitive::ClipRect {
        children: ref overlay_children,
        ..
    } = out_marked.scene.primitives[clip_idxs[1]]
    else {
        unreachable!();
    };
    let ref_line_seg_count: usize = overlay_children
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Mark { mark_index: 1 },
                        part: ChartPart::Stroke,
                        ..
                    },
                children,
            } => Some(
                children
                    .iter()
                    .filter(|c| matches!(c, ChartPrimitive::Line { .. }))
                    .count(),
            ),
            _ => None,
        })
        .sum();
    assert!(
        ref_line_seg_count >= 2,
        "referenceLine crossing lollipop outside label must gap-break cleanly (>= 2 segments), got {ref_line_seg_count}"
    );
    // Bar 1 ("50") label must NOT have been relocated inside the bar (`x > dot1.x + dot_outer`).
    let dot1_x = out_marked.scene.primitives[(clip_idxs[0] + 1)..clip_idxs[1]]
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index: 1 },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => match children.first() {
                Some(ChartPrimitive::Circle { center, .. }) => Some(center.x.get()),
                _ => None,
            },
            _ => None,
        })
        .expect("expected dot 1");
    let lbl1_x = out_marked
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "50" && t.weight == 500 => {
                Some(t.position.x.get())
            }
            _ => None,
        })
        .expect("expected bar 1 label");
    assert!(
        f64::from(lbl1_x) >= f64::from(dot1_x) + dot_outer,
        "bar 1 label must stay outside dot (no inside-bar relocation): lbl_x={lbl1_x}, dot_x={dot1_x}"
    );

    // Default `style: BarStyle::Bar` emits a single `ClipRect`.
    let plain_bar = render_horizontal_bars(
        &base_horizontal_bars(&["A", "B"], vec![10.0, 20.0]),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(
        plain_bar
            .scene
            .primitives
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
            .count(),
        1
    );
}

#[test]
fn lollipop_scenario_4_horizontal_compact_narrow_band_capping_and_diagonal_callout() {
    use crate::charts::bars::{
        DOT_MAX_BAND_RATIO, DOT_RADIUS_COMPACT_PT, DOT_RADIUS_REGULAR_PT, DOT_STROKE_WIDTH_PT,
        STEM_WIDTH_COMPACT,
    };
    use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
    use crate::spec::{CalloutLeaderStyle, CalloutPointer, CalloutStyle};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. Compact viewport (`1.25pt` stem, `3.25pt` dot radius) + compact diagonal callout clearance (`5.2pt`).
    let compact_vp = ChartViewport::new(pt(220.0), pt(130.0)).unwrap();
    let mut compact = base_horizontal_bars(&["North", "South", "West"], vec![90.0, 55.0, 35.0]);
    compact.style = BarStyle::Lollipop;
    compact.value_label_mode = ValueLabelMode::None;
    compact.marks = vec![ChartMark::Callout(CalloutMark {
        category_index: 0,
        value: 90.0,
        text: "Leader".to_owned(),
        color: None,
        style: CalloutStyle::Plain,
        leader_style: CalloutLeaderStyle::Straight,
        pointer: CalloutPointer::None,
    })];
    let compact_out = render_horizontal_bars(&compact, compact_vp, &theme, &shaper).unwrap();
    assert!(
        compact_out.diagnostics.is_empty(),
        "compact horizontal lollipop + callout failed: {:?}",
        compact_out.diagnostics
    );

    let mut stem_w = None;
    let mut dot0_center = None;
    let mut leader_end = None;
    for prim in &compact_out.scene.primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                for c in children {
                    if let ChartPrimitive::Tagged {
                        tag:
                            ChartTag::Target {
                                target: ChartTarget::Bar { category_index: 0 },
                                part: ChartPart::Shape,
                                ..
                            },
                        children: lines,
                    } = c
                        && let Some(ChartPrimitive::Line { stroke, .. }) = lines.first()
                    {
                        stem_w = Some(stroke.width);
                    }
                }
            }
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index: 0 },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => {
                if let Some(ChartPrimitive::Circle { center, radius, .. }) = children.first() {
                    assert!((f64::from(radius.get()) - DOT_RADIUS_COMPACT_PT).abs() < 1e-3);
                    dot0_center = Some(*center);
                }
            }
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Mark { mark_index: 0 },
                        part: ChartPart::Leader,
                        ..
                    },
                children,
            } => {
                if let Some(ChartPrimitive::Line { end, .. }) = children.first() {
                    leader_end = Some(*end);
                }
            }
            _ => {}
        }
    }
    assert_eq!(stem_w.expect("expected compact stem"), STEM_WIDTH_COMPACT);
    let dc = dot0_center.expect("expected dot 0");
    let le = leader_end.expect("expected callout leader");
    let dist = f64::from(le.x.get() - dc.x.get()).hypot(f64::from(le.y.get() - dc.y.get()));
    let compact_diag =
        (DOT_RADIUS_COMPACT_PT + 0.5 * DOT_STROKE_WIDTH_PT) * std::f64::consts::SQRT_2;
    assert!(
        dist >= compact_diag,
        "compact horizontal callout leader endpoint ({dist:.3}pt) must clear compact dot diagonal ({compact_diag:.4}pt)"
    );

    // 2. Dense rows narrow-band dot radius capping (`0.45 * band_height - 0.375pt`) so adjacent dots never touch.
    let dense_vp = ChartViewport::new(pt(340.0), pt(260.0)).unwrap();
    let n_dense = 22_usize;
    let cats: Vec<String> = (0..n_dense).map(|i| format!("R{i}")).collect();
    let vals: Vec<f64> = (0..n_dense).map(|i| 20.0 + (i as f64) * 3.0).collect();
    let mut dense = HorizontalBarsInput {
        categories: cats,
        values: vals,
        style: BarStyle::Lollipop,
        value_label_mode: ValueLabelMode::None,
        ..base_horizontal_bars(&["A"], vec![1.0])
    };
    dense.chrome.value_axis = crate::charts::ChartVisibility::Visible;
    let dense_out = render_horizontal_bars(&dense, dense_vp, &theme, &shaper).unwrap();
    assert!(
        dense_out.diagnostics.is_empty(),
        "dense horizontal lollipop diagnostics: {:?}",
        dense_out.diagnostics
    );
    let dense_band = BandScale::new(
        &dense.categories,
        (
            dense_out.scene.plot_box.y(),
            dense_out.scene.plot_box.bottom().unwrap(),
        ),
        HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let bh = f64::from(dense_band.band_width().get());
    assert!(
        DOT_MAX_BAND_RATIO * bh < DOT_RADIUS_REGULAR_PT + 0.5 * DOT_STROKE_WIDTH_PT,
        "test setup must trigger narrow-band dot capping (band_height={bh})"
    );
    let expected_r = (DOT_MAX_BAND_RATIO * bh - 0.5 * DOT_STROKE_WIDTH_PT).max(0.0);
    let dots: Vec<(f32, f32)> = dense_out
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { .. },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } => match children.first() {
                Some(ChartPrimitive::Circle { center, radius, .. }) => {
                    Some((center.y.get(), radius.get()))
                }
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(dots.len(), n_dense);
    let half_stroke = 0.5 * DOT_STROKE_WIDTH_PT;
    for &(_, r) in &dots {
        assert!(
            (f64::from(r) - expected_r).abs() < 1e-2,
            "dense horizontal dot radius {r} must equal capped {expected_r}"
        );
    }
    for pair in dots.windows(2) {
        let bottom_0 = f64::from(pair[0].0 + pair[0].1) + half_stroke;
        let top_1 = f64::from(pair[1].0 - pair[1].1) - half_stroke;
        assert!(
            bottom_0 < top_1,
            "adjacent dense horizontal lollipop dots must never touch: {bottom_0} vs {top_1}"
        );
    }
}
