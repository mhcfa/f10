use std::num::NonZeroUsize;

use super::{
    RecordingMeasurer, bundled_latin_fonts, clipped_children_for_plot, extract_clipped_bar_rects,
    measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::marks::Aabb;
use crate::charts::theme::choose_contrasting_color;
use crate::charts::{
    BandScale, CalloutMark, CartesianFrameSpec, ChartClipState, ChartCompactMode, ChartError,
    ChartLegendLoc, ChartMark, ChartOrientation, ChartPrimitive, ChartRenderSpec, ChartTextAnchor,
    ChartTextBaseline, ChartTheme, ChartViewport, FOOTBALL_FIELD_BAND_PADDING, FootballFieldInput,
    FootballFieldRangeInput, LinearScale, ReferenceLineMark, ValueDomainMode, render_chart,
    render_football_field, solve_plot_box,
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
        ranges,
        bar_color: None,
        midpoint_color: None,
        range_label: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}").unwrap()),
        x_lim: None,
        domain_mode: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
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
    spec.bar_color = Some(custom_bar);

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
        .primitives
        .iter()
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
    let categories: Vec<String> = spec.ranges.iter().map(|r| r.label.clone()).collect();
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
        assert_eq!(rect.y(), band.start(idx).unwrap().unwrap());
        assert_eq!(rect.height(), band.band_width());
    }
    assert!(bars[0].0.y() < bars[1].0.y() && bars[1].0.y() < bars[2].0.y());

    // Default monochrome fill falls back to theme.actual_color when bar_color is None.
    let mut monochrome = spec.clone();
    monochrome.bar_color = None;
    monochrome.ranges[1].color = None;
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
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::non_negative("rp", (3.5 + max_right_w) as f32).unwrap(),
            left_pad: Pt::non_negative("lp", (3.5 + max_left_w) as f32).unwrap(),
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
        .primitives
        .iter()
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
        .primitives
        .iter()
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
            .primitives
            .iter()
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
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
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
        out_anchored.scene.primitives.iter().any(|p| matches!(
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
    let axis_lines = out_cross
        .scene
        .primitives
        .iter()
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
        !out.scene.primitives.iter().any(|p| matches!(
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
    explicit_mid.range_label = Some("Valuation Range".to_owned());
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
        .primitives
        .iter()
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
    let legend_diamond = out_exp
        .scene
        .primitives
        .iter()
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
    auto_legend.bar_color = Some(pale_blue);
    let out_auto_leg = render_football_field(&auto_legend, vp, &theme, &shaper).unwrap();
    let auto_swatch_diamond = out_auto_leg
        .scene
        .primitives
        .iter()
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
    no_mid.range_label = Some("Range".to_owned());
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
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "隐藏中点"))
    );
    assert!(
        !out_no_mid
            .scene
            .primitives
            .iter()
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
        &sliver
            .ranges
            .iter()
            .map(|r| r.label.clone())
            .collect::<Vec<_>>(),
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
        &boundary
            .ranges
            .iter()
            .map(|r| r.label.clone())
            .collect::<Vec<_>>(),
        (bplot.y(), bplot.bottom().unwrap()),
        FOOTBALL_FIELD_BAND_PADDING,
    )
    .unwrap();
    let lbl_mid_left = out_bnd
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "$115" && t.position.y == b_band.center(2).unwrap().unwrap() =>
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
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "$145" && t.position.y == b_band.center(3).unwrap().unwrap() =>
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
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "$100" && t.position.y == b_band.center(0).unwrap().unwrap() =>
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
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "$160" && t.position.y == b_band.center(1).unwrap().unwrap() =>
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
        &spec
            .ranges
            .iter()
            .map(|r| r.label.clone())
            .collect::<Vec<_>>(),
        (plot.y(), plot.bottom().unwrap()),
        FOOTBALL_FIELD_BAND_PADDING,
    )
    .unwrap();
    assert_eq!(ticks[0].0.y, band.start(0).unwrap().unwrap());
    assert!(
        (f64::from(ticks[0].1.y.get())
            - (f64::from(band.start(0).unwrap().unwrap().get())
                + f64::from(band.band_width().get())))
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
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.tnum && t.position.y == band.center(0).unwrap().unwrap() =>
            {
                Some(t)
            }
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
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.tnum && t.position.y == band.center(1).unwrap().unwrap() =>
            {
                Some(t)
            }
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
            .primitives
            .iter()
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
        .primitives
        .iter()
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
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::non_negative("rp", (3.5 + right_w) as f32).unwrap(),
            left_pad: Pt::ZERO,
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
        .primitives
        .iter()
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
            .primitives
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "$120" && t.weight == 500 => Some(t),
                _ => None,
            })
            .unwrap();
        let high_lbl = out
            .scene
            .primitives
            .iter()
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
        .primitives
        .iter()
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
        .primitives
        .iter()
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
        .primitives
        .iter()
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
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$140" && t.weight == 500 => Some(t),
            _ => None,
        })
        .unwrap();
    let sib_high = out_sib
        .scene
        .primitives
        .iter()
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
    corner_spec.range_label = Some("Valuation Range".to_owned());
    corner_spec.legend_loc = Some(ChartLegendLoc::UpperRight);
    let out_corner = render_football_field(&corner_spec, vp, &light, &shaper).unwrap();
    assert!(
        out_corner.diagnostics.is_empty(),
        "{:?}",
        out_corner.diagnostics
    );
    let top_high = out_corner
        .scene
        .primitives
        .iter()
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
        .primitives
        .iter()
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
        .primitives
        .iter()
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
        .primitives
        .iter()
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
        .primitives
        .iter()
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
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$40" => Some(t),
            _ => None,
        })
        .unwrap();
    let lbl_80_below = out_clip
        .scene
        .primitives
        .iter()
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
    bad_range_lbl.range_label = Some("   ".to_owned());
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
