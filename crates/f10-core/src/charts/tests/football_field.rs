use std::num::NonZeroUsize;

use super::{
    RecordingMeasurer, bundled_latin_fonts, clipped_children_for_plot, extract_clipped_bar_rects,
    iter_unclipped_leaves, measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::marks::Aabb;
use crate::charts::theme::choose_contrasting_color;
use crate::charts::{
    BandScale, CalloutMark, CartesianFrameSpec, ChartClipState, ChartCompactMode, ChartError,
    ChartLegendLoc, ChartMark, ChartOrientation, ChartPrimitive, ChartRenderSpec, ChartTextAnchor,
    ChartTextBaseline, ChartTheme, ChartViewport, DivergingFootballFieldRangeInput,
    FOOTBALL_FIELD_BAND_PADDING, FootballFieldInput, FootballFieldMode, FootballFieldRangeInput,
    LinearScale, ReferenceLineMark, ValueDomainMode, render_chart, render_football_field,
    solve_plot_box,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::Pt;
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, TextShaper};

fn range_row(
    label: &str,
    low: f64,
    high: f64,
    midpoint: Option<f64>,
    color: Option<Rgba>,
) -> FootballFieldRangeInput {
    FootballFieldRangeInput {
        label: label.to_owned(),
        low,
        high,
        midpoint,
        color,
    }
}

fn base_football_field(ranges: Vec<FootballFieldRangeInput>) -> FootballFieldInput {
    FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges,
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}").unwrap()),
        x_lim: None,
        domain_mode: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    }
}

fn uniform_parts_mut(
    spec: &mut FootballFieldInput,
) -> (
    &mut Vec<FootballFieldRangeInput>,
    &mut Option<Rgba>,
    &mut Option<String>,
) {
    match &mut spec.mode {
        FootballFieldMode::Uniform {
            ranges,
            bar_color,
            range_label,
        } => (ranges, bar_color, range_label),
        FootballFieldMode::Diverging { .. } => panic!("expected Uniform FootballFieldMode"),
    }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

fn light_contrast_theme() -> ChartTheme {
    let mut theme = sample_theme();
    theme.label_color = rgb(0x26, 0x26, 0x26);
    theme.marker_halo_color = rgb(0xFF, 0xFF, 0xFF);
    theme.actual_color = rgb(0x00, 0x35, 0x6B);
    theme
}

fn dark_contrast_theme() -> ChartTheme {
    let mut theme = sample_theme();
    theme.label_color = rgb(0xE5, 0xE5, 0xE5);
    theme.marker_halo_color = rgb(0x17, 0x17, 0x17);
    theme.actual_color = rgb(0x6B, 0xA8, 0xE5);
    theme.legend_card_fill = rgb(0x26, 0x26, 0x26);
    theme.callout_fill = rgb(0x26, 0x26, 0x26);
    theme
}

#[test]
fn c04_scenario_4_horizontal_range_rendering_domain_modes_and_font_measurer_pads() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(240.0)).unwrap();
    let families = ["Instrument Sans"];

    // 1. Positive-only valuation ranges: default AutoFit tight domain [100, 160] (no 0.0 anchor, no 12% headroom),
    //    ranges[0] at top, band_padding = 0.34, radius = 0pt, unstroked rects clipped in ClipRect,
    //    per-row color > bar_color > theme.actual_color.
    let custom_bar = rgb(15, 118, 110);
    let row_override = rgb(217, 119, 6);
    let mut spec = base_football_field(vec![
        range_row("DCF (Perpetuity)", 100.0, 143.0, None, None),
        range_row("Trading Comps", 112.0, 160.0, None, Some(row_override)),
        range_row("Precedent M&A", 120.0, 150.0, None, None),
    ]);
    *uniform_parts_mut(&mut spec).1 = Some(custom_bar);

    let wrapped = ChartRenderSpec::FootballField(spec.clone());
    assert_eq!(wrapped.preset_name(), "footballField");

    let recorder = RecordingMeasurer::new(&shaper);
    let out = render_chart(&wrapped, vp, &theme, &recorder).unwrap();
    let out_direct = render_football_field(&spec, vp, &theme, &shaper).unwrap();
    assert_eq!(out, out_direct, "dispatch parity and determinism");
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    // Tight AutoFit domain: includes $100 and $160 ticks, omits $0 and $180 (no 12% headroom).
    let tick_texts: Vec<&str> = out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::Middle && t.tnum => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert!(
        tick_texts.contains(&"$100") && tick_texts.contains(&"$160"),
        "expected tight AutoFit ticks [$100..$160], got {tick_texts:?}"
    );
    assert!(
        !tick_texts.contains(&"$0") && !tick_texts.contains(&"$180"),
        "AutoFit must neither pull 0.0 nor add 12% headroom: {tick_texts:?}"
    );

    // Unique endpoint label "$143" measured strictly once with tnum = true.
    let queries_143: Vec<_> = recorder
        .queries
        .borrow()
        .iter()
        .filter(|(txt, _)| txt == "$143")
        .cloned()
        .collect();
    assert_eq!(queries_143, vec![("$143".to_owned(), true)]);

    // Geometry: ranges[0] at top, band_padding = 0.34, per-row override on row 1.
    let plot = out.scene.plot_box;
    let categories: Vec<String> = spec.range_labels();
    let band = BandScale::new(
        &categories,
        (plot.y(), plot.bottom().unwrap()),
        FOOTBALL_FIELD_BAND_PADDING,
    )
    .unwrap();
    let bars = extract_clipped_bar_rects(&out.scene.primitives, plot);
    assert_eq!(bars.len(), 3);
    assert_eq!(bars[0].1, Some(custom_bar));
    assert_eq!(bars[1].1, Some(row_override));
    assert_eq!(bars[2].1, Some(custom_bar));
    for (idx, (rect, _)) in bars.iter().enumerate() {
        assert_eq!(rect.y(), band.start(idx).unwrap());
        assert_eq!(rect.height(), band.band_width());
    }
    assert!(bars[0].0.y() < bars[1].0.y() && bars[1].0.y() < bars[2].0.y());

    // Default monochrome fill falls back to theme.actual_color when bar_color is None.
    let mut monochrome = spec.clone();
    let (mono_ranges, mono_bar_color, _) = uniform_parts_mut(&mut monochrome);
    *mono_bar_color = None;
    mono_ranges[1].color = None;
    let out_mono = render_football_field(&monochrome, vp, &theme, &shaper).unwrap();
    for (_, fill) in extract_clipped_bar_rects(&out_mono.scene.primitives, out_mono.scene.plot_box)
    {
        assert_eq!(fill, Some(theme.actual_color));
    }

    // Exact FontMeasurer left_pad and right_pad parity with solve_plot_box.
    let val_style = TextMeasureStyle {
        families: &families,
        size: theme.typography.regular.value_size,
        weight: 500,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let max_left_w = ["$100", "$112", "$120"]
        .into_iter()
        .map(|s| f64::from(shaper.measure_text(s, &val_style).width.get()))
        .fold(0.0_f64, f64::max);
    let max_right_w = ["$143", "$160", "$150"]
        .into_iter()
        .map(|s| f64::from(shaper.measure_text(s, &val_style).width.get()))
        .fold(0.0_f64, f64::max);
    let expected_frame = solve_plot_box(
        &CartesianFrameSpec {
            orientation: ChartOrientation::Horizontal,
            categories: categories.clone(),
            domain_values: vec![100.0, 143.0, 112.0, 160.0, 120.0, 150.0],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::AutoFit,
            explicit_lim: None,
            band_padding: FOOTBALL_FIELD_BAND_PADDING,
            axis_label: None,
            value_fmt: spec.value_fmt.clone(),
            secondary_axis: None,
            forecast_start: None,
            forecast_tick_color: None,
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::non_negative("rp", (3.5 + max_right_w) as f32).unwrap(),
            left_pad: Pt::non_negative("lp", (3.5 + max_left_w) as f32).unwrap(),
            chrome: crate::charts::CartesianChrome::default(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out.scene.plot_box, expected_frame.plot_box);

    // Endpoint labels: weight 500, tnum = true, CapCenter; low==d_min clears Y category label,
    // high==d_max stays inside viewport right edge.
    let endpoint_labels: Vec<_> = out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.tnum && t.baseline == ChartTextBaseline::CapCenter && t.weight == 500 =>
            {
                Some(t)
            }
            _ => None,
        })
        .collect();
    assert_eq!(endpoint_labels.len(), 6);
    assert_eq!(
        endpoint_labels
            .iter()
            .map(|t| t.content.as_str())
            .collect::<Vec<_>>(),
        vec!["$100", "$143", "$112", "$160", "$120", "$150"]
    );
    let cat0 = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "DCF (Perpetuity)" => Some(t),
            _ => None,
        })
        .unwrap();
    let low0_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        endpoint_labels[0],
    ));
    let cat0_aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, cat0));
    assert!(cat0_aabb.right + 5.9 < low0_aabb.left);
    let high1_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        endpoint_labels[3],
    ));
    assert!(high1_aabb.right <= f64::from(vp.width().get()) - 5.9);

    // 2. showValues: false omits endpoint labels and sets left_pad = right_pad = 0pt.
    let mut no_vals = spec.clone();
    no_vals.show_values = false;
    let out_no_vals = render_football_field(&no_vals, vp, &theme, &shaper).unwrap();
    assert!(out_no_vals.diagnostics.is_empty());
    assert!(
        !out_no_vals
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.tnum && t.weight == 500))
    );
    assert!(out_no_vals.scene.plot_box.x() < out.scene.plot_box.x());
    assert!(out_no_vals.scene.plot_box.width() > out.scene.plot_box.width());
    let zero_pad_frame = solve_plot_box(
        &CartesianFrameSpec {
            orientation: ChartOrientation::Horizontal,
            categories,
            domain_values: vec![100.0, 143.0, 112.0, 160.0, 120.0, 150.0],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::AutoFit,
            explicit_lim: None,
            band_padding: FOOTBALL_FIELD_BAND_PADDING,
            axis_label: None,
            value_fmt: spec.value_fmt.clone(),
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
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out_no_vals.scene.plot_box, zero_pad_frame.plot_box);

    // 3. domainMode: ZeroAnchored includes 0.0.
    let mut anchored = spec;
    anchored.domain_mode = Some(ValueDomainMode::ZeroAnchored);
    let out_anchored = render_football_field(&anchored, vp, &theme, &shaper).unwrap();
    assert!(out_anchored.diagnostics.is_empty());
    assert!(
        out_anchored.scene.iter_leaves().any(|p| matches!(
            p,
            ChartPrimitive::Text(t) if t.content == "$0" && t.anchor == ChartTextAnchor::Middle
        )),
        "ZeroAnchored domainMode must include $0 tick"
    );

    // 4. Zero-crossing range emits vertical 0.0 axis spine (2 axis_color lines).
    let crossing = base_football_field(vec![
        range_row("Bear / Bull", -25.0, 45.0, Some(10.0), None),
        range_row("Consensus", 5.0, 35.0, None, None),
    ]);
    let out_cross = render_football_field(&crossing, vp, &theme, &shaper).unwrap();
    assert!(
        out_cross.diagnostics.is_empty(),
        "{:?}",
        out_cross.diagnostics
    );
    let axis_lines = iter_unclipped_leaves(&out_cross.scene.primitives)
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == theme.axis_color))
        .count();
    assert_eq!(
        axis_lines, 2,
        "zero-crossing domain must emit left spine + vertical zero baseline"
    );

    // 5. Constant low == high range expands domain finitely.
    let constant = base_football_field(vec![range_row("Spot", 125.0, 125.0, None, None)]);
    let out_const = render_football_field(&constant, vp, &theme, &shaper).unwrap();
    assert!(
        out_const.diagnostics.is_empty(),
        "{:?}",
        out_const.diagnostics
    );
}

