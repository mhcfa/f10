use super::iter_unclipped_leaves;
use crate::charts::bars::{TOTAL_LABEL_WEIGHT, VALUE_LABEL_WEIGHT};
use crate::charts::cartesian::LegendSwatch;
use crate::charts::variance_bridge::{
    VARIANCE_BRIDGE_BAND_PADDING, VarianceBridgeInput, VarianceBridgeStepInput,
    accumulate_bridge_steps, render_variance_bridge,
};
use crate::charts::{
    BandScale, BridgeStepKind, CalloutMark, ChartClipState, ChartCompactMode, ChartError,
    ChartLegendLoc, ChartMark, ChartPrimitive, ChartRenderSpec, ChartText, ChartTextAnchor,
    ChartTextBaseline, ChartViewport, LinearScale, ReferenceLineMark, render_chart,
};
use crate::diagnostic::DiagnosticCode;
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, TextShaper};

use super::{bundled_latin_fonts, pt, rgb, sample_theme};

fn total_step(label: &str, value: f64) -> VarianceBridgeStepInput {
    VarianceBridgeStepInput {
        label: label.to_owned(),
        kind: BridgeStepKind::Total,
        value,
        color: None,
        value_label: None,
    }
}

fn delta_step(label: &str, value: f64) -> VarianceBridgeStepInput {
    VarianceBridgeStepInput {
        label: label.to_owned(),
        kind: BridgeStepKind::Delta,
        value,
        color: None,
        value_label: None,
    }
}

fn base_bridge_input(steps: Vec<VarianceBridgeStepInput>) -> VarianceBridgeInput {
    VarianceBridgeInput {
        steps,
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
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    }
}

fn extract_clipped_children(primitives: &[ChartPrimitive], plot_box: Rect) -> Vec<&ChartPrimitive> {
    for prim in primitives {
        if let ChartPrimitive::ClipRect { rect, children } = prim
            && *rect == plot_box
        {
            return ChartPrimitive::iter_leaves(children).collect();
        }
    }
    panic!("expected ClipRect matching plot_box {plot_box:?}");
}

fn extract_bar_rects(primitives: &[ChartPrimitive], plot_box: Rect) -> Vec<(Rect, Option<Rgba>)> {
    let mut out = Vec::new();
    for child in extract_clipped_children(primitives, plot_box) {
        if let ChartPrimitive::Rect {
            rect,
            radius,
            fill,
            stroke,
        } = child
        {
            assert_eq!(
                *radius,
                Pt::ZERO,
                "varianceBridge bars must use radius = 0pt"
            );
            assert!(stroke.is_none(), "varianceBridge bars must not be stroked");
            out.push((*rect, *fill));
        }
    }
    out
}

fn extract_dotted_connectors(
    primitives: &[ChartPrimitive],
    plot_box: Rect,
    expected_color: Rgba,
) -> Vec<(Point, Point)> {
    let mut out = Vec::new();
    for child in extract_clipped_children(primitives, plot_box) {
        if let ChartPrimitive::Line { start, end, stroke } = child
            && stroke.style == StrokeStyle::Dotted
            && stroke.color == expected_color
            && (stroke.width.get() - 0.75).abs() < 1e-4
        {
            assert!(
                (start.y.get() - end.y.get()).abs() < 1e-4,
                "connector must be horizontal: {start:?} -> {end:?}"
            );
            out.push((*start, *end));
        }
    }
    out
}

fn find_texts<'a>(primitives: &'a [ChartPrimitive], content: &str) -> Vec<&'a ChartText> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == content => Some(t),
            ChartPrimitive::Text(_)
            | ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Tagged { .. } => None,
        })
        .collect()
}

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn c02_scenario_2_nominal_variance_bridge_geometry_connectors_labels_and_default_legend() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    let mut spec = base_bridge_input(vec![
        total_step("FY25", 100.0),
        delta_step("Vol", 30.0),
        delta_step("Mix", -12.0),
        total_step("FY26", 118.0),
    ]);
    spec.value_fmt = Some(ValueFormatSpec::parse("${:,.0f}M").unwrap());

    let out_a = render_variance_bridge(&spec, vp, &theme, &shaper).unwrap();
    let out_b = render_variance_bridge(&spec, vp, &theme, &shaper).unwrap();
    assert_eq!(out_a, out_b, "renderer must be deterministic");
    assert!(
        out_a.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out_a.diagnostics
    );
    assert_eq!(out_a.scene.clip_state, ChartClipState::Unclipped);

    // ChartRenderSpec dispatch and preset_name parity.
    let wrapped = ChartRenderSpec::VarianceBridge(spec.clone());
    assert_eq!(wrapped.preset_name(), "varianceBridge");
    assert_eq!(render_chart(&wrapped, vp, &theme, &shaper).unwrap(), out_a);

    let plot = out_a.scene.plot_box;
    let clipped = extract_clipped_children(&out_a.scene.primitives, plot);

    // Verify all dotted connectors appear strictly AFTER all bar rects in `ClipRect`.
    let last_rect_pos = clipped
        .iter()
        .rposition(|p| matches!(p, ChartPrimitive::Rect { .. }))
        .expect("expected bar rects");
    let first_conn_pos = clipped
        .iter()
        .position(|p| {
            matches!(
                p,
                ChartPrimitive::Line { stroke, .. } if stroke.style == StrokeStyle::Dotted
            )
        })
        .expect("expected dotted connectors");
    assert!(
        first_conn_pos > last_rect_pos,
        "dotted connectors must be emitted after bar rects"
    );

    // Verify band scale with VARIANCE_BRIDGE_BAND_PADDING = 0.34 and 4 bar colors/intervals.
    let step_cats: Vec<String> = ["FY25", "Vol", "Mix", "FY26"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let band = BandScale::new(
        &step_cats,
        (plot.x(), pt(plot.x().get() + plot.width().get())),
        VARIANCE_BRIDGE_BAND_PADDING,
    )
    .unwrap();
    let bars = extract_bar_rects(&out_a.scene.primitives, plot);
    assert_eq!(bars.len(), 4);
    let expected_colors = [
        theme.actual_color,
        theme.positive_color,
        theme.negative_color,
        theme.actual_color,
    ];
    for (idx, ((rect, fill), exp_color)) in bars.iter().zip(expected_colors).enumerate() {
        assert_eq!(*fill, Some(exp_color), "bar {idx} color mismatch");
        assert!(approx_eq(
            rect.x().get(),
            band.start(idx).unwrap().get(),
            1e-3
        ));
        assert!(approx_eq(rect.width().get(), band.band_width().get(), 1e-3));
    }

    // Reconstruct active value scale from bar 0 ([0, 100]) to check exact floating spans and connectors.
    let y_zero = bars[0].0.y().get() + bars[0].0.height().get();
    let y_100 = bars[0].0.y().get();
    let px_per_unit = (y_zero - y_100) / 100.0;
    assert!(px_per_unit > 0.0);
    // Bar 1: [100, 130]
    assert!(approx_eq(
        bars[1].0.y().get() + bars[1].0.height().get(),
        y_100,
        0.05
    ));
    assert!(approx_eq(
        bars[1].0.y().get(),
        y_zero - 130.0 * px_per_unit,
        0.05
    ));
    // Bar 2: [118, 130]
    assert!(approx_eq(
        bars[2].0.y().get(),
        y_zero - 130.0 * px_per_unit,
        0.05
    ));
    assert!(approx_eq(
        bars[2].0.y().get() + bars[2].0.height().get(),
        y_zero - 118.0 * px_per_unit,
        0.05
    ));
    // Bar 3: [0, 118]
    assert!(approx_eq(
        bars[3].0.y().get() + bars[3].0.height().get(),
        y_zero,
        0.05
    ));
    assert!(approx_eq(
        bars[3].0.y().get(),
        y_zero - 118.0 * px_per_unit,
        0.05
    ));

    // Verify 3 horizontal dotted 0.75pt connectors at 100, 130, 118 linking bar_right[i]..bar_left[i+1].
    let connectors =
        extract_dotted_connectors(&out_a.scene.primitives, plot, theme.muted_label_color);
    assert_eq!(connectors.len(), 3);
    let expected_levels = [100.0_f32, 130.0, 118.0];
    for (idx, ((start, end), level)) in connectors.iter().zip(expected_levels).enumerate() {
        let bar_right = bars[idx].0.x().get() + bars[idx].0.width().get();
        let next_left = bars[idx + 1].0.x().get();
        assert!(approx_eq(start.x.get(), bar_right, 0.02));
        assert!(approx_eq(end.x.get(), next_left, 0.02));
        assert!(approx_eq(start.y.get(), y_zero - level * px_per_unit, 0.05));
    }

    // Verify direct labels: formatting, weights (600 for total, 500 for delta), tnum, anchor, baseline.
    let expected_labels = [
        (
            "$100M",
            TOTAL_LABEL_WEIGHT,
            ChartTextBaseline::Alphabetic,
            100.0_f32,
            theme.label_color,
        ),
        (
            "+$30M",
            VALUE_LABEL_WEIGHT,
            ChartTextBaseline::Alphabetic,
            130.0,
            theme.positive_color,
        ),
        (
            "-$12M",
            VALUE_LABEL_WEIGHT,
            ChartTextBaseline::Hanging,
            118.0,
            theme.negative_color,
        ),
        (
            "$118M",
            TOTAL_LABEL_WEIGHT,
            ChartTextBaseline::Alphabetic,
            118.0,
            theme.label_color,
        ),
    ];
    for (idx, (content, weight, baseline, anchor_val, expected_color)) in
        expected_labels.into_iter().enumerate()
    {
        let matches: Vec<&ChartText> = find_texts(&out_a.scene.primitives, content)
            .into_iter()
            .filter(|t| t.anchor == ChartTextAnchor::Middle)
            .collect();
        assert_eq!(matches.len(), 1, "expected exactly 1 label `{content}`");
        let t = matches[0];
        assert_eq!(t.weight, weight, "weight mismatch for `{content}`");
        assert_eq!(t.baseline, baseline, "baseline mismatch for `{content}`");
        assert_eq!(t.anchor, ChartTextAnchor::Middle);
        assert!(t.tnum, "label `{content}` must enable tabular numerals");
        assert_eq!(t.color, expected_color);
        assert!(approx_eq(
            t.position.x.get(),
            band.center(idx).unwrap().get(),
            0.02
        ));
        let anchor_y = y_zero - anchor_val * px_per_unit;
        match baseline {
            ChartTextBaseline::Alphabetic => assert!(t.position.y.get() < anchor_y),
            ChartTextBaseline::Hanging => assert!(t.position.y.get() > anchor_y),
            ChartTextBaseline::CapCenter => unreachable!(),
        }
    }

    // Default legend is hidden (`ChartLegendLoc::None`).
    for forbidden in ["Total", "Positive", "Negative"] {
        assert!(
            find_texts(&out_a.scene.primitives, forbidden).is_empty(),
            "legend entry `{forbidden}` must not appear by default"
        );
    }
}

#[test]
fn c02_scenario_3_edge_step_geometries_and_auto_domain_headroom() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    // (a) Delta-first start (implicit cursor 0.0), (b) mid-bridge subtotal resetting cursor,
    // (c) positive & negative deltas crossing 0.0, (d) negative total, (h) rounded closing total.
    let mixed_steps = vec![
        delta_step("StartD", 20.0),    // [0, 20]
        delta_step("CrossNeg", -50.0), // [20, -30] -> lo=-30, hi=20
        delta_step("CrossPos", 55.0),  // [-30, 25] -> lo=-30, hi=25
        total_step("Sub", 30.0),       // reset cursor to 30, [0, 30]
        total_step("NegTot", -40.0),   // reset cursor to -40, [-40, 0]
        delta_step("Rec", 50.4),       // [-40, 10.4]
        total_step("Close", 11.0),     // explicit rounded closing total [0, 11]
    ];
    let acc = accumulate_bridge_steps(mixed_steps.iter().map(|s| (s.kind, s.value))).unwrap();
    assert_eq!(acc.steps[0].start, 0.0);
    assert_eq!(acc.steps[0].end, 20.0);
    assert_eq!((acc.steps[1].lo, acc.steps[1].hi), (-30.0, 20.0));
    assert_eq!((acc.steps[2].lo, acc.steps[2].hi), (-30.0, 25.0));
    assert_eq!((acc.steps[3].start, acc.steps[3].end), (0.0, 30.0));
    assert_eq!((acc.steps[4].start, acc.steps[4].end), (0.0, -40.0));
    assert_eq!(acc.steps[5].start, -40.0);
    assert!((acc.steps[5].end - 10.4).abs() < 1e-12);
    assert_eq!((acc.steps[6].start, acc.steps[6].end), (0.0, 11.0));
    assert_eq!(acc.domain_values().len(), mixed_steps.len() * 2);

    let mut mixed_spec = base_bridge_input(mixed_steps);
    mixed_spec.value_fmt = Some(ValueFormatSpec::parse("{:.0f}").unwrap());
    let out = render_variance_bridge(&mixed_spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let bars = extract_bar_rects(&out.scene.primitives, out.scene.plot_box);
    assert_eq!(bars.len(), 7);
    let conns = extract_dotted_connectors(
        &out.scene.primitives,
        out.scene.plot_box,
        theme.muted_label_color,
    );
    // Discontinuous Total resets (Sub=30 != 25, NegTot=-40 != 30, Close=11 != 10.4) suppress
    // incoming connectors; only Delta transitions (0->1, 1->2, 4->5) emit connectors.
    assert_eq!(conns.len(), 3);
    // Negative total `-40` has label Below (`Hanging`) and weight 600.
    let neg_tot_lbl: Vec<&ChartText> = find_texts(&out.scene.primitives, "-40")
        .into_iter()
        .filter(|t| t.anchor == ChartTextAnchor::Middle)
        .collect();
    assert_eq!(neg_tot_lbl.len(), 1);
    assert_eq!(neg_tot_lbl[0].baseline, ChartTextBaseline::Hanging);
    assert_eq!(neg_tot_lbl[0].weight, TOTAL_LABEL_WEIGHT);

    // (e) 0.0 total & 0.0 delta (including -0.0 normalization): rect omitted, unsigned zero label.
    let mut zero_spec = base_bridge_input(vec![
        total_step("ZTot", -0.0),
        total_step("Pos", 40.0),
        delta_step("ZPosD", 0.0),
        total_step("Neg", -40.0),
        delta_step("ZNegD", -0.0),
    ]);
    zero_spec.value_fmt = Some(ValueFormatSpec::parse("${:.0f}").unwrap());
    let zero_out = render_variance_bridge(&zero_spec, vp, &theme, &shaper).unwrap();
    assert!(
        zero_out.diagnostics.is_empty(),
        "{:?}",
        zero_out.diagnostics
    );
    // Only `Pos` and `Neg` draw bar rects (3 zero steps omit rects).
    let zero_bars = extract_bar_rects(&zero_out.scene.primitives, zero_out.scene.plot_box);
    assert_eq!(zero_bars.len(), 2);
    // Only continuous Delta transitions (Pos->ZPosD at 40, Neg->ZNegD at -40) emit connectors;
    // discontinuous Total resets (ZTot=0 -> Pos=40, ZPosD=40 -> Neg=-40) suppress connectors.
    let zero_conns = extract_dotted_connectors(
        &zero_out.scene.primitives,
        zero_out.scene.plot_box,
        theme.muted_label_color,
    );
    assert_eq!(zero_conns.len(), 2);
    // Check unsigned zero labels (`$0`, never `+$0` or `-$0`).
    let zero_labels = find_texts(&zero_out.scene.primitives, "$0");
    // Expect 3 zero step labels + 1 value-axis tick `$0`. Filter by middle anchor.
    let step_zero_labels: Vec<&ChartText> = zero_labels
        .into_iter()
        .filter(|t| t.anchor == ChartTextAnchor::Middle)
        .collect();
    assert_eq!(step_zero_labels.len(), 3);
    assert_eq!(step_zero_labels[0].weight, TOTAL_LABEL_WEIGHT);
    assert_eq!(step_zero_labels[0].baseline, ChartTextBaseline::Alphabetic); // 0.0 total -> Above
    assert_eq!(step_zero_labels[1].weight, VALUE_LABEL_WEIGHT);
    assert_eq!(step_zero_labels[1].baseline, ChartTextBaseline::Alphabetic); // delta 0 at +40 -> Above
    assert_eq!(step_zero_labels[2].weight, VALUE_LABEL_WEIGHT);
    assert_eq!(step_zero_labels[2].baseline, ChartTextBaseline::Hanging); // delta 0 at -40 -> Below

    // (f) Absorbed deltas (`1e20 + 1.0 == 1e20` and `1e20 - 1.0 == 1e20`): zero-span rects omitted cleanly.
    let mut absorbed = base_bridge_input(vec![
        total_step("Huge", 1.0e20),
        delta_step("TinyPos", 1.0),
        delta_step("TinyNeg", -1.0),
    ]);
    absorbed.value_label_mode = crate::charts::ValueLabelMode::None;
    let abs_out = render_variance_bridge(&absorbed, vp, &theme, &shaper).unwrap();
    let abs_bars = extract_bar_rects(&abs_out.scene.primitives, abs_out.scene.plot_box);
    assert_eq!(
        abs_bars.len(),
        1,
        "absorbed deltas must omit zero-span rects"
    );

    // (g) Single-step bridge: 1 bar, 0 connectors.
    let single = base_bridge_input(vec![total_step("Only", 75.0)]);
    let single_out = render_variance_bridge(&single, vp, &theme, &shaper).unwrap();
    assert!(single_out.diagnostics.is_empty());
    assert_eq!(
        extract_bar_rects(&single_out.scene.primitives, single_out.scene.plot_box).len(),
        1
    );
    assert_eq!(
        extract_dotted_connectors(
            &single_out.scene.primitives,
            single_out.scene.plot_box,
            theme.muted_label_color
        )
        .len(),
        0
    );

    // Auto-domain 12% headroom expands tick ceiling when `show_values: true` on exact nice peak `100.0`.
    let make_peak = |show_values: bool| {
        let mut s = base_bridge_input(vec![
            total_step("Start", 60.0),
            delta_step("Peak", 40.0),  // intermediate peak at 100.0
            delta_step("Drop", -30.0), // back down to 70.0
            total_step("End", 70.0),
        ]);
        s.value_label_mode = if show_values {
            crate::charts::ValueLabelMode::Outside
        } else {
            crate::charts::ValueLabelMode::None
        };
        s
    };
    let out_with_labels = render_variance_bridge(&make_peak(true), vp, &theme, &shaper).unwrap();
    let out_no_labels = render_variance_bridge(&make_peak(false), vp, &theme, &shaper).unwrap();
    let bar_h_with = extract_bar_rects(
        &out_with_labels.scene.primitives,
        out_with_labels.scene.plot_box,
    )[0]
    .0
    .height()
    .get();
    let bar_h_no = extract_bar_rects(
        &out_no_labels.scene.primitives,
        out_no_labels.scene.plot_box,
    )[0]
    .0
    .height()
    .get();
    assert!(
        bar_h_with < bar_h_no,
        "12% headroom should expand domain when show_values=true (h_with={bar_h_with}, h_no={bar_h_no})"
    );
    assert!(
        find_texts(&out_with_labels.scene.primitives, "120").len() == 1
            || find_texts(&out_with_labels.scene.primitives, "125").len() == 1
            || find_texts(&out_with_labels.scene.primitives, "150").len() == 1,
        "expected headroom-expanded top tick above 100"
    );
}

#[test]
fn c02_scenario_4_color_overrides_and_opt_in_filtered_legend() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    let custom_tot = rgb(17, 24, 39);
    let custom_pos = rgb(5, 150, 105);
    let custom_neg = rgb(220, 38, 38);

    // 1. All 3 present with overrides & custom labels in [Total, Positive, Negative] order.
    let mut full = base_bridge_input(vec![
        total_step("FY25", 100.0),
        delta_step("Drop", -15.0),
        delta_step("Gain", 25.0),
        total_step("FY26", 110.0),
    ]);
    full.total_color = Some(custom_tot);
    full.positive_color = Some(custom_pos);
    full.negative_color = Some(custom_neg);
    full.total_label = Some("Baseline/End".to_owned());
    full.positive_label = Some("Tailwind".to_owned());
    full.negative_label = Some("Headwind".to_owned());
    full.legend_loc = Some(ChartLegendLoc::Top);

    let out_full = render_variance_bridge(&full, vp, &theme, &shaper).unwrap();
    assert!(
        out_full.diagnostics.is_empty(),
        "{:?}",
        out_full.diagnostics
    );
    let bars = extract_bar_rects(&out_full.scene.primitives, out_full.scene.plot_box);
    assert_eq!(bars[0].1, Some(custom_tot));
    assert_eq!(bars[1].1, Some(custom_neg));
    assert_eq!(bars[2].1, Some(custom_pos));
    assert_eq!(bars[3].1, Some(custom_tot));

    // Confirm legend labels appear in deterministic [Total, Positive, Negative] left-to-right order
    // even though negative delta appeared before positive delta in `steps`.
    let l_tot = find_texts(&out_full.scene.primitives, "Baseline/End");
    let l_pos = find_texts(&out_full.scene.primitives, "Tailwind");
    let l_neg = find_texts(&out_full.scene.primitives, "Headwind");
    assert_eq!((l_tot.len(), l_pos.len(), l_neg.len()), (1, 1, 1));
    assert!(l_tot[0].position.x < l_pos[0].position.x);
    assert!(l_pos[0].position.x < l_neg[0].position.x);

    // Verify 3 unclipped LegendSwatch::Box rects using resolved override colors in order.
    let _ = LegendSwatch::Box;
    let swatch_fills: Vec<Rgba> = iter_unclipped_leaves(&out_full.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect { fill: Some(c), .. }
                if *c == custom_tot || *c == custom_pos || *c == custom_neg =>
            {
                Some(*c)
            }
            _ => None,
        })
        .collect();
    assert_eq!(swatch_fills, vec![custom_tot, custom_pos, custom_neg]);

    // 2. Filtered legend when Positive delta is absent (default labels).
    let mut no_pos = base_bridge_input(vec![
        total_step("Start", 100.0),
        delta_step("Flat", 0.0),
        delta_step("Drop", -20.0),
    ]);
    no_pos.legend_loc = Some(ChartLegendLoc::Top);
    let out_no_pos = render_variance_bridge(&no_pos, vp, &theme, &shaper).unwrap();
    assert_eq!(find_texts(&out_no_pos.scene.primitives, "Total").len(), 1);
    assert!(find_texts(&out_no_pos.scene.primitives, "Positive").is_empty());
    assert_eq!(
        find_texts(&out_no_pos.scene.primitives, "Negative").len(),
        1
    );

    // 3. All-zero-delta bridge with explicit visible `legendLoc` omits legend completely.
    let mut all_zero_deltas =
        base_bridge_input(vec![delta_step("D1", 0.0), delta_step("D2", -0.0)]);
    all_zero_deltas.legend_loc = Some(ChartLegendLoc::Top);
    let out_zero_top = render_variance_bridge(&all_zero_deltas, vp, &theme, &shaper).unwrap();
    all_zero_deltas.legend_loc = Some(ChartLegendLoc::None);
    let out_zero_none = render_variance_bridge(&all_zero_deltas, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_zero_top.scene.plot_box, out_zero_none.scene.plot_box,
        "empty legend must not reserve plot space"
    );
    for lbl in ["Total", "Positive", "Negative"] {
        assert!(find_texts(&out_zero_top.scene.primitives, lbl).is_empty());
    }

    // 4. Explicit `legendLoc: None` or omitted omits legend even with custom labels.
    full.legend_loc = None;
    let out_omitted = render_variance_bridge(&full, vp, &theme, &shaper).unwrap();
    full.legend_loc = Some(ChartLegendLoc::None);
    let out_explicit_none = render_variance_bridge(&full, vp, &theme, &shaper).unwrap();
    assert_eq!(out_omitted, out_explicit_none);
    assert!(find_texts(&out_omitted.scene.primitives, "Baseline/End").is_empty());
}