#[test]
fn c04_scenario_5_midpoint_diamonds_legend_swatch_marker_and_explicit_legend() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = light_contrast_theme();
    let vp = ChartViewport::new(pt(480.0), pt(240.0)).unwrap();

    let dark_navy = rgb(0x00, 0x35, 0x6B);
    let pale_blue = rgb(0x9D, 0xC3, 0xE6);

    // 1. Sparse midpoints + point-range tick + referenceLine verify exact ClipRect paint order:
    //    rects (0..n) -> point ticks (0..n) -> midpoint diamonds (0..n) -> overlay mark clipped primitives.
    let mut spec = base_football_field(vec![
        range_row("Dark Bar", 100.0, 160.0, Some(130.0), Some(dark_navy)),
        range_row("No Mid", 110.0, 150.0, None, Some(dark_navy)),
        range_row("Pale Bar", 105.0, 155.0, Some(135.0), Some(pale_blue)),
        range_row("Point Tick", 125.0, 125.0, None, Some(dark_navy)),
    ]);
    spec.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 140.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: Some(StrokeStyle::Dashed),
    })];
    let out = render_football_field(&spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    // Omitted rangeLabel / midpointLabel emits NO legend (zero unclipped swatch Rect/Polygon primitives).
    assert!(
        !iter_unclipped_leaves(&out.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { .. } | ChartPrimitive::Polygon { .. }
        )),
        "omitted rangeLabel and midpointLabel must emit zero unclipped legend swatch primitives"
    );
    let children = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let kinds: Vec<&str> = children
        .iter()
        .map(|p| match p {
            ChartPrimitive::Rect { .. } => "rect",
            ChartPrimitive::Line { stroke, .. } if stroke.style == StrokeStyle::Solid => "tick",
            ChartPrimitive::Polygon { points, .. } if points.len() == 4 => "diamond",
            ChartPrimitive::Line { stroke, .. } if stroke.style == StrokeStyle::Dashed => "ref",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["rect", "rect", "rect", "tick", "diamond", "diamond", "ref"]
    );

    // Omitted midpointColor -> default contrast fill + 0.75pt solid bar_color stroke.
    let diamonds: Vec<_> = children
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } if points.len() == 4 => Some((points, *fill, stroke.unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(diamonds.len(), 2);
    // Dark navy bar -> white diamond fill, dark navy 0.75pt stroke.
    assert_eq!(diamonds[0].1, Some(theme.marker_halo_color));
    assert_eq!(diamonds[0].2.color, dark_navy);
    assert_eq!(diamonds[0].2.width, pt(0.75));
    assert_eq!(diamonds[0].2.style, StrokeStyle::Solid);
    let d0_cx = f64::from(diamonds[0].0[0].x.get());
    assert!((f64::from(diamonds[0].0[1].x.get()) - (d0_cx + 3.25 * 1.15)).abs() < 1e-3);
    // Pale blue bar -> dark label_color diamond fill, pale blue 0.75pt stroke.
    assert_eq!(diamonds[1].1, Some(theme.label_color));
    assert_eq!(diamonds[1].2.color, pale_blue);
    assert_eq!(diamonds[1].2.width, pt(0.75));

    // Compact viewport uses 2.5pt base diamond radius (optically scaled by 1.15x).
    let compact_vp = ChartViewport::new(pt(280.0), pt(175.0)).unwrap();
    let out_compact = render_football_field(&spec, compact_vp, &theme, &shaper).unwrap();
    let compact_diamond =
        clipped_children_for_plot(&out_compact.scene.primitives, out_compact.scene.plot_box)
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Polygon { points, .. } if points.len() == 4 => Some(points),
                _ => None,
            })
            .unwrap();
    let cdcx = f64::from(compact_diamond[0].x.get());
    assert!((f64::from(compact_diamond[1].x.get()) - (cdcx + 2.5 * 1.15)).abs() < 1e-3);

    // 2. Explicit midpointColor uses fill = midpointColor, stroke = marker_halo_color.
    let gold = rgb(217, 119, 6);
    let mut explicit_mid = spec.clone();
    explicit_mid.midpoint_color = Some(gold);
    *uniform_parts_mut(&mut explicit_mid).2 = Some("Valuation Range".to_owned());
    explicit_mid.midpoint_label = Some("Midpoint".to_owned());
    let out_exp = render_football_field(&explicit_mid, vp, &theme, &shaper).unwrap();
    assert!(out_exp.diagnostics.is_empty(), "{:?}", out_exp.diagnostics);
    for child in clipped_children_for_plot(&out_exp.scene.primitives, out_exp.scene.plot_box) {
        if let ChartPrimitive::Polygon { fill, stroke, .. } = child {
            assert_eq!(*fill, Some(gold));
            let s = stroke.unwrap();
            assert_eq!(s.color, theme.marker_halo_color);
            assert_eq!(s.width, pt(0.75));
        }
    }

    // Legend emits [rangeLabel, midpointLabel] at Top (y < plot_box.y) with Box + Diamond Marker.
    let legend_labels: Vec<_> = out_exp
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "Valuation Range" || t.content == "Midpoint" =>
            {
                Some(t)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        legend_labels
            .iter()
            .map(|t| t.content.as_str())
            .collect::<Vec<_>>(),
        vec!["Valuation Range", "Midpoint"]
    );
    assert!(legend_labels[0].position.y < out_exp.scene.plot_box.y());
    let legend_diamond = iter_unclipped_leaves(&out_exp.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } if points.len() == 4 => Some((points, *fill, stroke.unwrap())),
            _ => None,
        })
        .expect("expected Diamond legend swatch");
    assert_eq!(legend_diamond.1, Some(gold));
    assert_eq!(legend_diamond.2.color, theme.marker_halo_color);
    assert_eq!(legend_diamond.2.width, pt(0.75));
    let lcx = f64::from(legend_diamond.0[0].x.get());
    assert!((f64::from(legend_diamond.0[1].x.get()) - (lcx + 3.0 * 1.15)).abs() < 1e-3);

    // Legend diamond without explicit midpointColor derives fill/stroke from default_bar_color.
    let mut auto_legend = explicit_mid.clone();
    auto_legend.midpoint_color = None;
    *uniform_parts_mut(&mut auto_legend).1 = Some(pale_blue);
    let out_auto_leg = render_football_field(&auto_legend, vp, &theme, &shaper).unwrap();
    let auto_swatch_diamond = iter_unclipped_leaves(&out_auto_leg.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } if points.len() == 4 => Some((*fill, stroke.unwrap())),
            _ => None,
        })
        .unwrap();
    assert_eq!(auto_swatch_diamond.0, Some(theme.label_color));
    assert_eq!(auto_swatch_diamond.1.color, pale_blue);

    // 3. midpointLabel omitted when NO range specifies midpoint (unmapped CJK triggers zero MISSING_GLYPH).
    let mut no_mid = base_football_field(vec![range_row("DCF", 100.0, 150.0, None, None)]);
    *uniform_parts_mut(&mut no_mid).2 = Some("Range".to_owned());
    no_mid.midpoint_label = Some("隐藏中点".to_owned());
    let out_no_mid = render_football_field(&no_mid, vp, &theme, &shaper).unwrap();
    assert!(
        out_no_mid.diagnostics.is_empty(),
        "{:?}",
        out_no_mid.diagnostics
    );
    assert!(
        !out_no_mid
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "隐藏中点"))
    );
    assert!(
        !iter_unclipped_leaves(&out_no_mid.scene.primitives)
            .any(|p| matches!(p, ChartPrimitive::Polygon { .. }))
    );

    // 4. Sliver bar height (<= 0.83pt) omits diamonds cleanly without GeometryError.
    let mut sliver_ranges = Vec::new();
    for i in 0..80 {
        sliver_ranges.push(range_row(&format!("R{i}"), 100.0, 150.0, Some(125.0), None));
    }
    let mut sliver = base_football_field(sliver_ranges);
    sliver.show_values = false;
    let sliver_vp = ChartViewport::new(pt(400.0), pt(120.0)).unwrap();
    let out_sliver = render_football_field(&sliver, sliver_vp, &theme, &shaper).unwrap();
    let sliver_band = BandScale::new(
        &sliver.range_labels(),
        (
            out_sliver.scene.plot_box.y(),
            out_sliver.scene.plot_box.bottom().unwrap(),
        ),
        FOOTBALL_FIELD_BAND_PADDING,
    )
    .unwrap();
    assert!(
        f64::from(sliver_band.band_width().get()) <= 0.83,
        "expected sliver bar_h <= 0.83pt, got {}",
        sliver_band.band_width().get()
    );
    assert!(
        !clipped_children_for_plot(&out_sliver.scene.primitives, out_sliver.scene.plot_box)
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Polygon { .. })),
        "sliver bars must omit midpoint diamonds cleanly"
    );

    // 5. Boundary midpoints (interior & at domain edges): outside labels clear visible diamond tip
    //    without overflowing pre-measured left_pad / right_pad.
    let mut boundary = base_football_field(vec![
        range_row("Edge Left", 100.0, 140.0, Some(100.0), None),
        range_row("Edge Right", 120.0, 160.0, Some(160.0), None),
        range_row("Mid Left", 115.0, 145.0, Some(115.0), None),
        range_row("Mid Right", 115.0, 145.0, Some(145.0), None),
    ]);
    boundary.x_lim = Some((100.0, 160.0));
    let out_bnd = render_football_field(&boundary, vp, &theme, &shaper).unwrap();
    assert!(out_bnd.diagnostics.is_empty(), "{:?}", out_bnd.diagnostics);
    let bplot = out_bnd.scene.plot_box;
    let scale = LinearScale::new((100.0, 160.0), (bplot.x(), bplot.right().unwrap())).unwrap();
    let x_115 = f64::from(scale.map(115.0).unwrap().get());
    let x_145 = f64::from(scale.map(145.0).unwrap().get());
    let b_band = BandScale::new(
        &boundary.range_labels(),
        (bplot.y(), bplot.bottom().unwrap()),
        FOOTBALL_FIELD_BAND_PADDING,
    )
    .unwrap();
    let lbl_mid_left = out_bnd
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "$115" && t.position.y == b_band.center(2).unwrap() =>
            {
                Some(t)
            }
            _ => None,
        })
        .unwrap();
    // Diamond left outer tip is x_115 - (3.25 * 1.15 + 0.375) = x_115 - 4.1125; label clears by 3.5pt.
    let diamond_tip = 3.25 * 1.15 + 0.375;
    assert!(
        (f64::from(lbl_mid_left.position.x.get()) - (x_115 - diamond_tip - 3.5)).abs() < 1e-2,
        "interior boundary low label {} should clear diamond tip",
        lbl_mid_left.position.x.get()
    );
    let lbl_mid_right = out_bnd
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "$145" && t.position.y == b_band.center(3).unwrap() =>
            {
                Some(t)
            }
            _ => None,
        })
        .unwrap();
    assert!(
        (f64::from(lbl_mid_right.position.x.get()) - (x_145 + diamond_tip + 3.5)).abs() < 1e-2,
        "interior boundary high label {} should clear diamond tip",
        lbl_mid_right.position.x.get()
    );
    // Domain-edge boundary midpoints clamp anchor to plot_left / plot_right (no left_pad/right_pad overflow).
    let lbl_edge_left = out_bnd
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "$100" && t.position.y == b_band.center(0).unwrap() =>
            {
                Some(t)
            }
            _ => None,
        })
        .unwrap();
    assert!(
        (f64::from(lbl_edge_left.position.x.get()) - (f64::from(bplot.x().get()) - 3.5)).abs()
            < 1e-2
    );
    let lbl_edge_right = out_bnd
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "$160" && t.position.y == b_band.center(1).unwrap() =>
            {
                Some(t)
            }
            _ => None,
        })
        .unwrap();
    assert!(
        (f64::from(lbl_edge_right.position.x.get())
            - (f64::from(bplot.right().unwrap().get()) + 3.5))
            .abs()
            < 1e-2
    );
}