#[test]
fn c02_scenario_5_explicit_ylim_clipping_connector_skipping_weight_top_pad_and_missing_glyph_parity()
 {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. Exact boundary equality stays Unclipped and emits boundary connectors.
    let mut exact = base_bridge_input(vec![
        total_step("Start", 100.0),
        delta_step("Up", 30.0),     // end = 130.0 == d_max
        delta_step("Down", -130.0), // end = 0.0 == d_min
        total_step("End", 0.0),
    ]);
    exact.y_lim = Some((0.0, 130.0));
    exact.value_label_mode = crate::charts::ValueLabelMode::None;
    let out_exact = render_variance_bridge(&exact, vp, &theme, &shaper).unwrap();
    assert_eq!(out_exact.scene.clip_state, ChartClipState::Unclipped);
    let exact_conns = extract_dotted_connectors(
        &out_exact.scene.primitives,
        out_exact.scene.plot_box,
        theme.muted_label_color,
    );
    assert_eq!(
        exact_conns.len(),
        3,
        "connectors at exact d_min and d_max must be emitted"
    );

    // 2. Clipped non-zero baseline (0.0 < d_min) marks Clipped even when deltas fit inside range.
    let mut shifted = base_bridge_input(vec![total_step("Start", 80.0), delta_step("Up", 10.0)]);
    shifted.y_lim = Some((50.0, 100.0));
    shifted.value_label_mode = crate::charts::ValueLabelMode::None;
    let out_shifted = render_variance_bridge(&shifted, vp, &theme, &shaper).unwrap();
    assert_eq!(out_shifted.scene.clip_state, ChartClipState::Clipped);

    // 2b. `delta == 0.0` label placement under shifted positive and negative explicit `yLim`
    // (`value_label_placement(start, baseline_val)` with `show_values: true`).
    let mut shifted_pos_zero = base_bridge_input(vec![
        total_step("Below", 30.0),
        delta_step("ZBelow", 0.0), // start 30 < baseline 50 -> Below
        total_step("At", 50.0),
        delta_step("ZAt", 0.0), // start 50 == baseline 50 (>= 0) -> Above
        total_step("Above", 80.0),
        delta_step("ZAbove", 0.0), // start 80 > baseline 50 -> Above
    ]);
    shifted_pos_zero.y_lim = Some((50.0, 100.0));
    shifted_pos_zero.value_fmt = Some(ValueFormatSpec::parse("${:.0f}").unwrap());
    let out_pos_zero = render_variance_bridge(&shifted_pos_zero, vp, &theme, &shaper).unwrap();
    let pos_zero_lbls: Vec<&ChartText> = find_texts(&out_pos_zero.scene.primitives, "$0")
        .into_iter()
        .filter(|t| t.anchor == ChartTextAnchor::Middle)
        .collect();
    assert_eq!(pos_zero_lbls.len(), 3);
    assert_eq!(pos_zero_lbls[0].baseline, ChartTextBaseline::Hanging);
    assert_eq!(pos_zero_lbls[1].baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(pos_zero_lbls[2].baseline, ChartTextBaseline::Alphabetic);
    assert!(pos_zero_lbls.iter().all(|t| t.weight == VALUE_LABEL_WEIGHT));

    let mut shifted_neg_zero = base_bridge_input(vec![
        total_step("Below", -80.0),
        delta_step("ZBelow", 0.0), // start -80 < baseline -50 -> Below
        total_step("At", -50.0),
        delta_step("ZAt", 0.0), // start -50 == baseline -50 (< 0) -> Below
        total_step("Above", -20.0),
        delta_step("ZAbove", 0.0), // start -20 > baseline -50 -> Above
    ]);
    shifted_neg_zero.y_lim = Some((-100.0, -50.0));
    shifted_neg_zero.value_fmt = Some(ValueFormatSpec::parse("${:.0f}").unwrap());
    let out_neg_zero = render_variance_bridge(&shifted_neg_zero, vp, &theme, &shaper).unwrap();
    let neg_zero_lbls: Vec<&ChartText> = find_texts(&out_neg_zero.scene.primitives, "$0")
        .into_iter()
        .filter(|t| t.anchor == ChartTextAnchor::Middle)
        .collect();
    assert_eq!(neg_zero_lbls.len(), 3);
    assert_eq!(neg_zero_lbls[0].baseline, ChartTextBaseline::Hanging);
    assert_eq!(neg_zero_lbls[1].baseline, ChartTextBaseline::Hanging);
    assert_eq!(neg_zero_lbls[2].baseline, ChartTextBaseline::Alphabetic);
    assert!(neg_zero_lbls.iter().all(|t| t.weight == VALUE_LABEL_WEIGHT));

    // 3. Connectors outside [d_min, d_max] are omitted; clipped bars clamp inside plot_box + clip_pad.
    let mut clipped = base_bridge_input(vec![
        total_step("Start", 60.0), // end 60 (inside [20, 80]) -> connector emitted
        delta_step("Peak", 50.0),  // end 110 (> 80) -> connector skipped
        delta_step("Plunge", -100.0), // end 10 (< 20) -> connector skipped
        delta_step("Back", 40.0),  // end 50 (inside [20, 80]) -> connector emitted
        total_step("End", 50.0),
    ]);
    clipped.y_lim = Some((20.0, 80.0));
    clipped.value_label_mode = crate::charts::ValueLabelMode::None;
    let out_clipped = render_variance_bridge(&clipped, vp, &theme, &shaper).unwrap();
    assert_eq!(out_clipped.scene.clip_state, ChartClipState::Clipped);
    let clip_conns = extract_dotted_connectors(
        &out_clipped.scene.primitives,
        out_clipped.scene.plot_box,
        theme.muted_label_color,
    );
    assert_eq!(
        clip_conns.len(),
        2,
        "only in-range connectors 0->1 and 3->4 emit"
    );
    let scale = LinearScale::new(
        (20.0, 80.0),
        (
            pt(out_clipped.scene.plot_box.y().get() + out_clipped.scene.plot_box.height().get()),
            out_clipped.scene.plot_box.y(),
        ),
    )
    .unwrap();
    assert!(approx_eq(
        clip_conns[0].0.y.get(),
        scale.map(60.0).unwrap().get(),
        0.02
    ));
    assert!(approx_eq(
        clip_conns[1].0.y.get(),
        scale.map(50.0).unwrap().get(),
        0.02
    ));

    // Clamped bars extend symmetrically by at most clip_pad (<= 1.0pt) outside plot_box inside ClipRect.
    let p_top = out_clipped.scene.plot_box.y().get();
    let p_bot = p_top + out_clipped.scene.plot_box.height().get();
    let clip_bars = extract_bar_rects(&out_clipped.scene.primitives, out_clipped.scene.plot_box);
    assert_eq!(clip_bars.len(), 5);
    assert!(clip_bars[1].0.y().get() >= p_top - 1.01 && clip_bars[1].0.y().get() < p_top);
    assert!(
        clip_bars[2].0.y().get() + clip_bars[2].0.height().get() <= p_bot + 1.01
            && clip_bars[2].0.y().get() + clip_bars[2].0.height().get() > p_bot
    );

    // 4. `top_pad` reflects per-step weights (600 for Total, 500 for Delta) for `Above` labels only.
    struct WeightAscentMeasurer<'a> {
        inner: &'a dyn FontMeasurer,
        ascent_600: f32,
        ascent_500: f32,
    }
    impl FontMeasurer for WeightAscentMeasurer<'_> {
        fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
            let mut m = self.inner.measure_text(text, style);
            if style.tnum {
                let asc = match style.weight {
                    TOTAL_LABEL_WEIGHT => self.ascent_600,
                    VALUE_LABEL_WEIGHT => self.ascent_500,
                    _ => return m,
                };
                m.ascent = pt(asc);
                m.cap_height = pt(asc);
            }
            m
        }
        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            self.inner.cap_height_pt(style)
        }
    }
    // Anchor both Start (weight 600, val 50) and Up (weight 500, end 70) at/above explicit y_max
    // so closed-form explicit-yLim deficit equals full `label_gap + ascent` verbatim.
    let mut weight_spec = base_bridge_input(vec![
        total_step("Start", 50.0), // Above, weight 600
        delta_step("Up", 20.0),    // Above, weight 500 (end = 70 >= 50)
        delta_step("Down", -10.0), // Below, weight 500
    ]);
    weight_spec.y_lim = Some((0.0, 50.0));
    let tall_total = WeightAscentMeasurer {
        inner: &shaper,
        ascent_600: 18.0,
        ascent_500: 6.0,
    };
    let tall_delta = WeightAscentMeasurer {
        inner: &shaper,
        ascent_600: 6.0,
        ascent_500: 16.0,
    };
    let flat_both = WeightAscentMeasurer {
        inner: &shaper,
        ascent_600: 6.0,
        ascent_500: 6.0,
    };
    let out_tall_tot = render_variance_bridge(&weight_spec, vp, &theme, &tall_total).unwrap();
    let out_tall_del = render_variance_bridge(&weight_spec, vp, &theme, &tall_delta).unwrap();
    let out_flat = render_variance_bridge(&weight_spec, vp, &theme, &flat_both).unwrap();
    assert!(
        approx_eq(
            out_tall_tot.scene.plot_box.y().get() - out_flat.scene.plot_box.y().get(),
            12.0,
            0.05
        ),
        "weight 600 Total Above label must drive top_pad delta when anchor >= y_max"
    );
    assert!(
        approx_eq(
            out_tall_del.scene.plot_box.y().get() - out_flat.scene.plot_box.y().get(),
            10.0,
            0.05
        ),
        "weight 500 Delta Above label must drive top_pad delta when anchor >= y_max"
    );

    // With generous explicit yLim headroom (50/70 inside [0, 100]), closed-form deficit reclaims top_pad to 0pt.
    weight_spec.y_lim = Some((0.0, 100.0));
    assert_eq!(
        render_variance_bridge(&weight_spec, vp, &theme, &tall_total)
            .unwrap()
            .scene
            .plot_box
            .y(),
        render_variance_bridge(&weight_spec, vp, &theme, &flat_both)
            .unwrap()
            .scene
            .plot_box
            .y()
    );

    // Negative total (`Below`, weight 600) must NOT inflate `top_pad`.
    let mut below_only =
        base_bridge_input(vec![total_step("Neg", -50.0), delta_step("Drop", -10.0)]);
    below_only.y_lim = Some((-80.0, 0.0));
    let out_below_tall = render_variance_bridge(&below_only, vp, &theme, &tall_total).unwrap();
    let out_below_flat = render_variance_bridge(&below_only, vp, &theme, &flat_both).unwrap();
    assert_eq!(
        out_below_tall.scene.plot_box.y(),
        out_below_flat.scene.plot_box.y()
    );

    // 5. `CHART_TOO_SMALL` `MISSING_GLYPH` parity in exact step order `0..n`.
    struct StepMissingGlyphMeasurer<'a>(&'a dyn FontMeasurer);
    impl FontMeasurer for StepMissingGlyphMeasurer<'_> {
        fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
            let mut m = self.0.measure_text(text, style);
            if style.tnum && text.ends_with('#') {
                let cp = match (text, style.weight) {
                    ("10#", TOTAL_LABEL_WEIGHT) => Some('\u{E101}'),
                    ("+20#", VALUE_LABEL_WEIGHT) => Some('\u{E102}'),
                    ("-5#", VALUE_LABEL_WEIGHT) => Some('\u{E103}'),
                    ("25#", TOTAL_LABEL_WEIGHT) => Some('\u{E104}'),
                    _ => None,
                };
                if let Some(codepoint) = cp {
                    m.missing_glyphs.push(MissingGlyph {
                        codepoint,
                        byte_offset: 0,
                        run_index: 0,
                    });
                }
            }
            m
        }
        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            self.0.cap_height_pt(style)
        }
    }
    let mg_measurer = StepMissingGlyphMeasurer(&shaper);
    let mut mg_spec = base_bridge_input(vec![
        total_step("S0", 10.0),
        delta_step("S1", 20.0),
        delta_step("S2", -5.0),
        total_step("S3", 25.0),
    ]);
    mg_spec.value_fmt = Some(ValueFormatSpec::parse("{:.0f}#").unwrap());
    mg_spec.y_lim = Some((0.0, 40.0));
    let mut mg_auto = mg_spec.clone();
    mg_auto.y_lim = None;

    let out_mg_auto = render_variance_bridge(&mg_auto, vp, &theme, &mg_measurer).unwrap();
    let out_mg_read = render_variance_bridge(&mg_spec, vp, &theme, &mg_measurer).unwrap();
    let tiny_vp = ChartViewport::new(pt(85.0), pt(55.0)).unwrap();
    let out_mg_tiny = render_variance_bridge(&mg_spec, tiny_vp, &theme, &mg_measurer).unwrap();

    assert_eq!(
        out_mg_tiny.scene.compact_mode,
        ChartCompactMode::NarrowAndShort
    );
    assert!(
        out_mg_tiny
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let find_mg = |out: &crate::charts::ChartOutput| -> String {
        out.diagnostics
            .iter()
            .find(|d| d.code == DiagnosticCode::MissingGlyph)
            .expect("expected MISSING_GLYPH")
            .message
            .clone()
    };
    assert_eq!(
        find_mg(&out_mg_auto),
        "missing glyphs: U+E101, U+E102, U+E103, U+E104"
    );
    assert_eq!(find_mg(&out_mg_read), find_mg(&out_mg_auto));
    assert_eq!(find_mg(&out_mg_tiny), find_mg(&out_mg_read));
}

#[test]
fn c02_scenario_6_overlay_marks_connector_callout_avoidance_and_collision_prefixes() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. Reference line + callout extend auto-domain beyond bridge steps.
    let mut mark_domain = base_bridge_input(vec![
        total_step("Start", 40.0),
        delta_step("Add", 10.0),
        total_step("End", 50.0),
    ]);
    mark_domain.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 150.0,
            label: Some("Goal".to_owned()),
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 50.0,
            text: "Note".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }),
    ];
    let out_mark = render_variance_bridge(&mark_domain, vp, &theme, &shaper).unwrap();
    assert!(
        out_mark.diagnostics.is_empty(),
        "{:?}",
        out_mark.diagnostics
    );
    assert_eq!(find_texts(&out_mark.scene.primitives, "Goal").len(), 1);
    assert_eq!(find_texts(&out_mark.scene.primitives, "Note").len(), 1);
    assert!(
        !find_texts(&out_mark.scene.primitives, "150").is_empty()
            || !find_texts(&out_mark.scene.primitives, "160").is_empty()
            || !find_texts(&out_mark.scene.primitives, "200").is_empty(),
        "reference line at 150 must extend auto-domain"
    );

    // 2. Dotted connectors registered in `SeriesObstacles.segments` strictly influence callout placement.
    // Put the only bar rect at step 0 (`cat = 0`), leave steps 1..=3 as zero deltas (no bar rects),
    // and anchor a callout at `cat = 2, value = 50.0`. Compute the exact data value `lvl_b` passing
    // straight through the baseline callout's card center (`pos_a.y`) and verify that moving the
    // dotted connectors `1->2` and `2->3` to `lvl_b` forces the callout to relocate away.
    let make_isolated_connector_probe = |lvl: f64| {
        let mut s = base_bridge_input(vec![
            total_step("S0", lvl),
            delta_step("S1", 0.0),
            delta_step("S2", 0.0),
            delta_step("S3", 0.0),
        ]);
        s.y_lim = Some((0.0, 100.0));
        s.value_label_mode = crate::charts::ValueLabelMode::None;
        s.marks = vec![ChartMark::Callout(CalloutMark {
            category_index: 2,
            value: 50.0,
            text: "Long Connector Avoidance Card".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })];
        s
    };
    let out_clear =
        render_variance_bridge(&make_isolated_connector_probe(0.0), vp, &theme, &shaper).unwrap();
    assert!(
        out_clear.diagnostics.is_empty(),
        "{:?}",
        out_clear.diagnostics
    );
    assert!(
        extract_bar_rects(&out_clear.scene.primitives, out_clear.scene.plot_box).is_empty(),
        "baseline probe should draw zero bar rects"
    );
    let pos_clear =
        find_texts(&out_clear.scene.primitives, "Long Connector Avoidance Card")[0].position;
    let plot_clear = out_clear.scene.plot_box;
    let p_top = f64::from(plot_clear.y().get());
    let p_h = f64::from(plot_clear.height().get());
    let hit_lvl = 100.0 * (1.0 - (f64::from(pos_clear.y.get()) - p_top) / p_h);

    let out_blocked =
        render_variance_bridge(&make_isolated_connector_probe(hit_lvl), vp, &theme, &shaper)
            .unwrap();
    assert!(
        out_blocked.diagnostics.is_empty(),
        "{:?}",
        out_blocked.diagnostics
    );
    let blocked_bars = extract_bar_rects(&out_blocked.scene.primitives, out_blocked.scene.plot_box);
    assert_eq!(blocked_bars.len(), 1, "only step 0 draws a bar rect");
    let bar0_right = blocked_bars[0].0.x().get() + blocked_bars[0].0.width().get();
    assert!(
        pos_clear.x.get() - bar0_right > 80.0,
        "step 0 bar must be far left of baseline callout"
    );
    let blocked_conns = extract_dotted_connectors(
        &out_blocked.scene.primitives,
        out_blocked.scene.plot_box,
        theme.muted_label_color,
    );
    assert_eq!(blocked_conns.len(), 3);
    assert!(approx_eq(
        blocked_conns[2].0.y.get(),
        pos_clear.y.get(),
        0.2
    ));
    let pos_blocked = find_texts(
        &out_blocked.scene.primitives,
        "Long Connector Avoidance Card",
    )[0]
    .position;
    assert_ne!(
        pos_blocked, pos_clear,
        "callout must relocate when dotted connector passes through its baseline card"
    );
    assert!(
        (pos_blocked.y.get() - blocked_conns[2].0.y.get()).abs() > 4.0,
        "relocated callout must clear dotted connector y (pos_blocked={}, conn_y={})",
        pos_blocked.y.get(),
        blocked_conns[2].0.y.get()
    );

    // 3. Collision diagnostic prefixes: `"chart value labels overlap"` vs `"chart labels overlap"`.
    let mut crowded_values = base_bridge_input(
        (0..12)
            .map(|i| delta_step(&format!("S{i}"), 123_456.0))
            .collect(),
    );
    crowded_values.value_fmt = Some(ValueFormatSpec::parse("${:,.0f}M").unwrap());
    let narrow_vp = ChartViewport::new(pt(240.0), pt(180.0)).unwrap();
    let out_val_coll = render_variance_bridge(&crowded_values, narrow_vp, &theme, &shaper).unwrap();
    let val_coll = out_val_coll
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION with crowded value labels");
    assert!(
        val_coll.message.starts_with("chart value labels overlap"),
        "unexpected message: {}",
        val_coll.message
    );

    let mut crowded_marks = base_bridge_input(vec![total_step("A", 50.0), total_step("B", 60.0)]);
    crowded_marks.value_label_mode = crate::charts::ValueLabelMode::None;
    crowded_marks.marks = (0..6)
        .map(|i| {
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0 + (i as f64) * 0.1,
                label: Some(format!("Long Reference Line Label {i}")),
                label_placement: None,
                color: None,
                line_style: None,
            })
        })
        .collect();
    let out_mark_coll = render_variance_bridge(&crowded_marks, narrow_vp, &theme, &shaper).unwrap();
    let mark_coll = out_mark_coll
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION with overlapping referenceLine labels");
    assert!(
        mark_coll.message.starts_with("chart labels overlap"),
        "unexpected message: {}",
        mark_coll.message
    );
}