#[test]
fn c04_scenario_6_degenerate_point_ranges_and_quantized_zero_width_spans() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. Point range without midpoint -> vertical tick Line (1.5pt regular, 1.25pt compact), NO Rect, 1 label Right.
    //    Point range with midpoint -> NO Rect, NO vertical tick Line, Diamond Polygon, 1 label Right clearing tip.
    let spec = base_football_field(vec![
        range_row("Spot Tick", 120.0, 120.0, None, None),
        range_row("Spot Diamond", 140.0, 140.0, Some(140.0), None),
        range_row("Wide Range", 100.0, 160.0, None, None),
    ]);
    let out = render_football_field(&spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let plot = out.scene.plot_box;
    let bars = extract_clipped_bar_rects(&out.scene.primitives, plot);
    assert_eq!(bars.len(), 1, "only Wide Range emits a bar Rect");

    let children = clipped_children_for_plot(&out.scene.primitives, plot);
    let ticks: Vec<_> = children
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } => Some((*start, *end, *stroke)),
            _ => None,
        })
        .collect();
    assert_eq!(ticks.len(), 1, "only Spot Tick emits a vertical tick Line");
    assert_eq!(ticks[0].2.width, pt(1.5));
    assert_eq!(ticks[0].2.style, StrokeStyle::Solid);
    assert_eq!(ticks[0].2.color, theme.actual_color);
    let band = BandScale::new(
        &spec.range_labels(),
        (plot.y(), plot.bottom().unwrap()),
        FOOTBALL_FIELD_BAND_PADDING,
    )
    .unwrap();
    assert_eq!(ticks[0].0.y, band.start(0).unwrap());
    assert!(
        (f64::from(ticks[0].1.y.get())
            - (f64::from(band.start(0).unwrap().get()) + f64::from(band.band_width().get())))
        .abs()
            < 1e-3
    );

    // Compact viewport uses 1.25pt tick stroke width.
    let compact_vp = ChartViewport::new(pt(280.0), pt(180.0)).unwrap();
    let out_compact = render_football_field(&spec, compact_vp, &theme, &shaper).unwrap();
    let c_tick =
        clipped_children_for_plot(&out_compact.scene.primitives, out_compact.scene.plot_box)
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Line { stroke, .. } => Some(*stroke),
                _ => None,
            })
            .unwrap();
    assert_eq!(c_tick.width, pt(1.25));

    // Spot Tick & Spot Diamond each emit exactly ONE value label anchored Start (Right).
    let tick_labels: Vec<_> = out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.tnum && t.position.y == band.center(0).unwrap() => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(tick_labels.len(), 1);
    assert_eq!(tick_labels[0].content, "$120");
    assert_eq!(tick_labels[0].anchor, ChartTextAnchor::Start);
    assert!(
        (f64::from(tick_labels[0].position.x.get()) - (f64::from(ticks[0].0.x.get()) + 0.75 + 3.5))
            .abs()
            < 1e-2
    );

    let spot_diamonds: Vec<_> = children
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Polygon { points, .. } if points.len() == 4 => Some(points),
            _ => None,
        })
        .collect();
    assert_eq!(
        spot_diamonds.len(),
        1,
        "Spot Diamond must emit exactly 1 4-point Diamond Polygon inside ClipRect"
    );
    let spot_diamond_cx = f64::from(spot_diamonds[0][0].x.get());
    let spot_diamond_r = f64::from(spot_diamonds[0][1].x.get()) - spot_diamond_cx;
    let spot_diamond_r_eff = spot_diamond_r + 0.5 * 0.75;

    let diamond_labels: Vec<_> = out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.tnum && t.position.y == band.center(1).unwrap() => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(diamond_labels.len(), 1);
    assert_eq!(diamond_labels[0].content, "$140");
    assert_eq!(diamond_labels[0].anchor, ChartTextAnchor::Start);
    assert!(
        (f64::from(diamond_labels[0].position.x.get())
            - (spot_diamond_cx + spot_diamond_r_eff + 3.5))
            .abs()
            < 1e-2,
        "Spot Diamond label {} must clear visible diamond right tip {}",
        diamond_labels[0].position.x.get(),
        spot_diamond_cx + spot_diamond_r_eff + 3.5
    );

    // 2. Point-range vertical tick registered in SeriesObstacles.segments: differential check
    //    where TopRight refLine label crosses the top row's vertical tick at 120 (forcing TopLeft)
    //    versus staying TopRight when the tick sits away at 155.
    let obs_vp = ChartViewport::new(pt(460.0), pt(160.0)).unwrap();
    let make_tick_obs = |tick_val: f64| {
        let mut s = base_football_field(vec![
            range_row("R0", tick_val, tick_val, None, None),
            range_row("R1", 155.0, 155.0, None, None),
            range_row("R2", 155.0, 155.0, None, None),
            range_row("R3", 155.0, 155.0, None, None),
            range_row("R4", 155.0, 155.0, None, None),
            range_row("R5", 155.0, 155.0, None, None),
        ]);
        s.x_lim = Some((100.0, 160.0));
        s.show_values = false;
        s.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 118.0,
            label: Some("Ref Tick Check".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        })];
        render_football_field(&s, obs_vp, &theme, &shaper).unwrap()
    };
    let out_clear = make_tick_obs(155.0);
    let out_blocked = make_tick_obs(120.0);
    let find_ref_anchor = |out: &crate::charts::ChartOutput| {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "Ref Tick Check" => Some(t.anchor),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(find_ref_anchor(&out_clear), ChartTextAnchor::Start);
    assert_eq!(
        find_ref_anchor(&out_blocked),
        ChartTextAnchor::End,
        "vertical tick must be registered as a SeriesObstacles segment"
    );

    // 3. Point range flips Left when Right hits an in-range vertical referenceLine.
    let mut flip_point = base_football_field(vec![range_row("Spot", 130.0, 130.0, None, None)]);
    flip_point.x_lim = Some((100.0, 160.0));
    flip_point.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 132.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    let out_flip = render_football_field(&flip_point, vp, &theme, &shaper).unwrap();
    assert!(
        out_flip.diagnostics.is_empty(),
        "{:?}",
        out_flip.diagnostics
    );
    let flipped_lbl = out_flip
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$130" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(flipped_lbl.anchor, ChartTextAnchor::End);

    // 4. All-point-range chart yields left_pad == 0pt.
    let all_pts = base_football_field(vec![
        range_row("P1", 100.0, 100.0, None, None),
        range_row("P2", 150.0, 150.0, Some(150.0), None),
    ]);
    let out_all_pts = render_football_field(&all_pts, vp, &theme, &shaper).unwrap();
    let families = ["Instrument Sans"];
    let val_style = TextMeasureStyle {
        families: &families,
        size: theme.typography.regular.value_size,
        weight: 500,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let right_w = f64::from(shaper.measure_text("$150", &val_style).width.get());
    let expected_all_pts = solve_plot_box(
        &CartesianFrameSpec {
            orientation: ChartOrientation::Horizontal,
            categories: vec!["P1".to_owned(), "P2".to_owned()],
            domain_values: vec![100.0, 100.0, 150.0, 150.0],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::AutoFit,
            explicit_lim: None,
            band_padding: FOOTBALL_FIELD_BAND_PADDING,
            axis_label: None,
            value_fmt: all_pts.value_fmt.clone(),
            secondary_axis: None,
            forecast_start: None,
            forecast_tick_color: None,
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::non_negative("rp", (3.5 + right_w) as f32).unwrap(),
            left_pad: Pt::ZERO,
            chrome: crate::charts::CartesianChrome::default(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out_all_pts.scene.plot_box, expected_all_pts.plot_box);

    // 5. Sub-f32 low < high omits Rect AND vertical tick while emitting BOTH low and high outside labels.
    let sub_hi = 150.0 + 1.0e-12;
    assert!(150.0 < sub_hi, "must be strictly distinct in f64");
    let tiny_span = base_football_field(vec![
        range_row("Wide", 100.0, 200.0, None, None),
        range_row("SubF32", 150.0, sub_hi, None, None),
    ]);
    let out_tiny = render_football_field(&tiny_span, vp, &theme, &shaper).unwrap();
    assert!(
        out_tiny.diagnostics.is_empty(),
        "{:?}",
        out_tiny.diagnostics
    );
    assert_eq!(
        extract_clipped_bar_rects(&out_tiny.scene.primitives, out_tiny.scene.plot_box).len(),
        1
    );
    assert!(
        !clipped_children_for_plot(&out_tiny.scene.primitives, out_tiny.scene.plot_box)
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Line { .. })),
        "sub-f32 low < high must NOT emit a vertical point tick"
    );
    let sub_labels: Vec<_> = out_tiny
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$150" && t.weight == 500 => Some(t.anchor),
            _ => None,
        })
        .collect();
    assert_eq!(
        sub_labels,
        vec![ChartTextAnchor::End, ChartTextAnchor::Start]
    );
}