#[test]
fn c02_direct_renderer_rejects_invalid_inputs() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();

    let mut blank_total_lbl = base_bridge_input(vec![total_step("A", 10.0)]);
    blank_total_lbl.total_label = Some("   ".to_owned());

    let mut ctrl_pos_lbl = base_bridge_input(vec![total_step("A", 10.0)]);
    ctrl_pos_lbl.positive_label = Some("Bad\nLabel".to_owned());

    let mut blank_neg_lbl = base_bridge_input(vec![total_step("A", 10.0)]);
    blank_neg_lbl.negative_label = Some("\t".to_owned());

    let mut oob_callout = base_bridge_input(vec![total_step("A", 10.0)]);
    oob_callout.marks = vec![ChartMark::Callout(CalloutMark {
        category_index: 1,
        value: 10.0,
        text: "OOB".to_owned(),
        color: None,
        style: crate::spec::CalloutStyle::Card,
        leader_style: crate::spec::CalloutLeaderStyle::Straight,
        pointer: crate::spec::CalloutPointer::None,
    })];

    let cases: [(&str, VarianceBridgeInput); 9] = [
        ("steps", base_bridge_input(vec![])),
        ("steps", base_bridge_input(vec![total_step("   ", 10.0)])),
        ("steps", base_bridge_input(vec![total_step("A\x07", 10.0)])),
        ("steps", base_bridge_input(vec![total_step("A", f64::NAN)])),
        (
            "steps",
            base_bridge_input(vec![delta_step("A", f64::INFINITY)]),
        ),
        (
            "steps",
            base_bridge_input(vec![total_step("A", 1.0e308), delta_step("B", 1.0e308)]),
        ),
        ("total_label", blank_total_lbl),
        ("positive_label", ctrl_pos_lbl),
        ("negative_label", blank_neg_lbl),
    ];
    for (expected_field, input) in cases {
        let err = render_variance_bridge(&input, vp, &theme, &shaper).unwrap_err();
        assert!(
            matches!(err, ChartError::InvalidInput { field, .. } if field == expected_field),
            "expected field `{expected_field}`, got {err:?}"
        );
    }
    let oob_err = render_variance_bridge(&oob_callout, vp, &theme, &shaper).unwrap_err();
    assert!(matches!(
        oob_err,
        ChartError::InvalidInput { field: "marks", .. }
    ));
}

#[test]
fn polish_scenario_2_variance_bridge_zero_boundary_label_clearance() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    let cases = [
        (
            "drop_to_zero",
            vec![
                total_step("Start", 100.0),
                delta_step("Drop", -100.0),
                total_step("End", 0.0),
            ],
            (600.0_f32, 400.0_f32),
            false,
        ),
        (
            "near_zero_compact",
            vec![
                total_step("Start", 100.0),
                delta_step("Drop", -95.0),
                total_step("End", 5.0),
            ],
            (240.0_f32, 160.0_f32),
            false,
        ),
        (
            "rise_to_zero_all_negative",
            vec![
                total_step("Start", -100.0),
                delta_step("Gain", 100.0),
                total_step("End", 0.0),
            ],
            (240.0_f32, 150.0_f32),
            true,
        ),
    ];

    for (name, steps, (w, h), all_non_positive) in cases {
        let mut input = base_bridge_input(steps);
        input.value_fmt = None;
        let out = render_variance_bridge(
            &input,
            ChartViewport::new(pt(w), pt(h)).unwrap(),
            &theme,
            &shaper,
        )
        .unwrap();
        let collisions: Vec<_> = out
            .diagnostics
            .iter()
            .filter(|d| d.code == DiagnosticCode::ChartLabelCollision)
            .collect();
        assert!(
            collisions.is_empty(),
            "case `{name}` had label collisions: {collisions:?}"
        );
        // Auto-domain stays cleanly zero-anchored (no fabricated opposite-sign Y ticks).
        let y_ticks: Vec<f64> = out
            .scene
            .iter_leaves()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.anchor == ChartTextAnchor::End
                        && t.baseline == ChartTextBaseline::CapCenter
                        && t.tnum =>
                {
                    t.content.replace(',', "").parse::<f64>().ok()
                }
                _ => None,
            })
            .collect();
        assert!(!y_ticks.is_empty(), "case `{name}` missing Y ticks");
        if all_non_positive {
            assert!(
                y_ticks.iter().all(|&v| v <= 0.0),
                "case `{name}` fabricated positive tick: {y_ticks:?}"
            );
        } else {
            assert!(
                y_ticks.iter().all(|&v| v >= 0.0),
                "case `{name}` fabricated negative tick: {y_ticks:?}"
            );
        }
    }

    // Normal positive auto-domain keeps top_pad = bottom_pad = 0pt.
    let normal = base_bridge_input(vec![
        total_step("Start", 100.0),
        delta_step("Add", 20.0),
        total_step("End", 120.0),
    ]);
    let mut normal_hidden = normal.clone();
    normal_hidden.value_label_mode = crate::charts::ValueLabelMode::None;
    let vp_std = ChartViewport::new(pt(400.0), pt(240.0)).unwrap();
    assert_eq!(
        render_variance_bridge(&normal, vp_std, &theme, &shaper)
            .unwrap()
            .scene
            .plot_box,
        render_variance_bridge(&normal_hidden, vp_std, &theme, &shaper)
            .unwrap()
            .scene
            .plot_box
    );
}

#[test]
fn polish_scenario_5_and_6_bridge_label_tints_and_connector_style() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.positive_color = rgb(13, 115, 119); // legible on #FFFFFF
    theme.negative_color = rgb(185, 28, 28); // legible on #FFFFFF
    let vp = ChartViewport::new(pt(440.0), pt(240.0)).unwrap();

    let mut input = base_bridge_input(vec![
        total_step("Start", 100.0),
        delta_step("Gain", 25.0),
        delta_step("Flat", 0.0),
        delta_step("Loss", -10.0),
        total_step("End", 115.0),
    ]);
    input.value_fmt = Some(ValueFormatSpec::parse("{:.0f}").unwrap());
    let out = render_variance_bridge(&input, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let find_val = |txt: &str, weight: u16| {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == txt && t.weight == weight => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing `{txt}` (w={weight})"))
    };
    assert_eq!(find_val("100", 600).color, theme.label_color);
    assert_eq!(find_val("+25", 500).color, theme.positive_color);
    assert_eq!(find_val("0", 500).color, theme.label_color);
    assert_eq!(find_val("-10", 500).color, theme.negative_color);
    assert_eq!(find_val("115", 600).color, theme.label_color);

    // Scenario 6: dotted step connectors use 0.75pt and theme.muted_label_color.
    let clipped = super::clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let dotted: Vec<_> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { stroke, .. } if stroke.style == StrokeStyle::Dotted => {
                Some(*stroke)
            }
            _ => None,
        })
        .collect();
    assert_eq!(dotted.len(), 4);
    for s in dotted {
        assert_eq!(s.width, pt(0.75));
        assert_eq!(s.color, theme.muted_label_color);
    }

    // Low-contrast positive_color falls back to theme.label_color.
    let mut low = input;
    low.positive_color = Some(rgb(0xEE, 0xEE, 0xEE));
    let out_low = render_variance_bridge(&low, vp, &theme, &shaper).unwrap();
    let gain_low = out_low
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "+25" && t.weight == 500 => Some(t),
            _ => None,
        })
        .expect("expected +25 label");
    assert_eq!(gain_low.color, theme.label_color);
}

#[test]
fn scenario_8_variance_bridge_symmetric_zero_spine_clearance() {
    use crate::charts::marks::Aabb;
    use crate::charts::{LineOverlayAxis, LineOverlayMark};
    use crate::spec::SeriesMarker;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();

    let find_unclipped = |out: &crate::charts::ChartOutput, txt: &str| {
        let ci = out
            .scene
            .primitives
            .iter()
            .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
            .unwrap();
        ChartPrimitive::iter_leaves(&out.scene.primitives[ci + 1..])
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == txt => Some(t.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing unclipped text `{txt}`"))
    };

    // (a) Negative delta staying non-negative (`delta < 0, end >= 0`) near $0 flips Above `step.start`.
    let mut neg_near_zero = base_bridge_input(vec![
        total_step("Start", 100.0),
        delta_step("BigDrop", -60.0), // end=40, well clear of 0 -> stays Below
        delta_step("NearZero", -36.0), // start=40, end=4 -> default Below crosses y(0) -> flips Above 40
        total_step("End", 4.0),
    ]);
    neg_near_zero.y_lim = Some((0.0, 120.0));
    let out_a = render_variance_bridge(&neg_near_zero, vp, &theme, &shaper).unwrap();
    assert!(out_a.diagnostics.is_empty(), "{:?}", out_a.diagnostics);
    let big_drop = find_unclipped(&out_a, "-60");
    let near_zero = find_unclipped(&out_a, "-36");
    let bars_a = extract_bar_rects(&out_a.scene.primitives, out_a.scene.plot_box);
    // `-60` stays Below bar 1.
    assert_eq!(big_drop.baseline, ChartTextBaseline::Hanging);
    assert!(big_drop.position.y > bars_a[1].0.bottom().unwrap());
    // `-36` flips Above bar 2 (`step.start = 40`).
    assert_eq!(near_zero.baseline, ChartTextBaseline::Alphabetic);
    assert!(
        near_zero.position.y < bars_a[2].0.y(),
        "expected `-36` to flip Above bar top ({}), got {}",
        bars_a[2].0.y().get(),
        near_zero.position.y.get()
    );
    // `Total` step "4" remains Above as normal.
    let end_tot = find_unclipped(&out_a, "4");
    assert_eq!(end_tot.baseline, ChartTextBaseline::Alphabetic);

    // (b) Symmetric positive delta staying non-positive (`delta > 0, end <= 0`) near elevated y(0.0)
    //     flips Below `step.start`.
    let mut pos_near_zero = base_bridge_input(vec![
        total_step("Start", -100.0),
        delta_step("BigGain", 60.0), // end=-40, well clear of 0 -> stays Above
        delta_step("NearZero", 36.0), // start=-40, end=-4 -> default Above crosses y(0) -> flips Below -40
        total_step("End", -4.0),
    ]);
    pos_near_zero.y_lim = Some((-120.0, 0.0));
    let out_b = render_variance_bridge(&pos_near_zero, vp, &theme, &shaper).unwrap();
    assert!(out_b.diagnostics.is_empty(), "{:?}", out_b.diagnostics);
    let big_gain = find_unclipped(&out_b, "+60");
    let pos_nz = find_unclipped(&out_b, "+36");
    let bars_b = extract_bar_rects(&out_b.scene.primitives, out_b.scene.plot_box);
    assert_eq!(big_gain.baseline, ChartTextBaseline::Alphabetic);
    assert!(big_gain.position.y < bars_b[1].0.y());
    assert_eq!(pos_nz.baseline, ChartTextBaseline::Hanging);
    assert!(
        pos_nz.position.y > bars_b[2].0.bottom().unwrap(),
        "expected `+36` to flip Below bar bottom ({}), got {}",
        bars_b[2].0.bottom().unwrap().get(),
        pos_nz.position.y.get()
    );

    // (c) Sign-crossing delta (`start > 0 && end < 0`) MUST NOT flip.
    let mut sign_cross = base_bridge_input(vec![
        total_step("Start", 20.0),
        delta_step("Cross", -25.0), // end = -5 < 0 -> stays Below
        total_step("End", -5.0),
    ]);
    sign_cross.y_lim = Some((-40.0, 40.0));
    let out_cross = render_variance_bridge(&sign_cross, vp, &theme, &shaper).unwrap();
    let cross_lbl = find_unclipped(&out_cross, "-25");
    assert_eq!(cross_lbl.baseline, ChartTextBaseline::Hanging);

    // (d) Flip rejected when flipped candidate would exceed `plot_box` (`step.start == y_max`).
    let mut blocked_top = base_bridge_input(vec![
        total_step("Start", 100.0),
        delta_step("DropAll", -98.0), // start=100 == y_max -> Above exceeds plot_box.top!
        total_step("End", 2.0),
    ]);
    blocked_top.y_lim = Some((0.0, 100.0));
    let out_blocked = render_variance_bridge(&blocked_top, vp, &theme, &shaper).unwrap();
    let drop_all = find_unclipped(&out_blocked, "-98");
    assert_eq!(
        drop_all.baseline,
        ChartTextBaseline::Hanging,
        "flip exceeding plot_box.top must be rejected"
    );

    // (e) Flip rejected when flipped candidate would overlap a sibling step label, including
    //     sequential step-order update where an accepted prior flip blocks the next step's flip.
    let mut sibling_block = base_bridge_input(vec![
        total_step("S0", 40.0),
        delta_step("S1", -38.0), // start=40 -> Above 40 hits S0's wide "$40.0000M" label
        total_step("S2", 2.0),
        total_step("S3", 2.0),
        total_step("S4", 2.0),
    ]);
    sibling_block.y_lim = Some((0.0, 120.0));
    sibling_block.value_fmt = Some(ValueFormatSpec::parse("${:,.4f}M").unwrap());
    let narrow_vp = ChartViewport::new(pt(210.0), pt(180.0)).unwrap();
    let out_sib = render_variance_bridge(&sibling_block, narrow_vp, &theme, &shaper).unwrap();
    let sib_lbl = find_unclipped(&out_sib, "-$38.0000M");
    assert_eq!(
        sib_lbl.baseline,
        ChartTextBaseline::Hanging,
        "flip colliding with sibling step 0 label at y=40 must be rejected"
    );

    // Prior accepted flip (S2 flipping Above 12) blocks adjacent S3 from flipping Above 7.
    let mut seq_flip = base_bridge_input(vec![
        total_step("S0", 100.0),
        delta_step("S1", -88.0), // end=12 (clear of y=0) -> stays Below 12
        delta_step("S2", -5.0),  // 12->7 (crosses y=0) -> flips Above 12 (vertically clear of S1)
        delta_step("S3", -3.0),  // 7->4 (crosses y=0) -> Above 7 overlaps S2's flipped Above 12!
        total_step("S4", 80.0),  // far above so only S2's prior accepted flip blocks S3
    ]);
    seq_flip.y_lim = Some((0.0, 120.0));
    seq_flip.value_fmt = Some(ValueFormatSpec::parse("${:,.4f}M").unwrap());
    let seq_vp = ChartViewport::new(pt(210.0), pt(165.0)).unwrap();
    let out_seq = render_variance_bridge(&seq_flip, seq_vp, &theme, &shaper).unwrap();
    assert_eq!(
        find_unclipped(&out_seq, "-$88.0000M").baseline,
        ChartTextBaseline::Hanging,
        "S1 (end=12) should stay Below clear of y=0"
    );
    assert_eq!(
        find_unclipped(&out_seq, "-$5.0000M").baseline,
        ChartTextBaseline::Alphabetic,
        "S2 should flip Above 12 first"
    );
    assert_eq!(
        find_unclipped(&out_seq, "-$3.0000M").baseline,
        ChartTextBaseline::Hanging,
        "S3 flip Above 7 must be rejected due to S2's previously accepted flip Above 12"
    );

    // (f) Flipped delta label + `lineOverlay` marker hitting the flipped `Above` label relocates
    //     using the updated `Above` host placement (inside top crown -> `Hanging`, below bar.top).
    let pb_a = out_a.scene.plot_box;
    let flipped_mid_y = f64::from(near_zero.position.y.get()) - 2.5;
    let marker_val = 120.0 * (f64::from(pb_a.bottom().unwrap().get()) - flipped_mid_y)
        / f64::from(pb_a.height().get());
    let mut with_overlay = neg_near_zero;
    with_overlay.marks = vec![ChartMark::LineOverlay(LineOverlayMark {
        interpolation: crate::spec::LineInterpolation::Linear,
        values: vec![Some(10.0), Some(10.0), Some(marker_val), Some(10.0)],
        axis: LineOverlayAxis::Primary,
        label: None,
        color: None,
        line_style: Some(StrokeStyle::Solid),
        marker: SeriesMarker::Circle,
        show_values: false,
        emphasis: crate::spec::SeriesEmphasis::Secondary,
        marker_placement: None,
    })];
    let out_ov = render_variance_bridge(&with_overlay, vp, &theme, &shaper).unwrap();
    assert!(out_ov.diagnostics.is_empty(), "{:?}", out_ov.diagnostics);
    let relocated_nz = find_unclipped(&out_ov, "-36");
    let bars_ov = extract_bar_rects(&out_ov.scene.primitives, out_ov.scene.plot_box);
    // Tall enough bar (40 -> 4): Candidate A puts `Above` label inside top crown (`Hanging`, y > bar.top).
    assert_eq!(relocated_nz.baseline, ChartTextBaseline::Hanging);
    assert!(
        relocated_nz.position.y > bars_ov[2].0.y()
            && relocated_nz.position.y < bars_ov[2].0.bottom().unwrap(),
        "flipped label hit by lineOverlay marker must relocate inside top bar crown using updated Above host placement (y={}, bar=[{}, {}])",
        relocated_nz.position.y.get(),
        bars_ov[2].0.y().get(),
        bars_ov[2].0.bottom().unwrap().get()
    );

    // (g) Flip rejected solely by `clear_of_other_bars`: near-zero negative delta S2 (`40 -> 4`)
    //     clears `plot_box`, viewport, legends, frame labels, and sibling step labels when flipped
    //     `Above 40`, yet overlaps adjacent taller bars S1 (`[40, 100]`) / S3 (`[0, 100]`).
    let mut bar_blocked_flip = base_bridge_input(vec![
        total_step("S0", 100.0),
        delta_step("S1", -60.0), // [40, 100], label Below 40 (clear of S2 Above 40)
        delta_step("S2", -36.0), // [4, 40], default Below 4 hits y(0) -> tries flipping Above 40
        total_step("S3", 100.0), // [0, 100], label Above 100 (clear of S2 Above 40)
        total_step("S4", 100.0),
        total_step("S5", 100.0),
        total_step("S6", 100.0),
    ]);
    bar_blocked_flip.y_lim = Some((0.0, 120.0));
    bar_blocked_flip.value_fmt = Some(ValueFormatSpec::parse("${:,.4f}M").unwrap());
    let narrow_bar_vp = ChartViewport::new(pt(240.0), pt(180.0)).unwrap();
    let out_bar_blk =
        render_variance_bridge(&bar_blocked_flip, narrow_bar_vp, &theme, &shaper).unwrap();
    let s2_lbl = find_unclipped(&out_bar_blk, "-$36.0000M");
    assert_eq!(
        s2_lbl.baseline,
        ChartTextBaseline::Hanging,
        "flip colliding with adjacent non-host bars (`clear_of_other_bars`) must be rejected"
    );
    // Verify the hypothetical flipped `Above 40` box indeed clears `plot_box` and all sibling
    // labels while overlapping S1's bar rect, proving `clear_of_other_bars` is the sole gate.
    let bars_blk = extract_bar_rects(&out_bar_blk.scene.primitives, out_bar_blk.scene.plot_box);
    let pb_blk = out_bar_blk.scene.plot_box;
    let y_40 = f64::from(pb_blk.bottom().unwrap().get())
        - (40.0 / 120.0) * f64::from(pb_blk.height().get());
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let resolved_narrow = theme.resolve_viewport(narrow_bar_vp).unwrap();
    let s2_metrics = crate::charts::scene::TextBoxMetrics::from_measured(&shaper.measure_text(
        "-$36.0000M",
        &TextMeasureStyle {
            families: &family_refs,
            size: resolved_narrow.typography.value_size,
            weight: VALUE_LABEL_WEIGHT,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        },
    ));
    let cand_above = Aabb::from_rect(
        crate::charts::scene::chart_text_aabb(
            Point {
                x: s2_lbl.position.x,
                y: pt((y_40 - crate::charts::bars::bar_label_gap_pt(resolved_narrow)) as f32),
            },
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
            s2_metrics,
        )
        .unwrap(),
    );
    assert!(
        !cand_above.exceeds(Aabb::from_rect(pb_blk)),
        "hypothetical Above 40 candidate must stay inside plot_box: {cand_above:?} vs {pb_blk:?}"
    );
    let ci_blk = out_bar_blk
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    for prim in ChartPrimitive::iter_leaves(&out_bar_blk.scene.primitives[ci_blk + 1..]) {
        if let ChartPrimitive::Text(t) = prim
            && t.content != "-$36.0000M"
        {
            let m = crate::charts::scene::TextBoxMetrics::from_measured(&shaper.measure_text(
                &t.content,
                &TextMeasureStyle {
                    families: &family_refs,
                    size: t.size,
                    weight: t.weight,
                    italic: t.italic,
                    letter_spacing: Pt::ZERO,
                    tnum: t.tnum,
                },
            ));
            let sib = Aabb::from_rect(
                crate::charts::scene::chart_text_aabb(t.position, t.anchor, t.baseline, m).unwrap(),
            );
            assert!(
                !cand_above.overlaps(sib),
                "hypothetical Above 40 candidate must clear sibling label `{}` ({sib:?}), got {cand_above:?}",
                t.content
            );
        }
    }
    assert!(
        cand_above.overlaps(Aabb::from_rect(bars_blk[1].0))
            || cand_above.overlaps(Aabb::from_rect(bars_blk[3].0)),
        "hypothetical Above 40 candidate must overlap adjacent S1/S3 bar: {cand_above:?}, S1={:?}, S3={:?}",
        bars_blk[1].0,
        bars_blk[3].0
    );

    // Control: widening the viewport so `Above 40` clears adjacent S1/S3 bars accepts the flip.
    let wide_bar_vp = ChartViewport::new(pt(560.0), pt(180.0)).unwrap();
    let out_bar_clear =
        render_variance_bridge(&bar_blocked_flip, wide_bar_vp, &theme, &shaper).unwrap();
    assert_eq!(
        find_unclipped(&out_bar_clear, "-$36.0000M").baseline,
        ChartTextBaseline::Alphabetic,
        "once wide enough to clear adjacent bars, S2 must flip Above 40"
    );
}

#[test]
fn editorial_tier_1a_scenario_8_variance_bridge_step_color_legend_exclusion_and_zero_spine_guard() {
    use crate::charts::{CartesianChrome, ChartVisibility};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    let violet = rgb(109, 40, 217); // legible on white
    let teal = rgb(13, 115, 119);
    let pale = rgb(0xEE, 0xEE, 0xEE); // low contrast -> fallback to label_color

    // 1. Overridden Total stays weight 600 & label_color; overridden Delta (nonzero + zero-delta)
    //    fills with custom color & tints contrast-safely; overridden steps excluded from default legend.
    let mut input = base_bridge_input(vec![
        VarianceBridgeStepInput {
            label: "Start".to_owned(),
            kind: BridgeStepKind::Total,
            value: 100.0,
            color: Some(violet),
            value_label: None,
        },
        VarianceBridgeStepInput {
            label: "OnlyPos".to_owned(),
            kind: BridgeStepKind::Delta,
            value: 25.0,
            color: Some(teal),
            value_label: None,
        },
        VarianceBridgeStepInput {
            label: "ZeroOver".to_owned(),
            kind: BridgeStepKind::Delta,
            value: 0.0,
            color: Some(violet),
            value_label: None,
        },
        VarianceBridgeStepInput {
            label: "PaleDrop".to_owned(),
            kind: BridgeStepKind::Delta,
            value: -10.0,
            color: Some(pale),
            value_label: None,
        },
        VarianceBridgeStepInput {
            label: "End".to_owned(),
            kind: BridgeStepKind::Total,
            value: 115.0,
            color: None,
            value_label: None,
        },
    ]);
    input.value_fmt = Some(ValueFormatSpec::parse("{:.0f}").unwrap());
    input.legend_loc = Some(ChartLegendLoc::Top);

    let out = render_variance_bridge(&input, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let bars = extract_bar_rects(&out.scene.primitives, out.scene.plot_box);
    // 4 nonzero bars: Start(violet), OnlyPos(teal), PaleDrop(pale), End(theme.actual_color)
    assert_eq!(bars.len(), 4);
    assert_eq!(bars[0].1, Some(violet));
    assert_eq!(bars[1].1, Some(teal));
    assert_eq!(bars[2].1, Some(pale));
    assert_eq!(bars[3].1, Some(theme.actual_color));

    let find_val = |txt: &str, w: u16| {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == txt && t.weight == w => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing `{txt}` (w={w})"))
    };
    assert_eq!(find_val("100", 600).color, theme.label_color);
    assert_eq!(find_val("+25", 500).color, teal);
    assert_eq!(find_val("0", 500).color, violet);
    assert_eq!(find_val("-10", 500).color, theme.label_color);

    // Since OnlyPos and PaleDrop both have explicit color overrides, ONLY unoverridden "Total" (End)
    // appears in default legend (Positive and Negative are suppressed!).
    let legend_texts: Vec<&str> = out
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.position.y.get() < out.scene.plot_box.y().get() => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_texts, vec!["Total"]);

    // 2. Zero-spine flip guard respects chrome: near-zero negative delta flips Above when
    //    either axisSpine or zeroBaseline is Visible, and stays Below when BOTH are Hidden.
    let mut flip_probe = base_bridge_input(vec![
        total_step("Start", 100.0),
        delta_step("BigDrop", -60.0),
        delta_step("NearZero", -36.0), // 40 -> 4 near y(0)
        total_step("End", 4.0),
    ]);
    flip_probe.y_lim = Some((0.0, 120.0));
    flip_probe.chrome = CartesianChrome {
        axis_spine: ChartVisibility::Hidden,
        zero_baseline: ChartVisibility::Hidden,
        ..CartesianChrome::default()
    };
    let out_hidden = render_variance_bridge(&flip_probe, vp, &theme, &shaper).unwrap();
    let lbl_hidden = out_hidden
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "-36" => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        lbl_hidden.baseline,
        ChartTextBaseline::Hanging,
        "with both axisSpine & zeroBaseline Hidden, -36 must stay Below (no zero-spine flip)"
    );

    flip_probe.chrome.zero_baseline = ChartVisibility::Visible;
    let out_zero_vis = render_variance_bridge(&flip_probe, vp, &theme, &shaper).unwrap();
    let lbl_vis = out_zero_vis
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "-36" => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        lbl_vis.baseline,
        ChartTextBaseline::Alphabetic,
        "with zeroBaseline Visible (even if axisSpine Hidden), -36 must flip Above"
    );
}