#[test]
fn c04_scenario_7_ref_line_avoidance_wcag_contrast_and_collision_diagnostics() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let light = light_contrast_theme();
    let dark = dark_contrast_theme();
    let vp = ChartViewport::new(pt(480.0), pt(220.0)).unwrap();

    // 1. Exact verified WCAG 2.1 contrast outcomes on choose_contrasting_color.
    let dark_navy = rgb(0x00, 0x35, 0x6B);
    let pale_blue = rgb(0x9D, 0xC3, 0xE6);
    let sky_blue = rgb(0x6B, 0xA8, 0xE5);
    let mid_gray = rgb(0x73, 0x73, 0x73);
    let charcoal = rgb(0x40, 0x40, 0x40);
    let translucent_navy = rgba(0x00, 0x35, 0x6B, 0x33);
    let transparent = rgba(0x00, 0x00, 0x00, 0x00);

    assert_eq!(
        choose_contrasting_color(
            dark_navy,
            light.marker_halo_color,
            light.label_color,
            light.marker_halo_color
        ),
        rgb(0xFF, 0xFF, 0xFF)
    );
    assert_eq!(
        choose_contrasting_color(
            pale_blue,
            light.marker_halo_color,
            light.label_color,
            light.marker_halo_color
        ),
        rgb(0x26, 0x26, 0x26)
    );
    assert_eq!(
        choose_contrasting_color(
            sky_blue,
            dark.marker_halo_color,
            dark.label_color,
            dark.marker_halo_color
        ),
        rgb(0x17, 0x17, 0x17)
    );
    assert_eq!(
        choose_contrasting_color(
            mid_gray,
            dark.marker_halo_color,
            dark.label_color,
            dark.marker_halo_color
        ),
        rgb(0x17, 0x17, 0x17)
    );
    assert_eq!(
        choose_contrasting_color(
            charcoal,
            dark.marker_halo_color,
            dark.label_color,
            dark.marker_halo_color
        ),
        rgb(0xE5, 0xE5, 0xE5)
    );
    assert_eq!(
        choose_contrasting_color(
            translucent_navy,
            light.marker_halo_color,
            light.label_color,
            light.marker_halo_color
        ),
        light.label_color
    );
    assert_eq!(
        choose_contrasting_color(
            transparent,
            light.marker_halo_color,
            light.label_color,
            light.marker_halo_color
        ),
        light.label_color
    );
    assert_eq!(
        choose_contrasting_color(
            transparent,
            dark.marker_halo_color,
            dark.label_color,
            dark.marker_halo_color
        ),
        dark.label_color
    );
    // Exact equal-contrast tie with distinct Rgba inputs breaks deterministically toward
    // `primary` in both argument orders while also exercising candidate alpha compositing
    // (both composite to `charcoal`, giving exact 1.0 == 1.0 WCAG contrast).
    let tie_transparent = rgba(0xFF, 0x00, 0x00, 0x00);
    let tie_opaque = charcoal;
    assert_ne!(tie_transparent, tie_opaque);
    assert_eq!(
        choose_contrasting_color(charcoal, tie_opaque, tie_transparent, tie_opaque),
        tie_transparent
    );
    assert_eq!(
        choose_contrasting_color(charcoal, tie_transparent, tie_opaque, tie_transparent),
        tie_opaque
    );

    // 2. Rendered inside-bar contrast across light and dark bars when in-range referenceLines block both outside sides.
    let cases = [
        (&light, dark_navy, rgb(0xFF, 0xFF, 0xFF)),
        (&light, pale_blue, rgb(0x26, 0x26, 0x26)),
        (&light, translucent_navy, light.label_color),
        (&light, transparent, light.label_color),
        (&dark, sky_blue, rgb(0x17, 0x17, 0x17)),
        (&dark, mid_gray, rgb(0x17, 0x17, 0x17)),
        (&dark, charcoal, rgb(0xE5, 0xE5, 0xE5)),
    ];
    for (active_theme, bar_fill, expected_text) in cases {
        let mut s = base_football_field(vec![range_row("DCF", 120.0, 180.0, None, Some(bar_fill))]);
        s.x_lim = Some((100.0, 200.0));
        s.marks = vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 118.0,
                label: None,
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 182.0,
                label: None,
                label_placement: None,
                color: None,
                line_style: None,
            }),
        ];
        let out = render_football_field(&s, vp, active_theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let low_lbl = out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "$120" && t.weight == 500 => Some(t),
                _ => None,
            })
            .unwrap();
        let high_lbl = out
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "$180" && t.weight == 500 => Some(t),
                _ => None,
            })
            .unwrap();
        assert_eq!(low_lbl.anchor, ChartTextAnchor::Start, "low flipped inside");
        assert_eq!(high_lbl.anchor, ChartTextAnchor::End, "high flipped inside");
        assert_eq!(low_lbl.color, expected_text, "fill={bar_fill:?}");
        assert_eq!(high_lbl.color, expected_text, "fill={bar_fill:?}");
    }

    // 2b. Differential boundary test strictly inside vs strictly outside the vertical referenceLine
    //     avoidance band (`half_band = 0.5 * ref_stroke_w + 1.5pt = 2.0pt` regular).
    let mut band_base =
        base_football_field(vec![range_row("DCF", 120.0, 180.0, None, Some(dark_navy))]);
    band_base.x_lim = Some((100.0, 200.0));
    let out_base = render_football_field(&band_base, vp, &light, &shaper).unwrap();
    let base_plot = out_base.scene.plot_box;
    let base_scale =
        LinearScale::new((100.0, 200.0), (base_plot.x(), base_plot.right().unwrap())).unwrap();
    let base_low_lbl = out_base
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$120" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    let low_out_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &light.font_families,
        base_low_lbl,
    ));
    let half_band = 0.5 * 1.0 + 1.5; // 2.0pt regular
    let plot_left_f = f64::from(base_plot.x().get());
    let plot_w_f = f64::from(base_plot.width().get());
    let val_at_x = |x: f64| 100.0 + ((x - plot_left_f) / plot_w_f) * 100.0;

    let v_strictly_inside = val_at_x(low_out_aabb.right + half_band - 0.1);
    let v_strictly_outside = val_at_x(low_out_aabb.right + half_band + 0.1);
    assert!(
        f64::from(base_scale.map(v_strictly_inside).unwrap().get()) - half_band
            < low_out_aabb.right
    );
    assert!(
        f64::from(base_scale.map(v_strictly_outside).unwrap().get()) - half_band
            > low_out_aabb.right
    );

    let mut band_inside = band_base.clone();
    band_inside.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: v_strictly_inside,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    let out_inside = render_football_field(&band_inside, vp, &light, &shaper).unwrap();
    let low_inside = out_inside
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$120" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        low_inside.anchor,
        ChartTextAnchor::Start,
        "refLine strictly inside 2.0pt half_band must flip low label inside"
    );
    assert_eq!(low_inside.color, rgb(0xFF, 0xFF, 0xFF));

    let mut band_outside = band_base;
    band_outside.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: v_strictly_outside,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    let out_outside = render_football_field(&band_outside, vp, &light, &shaper).unwrap();
    let low_outside = out_outside
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$120" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        low_outside.anchor,
        ChartTextAnchor::End,
        "refLine strictly outside 2.0pt half_band must keep low label outside"
    );
    assert_eq!(low_outside.color, light.label_color);

    // 2c. `(In, In)` sibling clearance rejection: each inside label fits individually,
    //     yet `low_in.right + inside_pad_x > high_in.left`, so `(In, Out)` wins via `combo_idx`
    //     tie-break when both outside labels cross vertical referenceLines, and the right
    //     referenceLine breaks into >= 2 segments around the outside high label.
    let mut sibling_spec =
        base_football_field(vec![range_row("DCF", 140.0, 150.0, None, Some(dark_navy))]);
    sibling_spec.x_lim = Some((100.0, 200.0));
    sibling_spec.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 138.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 152.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        }),
    ];
    let out_sib = render_football_field(&sibling_spec, vp, &light, &shaper).unwrap();
    assert!(out_sib.diagnostics.is_empty(), "{:?}", out_sib.diagnostics);

    let sib_bars = extract_clipped_bar_rects(&out_sib.scene.primitives, out_sib.scene.plot_box);
    assert_eq!(sib_bars.len(), 1);
    let sib_bar_aabb = Aabb::from_rect(sib_bars[0].0);
    let families = ["Instrument Sans"];
    let val_style = TextMeasureStyle {
        families: &families,
        size: light.typography.regular.value_size,
        weight: 500,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let w_low = f64::from(shaper.measure_text("$140", &val_style).width.get());
    let w_high = f64::from(shaper.measure_text("$150", &val_style).width.get());
    let inside_pad_x = 3.5;
    let low_in_right = sib_bar_aabb.left + inside_pad_x + w_low;
    let high_in_left = sib_bar_aabb.right - inside_pad_x - w_high;
    assert!(
        low_in_right + inside_pad_x <= sib_bar_aabb.right,
        "low_in must fit individually inside the bar"
    );
    assert!(
        high_in_left >= sib_bar_aabb.left + inside_pad_x,
        "high_in must fit individually inside the bar"
    );
    assert!(
        low_in_right + inside_pad_x > high_in_left,
        "(In, In) must fail sibling clearance check"
    );

    let sib_low = out_sib
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$140" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    let sib_high = out_sib
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$150" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        sib_low.anchor,
        ChartTextAnchor::Start,
        "(In, Out) selects low inside"
    );
    assert_eq!(sib_low.color, rgb(0xFF, 0xFF, 0xFF));
    assert_eq!(
        sib_high.anchor,
        ChartTextAnchor::Start,
        "(In, Out) keeps high outside"
    );
    assert_eq!(sib_high.color, light.label_color);

    let sib_scale = LinearScale::new(
        (100.0, 200.0),
        (
            out_sib.scene.plot_box.x(),
            out_sib.scene.plot_box.right().unwrap(),
        ),
    )
    .unwrap();
    let left_ref_x = sib_scale.map(138.0).unwrap();
    let right_ref_x = sib_scale.map(152.0).unwrap();
    let sib_children = clipped_children_for_plot(&out_sib.scene.primitives, out_sib.scene.plot_box);
    let left_ref_segs = sib_children
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, stroke, .. }
                    if stroke.style == StrokeStyle::Dashed && start.x == left_ref_x
            )
        })
        .count();
    let right_ref_segs = sib_children
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { start, stroke, .. }
                    if stroke.style == StrokeStyle::Dashed && start.x == right_ref_x
            )
        })
        .count();
    assert_eq!(
        left_ref_segs, 1,
        "left referenceLine stays unbroken after low flips inside"
    );
    assert!(
        right_ref_segs >= 2,
        "right referenceLine must break into >= 2 segments around outside high label, got {right_ref_segs}"
    );

    // 3. Single-side flip against corner legend_card_box (UpperRight blocks high outside label of row 0).
    let mut corner_spec = base_football_field(vec![
        range_row("Row 0", 110.0, 170.0, None, Some(dark_navy)),
        range_row("Row 1", 110.0, 145.0, None, Some(dark_navy)),
        range_row("Row 2", 110.0, 140.0, None, Some(dark_navy)),
        range_row("Row 3", 110.0, 135.0, None, Some(dark_navy)),
        range_row("Row 4", 110.0, 130.0, None, Some(dark_navy)),
    ]);
    corner_spec.x_lim = Some((100.0, 200.0));
    *uniform_parts_mut(&mut corner_spec).2 = Some("Valuation Range".to_owned());
    corner_spec.legend_loc = Some(ChartLegendLoc::UpperRight);
    let out_corner = render_football_field(&corner_spec, vp, &light, &shaper).unwrap();
    assert!(
        out_corner.diagnostics.is_empty(),
        "{:?}",
        out_corner.diagnostics
    );
    let top_high = out_corner
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$170" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(top_high.anchor, ChartTextAnchor::End);
    assert_eq!(top_high.color, rgb(0xFF, 0xFF, 0xFF));

    // 4. Narrow bar keeps label outside AND vertical referenceLine breaks around it (2+ segments).
    let mut narrow = base_football_field(vec![range_row("Tight", 148.0, 152.0, None, None)]);
    narrow.x_lim = Some((100.0, 200.0));
    narrow.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 155.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: Some(StrokeStyle::Dashed),
    })];
    let out_narrow = render_football_field(&narrow, vp, &light, &shaper).unwrap();
    assert!(
        out_narrow.diagnostics.is_empty(),
        "{:?}",
        out_narrow.diagnostics
    );
    let tight_high = out_narrow
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$152" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        tight_high.anchor,
        ChartTextAnchor::Start,
        "narrow bar stays outside"
    );
    assert_eq!(tight_high.color, light.label_color);
    let ref_segs = clipped_children_for_plot(
        &out_narrow.scene.primitives,
        out_narrow.scene.plot_box,
    )
    .iter()
    .filter(
        |p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.style == StrokeStyle::Dashed),
    )
    .count();
    assert!(
        ref_segs >= 2,
        "vertical referenceLine must break around outside label, got {ref_segs} segment(s)"
    );

    // 5. Diamond-blocked bar keeps label outside when midpoint diamond leaves insufficient room.
    let mut diamond_blocked =
        base_football_field(vec![range_row("Blocked", 120.0, 180.0, Some(122.0), None)]);
    diamond_blocked.x_lim = Some((100.0, 200.0));
    diamond_blocked.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 118.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    let out_db = render_football_field(&diamond_blocked, vp, &light, &shaper).unwrap();
    let db_low = out_db
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$120" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        db_low.anchor,
        ChartTextAnchor::End,
        "diamond blocks low inside-flip"
    );

    // 6. Short bar height (bar_h < text height) refuses inside-flip.
    let short_rows: Vec<_> = (0..18)
        .map(|i| range_row(&format!("M{i}"), 120.0, 180.0, None, None))
        .collect();
    let mut short_spec = base_football_field(short_rows);
    short_spec.x_lim = Some((100.0, 200.0));
    short_spec.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 118.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    let short_vp = ChartViewport::new(pt(480.0), pt(160.0)).unwrap();
    let out_short = render_football_field(&short_spec, short_vp, &light, &shaper).unwrap();
    let short_low = out_short
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$120" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        short_low.anchor,
        ChartTextAnchor::End,
        "short bar keeps label outside"
    );

    // 7. Out-of-range referenceLine never triggers inside-flip.
    let mut oor_ref = base_football_field(vec![range_row("DCF", 100.0, 180.0, None, None)]);
    oor_ref.x_lim = Some((100.0, 200.0));
    oor_ref.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 98.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    let out_oor = render_football_field(&oor_ref, vp, &light, &shaper).unwrap();
    assert_eq!(out_oor.scene.clip_state, ChartClipState::Clipped);
    let oor_low = out_oor
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$100" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        oor_low.anchor,
        ChartTextAnchor::End,
        "out-of-range referenceLine must never trigger inside-flip"
    );

    // 8. Unresolvable collision diagnostic message prefixes.
    let mut cramped_vals = base_football_field(
        (0..24)
            .map(|i| range_row(&format!("R{i}"), 120.0, 180.0, None, None))
            .collect(),
    );
    cramped_vals.show_values = true;
    let out_col_vals = render_football_field(&cramped_vals, short_vp, &light, &shaper).unwrap();
    let diag_vals = out_col_vals
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION with show_values: true");
    assert!(
        diag_vals.message.starts_with("chart value labels overlap"),
        "got `{}`",
        diag_vals.message
    );

    let mut cramped_no_vals = base_football_field(vec![range_row("DCF", 100.0, 200.0, None, None)]);
    cramped_no_vals.show_values = false;
    cramped_no_vals.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 150.0,
            label: Some("Very Long Reference Label One".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 150.0,
            label: Some("Very Long Reference Label Two".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 150.0,
            label: Some("Very Long Reference Label Three".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 150.0,
            label: Some("Very Long Reference Label Four".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 150.0,
            label: Some("Very Long Reference Label Five".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        }),
    ];
    let out_col_no_vals = render_football_field(&cramped_no_vals, vp, &light, &shaper).unwrap();
    let diag_no_vals = out_col_no_vals
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION with show_values: false");
    assert!(
        diag_no_vals.message.starts_with("chart labels overlap"),
        "got `{}`",
        diag_no_vals.message
    );
}

#[test]
fn c04_scenario_8_xlim_clipping_too_small_missing_glyph_parity_and_errors() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(240.0)).unwrap();

    // 1. Positive-only xLim with all ranges strictly inside stays Unclipped (never checks 0.0!).
    //    Exact boundary equality also stays Unclipped.
    let mut exact = base_football_field(vec![
        range_row("Exact", 100.0, 200.0, Some(150.0), None),
        range_row("Inside", 120.0, 180.0, None, None),
    ]);
    exact.x_lim = Some((100.0, 200.0));
    exact.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 200.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    let out_exact = render_football_field(&exact, vp, &theme, &shaper).unwrap();
    assert!(
        out_exact.diagnostics.is_empty(),
        "{:?}",
        out_exact.diagnostics
    );
    assert_eq!(out_exact.scene.clip_state, ChartClipState::Unclipped);

    // 2. Partial clips & wholly out-of-range bars (including point range & midpoint).
    let mut clipped = base_football_field(vec![
        range_row("Below", 40.0, 80.0, Some(60.0), None),
        range_row("PartialLeft", 80.0, 140.0, Some(110.0), None),
        range_row("PartialRight", 160.0, 240.0, Some(210.0), None),
        range_row("Above", 220.0, 260.0, None, None),
        range_row("PointOOR", 250.0, 250.0, None, None),
    ]);
    clipped.x_lim = Some((100.0, 200.0));
    let out_clip = render_football_field(&clipped, vp, &theme, &shaper).unwrap();
    assert!(
        out_clip.diagnostics.is_empty(),
        "{:?}",
        out_clip.diagnostics
    );
    assert_eq!(out_clip.scene.clip_state, ChartClipState::Clipped);

    let plot = out_clip.scene.plot_box;
    let bars = extract_clipped_bar_rects(&out_clip.scene.primitives, plot);
    assert_eq!(
        bars.len(),
        2,
        "only PartialLeft and PartialRight emit bar Rects"
    );
    let children = clipped_children_for_plot(&out_clip.scene.primitives, plot);
    let diamond_count = children
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Polygon { .. }))
        .count();
    assert_eq!(
        diamond_count, 1,
        "only in-range midpoint 110 emits a diamond"
    );
    let tick_count = children
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
        .count();
    assert_eq!(
        tick_count, 0,
        "out-of-range point range omits vertical tick"
    );

    // Wholly out-of-range bar labels clamp to plot_left / plot_right with no inside-flip.
    let lbl_40 = out_clip
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$40" => Some(t),
            _ => None,
        })
        .unwrap();
    let lbl_80_below = out_clip
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$80" && t.anchor == ChartTextAnchor::Start => {
                Some(t)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(lbl_40.anchor, ChartTextAnchor::End);
    assert!((f64::from(lbl_40.position.x.get()) - (f64::from(plot.x().get()) - 3.5)).abs() < 1e-2);
    assert!(
        (f64::from(lbl_80_below.position.x.get()) - (f64::from(plot.x().get()) + 3.5)).abs() < 1e-2
    );

    // 3. CHART_TOO_SMALL clears primitives, reports compact_mode + Unclipped, and preserves
    //    deduplicated pre-measured MISSING_GLYPHs in row order (low, then high).
    struct EndpointMissingMeasurer<'a>(&'a dyn FontMeasurer);
    impl FontMeasurer for EndpointMissingMeasurer<'_> {
        fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
            let mut m = self.0.measure_text(text, style);
            if style.weight == 500 && style.tnum {
                let cps: &[char] = match text {
                    "$11" => &['\u{E101}'],
                    "$22" => &['\u{E102}', '\u{E101}'],
                    "$33" => &['\u{E103}'],
                    "$44" => &['\u{E104}', '\u{E102}'],
                    _ => &[],
                };
                for (i, &cp) in cps.iter().enumerate() {
                    m.missing_glyphs.push(MissingGlyph {
                        run_index: 0,
                        byte_offset: i,
                        codepoint: cp,
                    });
                }
            }
            m
        }
        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            self.0.cap_height_pt(style)
        }
    }
    let tiny_vp = ChartViewport::new(pt(90.0), pt(60.0)).unwrap();
    let missing_measurer = EndpointMissingMeasurer(&shaper);
    for x_lim in [None, Some((15.0, 40.0))] {
        let mut s = base_football_field(vec![
            range_row("A", 11.0, 22.0, None, None),
            range_row("B", 33.0, 33.0, None, None),
            range_row("C", 33.0, 44.0, None, None),
        ]);
        s.x_lim = x_lim;
        let out_tiny = render_football_field(&s, tiny_vp, &theme, &missing_measurer).unwrap();
        assert!(out_tiny.scene.primitives.is_empty());
        assert_eq!(
            out_tiny.scene.compact_mode,
            ChartCompactMode::NarrowAndShort
        );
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
            .expect("expected pre-measured MISSING_GLYPH under CHART_TOO_SMALL");
        let p1 = mg.message.find("U+E101").unwrap();
        let p2 = mg.message.find("U+E102").unwrap();
        let p3 = mg.message.find("U+E103").unwrap();
        let p4 = mg.message.find("U+E104").unwrap();
        assert!(p1 < p2 && p2 < p3 && p3 < p4, "got `{}`", mg.message);
        assert_eq!(mg.message.matches("U+E101").count(), 1);
        assert_eq!(mg.message.matches("U+E102").count(), 1);
        assert_eq!(mg.message.matches("U+E103").count(), 1);
    }

    // 4. Direct programmatic ChartError checks.
    assert!(matches!(
        render_football_field(&base_football_field(vec![]), vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "ranges",
            ..
        })
    ));
    let ctrl_label = base_football_field(vec![range_row("\t  ", 1.0, 2.0, None, None)]);
    let err_ctrl = render_football_field(&ctrl_label, vp, &theme, &shaper).unwrap_err();
    assert!(err_ctrl.to_string().contains("control character"));

    assert!(matches!(
        render_football_field(
            &base_football_field(vec![range_row("   ", 1.0, 2.0, None, None)]),
            vp,
            &theme,
            &shaper,
        ),
        Err(ChartError::InvalidInput {
            field: "ranges",
            ..
        })
    ));
    assert!(matches!(
        render_football_field(
            &base_football_field(vec![range_row("A", f64::NAN, 2.0, None, None)]),
            vp,
            &theme,
            &shaper,
        ),
        Err(ChartError::InvalidInput {
            field: "ranges",
            ..
        })
    ));
    assert!(matches!(
        render_football_field(
            &base_football_field(vec![range_row("A", 1.0, f64::INFINITY, None, None)]),
            vp,
            &theme,
            &shaper,
        ),
        Err(ChartError::InvalidInput {
            field: "ranges",
            ..
        })
    ));
    assert!(matches!(
        render_football_field(
            &base_football_field(vec![range_row("A", 10.0, 5.0, None, None)]),
            vp,
            &theme,
            &shaper,
        ),
        Err(ChartError::InvalidInput {
            field: "ranges",
            ..
        })
    ));
    assert!(matches!(
        render_football_field(
            &base_football_field(vec![range_row(
                "A",
                5.0,
                10.0,
                Some(f64::NEG_INFINITY),
                None
            )]),
            vp,
            &theme,
            &shaper,
        ),
        Err(ChartError::InvalidInput {
            field: "ranges",
            ..
        })
    ));
    assert!(matches!(
        render_football_field(
            &base_football_field(vec![range_row("A", 5.0, 10.0, Some(4.9), None)]),
            vp,
            &theme,
            &shaper,
        ),
        Err(ChartError::InvalidInput {
            field: "ranges",
            ..
        })
    ));
    assert!(matches!(
        render_football_field(
            &base_football_field(vec![range_row("A", 5.0, 10.0, Some(10.1), None)]),
            vp,
            &theme,
            &shaper,
        ),
        Err(ChartError::InvalidInput {
            field: "ranges",
            ..
        })
    ));
    let mut bad_range_lbl = base_football_field(vec![range_row("A", 1.0, 2.0, None, None)]);
    *uniform_parts_mut(&mut bad_range_lbl).2 = Some("   ".to_owned());
    assert!(matches!(
        render_football_field(&bad_range_lbl, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "range_label",
            ..
        })
    ));
    let mut bad_mid_lbl = base_football_field(vec![range_row("A", 1.0, 2.0, None, None)]);
    bad_mid_lbl.midpoint_label = Some("Bad\nMid".to_owned());
    assert!(matches!(
        render_football_field(&bad_mid_lbl, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "midpoint_label",
            ..
        })
    ));
    let mut bad_xlim = base_football_field(vec![range_row("A", 1.0, 2.0, None, None)]);
    bad_xlim.x_lim = Some((5.0, 5.0));
    assert!(matches!(
        render_football_field(&bad_xlim, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "explicit_lim",
            ..
        })
    ));
    let mut bad_mark = base_football_field(vec![range_row("A", 1.0, 2.0, None, None)]);
    bad_mark.marks = vec![ChartMark::Callout(CalloutMark {
        category_index: 1,
        value: 1.5,
        text: "OOB".to_owned(),
        color: None,
        style: crate::spec::CalloutStyle::Card,
        leader_style: crate::spec::CalloutLeaderStyle::Straight,
        pointer: crate::spec::CalloutPointer::None,
    })];
    bad_mark.legend_ncol = NonZeroUsize::new(1);
    assert!(matches!(
        render_football_field(&bad_mark, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
}

#[test]
fn polish_scenario_12_point_range_midpoint_fill_and_tiny_bar_fallback() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let custom_color = rgb(14, 116, 144);

    // 1. Normal row height: point-range (`low == high`) with `midpoint: Some(low)` and
    // `midpoint_color: None` fills diamond with `range.color` and strokes with `marker_halo_color`.
    let spec = base_football_field(vec![range_row(
        "Current",
        50.0,
        50.0,
        Some(50.0),
        Some(custom_color),
    )]);
    let out = render_football_field(
        &spec,
        ChartViewport::new(pt(400.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let diamond = clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } if points.len() == 4 => Some((*fill, *stroke)),
            _ => None,
        })
        .expect("expected midpoint diamond on point-range row");
    assert_eq!(diamond.0, Some(custom_color));
    assert_eq!(diamond.1.unwrap().color, theme.marker_halo_color);

    // 2. Tiny row height (`bar_h <= 0.833pt`): falls back to vertical point-range tick line.
    let many_rows: Vec<_> = (0..80)
        .map(|i| range_row(&format!("R{i}"), 50.0, 50.0, Some(50.0), Some(custom_color)))
        .collect();
    let mut tiny_spec = base_football_field(many_rows);
    tiny_spec.show_values = false;
    tiny_spec.axis_label = None;
    let out_tiny = render_football_field(
        &tiny_spec,
        ChartViewport::new(pt(360.0), pt(120.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let tiny_band = BandScale::new(
        &(0..80).map(|i| format!("R{i}")).collect::<Vec<_>>(),
        (
            out_tiny.scene.plot_box.y(),
            out_tiny.scene.plot_box.bottom().unwrap(),
        ),
        FOOTBALL_FIELD_BAND_PADDING,
    )
    .unwrap()
    .band_width();
    assert!(
        tiny_band.get() <= 0.833,
        "expected bar_h <= 0.833pt, got {}",
        tiny_band.get()
    );
    let tiny_clipped =
        clipped_children_for_plot(&out_tiny.scene.primitives, out_tiny.scene.plot_box);
    let tick_count = tiny_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { start, end, stroke } if start.x == end.x && stroke.color == custom_color))
        .count();
    assert_eq!(tick_count, 80, "expected fallback point ticks on tiny rows");

    // 3. Scenario 7 height cap: medium-dense rows where 0.45 * bar_h caps the optically-scaled
    //    (1.15x) diamond so drawn half-extent + 0.5 * stroke.width <= 0.45 * bar_h.
    let capped_rows: Vec<_> = (0..18)
        .map(|i| range_row(&format!("M{i}"), 20.0, 80.0, Some(50.0), Some(custom_color)))
        .collect();
    let mut capped_spec = base_football_field(capped_rows);
    capped_spec.show_values = false;
    capped_spec.axis_label = None;
    let out_capped = render_football_field(
        &capped_spec,
        ChartViewport::new(pt(360.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let capped_bar_h = f64::from(
        BandScale::new(
            &(0..18).map(|i| format!("M{i}")).collect::<Vec<_>>(),
            (
                out_capped.scene.plot_box.y(),
                out_capped.scene.plot_box.bottom().unwrap(),
            ),
            FOOTBALL_FIELD_BAND_PADDING,
        )
        .unwrap()
        .band_width()
        .get(),
    );
    assert!(
        capped_bar_h > 0.833 && 0.45 * capped_bar_h < 3.5 * 1.15,
        "expected height cap to activate, got bar_h={capped_bar_h}"
    );
    let capped_clipped =
        clipped_children_for_plot(&out_capped.scene.primitives, out_capped.scene.plot_box);
    let capped_diamonds: Vec<_> = capped_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Polygon {
                points,
                stroke: Some(s),
                ..
            } if points.len() == 4 => {
                let half_h = 0.5 * f64::from(points[2].y.get() - points[0].y.get()).abs();
                Some(half_h + 0.5 * f64::from(s.width.get()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(capped_diamonds.len(), 18);
    for total_half_h in capped_diamonds {
        assert!(
            total_half_h <= 0.45 * capped_bar_h + 1e-4,
            "diamond total half height {total_half_h} exceeded 0.45 * bar_h ({})",
            0.45 * capped_bar_h
        );
    }
}

fn diverging_row(
    label: &str,
    low: f64,
    high: f64,
    midpoint: f64,
    low_color: Option<Rgba>,
    high_color: Option<Rgba>,
) -> DivergingFootballFieldRangeInput {
    DivergingFootballFieldRangeInput {
        label: label.to_owned(),
        low,
        high,
        midpoint,
        low_color,
        high_color,
    }
}

fn base_diverging_football_field(
    ranges: Vec<DivergingFootballFieldRangeInput>,
) -> FootballFieldInput {
    FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Diverging {
            ranges,
            low_color: None,
            high_color: None,
            low_label: None,
            high_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}").unwrap()),
        x_lim: None,
        domain_mode: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    }
}

fn extract_tagged_range_shapes(
    primitives: &[ChartPrimitive],
    range_index: usize,
) -> Vec<(
    Option<crate::charts::tag::ChartGeometryAnchor>,
    Vec<&ChartPrimitive>,
)> {
    let mut out = Vec::new();
    for prim in primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                out.extend(extract_tagged_range_shapes(children, range_index));
            }
            ChartPrimitive::Tagged { tag, children } => {
                if let crate::charts::ChartTag::Target {
                    target: crate::charts::ChartTarget::Range { range_index: idx },
                    part: crate::charts::ChartPart::Shape,
                    anchor,
                } = tag
                    && *idx == range_index
                {
                    out.push((*anchor, children.iter().collect()));
                }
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

#[test]
fn diverging_scenario_1_2_split_bars_seam_legend_overrides_and_tiny_ticks() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let light = light_contrast_theme();
    let dark = dark_contrast_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    // Scenario 1: two-sided, one-sided (upside & downside), and degenerate point rows with legend.
    let mut spec = base_diverging_football_field(vec![
        diverging_row("Revenue Growth", 82.0, 146.0, 110.0, None, None),
        diverging_row("Upside Only", 110.0, 138.0, 110.0, None, None),
        diverging_row("Downside Only", 91.0, 110.0, 110.0, None, None),
        diverging_row("Base Point", 110.0, 110.0, 110.0, None, None),
    ]);
    if let FootballFieldMode::Diverging {
        low_label,
        high_label,
        ..
    } = &mut spec.mode
    {
        *low_label = Some("Downside".to_owned());
        *high_label = Some("Upside".to_owned());
    }
    spec.midpoint_label = Some("Base".to_owned());

    let out = render_football_field(&spec, vp, &light, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let plot = out.scene.plot_box;
    let domain = match out.scene.domains {
        Some(crate::charts::ChartResolvedDomains::Horizontal { x }) => (x.min(), x.max()),
        other => panic!("expected Horizontal resolved domain, got {other:?}"),
    };
    let scale = LinearScale::new(domain, (plot.x(), plot.right().unwrap())).unwrap();
    let expected_x_mid = scale.map(110.0).unwrap();

    // Row 0 (two-sided): strictly ONE Tagged wrapper with BaselineX(x_mid) containing 2 rects meeting bit-for-bit.
    let row0_tagged = extract_tagged_range_shapes(&out.scene.primitives, 0);
    assert_eq!(
        row0_tagged.len(),
        1,
        "two-sided row must emit one Tagged Shape node"
    );
    assert_eq!(
        row0_tagged[0].0,
        Some(crate::charts::tag::ChartGeometryAnchor::BaselineX(
            expected_x_mid
        ))
    );
    assert_eq!(row0_tagged[0].1.len(), 2);
    let ChartPrimitive::Rect {
        rect: r0_low,
        fill: f0_low,
        stroke: s0_low,
        ..
    } = row0_tagged[0].1[0]
    else {
        panic!("expected lower Rect");
    };
    let ChartPrimitive::Rect {
        rect: r0_high,
        fill: f0_high,
        stroke: s0_high,
        ..
    } = row0_tagged[0].1[1]
    else {
        panic!("expected upper Rect");
    };
    assert_eq!(*f0_low, Some(light.negative_color));
    assert_eq!(*f0_high, Some(light.positive_color));
    assert!(s0_low.is_none() && s0_high.is_none());
    assert_eq!(
        r0_low.right(),
        Some(r0_high.x()),
        "lower and upper rects must meet bit-for-bit at seam_pt"
    );
    let seam_ulp_diff = r0_high
        .x()
        .get()
        .to_bits()
        .abs_diff(expected_x_mid.get().to_bits());
    assert!(
        seam_ulp_diff <= 1,
        "seam_pt ({}) must stay within <= 1 ULP of x_mid_pt ({})",
        r0_high.x().get(),
        expected_x_mid.get()
    );

    // Stress-test ULP seam exactness across varied domains & viewport widths.
    for width_pt in [317.3_f32, 389.7, 421.1, 513.9] {
        let stress_vp = ChartViewport::new(pt(width_pt), pt(180.0)).unwrap();
        let stress = base_diverging_football_field(vec![
            diverging_row("WACC", 13.7, 97.3, 41.3, None, None),
            diverging_row("Margin", 19.1, 88.9, 63.7, None, None),
        ]);
        let stress_out = render_football_field(&stress, stress_vp, &light, &shaper).unwrap();
        let s_plot = stress_out.scene.plot_box;
        let s_dom = match stress_out.scene.domains {
            Some(crate::charts::ChartResolvedDomains::Horizontal { x }) => (x.min(), x.max()),
            _ => panic!("expected Horizontal domain"),
        };
        let s_scale = LinearScale::new(s_dom, (s_plot.x(), s_plot.right().unwrap())).unwrap();
        for (idx, mid) in [(0, 41.3), (1, 63.7)] {
            let tagged = extract_tagged_range_shapes(&stress_out.scene.primitives, idx);
            assert_eq!(tagged.len(), 1);
            let [
                ChartPrimitive::Rect { rect: rl, .. },
                ChartPrimitive::Rect { rect: rh, .. },
            ] = tagged[0].1.as_slice()
            else {
                panic!("expected 2 rects");
            };
            assert_eq!(
                rl.right(),
                Some(rh.x()),
                "bit-for-bit seam failed at width={width_pt}"
            );
            let x_mid_pt = s_scale.map(mid).unwrap();
            assert!(
                rh.x().get().to_bits().abs_diff(x_mid_pt.get().to_bits()) <= 1,
                "seam drifted > 1 ULP from x_mid_pt at width={width_pt}"
            );
        }
    }

    // Row 1 (upside-only): strictly 1 upper rect colored positive_color.
    let row1_tagged = extract_tagged_range_shapes(&out.scene.primitives, 1);
    assert_eq!(row1_tagged.len(), 1);
    assert_eq!(row1_tagged[0].1.len(), 1);
    assert!(matches!(
        row1_tagged[0].1[0],
        ChartPrimitive::Rect { fill: Some(c), .. } if *c == light.positive_color
    ));

    // Row 2 (downside-only): strictly 1 lower rect colored negative_color.
    let row2_tagged = extract_tagged_range_shapes(&out.scene.primitives, 2);
    assert_eq!(row2_tagged.len(), 1);
    assert_eq!(row2_tagged[0].1.len(), 1);
    assert!(matches!(
        row2_tagged[0].1[0],
        ChartPrimitive::Rect { fill: Some(c), .. } if *c == light.negative_color
    ));

    // Row 3 (degenerate point row): zero Shape wrappers when diamond_r_pt > 0; diamond uses (label_color, marker_halo_color).
    assert!(extract_tagged_range_shapes(&out.scene.primitives, 3).is_empty());
    let diamonds: Vec<_> = clipped_children_for_plot(&out.scene.primitives, plot)
        .into_iter()
        .filter_map(|p| match p {
            ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            } if points.len() == 4 => Some((*fill, stroke.unwrap().color)),
            _ => None,
        })
        .collect();
    assert_eq!(diamonds.len(), 4);
    for (fill, stroke) in diamonds {
        assert_eq!(fill, Some(light.label_color));
        assert_eq!(stroke, light.marker_halo_color);
    }

    // Dark theme default midpoint diamonds also use (dark.label_color, dark.marker_halo_color).
    let out_dark = render_football_field(&spec, vp, &dark, &shaper).unwrap();
    assert!(
        out_dark.diagnostics.is_empty(),
        "{:?}",
        out_dark.diagnostics
    );
    for p in clipped_children_for_plot(&out_dark.scene.primitives, out_dark.scene.plot_box) {
        if let ChartPrimitive::Polygon {
            points,
            fill,
            stroke,
        } = p
            && points.len() == 4
        {
            assert_eq!(*fill, Some(dark.label_color));
            assert_eq!(stroke.unwrap().color, dark.marker_halo_color);
        }
    }

    // Legend order is [Downside, Upside, Base] at Top with Box + Box + Diamond swatches.
    let legend_texts: Vec<&str> = iter_unclipped_leaves(&out.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if matches!(t.content.as_str(), "Downside" | "Upside" | "Base") =>
            {
                assert!(t.position.y < plot.y(), "legend must default to Top");
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_texts, vec!["Downside", "Upside", "Base"]);

    // Tiny bar height (`diamond_r_pt == 0`) on degenerate diverging rows emits point tick in
    // `midpoint_color ?? theme.label_color` tagged Shape + Center.
    let tiny_rows: Vec<_> = (0..80)
        .map(|i| diverging_row(&format!("P{i}"), 50.0, 50.0, 50.0, None, None))
        .collect();
    let mut tiny_default = base_diverging_football_field(tiny_rows.clone());
    tiny_default.show_values = false;
    let tiny_vp = ChartViewport::new(pt(400.0), pt(120.0)).unwrap();
    let out_tiny_def = render_football_field(&tiny_default, tiny_vp, &light, &shaper).unwrap();
    let tiny_def_ticks: Vec<_> =
        clipped_children_for_plot(&out_tiny_def.scene.primitives, out_tiny_def.scene.plot_box)
            .into_iter()
            .filter_map(|p| match p {
                ChartPrimitive::Line { stroke, .. } => Some(stroke.color),
                _ => None,
            })
            .collect();
    assert_eq!(tiny_def_ticks.len(), 80);
    assert!(tiny_def_ticks.iter().all(|&c| c == light.label_color));
    let tiny_row0_tagged = extract_tagged_range_shapes(&out_tiny_def.scene.primitives, 0);
    assert_eq!(tiny_row0_tagged.len(), 1);
    assert!(matches!(
        tiny_row0_tagged[0].0,
        Some(crate::charts::tag::ChartGeometryAnchor::Center(_))
    ));

    let gold = rgb(0xD9, 0x77, 0x06);
    let mut tiny_explicit = base_diverging_football_field(tiny_rows);
    tiny_explicit.show_values = false;
    tiny_explicit.midpoint_color = Some(gold);
    let out_tiny_exp = render_football_field(&tiny_explicit, tiny_vp, &light, &shaper).unwrap();
    let tiny_exp_ticks: Vec<_> =
        clipped_children_for_plot(&out_tiny_exp.scene.primitives, out_tiny_exp.scene.plot_box)
            .into_iter()
            .filter_map(|p| match p {
                ChartPrimitive::Line { stroke, .. } => Some(stroke.color),
                _ => None,
            })
            .collect();
    assert_eq!(tiny_exp_ticks.len(), 80);
    assert!(tiny_exp_ticks.iter().all(|&c| c == gold));

    // Scenario 2: per-range `lowColor` / `highColor` override flips half paint AND inside-label
    // WCAG contrast while chart legend keeps chart-level `lowColor` / `highColor`.
    let dark_fill = rgb(0x00, 0x35, 0x6B);
    let pale_fill = rgb(0xE0, 0xF2, 0xFE);
    let mut override_spec = base_diverging_football_field(vec![
        diverging_row(
            "Inverted WACC",
            20.0,
            180.0,
            100.0,
            Some(pale_fill),
            Some(dark_fill),
        ),
        diverging_row("Normal Driver", 50.0, 150.0, 100.0, None, None),
    ]);
    if let FootballFieldMode::Diverging {
        low_color,
        high_color,
        low_label,
        high_label,
        ..
    } = &mut override_spec.mode
    {
        *low_color = Some(dark_fill);
        *high_color = Some(pale_fill);
        *low_label = Some("Downside".to_owned());
        *high_label = Some("Upside".to_owned());
    }
    override_spec.x_lim = Some((0.0, 200.0));
    override_spec.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 16.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 184.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        }),
    ];
    let out_ov = render_football_field(&override_spec, vp, &light, &shaper).unwrap();
    assert!(out_ov.diagnostics.is_empty(), "{:?}", out_ov.diagnostics);
    let ov_row0 = extract_tagged_range_shapes(&out_ov.scene.primitives, 0);
    let [
        ChartPrimitive::Rect {
            fill: Some(ov_low_fill),
            ..
        },
        ChartPrimitive::Rect {
            fill: Some(ov_high_fill),
            ..
        },
    ] = ov_row0[0].1.as_slice()
    else {
        panic!("expected 2 overridden rects");
    };
    assert_eq!(*ov_low_fill, pale_fill);
    assert_eq!(*ov_high_fill, dark_fill);

    // `$20` flipped inside pale lower half -> dark text (`light.label_color`);
    // `$180` flipped inside dark upper half -> white text (`light.marker_halo_color`).
    let lbl_20 = out_ov
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$20" => Some(t),
            _ => None,
        })
        .unwrap();
    let lbl_180 = out_ov
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$180" => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(lbl_20.anchor, ChartTextAnchor::Start);
    assert_eq!(lbl_20.color, light.label_color);
    assert_eq!(lbl_180.anchor, ChartTextAnchor::End);
    assert_eq!(lbl_180.color, light.marker_halo_color);

    // Legend box swatches still keep chart-level `low_color` (dark_fill) and `high_color` (pale_fill).
    let legend_box_fills: Vec<Rgba> = iter_unclipped_leaves(&out_ov.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                fill: Some(c),
                rect,
                ..
            } if rect.y() < out_ov.scene.plot_box.y() && (*c == dark_fill || *c == pale_fill) => {
                Some(*c)
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_box_fills, vec![dark_fill, pale_fill]);
}

#[test]
fn diverging_scenario_4_5_per_half_label_bounds_relocation_legend_filtering_and_errors() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let light = light_contrast_theme();
    let vp = ChartViewport::new(pt(480.0), pt(240.0)).unwrap();

    // Scenario 4a: Asymmetric bar where lower half `[100, 108]` is too narrow for `$100` while
    // upper half `[108, 190]` is wide. Reference line at 96 tries to push `$100` inside, yet
    // `$100` must NOT cross the midpoint seam into the upper half (stays outside), while
    // reference line at 194 pushes `$190` strictly inside `[108, 190]` clearing the diamond.
    let mut asym =
        base_diverging_football_field(vec![diverging_row("Asym", 100.0, 190.0, 108.0, None, None)]);
    asym.x_lim = Some((80.0, 210.0));
    asym.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 96.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 194.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        }),
    ];
    let out_asym = render_football_field(&asym, vp, &light, &shaper).unwrap();
    assert!(
        out_asym.diagnostics.is_empty(),
        "{:?}",
        out_asym.diagnostics
    );
    let lbl_100 = out_asym
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$100" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    let lbl_190 = out_asym
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$190" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        lbl_100.anchor,
        ChartTextAnchor::End,
        "narrow lower half must NOT allow low label to cross seam into upper half"
    );
    assert_eq!(lbl_190.anchor, ChartTextAnchor::End);
    let asym_plot = out_asym.scene.plot_box;
    let asym_scale =
        LinearScale::new((80.0, 210.0), (asym_plot.x(), asym_plot.right().unwrap())).unwrap();
    let seam_x = f64::from(asym_scale.map(108.0).unwrap().get());
    let lbl_190_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &light.font_families,
        lbl_190,
    ));
    assert!(
        lbl_190_aabb.left > seam_x + 3.5,
        "inside high label ({lbl_190_aabb:?}) must stay strictly right of seam ({seam_x})"
    );

    // Scenario 4b: One-sided upside-only row (`low == midpoint < high`) flanked by peers with a
    // callout at `low` (zero-width lower half -> `BarHostRect::Absent`): low label MUST NOT
    // relocate into the upper half; Stage 2 lifted stem keeps zero diagnostics.
    let mut one_sided_callout = base_diverging_football_field(vec![
        diverging_row("P1", 10.0, 90.0, 50.0, None, None),
        diverging_row("P2", 10.0, 90.0, 50.0, None, None),
        diverging_row("UpsideOnly", 50.0, 88.0, 50.0, None, None),
        diverging_row("P3", 10.0, 90.0, 50.0, None, None),
        diverging_row("P4", 10.0, 90.0, 50.0, None, None),
    ]);
    one_sided_callout.x_lim = Some((0.0, 100.0));
    one_sided_callout.marks = vec![ChartMark::Callout(CalloutMark {
        category_index: 2,
        value: 50.0,
        text: "Floor".to_owned(),
        color: Some(rgb(0xDC, 0x26, 0x26)),
        style: crate::spec::CalloutStyle::Card,
        leader_style: crate::spec::CalloutLeaderStyle::Straight,
        pointer: crate::spec::CalloutPointer::None,
    })];
    let out_os = render_football_field(&one_sided_callout, vp, &light, &shaper).unwrap();
    assert!(out_os.diagnostics.is_empty(), "{:?}", out_os.diagnostics);
    let lbl_50 = out_os
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$50" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        lbl_50.anchor,
        ChartTextAnchor::End,
        "zero-width lower half must never relocate low label into upper half"
    );

    // Scenario 4c: Clipped `xLim` where `midpoint` lies outside `xLim` (low=40, mid=60, high=160,
    // xLim=[80, 180]): only upper half emits, anchor clamps to plot_left, and low label stays outside.
    let mut clipped_mid = base_diverging_football_field(vec![diverging_row(
        "Clipped", 40.0, 160.0, 60.0, None, None,
    )]);
    clipped_mid.x_lim = Some((80.0, 180.0));
    clipped_mid.marks = vec![ChartMark::ReferenceLine(ReferenceLineMark {
        value: 81.0,
        label: None,
        label_placement: None,
        color: None,
        line_style: None,
    })];
    let out_cm = render_football_field(&clipped_mid, vp, &light, &shaper).unwrap();
    assert!(out_cm.diagnostics.is_empty(), "{:?}", out_cm.diagnostics);
    assert_eq!(out_cm.scene.clip_state, ChartClipState::Clipped);
    let cm_tagged = extract_tagged_range_shapes(&out_cm.scene.primitives, 0);
    assert_eq!(cm_tagged.len(), 1);
    assert_eq!(
        cm_tagged[0].1.len(),
        1,
        "only visible upper half should emit"
    );
    assert_eq!(
        cm_tagged[0].0,
        Some(crate::charts::tag::ChartGeometryAnchor::BaselineX(
            out_cm.scene.plot_box.x()
        )),
        "out-of-domain midpoint anchor must clamp to plot_left"
    );
    let lbl_40 = out_cm
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$40" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(lbl_40.anchor, ChartTextAnchor::End);

    // Scenario 5: Legend filtering on downside-only ranges omits `highLabel` (even with unmapped CJK
    // emitting zero MISSING_GLYPH), and all-degenerate ranges still emit `midpointLabel`.
    let mut down_only =
        base_diverging_football_field(vec![diverging_row("Risk", 70.0, 100.0, 100.0, None, None)]);
    if let FootballFieldMode::Diverging {
        low_label,
        high_label,
        ..
    } = &mut down_only.mode
    {
        *low_label = Some("Downside".to_owned());
        *high_label = Some("隐藏上行".to_owned());
    }
    down_only.midpoint_label = Some("Base".to_owned());
    let out_do = render_football_field(&down_only, vp, &light, &shaper).unwrap();
    assert!(out_do.diagnostics.is_empty(), "{:?}", out_do.diagnostics);
    let do_legend: Vec<&str> = iter_unclipped_leaves(&out_do.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if matches!(t.content.as_str(), "Downside" | "隐藏上行" | "Base") =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(do_legend, vec!["Downside", "Base"]);

    // All-degenerate rows still show `midpointLabel` while omitting `lowLabel` and `highLabel`.
    let mut all_degen =
        base_diverging_football_field(vec![diverging_row("Flat", 100.0, 100.0, 100.0, None, None)]);
    if let FootballFieldMode::Diverging {
        low_label,
        high_label,
        ..
    } = &mut all_degen.mode
    {
        *low_label = Some("Downside".to_owned());
        *high_label = Some("Upside".to_owned());
    }
    all_degen.midpoint_label = Some("Base".to_owned());
    let out_degen = render_football_field(&all_degen, vp, &light, &shaper).unwrap();
    assert!(
        out_degen.diagnostics.is_empty(),
        "{:?}",
        out_degen.diagnostics
    );
    let degen_legend: Vec<&str> = iter_unclipped_leaves(&out_degen.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if matches!(t.content.as_str(), "Downside" | "Upside" | "Base") =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(degen_legend, vec!["Base"]);

    // Raw-data legend filtering happens BEFORE xLim clipping: clipped upper half still keeps `highLabel`.
    let mut raw_clip_leg = base_diverging_football_field(vec![diverging_row(
        "ClippedHigh",
        60.0,
        160.0,
        120.0,
        None,
        None,
    )]);
    if let FootballFieldMode::Diverging {
        low_label,
        high_label,
        ..
    } = &mut raw_clip_leg.mode
    {
        *low_label = Some("Downside".to_owned());
        *high_label = Some("Upside".to_owned());
    }
    raw_clip_leg.x_lim = Some((50.0, 110.0));
    let out_rcl = render_football_field(&raw_clip_leg, vp, &light, &shaper).unwrap();
    let rcl_legend: Vec<&str> = iter_unclipped_leaves(&out_rcl.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if matches!(t.content.as_str(), "Downside" | "Upside") => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(rcl_legend, vec!["Downside", "Upside"]);

    // Programmatic diverging validation checks (`low_label`, `high_label`, non-finite/OOB midpoint).
    let mut bad_low_lbl =
        base_diverging_football_field(vec![diverging_row("A", 1.0, 3.0, 2.0, None, None)]);
    if let FootballFieldMode::Diverging { low_label, .. } = &mut bad_low_lbl.mode {
        *low_label = Some("  ".to_owned());
    }
    assert!(matches!(
        render_football_field(&bad_low_lbl, vp, &light, &shaper),
        Err(ChartError::InvalidInput {
            field: "low_label",
            ..
        })
    ));

    let mut bad_high_lbl =
        base_diverging_football_field(vec![diverging_row("A", 1.0, 3.0, 2.0, None, None)]);
    if let FootballFieldMode::Diverging { high_label, .. } = &mut bad_high_lbl.mode {
        *high_label = Some("Up\tBad".to_owned());
    }
    assert!(matches!(
        render_football_field(&bad_high_lbl, vp, &light, &shaper),
        Err(ChartError::InvalidInput {
            field: "high_label",
            ..
        })
    ));

    let bad_mid =
        base_diverging_football_field(vec![diverging_row("A", 1.0, 3.0, 4.0, None, None)]);
    assert!(matches!(
        render_football_field(&bad_mid, vp, &light, &shaper),
        Err(ChartError::InvalidInput {
            field: "ranges",
            ..
        })
    ));
}