#[test]
fn editorial_tier_1a_auto_domain_lo_zero_below_delta_with_visible_tick_marks_avoids_collision() {
    use crate::charts::theme::ChartCompactThresholds;
    use crate::charts::{CartesianChrome, ChartVisibility};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.compact_thresholds = ChartCompactThresholds {
        narrow_width: pt(260.0),
        short_height: pt(150.0),
    };

    fn find_text<'a>(out: &'a crate::charts::ChartOutput, content: &str) -> &'a ChartText {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == content => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected text `{content}`"))
    }

    // 1. Regular viewport (`400x165pt`): `lo == 0.0`, negative Delta ends at `14 > 0.12 * 100`,
    //    so `below_max_anchor` is `None`, yet unshifted `Below` label crosses `plot_bottom`.
    let regular_vp = ChartViewport::new(pt(400.0), pt(165.0)).unwrap();
    let mut regular_spec =
        base_bridge_input(vec![total_step("Start", 100.0), delta_step("Drop", -86.0)]);
    regular_spec.axis_label = Some("$ millions".to_owned());
    regular_spec.legend_loc = Some(ChartLegendLoc::Top);
    regular_spec.value_label_mode = crate::charts::ValueLabelMode::Outside;
    regular_spec.chrome = CartesianChrome {
        tick_marks: ChartVisibility::Visible,
        axis_spine: ChartVisibility::Hidden,
        zero_baseline: ChartVisibility::Hidden,
        ..CartesianChrome::default()
    };
    let out_reg = render_variance_bridge(&regular_spec, regular_vp, &theme, &shaper).unwrap();
    assert_eq!(out_reg.scene.compact_mode, ChartCompactMode::Regular);
    assert!(
        out_reg.diagnostics.is_empty(),
        "regular 400x165pt lo==0.0 varianceBridge with tickMarks=visible must not collide: {:?}",
        out_reg.diagnostics
    );
    let reg_plot_bot = f64::from(out_reg.scene.plot_box.bottom().unwrap().get());
    let reg_val = find_text(&out_reg, "-86");
    let reg_cat = find_text(&out_reg, "Drop");
    assert_eq!(reg_val.baseline, ChartTextBaseline::Hanging);
    let reg_val_aabb = super::measure_chart_text_aabb(&shaper, &theme.font_families, reg_val);
    let reg_cat_aabb = super::measure_chart_text_aabb(&shaper, &theme.font_families, reg_cat);
    // Shifted bar label clears regular tick-mark tip (3.5pt) + regular bar_label_gap (3.5pt).
    assert!(
        f64::from(reg_val_aabb.y().get()) >= reg_plot_bot + 3.5 + 3.5 - 0.05,
        "regular `-86` top ({}) must clear plot_bottom + tick_mark_len + label_gap ({})",
        reg_val_aabb.y().get(),
        reg_plot_bot + 7.0
    );
    // Category tick label clears shifted bar label bottom by regular tick_gap (6.0pt).
    assert!(
        f64::from(reg_cat_aabb.y().get())
            >= f64::from(reg_val_aabb.bottom().unwrap().get()) + 6.0 - 0.05,
        "regular `Drop` category tick top ({}) must clear shifted `-86` bottom ({}) by >= 6.0pt",
        reg_cat_aabb.y().get(),
        reg_val_aabb.bottom().unwrap().get()
    );

    // 2. Non-crossing control (`Start=100`, `Drop=-40` -> ends at 60 well above `plot_bottom`):
    //    `AutoBelowTickGuard` must NOT inflate `bottom_pad` when no `Below` label crosses `plot_bottom`.
    let mut non_crossing_vis =
        base_bridge_input(vec![total_step("Start", 100.0), delta_step("Drop", -40.0)]);
    non_crossing_vis.axis_label = Some("$ millions".to_owned());
    non_crossing_vis.legend_loc = Some(ChartLegendLoc::Top);
    non_crossing_vis.value_label_mode = crate::charts::ValueLabelMode::Outside;
    non_crossing_vis.chrome = CartesianChrome {
        tick_marks: ChartVisibility::Visible,
        axis_spine: ChartVisibility::Hidden,
        zero_baseline: ChartVisibility::Hidden,
        ..CartesianChrome::default()
    };
    let mut non_crossing_hid = non_crossing_vis.clone();
    non_crossing_hid.chrome.tick_marks = ChartVisibility::Hidden;
    let out_nc_vis =
        render_variance_bridge(&non_crossing_vis, regular_vp, &theme, &shaper).unwrap();
    let out_nc_hid =
        render_variance_bridge(&non_crossing_hid, regular_vp, &theme, &shaper).unwrap();
    assert!(
        out_nc_vis.diagnostics.is_empty(),
        "{:?}",
        out_nc_vis.diagnostics
    );
    assert!(
        out_nc_hid.diagnostics.is_empty(),
        "{:?}",
        out_nc_hid.diagnostics
    );
    assert!(
        approx_eq(
            out_nc_hid.scene.plot_box.height().get() - out_nc_vis.scene.plot_box.height().get(),
            3.5,
            0.05
        ),
        "non-crossing lo==0.0 Below label must only shrink plot height by tick_mark_len (3.5pt), not inflate bottom_pad (hid={}, vis={})",
        out_nc_hid.scene.plot_box.height().get(),
        out_nc_vis.scene.plot_box.height().get()
    );

    // 3. Visible spine / zero-baseline cases with `lo == 0.0` and `tickMarks: "visible"`:
    //    (a) When `Above` flip succeeds cleanly, zero diagnostics occur.
    let mut spine_vis_spec = regular_spec.clone();
    spine_vis_spec.chrome.axis_spine = ChartVisibility::Visible;
    spine_vis_spec.chrome.zero_baseline = ChartVisibility::Visible;
    let out_spine_vis =
        render_variance_bridge(&spine_vis_spec, regular_vp, &theme, &shaper).unwrap();
    assert!(
        out_spine_vis.diagnostics.is_empty(),
        "visible spine/zeroBaseline regular case must have zero diagnostics: {:?}",
        out_spine_vis.diagnostics
    );

    //    (b) When `Above` flip is blocked by sibling labels even with `axisSpine: Visible` and
    //        `zeroBaseline: Visible`, the shifted `Below` label still clears tick marks and
    //        category ticks with zero diagnostics.
    let mut blocked_flip = base_bridge_input(vec![
        total_step("S0", 20.0),
        total_step("S1", 100.0),
        delta_step("S2", -86.0), // [14, 100] -> end 14 > 12 (below_max_anchor None), Above 100 blocked by S1/S3
        total_step("S3", 100.0),
        total_step("S4", 20.0),
    ]);
    blocked_flip.value_fmt = Some(ValueFormatSpec::parse("${:,.4f}M").unwrap());
    blocked_flip.axis_label = Some("$ millions".to_owned());
    blocked_flip.legend_loc = Some(ChartLegendLoc::Top);
    blocked_flip.value_label_mode = crate::charts::ValueLabelMode::Outside;
    blocked_flip.chrome = CartesianChrome {
        tick_marks: ChartVisibility::Visible,
        axis_spine: ChartVisibility::Visible,
        zero_baseline: ChartVisibility::Visible,
        ..CartesianChrome::default()
    };
    let blocked_vp = ChartViewport::new(pt(300.0), pt(165.0)).unwrap();
    let out_blocked = render_variance_bridge(&blocked_flip, blocked_vp, &theme, &shaper).unwrap();
    assert!(
        out_blocked.diagnostics.is_empty(),
        "visible spine/zeroBaseline with blocked flip must still clear category ticks: {:?}",
        out_blocked.diagnostics
    );
    let blk_val = find_text(&out_blocked, "-$86.0000M");
    let blk_cat = find_text(&out_blocked, "S2");
    assert_eq!(blk_val.baseline, ChartTextBaseline::Hanging);
    let blk_val_aabb = super::measure_chart_text_aabb(&shaper, &theme.font_families, blk_val);
    let blk_cat_aabb = super::measure_chart_text_aabb(&shaper, &theme.font_families, blk_cat);
    assert!(
        f64::from(blk_cat_aabb.y().get())
            >= f64::from(blk_val_aabb.bottom().unwrap().get()) + 6.0 - 0.05,
        "blocked-flip `S2` category tick top ({}) must clear shifted `-$86.0000M` bottom ({}) by >= 6.0pt",
        blk_cat_aabb.y().get(),
        blk_val_aabb.bottom().unwrap().get()
    );
}

#[test]
fn editorial_tier_1a_auto_domain_lo_zero_below_delta_compact_with_visible_tick_marks_avoids_collision()
 {
    use crate::charts::theme::ChartCompactThresholds;
    use crate::charts::{CartesianChrome, ChartVisibility};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.compact_thresholds = ChartCompactThresholds {
        narrow_width: pt(260.0),
        short_height: pt(150.0),
    };

    fn find_text<'a>(out: &'a crate::charts::ChartOutput, content: &str) -> &'a ChartText {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == content => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected text `{content}`"))
    }

    // Compact viewports (`260x120pt`, `240x110pt`, `240x100pt`): `lo == 0.0`, negative Delta
    // ends at `15 > 0.12 * 100`, so `below_max_anchor` is `None`, yet unshifted `Below` label
    // crosses `plot_bottom`.
    for (w, h) in [(260.0_f32, 120.0_f32), (240.0, 110.0), (240.0, 100.0)] {
        let compact_vp = ChartViewport::new(pt(w), pt(h)).unwrap();
        let mut compact_spec =
            base_bridge_input(vec![total_step("Start", 100.0), delta_step("Drop", -85.0)]);
        compact_spec.value_label_mode = crate::charts::ValueLabelMode::Outside;
        compact_spec.chrome = CartesianChrome {
            tick_marks: ChartVisibility::Visible,
            axis_spine: ChartVisibility::Hidden,
            zero_baseline: ChartVisibility::Hidden,
            ..CartesianChrome::default()
        };
        let out_cmp = render_variance_bridge(&compact_spec, compact_vp, &theme, &shaper).unwrap();
        assert_ne!(out_cmp.scene.compact_mode, ChartCompactMode::Regular);
        assert!(
            out_cmp.diagnostics.is_empty(),
            "compact {w}x{h}pt lo==0.0 varianceBridge with tickMarks=visible must not collide: {:?}",
            out_cmp.diagnostics
        );
        let cmp_plot_bot = f64::from(out_cmp.scene.plot_box.bottom().unwrap().get());
        let cmp_val = find_text(&out_cmp, "-85");
        let cmp_cat = find_text(&out_cmp, "Drop");
        assert_eq!(cmp_val.baseline, ChartTextBaseline::Hanging);
        let cmp_val_aabb = super::measure_chart_text_aabb(&shaper, &theme.font_families, cmp_val);
        let cmp_cat_aabb = super::measure_chart_text_aabb(&shaper, &theme.font_families, cmp_cat);
        // Shifted bar label clears compact tick-mark tip (2.5pt) + compact bar_label_gap (2.5pt).
        assert!(
            f64::from(cmp_val_aabb.y().get()) >= cmp_plot_bot + 2.5 + 2.5 - 0.05,
            "compact {w}x{h}pt `-85` top ({}) must clear plot_bottom + tick_mark_len + label_gap ({})",
            cmp_val_aabb.y().get(),
            cmp_plot_bot + 5.0
        );
        // Category tick label clears shifted bar label bottom by compact tick_gap (4.0pt).
        assert!(
            f64::from(cmp_cat_aabb.y().get())
                >= f64::from(cmp_val_aabb.bottom().unwrap().get()) + 4.0 - 0.05,
            "compact {w}x{h}pt `Drop` category tick top ({}) must clear shifted `-85` bottom ({}) by >= 4.0pt",
            cmp_cat_aabb.y().get(),
            cmp_val_aabb.bottom().unwrap().get()
        );
    }
}

#[test]
fn phase2_scenario_6_variance_bridge_discontinuous_total_connector_suppression_and_continuity() {
    use serde_json::json;

    use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
    use crate::compiler::{TargetNodeDetail, compile};
    use crate::images::ImageAssets;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    fn connector_targets(primitives: &[ChartPrimitive]) -> Vec<usize> {
        let mut out = Vec::new();
        for prim in primitives {
            match prim {
                ChartPrimitive::Tagged { tag, children } => {
                    if let ChartTag::Target {
                        target: ChartTarget::BridgeStep { step_index },
                        part: ChartPart::Connector,
                        ..
                    } = tag
                    {
                        out.push(*step_index);
                    }
                    out.extend(connector_targets(children));
                }
                ChartPrimitive::ClipRect { children, .. } => {
                    out.extend(connector_targets(children));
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

    // 1. Discontinuous downward reset: [Total(100), Delta(20), Total(50)] -> only step 1 connects.
    let reset_spec = base_bridge_input(vec![
        total_step("Start", 100.0),
        delta_step("Gain", 20.0),
        total_step("Reset", 50.0),
    ]);
    let reset_out = render_variance_bridge(&reset_spec, vp, &theme, &shaper).unwrap();
    assert!(reset_out.diagnostics.is_empty());
    assert_eq!(connector_targets(&reset_out.scene.primitives), vec![1]);

    // 2. Discontinuous upward jump: [Total(50), Delta(20), Total(100)] -> only step 1 connects.
    let jump_spec = base_bridge_input(vec![
        total_step("Start", 50.0),
        delta_step("Gain", 20.0),
        total_step("Jump", 100.0),
    ]);
    let jump_out = render_variance_bridge(&jump_spec, vp, &theme, &shaper).unwrap();
    assert!(jump_out.diagnostics.is_empty());
    assert_eq!(connector_targets(&jump_out.scene.primitives), vec![1]);

    // 3. Consecutive differing totals: [Total(30), Total(-40)] -> 0 connectors.
    let diff_tot = base_bridge_input(vec![total_step("A", 30.0), total_step("B", -40.0)]);
    let diff_out = render_variance_bridge(&diff_tot, vp, &theme, &shaper).unwrap();
    assert!(diff_out.diagnostics.is_empty());
    assert!(connector_targets(&diff_out.scene.primitives).is_empty());

    // 4. Matching continuous waterfalls preserve all expected connectors:
    //    (a) IEEE-754 sum drift: 0.1 + 0.2 -> Total(0.3)
    let drift_spec = base_bridge_input(vec![
        total_step("A", 0.1),
        delta_step("B", 0.2),
        total_step("C", 0.3),
    ]);
    let drift_out = render_variance_bridge(&drift_spec, vp, &theme, &shaper).unwrap();
    assert_eq!(connector_targets(&drift_out.scene.primitives), vec![1, 2]);

    //    (b) Zero cancellation: 0.1 + 0.2 - 0.3 -> Total(0.0)
    let cancel_spec = base_bridge_input(vec![
        total_step("A", 0.1),
        delta_step("B", 0.2),
        delta_step("C", -0.3),
        total_step("D", 0.0),
    ]);
    let cancel_out = render_variance_bridge(&cancel_spec, vp, &theme, &shaper).unwrap();
    assert_eq!(
        connector_targets(&cancel_out.scene.primitives),
        vec![1, 2, 3]
    );

    //    (c) Consecutive equal totals: Total(50) -> Total(50) and Total(0) -> Total(0)
    let eq_pos = base_bridge_input(vec![total_step("A", 50.0), total_step("B", 50.0)]);
    assert_eq!(
        connector_targets(
            &render_variance_bridge(&eq_pos, vp, &theme, &shaper)
                .unwrap()
                .scene
                .primitives
        ),
        vec![1]
    );
    let eq_zero = base_bridge_input(vec![total_step("Z1", 0.0), total_step("Z2", 0.0)]);
    assert_eq!(
        connector_targets(
            &render_variance_bridge(&eq_zero, vp, &theme, &shaper)
                .unwrap()
                .scene
                .primitives
        ),
        vec![1]
    );

    //    (d) Tiny 1e-105 and 1e-307 scales preserve matching Total and suppress discontinuous Total.
    for scale in [1e-105, 1e-307] {
        let mut tiny_match = base_bridge_input(vec![
            total_step("A", 1.0 * scale),
            delta_step("B", 2.0 * scale),
            total_step("C", 3.0 * scale),
        ]);
        tiny_match.value_label_mode = crate::charts::ValueLabelMode::None;
        let out_m = render_variance_bridge(&tiny_match, vp, &theme, &shaper).unwrap();
        assert_eq!(connector_targets(&out_m.scene.primitives), vec![1, 2]);

        let mut tiny_reset = base_bridge_input(vec![
            total_step("A", 1.0 * scale),
            delta_step("B", 2.0 * scale),
            total_step("Reset", 1.5 * scale),
        ]);
        tiny_reset.value_label_mode = crate::charts::ValueLabelMode::None;
        let out_r = render_variance_bridge(&tiny_reset, vp, &theme, &shaper).unwrap();
        assert_eq!(connector_targets(&out_r.scene.primitives), vec![1]);
    }

    // 5. E2E `compile()` + `targets()`: Reset(50) target rect tightly bounds Reset(50) bar without
    //    extending upward to y = 120.
    let doc_json = json!({
        "defaultPageSize": { "width": 460.0, "height": 260.0 },
        "defaultTheme": "light",
        "themes": {
            "light": {
                "colors": { "canvas": "#FFFFFF", "ink": "#0F172A", "accent": "#2563EB" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 1.3, "color": "ink" }
                },
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent", "#10B981"],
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
                "type": "chart",
                "id": "ch1",
                "spec": {
                    "type": "varianceBridge",
                    "showValues": false,
                    "steps": [
                        { "label": "Start", "kind": "total", "value": 100.0 },
                        { "label": "Gain", "kind": "delta", "value": 20.0 },
                        { "label": "Reset", "kind": "total", "value": 50.0 }
                    ]
                }
            }
        }]
    })
    .to_string();
    let compiled = compile(&doc_json, &fonts, &ImageAssets::new()).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let targets = compiled.targets();
    let ch = targets.pages[0]
        .nodes
        .iter()
        .find_map(|n| match &n.detail {
            Some(TargetNodeDetail::Chart(c)) => Some(c),
            _ => None,
        })
        .expect("expected chart targets");
    let start_rect = ch
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::BridgeStep { step_index: 0 })
        .and_then(|e| e.rect)
        .expect("Start rect");
    let reset_rect = ch
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::BridgeStep { step_index: 2 })
        .and_then(|e| e.rect)
        .expect("Reset rect");
    // Reset(50) height must be half of Start(100) height (not inflated to 120 by a dangling connector).
    assert!(
        (reset_rect.height().get() - 0.5 * start_rect.height().get()).abs() < 0.5,
        "Reset target rect height ({}) must equal half Start height ({})",
        reset_rect.height().get(),
        start_rect.height().get()
    );
    assert!(
        reset_rect.y().get() > start_rect.y().get() + 0.4 * start_rect.height().get(),
        "Reset target top ({}) must stay at y=50, well below Start top ({})",
        reset_rect.y().get(),
        start_rect.y().get()
    );
}
