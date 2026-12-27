//! Pure-Rust unit tests for `render_sankey` covering Scenarios 1–6, direct-API validation,
//! unanchored mid-stage placement, label modes, headers, and z-order invariants.

use crate::charts::marks::{Aabb, scale_rgba_alpha};
use crate::charts::tests::{RecordingMeasurer, bundled_latin_fonts, pt, rgb, sample_theme};
use crate::charts::{
    ChartClipState, ChartError, ChartPrimitive, ChartSankeyDisplacedStats, ChartSankeyStats,
    ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport, DEFAULT_SANKEY_FILL_OPACITY,
    PathCommand, SankeyInput, SankeyLinkColorMode, SankeyLinkInput, SankeyNodeInput,
    SankeyNodeLabelMode, SankeyStageInput, render_sankey,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::TextShaper;

fn node(id: &str, label: &str) -> SankeyNodeInput {
    SankeyNodeInput {
        id: id.to_owned(),
        label: label.to_owned(),
        color: None,
        value: None,
    }
}

fn node_val(id: &str, label: &str, value: f64) -> SankeyNodeInput {
    SankeyNodeInput {
        id: id.to_owned(),
        label: label.to_owned(),
        color: None,
        value: Some(value),
    }
}

fn node_color(id: &str, label: &str, color: Rgba) -> SankeyNodeInput {
    SankeyNodeInput {
        id: id.to_owned(),
        label: label.to_owned(),
        color: Some(color),
        value: None,
    }
}

fn stage(label: Option<&str>, nodes: Vec<SankeyNodeInput>) -> SankeyStageInput {
    SankeyStageInput {
        label: label.map(str::to_owned),
        nodes,
    }
}

fn link(source: &str, target: &str, value: f64) -> SankeyLinkInput {
    SankeyLinkInput {
        source: source.to_owned(),
        target: target.to_owned(),
        value,
        color: None,
    }
}

fn link_color(source: &str, target: &str, value: f64, color: Rgba) -> SankeyLinkInput {
    SankeyLinkInput {
        source: source.to_owned(),
        target: target.to_owned(),
        value,
        color: Some(color),
    }
}

fn viewport(w: f32, h: f32) -> ChartViewport {
    ChartViewport::new(pt(w), pt(h)).unwrap()
}

fn text_primitives(primitives: &[ChartPrimitive]) -> Vec<&ChartText> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t),
            _ => None,
        })
        .collect()
}

fn find_text<'a>(primitives: &'a [ChartPrimitive], content: &str) -> &'a ChartText {
    text_primitives(primitives)
        .into_iter()
        .find(|t| t.content == content)
        .unwrap_or_else(|| panic!("missing text primitive `{content}`"))
}

fn node_bar_rects(primitives: &[ChartPrimitive]) -> Vec<(Rect, Rgba)> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill: Some(color),
                stroke: None,
            } if *radius == Pt::ZERO => Some((*rect, *color)),
            _ => None,
        })
        .collect()
}

fn backdrop_rects(primitives: &[ChartPrimitive]) -> Vec<(Rect, Rgba)> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill: Some(color),
                stroke: None,
            } if radius.get() > 0.0 => Some((*rect, *color)),
            _ => None,
        })
        .collect()
}

fn ribbon_paths(primitives: &[ChartPrimitive]) -> Vec<(&[PathCommand], Rgba)> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands,
                fill: Some(color),
                stroke: None,
            } => Some((commands.as_slice(), *color)),
            _ => None,
        })
        .collect()
}

/// 5-stage P&L fixture (`4 -> 1 -> 2 -> 3 -> 2` nodes, 11 links) matching Scenario 1.
fn pnl_sankey_input() -> SankeyInput {
    SankeyInput {
        stages: vec![
            stage(
                Some("Segments"),
                vec![
                    node("cloud", "Cloud"),
                    node("ent", "Enterprise"),
                    node("smb", "SMB"),
                    node("svcs", "Services"),
                ],
            ),
            stage(Some("Revenue"), vec![node("rev", "Total Rev")]),
            stage(
                Some("Gross"),
                vec![node("gp", "Gross Profit"), node("cogs", "COGS")],
            ),
            stage(
                Some("Operating"),
                vec![
                    node("opinc", "Operating Inc."),
                    node("rd", "R&D"),
                    node("sga", "SG&A"),
                ],
            ),
            stage(
                Some("Bottom Line"),
                vec![node("net", "Net Income"), node("tax", "Tax")],
            ),
        ],
        links: vec![
            link("cloud", "rev", 420.0),
            link("ent", "rev", 310.0),
            link("smb", "rev", 170.0),
            link("svcs", "rev", 100.0),
            link("rev", "gp", 720.0),
            link("rev", "cogs", 280.0),
            link("gp", "opinc", 300.0),
            link("gp", "rd", 240.0),
            link("gp", "sga", 180.0),
            link("opinc", "net", 240.0),
            link("opinc", "tax", 60.0),
        ],
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameValueAndPercent,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    }
}

#[test]
fn scenario_1_pnl_flow_margins_alignment_backdrops_shares_tnum_and_z_order() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let recorder = RecordingMeasurer::new(&shaper);
    let theme = sample_theme();
    let input = pnl_sankey_input();

    let out = render_sankey(&input, viewport(540.0, 240.0), &theme, &recorder).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics on 540x240pt P&L Sankey, got {:?}",
        out.diagnostics
    );

    // Non-Cartesian invariants & telemetry stats (5 stages, 12 nodes, 11 links).
    assert_eq!(out.scene.clip_state, ChartClipState::Unclipped);
    assert!(out.scene.domains.is_none());
    assert!(out.scene.segment_labels.is_none());
    assert!(out.scene.polar.is_none());
    let stats = out.scene.sankey.expect("expected sankey stats");
    assert_eq!(stats.stages(), 5);
    assert_eq!(stats.nodes(), 12);
    assert_eq!(stats.links(), 11);
    assert!(stats.col_gap().is_positive());
    assert!(stats.min_node_height().is_positive());
    let disp = stats
        .displaced_labels()
        .expect("node_labels enabled on 5-stage Sankey");
    assert!(disp.min_interior_gap().is_some());
    assert_eq!(stats.skip_occlusions(), 0);

    // `plotBox` reserves stage-0 and stage-4 outer label margins plus header band above.
    assert!(
        out.scene.plot_box.x().get() > 40.0,
        "expected left margin for stage-0 labels, got x={}",
        out.scene.plot_box.x().get()
    );
    let right_margin = 540.0 - (out.scene.plot_box.x().get() + out.scene.plot_box.width().get());
    assert!(
        right_margin > 40.0,
        "expected right margin for stage-4 labels, got right_margin={right_margin}"
    );
    assert!(
        out.scene.plot_box.y().get() > 15.0,
        "expected top header band above plotBox, got y={}",
        out.scene.plot_box.y().get()
    );

    // Exact paint z-order: Ribbons -> Node Rects -> Stage headers -> Connectors -> Backdrops -> Node label Texts.
    let ribbons = ribbon_paths(&out.scene.primitives);
    let bars = node_bar_rects(&out.scene.primitives);
    let backdrops = backdrop_rects(&out.scene.primitives);
    assert_eq!(ribbons.len(), 11);
    assert_eq!(bars.len(), 12);

    // Verify z-order category sequence is monotonically non-decreasing.
    let mut prev_bucket = 0_u8;
    for prim in out.scene.iter_leaves() {
        let bucket = match prim {
            ChartPrimitive::Path { .. } => 1,
            ChartPrimitive::Rect { radius, .. } if *radius == Pt::ZERO => 2,
            ChartPrimitive::Text(t) if t.weight == 600 => 3, // stage headers
            ChartPrimitive::Line { .. } => 4,                // displaced connectors
            ChartPrimitive::Rect { .. } => 5,                // rounded backdrops
            ChartPrimitive::Text(_) => 6,                    // node labels
            ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Tagged { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Polygon { .. } => {
                panic!("unexpected primitive in sankey scene: {prim:?}")
            }
        };
        assert!(
            bucket >= prev_bucket,
            "sankey paint z-order violated: bucket {bucket} after {prev_bucket}"
        );
        prev_bucket = bucket;
    }

    // `Gross Profit` (node index 5) has outgoing ribbons crossing its right-hand label lane -> gets backdrop;
    // `COGS` (node index 6) is an early sink with zero outgoing ribbons -> receives NO backdrop.
    let expected_backdrop_fill = scale_rgba_alpha(theme.marker_halo_color, 0.85);
    assert!(
        !backdrops.is_empty(),
        "expected interior ribbon-crossing labels (e.g. Gross Profit) to receive backdrops"
    );
    for &(_, fill) in &backdrops {
        assert_eq!(fill, expected_backdrop_fill);
    }

    let gp_text = find_text(&out.scene.primitives, "Gross Profit");
    let cogs_text = find_text(&out.scene.primitives, "COGS");
    let has_backdrop_covering = |txt: &ChartText| -> bool {
        let px = f64::from(txt.position.x.get());
        let py = f64::from(txt.position.y.get());
        backdrops
            .iter()
            .any(|(r, _)| Aabb::from_rect(*r).contains_point(px + 1.0, py))
    };
    assert!(
        has_backdrop_covering(gp_text),
        "Gross Profit interior label crosses outgoing ribbons and must receive a backdrop"
    );
    assert!(
        !has_backdrop_covering(cogs_text),
        "COGS early-sink label does not cross any ribbon and must NOT receive a backdrop"
    );

    // Stage 0 anchors `End` outside-left; stages 1..=4 anchor `Start` to the right of their bar.
    assert_eq!(
        find_text(&out.scene.primitives, "Cloud").anchor,
        ChartTextAnchor::End
    );
    assert_eq!(gp_text.anchor, ChartTextAnchor::Start);
    assert_eq!(
        find_text(&out.scene.primitives, "Net Income").anchor,
        ChartTextAnchor::Start
    );

    // Flow-aligned columns: `Operating Inc.` (idx 7) and `Net Income` (idx 10) stay near the top
    // profit spine aligned with `Gross Profit` (idx 5) instead of dropping to vertical plot center.
    let gp_bar = bars[5].0;
    let opinc_bar = bars[7].0;
    let net_bar = bars[10].0;
    let plot_mid_y = out.scene.plot_box.y().get() + 0.5 * out.scene.plot_box.height().get();
    let gp_top = gp_bar.y().get();
    assert!(
        (opinc_bar.y().get() - gp_top).abs() <= 10.0,
        "Operating Inc. top ({}) should track Gross Profit top ({gp_top}) within one node gap",
        opinc_bar.y().get()
    );
    assert!(
        (net_bar.y().get() - opinc_bar.y().get()).abs() <= 10.0,
        "Net Income top ({}) should track Operating Inc. top ({}) within one node gap",
        net_bar.y().get(),
        opinc_bar.y().get()
    );
    let net_cy = net_bar.y().get() + 0.5 * net_bar.height().get();
    assert!(
        net_cy < plot_mid_y - 20.0,
        "Net Income center ({net_cy}) must track the upper profit spine rather than vertical center ({plot_mid_y})"
    );

    // Shares divide by Stage 0 `total_inflow` ($1000M): check rendered metric lines.
    assert!(find_text(&out.scene.primitives, "$420M (42%)").tnum);
    assert!(find_text(&out.scene.primitives, "$1000M (100%)").tnum);
    assert!(find_text(&out.scene.primitives, "$720M (72%)").tnum);
    assert!(find_text(&out.scene.primitives, "$280M (28%)").tnum);
    assert!(find_text(&out.scene.primitives, "$240M (24%)").tnum);
    assert!(find_text(&out.scene.primitives, "$60M (6%)").tnum);

    // Verify `tnum` parity during measurement: headers & node names use `tnum: false`, metric lines use `tnum: true`.
    let queries = recorder.queries.borrow();
    assert!(queries.iter().any(|(s, tnum)| s == "Segments" && !tnum));
    assert!(queries.iter().any(|(s, tnum)| s == "Gross Profit" && !tnum));
    assert!(queries.iter().any(|(s, tnum)| s == "$720M (72%)" && *tnum));
}

#[test]
fn scenario_2_skip_column_links_port_sorting_exact_thickness_and_z_order() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // Links deliberately declared in reversed vertical order, plus a skip-column link `a0 -> c1`.
    let input = SankeyInput {
        stages: vec![
            stage(None, vec![node("a0", "TopSrc"), node("a1", "BotSrc")]),
            stage(None, vec![node("b0", "MidTop"), node("b1", "MidBot")]),
            stage(None, vec![node("c0", "EndTop"), node("c1", "EndBot")]),
        ],
        links: vec![
            // Declare bottom targets before top targets on `a0`, and include skip-column `a0 -> c1`!
            link("a0", "c1", 20.0),
            link("a0", "b1", 30.0),
            link("a0", "b0", 50.0),
            link("a1", "b1", 40.0),
            link("a1", "b0", 10.0),
            link("b1", "c1", 70.0),
            link("b0", "c0", 60.0),
        ],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameAndValue,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };

    let out = render_sankey(&input, viewport(460.0, 220.0), &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let bars = node_bar_rects(&out.scene.primitives);
    let ribbons = ribbon_paths(&out.scene.primitives);
    assert_eq!(bars.len(), 6);
    assert_eq!(ribbons.len(), 7);

    // Every ribbon is painted BEFORE every node bar (so skip-column ribbon passes behind stage-1 bars).
    let leaves: Vec<_> = out.scene.iter_leaves().collect();
    let last_ribbon_pos = leaves
        .iter()
        .rposition(|p| matches!(p, ChartPrimitive::Path { .. }))
        .unwrap();
    let first_bar_pos = leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Rect { radius, .. } if *radius == Pt::ZERO))
        .unwrap();
    assert!(
        last_ribbon_pos < first_bar_pos,
        "all ribbons (including skip-column) must paint behind all node bars"
    );

    // Ribbons are sorted by descending thickness (`value * ky`).
    let mut prev_h = f32::INFINITY;
    let mut skip_found = false;
    let col0_right = bars[0].0.x().get() + bars[0].0.width().get();
    let col2_left = bars[4].0.x().get();

    // Collect ribbon endpoints for port-monotonicity checks.
    struct RibbonGeom {
        x0: f32,
        x1: f32,
        y0_top: f32,
        y0_bot: f32,
        y1_top: f32,
        y1_bot: f32,
    }
    let mut geoms = Vec::new();

    for (cmds, _) in &ribbons {
        assert_eq!(
            cmds.len(),
            5,
            "ribbon must have MoveTo, CubicTo, LineTo, CubicTo, Close"
        );
        let (
            PathCommand::MoveTo(p0),
            PathCommand::CubicTo {
                ctrl1: tc1,
                ctrl2: tc2,
                to: p1,
            },
            PathCommand::LineTo(p2),
            PathCommand::CubicTo {
                ctrl1: bc1,
                ctrl2: bc2,
                to: p3,
            },
            PathCommand::Close,
        ) = (&cmds[0], &cmds[1], &cmds[2], &cmds[3], &cmds[4])
        else {
            panic!("unexpected ribbon path commands: {cmds:?}");
        };
        let h_start = p3.y.get() - p0.y.get();
        let h_end = p2.y.get() - p1.y.get();
        assert!(
            (h_start - h_end).abs() < 1e-3,
            "ribbon thickness must match at both endpoints: start={h_start}, end={h_end}"
        );
        assert!(h_start > 0.0);
        // Horizontal-tangent midpoint control handles.
        let xm = 0.5 * (p0.x.get() + p1.x.get());
        assert!((tc1.x.get() - xm).abs() < 1e-3 && (tc1.y.get() - p0.y.get()).abs() < 1e-3);
        assert!((tc2.x.get() - xm).abs() < 1e-3 && (tc2.y.get() - p1.y.get()).abs() < 1e-3);
        assert!((bc1.x.get() - xm).abs() < 1e-3 && (bc1.y.get() - p2.y.get()).abs() < 1e-3);
        assert!((bc2.x.get() - xm).abs() < 1e-3 && (bc2.y.get() - p3.y.get()).abs() < 1e-3);

        // Descending value paint order.
        assert!(
            h_start <= prev_h + 1e-3,
            "ribbons must paint in descending value order: {h_start} after {prev_h}"
        );
        prev_h = h_start;

        if (p0.x.get() - col0_right).abs() < 0.1 && (p1.x.get() - col2_left).abs() < 0.1 {
            skip_found = true;
        }
        geoms.push(RibbonGeom {
            x0: p0.x.get(),
            x1: p1.x.get(),
            y0_top: p0.y.get(),
            y0_bot: p3.y.get(),
            y1_top: p1.y.get(),
            y1_bot: p2.y.get(),
        });
    }
    assert!(
        skip_found,
        "expected skip-column ribbon from stage 0 to stage 2"
    );

    // On `a0` (bar 0, height = 100*ky): outgoing ports to `b0` (top) -> `b1` (mid) -> `c1` (bot)
    // must stack monotonically top-to-bottom without self-induced crossings.
    let a0_rect = bars[0].0;
    let mut a0_out: Vec<&RibbonGeom> = geoms
        .iter()
        .filter(|g| {
            (g.x0 - col0_right).abs() < 0.1
                && g.y0_top >= a0_rect.y().get() - 0.1
                && g.y0_bot <= a0_rect.y().get() + a0_rect.height().get() + 0.1
        })
        .collect();
    assert_eq!(a0_out.len(), 3);
    a0_out.sort_by(|a, b| a.y0_top.total_cmp(&b.y0_top));
    // Verify ports touch contiguously and targets descend vertically (non-crossing).
    assert!((a0_out[0].y0_bot - a0_out[1].y0_top).abs() < 1e-2);
    assert!((a0_out[1].y0_bot - a0_out[2].y0_top).abs() < 1e-2);
    assert!(a0_out[0].y1_top < a0_out[1].y1_top);
    assert!(a0_out[1].y1_top < a0_out[2].y1_top);

    // Incoming ports on `b0` (bar 2): `a0 -> b0` (higher source) arrives ABOVE `a1 -> b0` (lower source).
    let b0_rect = bars[2].0;
    let mut b0_in: Vec<&RibbonGeom> = geoms
        .iter()
        .filter(|g| {
            (g.x1 - b0_rect.x().get()).abs() < 0.1
                && g.y1_top >= b0_rect.y().get() - 0.1
                && g.y1_bot <= b0_rect.y().get() + b0_rect.height().get() + 0.1
        })
        .collect();
    assert_eq!(b0_in.len(), 2);
    b0_in.sort_by(|a, b| a.y1_top.total_cmp(&b.y1_top));
    assert!(
        b0_in[0].y0_top < b0_in[1].y0_top,
        "incoming ports on b0 must order by ascending source outgoing port center_y"
    );
}

#[test]
fn scenario_3_lossy_funnel_explicit_node_value_heights_and_percentages() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    let input = SankeyInput {
        stages: vec![
            stage(Some("Visit"), vec![node_val("v", "Visitors", 1000.0)]),
            stage(Some("Signup"), vec![node("s", "Signups")]),
            stage(Some("Active"), vec![node("a", "Activated")]),
            stage(Some("Paid"), vec![node("p", "Paid")]),
        ],
        links: vec![
            link("v", "s", 400.0),
            link("s", "a", 180.0),
            link("a", "p", 60.0),
        ],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameValueAndPercent,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };

    let out = render_sankey(&input, viewport(520.0, 220.0), &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let bars = node_bar_rects(&out.scene.primitives);
    assert_eq!(bars.len(), 4);
    let h0 = bars[0].0.height().get();
    let h1 = bars[1].0.height().get();
    let h2 = bars[2].0.height().get();
    let h3 = bars[3].0.height().get();

    assert!(
        (h1 / h0 - 0.40).abs() < 1e-3,
        "expected 400/1000 ratio, got {}",
        h1 / h0
    );
    assert!(
        (h2 / h0 - 0.18).abs() < 1e-3,
        "expected 180/1000 ratio, got {}",
        h2 / h0
    );
    assert!(
        (h3 / h0 - 0.06).abs() < 1e-3,
        "expected 60/1000 ratio, got {}",
        h3 / h0
    );

    // Exact rendered percentages: 100% / 40% / 18% / 6% (default format adds grouping comma for 1,000).
    find_text(&out.scene.primitives, "1,000 (100%)");
    find_text(&out.scene.primitives, "400 (40%)");
    find_text(&out.scene.primitives, "180 (18%)");
    find_text(&out.scene.primitives, "60 (6%)");
}

#[test]
fn scenario_4_link_color_modes_override_and_zero_opacity_skips_ribbons_and_backdrops() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let src_col = rgb(20, 80, 200);
    let mid_col = rgb(16, 185, 129);
    let dst_col = rgb(220, 38, 38);
    let ovr_col = rgb(168, 85, 247);

    let make = |mode: SankeyLinkColorMode, opacity: Option<f32>| SankeyInput {
        stages: vec![
            stage(None, vec![node_color("a", "A", src_col)]),
            stage(None, vec![node_color("b", "B", mid_col)]),
            stage(None, vec![node_color("c", "C", dst_col)]),
        ],
        links: vec![link("a", "b", 100.0), link_color("b", "c", 100.0, ovr_col)],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameAndValue,
        link_color_mode: mode,
        fill_opacity: opacity,
    };

    // Source mode (default opacity 0.38): link 0 gets src_col, link 1 gets override.
    let out_src = render_sankey(
        &make(SankeyLinkColorMode::Source, None),
        viewport(420.0, 180.0),
        &theme,
        &shaper,
    )
    .unwrap();
    let r_src = ribbon_paths(&out_src.scene.primitives);
    assert_eq!(r_src.len(), 2);
    assert_eq!(
        r_src[0].1,
        scale_rgba_alpha(src_col, DEFAULT_SANKEY_FILL_OPACITY)
    );
    assert_eq!(
        r_src[1].1,
        scale_rgba_alpha(ovr_col, DEFAULT_SANKEY_FILL_OPACITY)
    );
    // Interior node `B` crosses visible ribbon `b -> c` -> gets a backdrop.
    assert_eq!(backdrop_rects(&out_src.scene.primitives).len(), 1);

    // Target mode: link 0 gets mid_col, link 1 still gets override.
    let out_tgt = render_sankey(
        &make(SankeyLinkColorMode::Target, Some(0.5)),
        viewport(420.0, 180.0),
        &theme,
        &shaper,
    )
    .unwrap();
    let r_tgt = ribbon_paths(&out_tgt.scene.primitives);
    assert_eq!(r_tgt[0].1, scale_rgba_alpha(mid_col, 0.5));
    assert_eq!(r_tgt[1].1, scale_rgba_alpha(ovr_col, 0.5));

    // Neutral mode: link 0 gets theme.muted_bar_color, link 1 still gets override.
    let out_neu = render_sankey(
        &make(SankeyLinkColorMode::Neutral, Some(0.38)),
        viewport(420.0, 180.0),
        &theme,
        &shaper,
    )
    .unwrap();
    let r_neu = ribbon_paths(&out_neu.scene.primitives);
    assert_eq!(r_neu[0].1, scale_rgba_alpha(theme.muted_bar_color, 0.38));
    assert_eq!(r_neu[1].1, scale_rgba_alpha(ovr_col, 0.38));

    // `fillOpacity: 0.0`: skips emitting ribbon `Path`s AND skips interior label backdrops!
    let out_zero = render_sankey(
        &make(SankeyLinkColorMode::Source, Some(0.0)),
        viewport(420.0, 180.0),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        out_zero.diagnostics.is_empty(),
        "{:?}",
        out_zero.diagnostics
    );
    assert!(
        ribbon_paths(&out_zero.scene.primitives).is_empty(),
        "fillOpacity 0.0 must skip all ribbon Path primitives"
    );
    assert!(
        backdrop_rects(&out_zero.scene.primitives).is_empty(),
        "fillOpacity 0.0 must skip interior label backdrops"
    );
}

#[test]
fn scenario_5_thin_node_pav_connectors_and_collision_diagnostics() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. Feasible case: 1 large node + 3 tiny clustered nodes at bottom of stage 1.
    //    PAV separates the 3 tiny labels vertically, shifting at least one outside its thin `[y, y+h]`
    //    and emitting a 0.6pt solid `axis_color` connector with exact `connector_inset = 1.5pt`.
    let feasible = SankeyInput {
        stages: vec![
            stage(None, vec![node("src", "Total")]),
            stage(
                None,
                vec![
                    node("big", "Core"),
                    node("t1", "Micro A"),
                    node("t2", "Micro B"),
                    node("t3", "Micro C"),
                ],
            ),
        ],
        links: vec![
            link("src", "big", 94.0),
            link("src", "t1", 2.0),
            link("src", "t2", 2.0),
            link("src", "t3", 2.0),
        ],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameAndValue,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };

    let out_ok = render_sankey(&feasible, viewport(460.0, 220.0), &theme, &shaper).unwrap();
    assert!(
        out_ok.diagnostics.is_empty(),
        "feasible thin-node PAV must emit zero diagnostics, got {:?}",
        out_ok.diagnostics
    );
    let connectors: Vec<_> = out_ok
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } => Some((*start, *end, *stroke)),
            _ => None,
        })
        .collect();
    assert!(
        !connectors.is_empty(),
        "expected displaced connector(s) for thin clustered nodes shifted outside [node.y, node.y + node.h]"
    );
    let bars = node_bar_rects(&out_ok.scene.primitives);
    let col1_right = bars[1].0.x().get() + bars[1].0.width().get();
    for (start, end, stroke) in &connectors {
        assert_eq!(stroke.color, theme.axis_color);
        assert_eq!(stroke.style, StrokeStyle::Solid);
        assert!((stroke.width.get() - 0.6).abs() < 1e-3);
        assert!((start.x.get() - col1_right).abs() < 1e-2);
        // `label_gap (6.0) - connector_inset (1.5) = 4.5pt` right of `col1_right`.
        assert!((end.x.get() - (col1_right + 4.5)).abs() < 1e-2);
    }

    // 2. Cramped vertical case: 8 nodes in a 105pt tall viewport -> labels collide (`CHART_LABEL_COLLISION`).
    let crowded_nodes: Vec<SankeyNodeInput> = (0..8)
        .map(|i| node(&format!("n{i}"), &format!("Bucket {i}")))
        .collect();
    let crowded_links: Vec<SankeyLinkInput> = (0..8)
        .map(|i| link("root", &format!("n{i}"), 10.0))
        .collect();
    let crowded = SankeyInput {
        stages: vec![
            stage(None, vec![node("root", "Root")]),
            stage(None, crowded_nodes),
        ],
        links: crowded_links,
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameAndValue,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let out_crowded = render_sankey(&crowded, viewport(420.0, 105.0), &theme, &shaper).unwrap();
    assert!(
        out_crowded
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error),
        "expected CHART_LABEL_COLLISION on cramped vertical stack, got {:?}",
        out_crowded.diagnostics
    );

    // 3. Narrow interior gap case: long interior node label hits next stage's bar (`CHART_LABEL_COLLISION`).
    let bar_hit = SankeyInput {
        stages: vec![
            stage(None, vec![node("a", "A")]),
            stage(
                None,
                vec![node(
                    "b",
                    "Extremely Long Interior Node Label That Hits Next Bar",
                )],
            ),
            stage(None, vec![node("c", "C")]),
        ],
        links: vec![link("a", "b", 50.0), link("b", "c", 50.0)],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::Name,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let out_bar_hit = render_sankey(&bar_hit, viewport(260.0, 160.0), &theme, &shaper).unwrap();
    assert!(
        out_bar_hit.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::ChartLabelCollision
                && d.severity == Severity::Error
                && d.message.contains("overlapping node bars")
        }),
        "expected node-bar collision diagnostic, got {:?}",
        out_bar_hit.diagnostics
    );

    // 4. Overlapping stage headers -> `CHART_LABEL_COLLISION`.
    let hdr_hit = SankeyInput {
        stages: vec![
            stage(Some("Very Wide First Stage Header"), vec![node("a", "A")]),
            stage(Some("Very Wide Second Stage Header"), vec![node("b", "B")]),
            stage(Some("Very Wide Third Stage Header"), vec![node("c", "C")]),
        ],
        links: vec![link("a", "b", 50.0), link("b", "c", 50.0)],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::None,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let out_hdr_hit = render_sankey(&hdr_hit, viewport(220.0, 160.0), &theme, &shaper).unwrap();
    let hdr_diag = out_hdr_hit
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .unwrap_or_else(|| {
            panic!(
                "expected stage-header collision diagnostic, got {:?}",
                out_hdr_hit.diagnostics
            )
        });
    assert_eq!(hdr_diag.severity, Severity::Error);
    assert!(
        hdr_diag.message.contains(
            "overlapping stage header pairs [\"Very Wide First Stage He...\" (stage 0) vs \"Very Wide Second Stage H...\" (stage 1), \"Very Wide Second Stage H...\" (stage 1) vs \"Very Wide Third Stage He...\" (stage 2)]"
        ),
        "expected exact stage-header pair culprit suffix, got {:?}",
        hdr_diag.message
    );
}

#[test]
fn scenario_6_chart_too_small_and_missing_glyph_parity() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // Unmapped CJK glyph in both a stage header and a node label.
    let spec = SankeyInput {
        stages: vec![
            stage(Some("Stage \u{4E2D}"), vec![node("a", "Alpha \u{6587}")]),
            stage(Some("End"), vec![node("b", "Beta")]),
        ],
        links: vec![link("a", "b", 100.0)],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameAndValue,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };

    let readable = render_sankey(&spec, viewport(420.0, 200.0), &theme, &shaper).unwrap();
    let readable_mg = readable
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("readable viewport must emit MISSING_GLYPH");

    // 1. Narrow width below min_plot_size -> CHART_TOO_SMALL + exact same MISSING_GLYPH.
    let narrow = render_sankey(&spec, viewport(90.0, 160.0), &theme, &shaper).unwrap();
    assert!(narrow.scene.primitives.is_empty());
    assert!(narrow.scene.sankey.is_none());
    assert!(
        narrow
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let narrow_mg = narrow
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("too-small viewport must preserve MISSING_GLYPH");
    assert_eq!(narrow_mg, readable_mg);

    // 2. Too many stages for `min_col_gap`: 10 stages in compact 130pt wide slot (`10*8 + 9*6 = 134pt`).
    let mut many_stages = Vec::new();
    let mut chain_links = Vec::new();
    for s in 0..10 {
        let lbl = if s == 0 {
            Some("Hdr \u{4E2D}".to_owned())
        } else {
            None
        };
        many_stages.push(SankeyStageInput {
            label: lbl,
            nodes: vec![node(&format!("s{s}"), &format!("N{s}"))],
        });
        if s > 0 {
            chain_links.push(link(&format!("s{}", s - 1), &format!("s{s}"), 10.0));
        }
    }
    let wide_chain = SankeyInput {
        stages: many_stages,
        links: chain_links,
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::None,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let too_many_stages =
        render_sankey(&wide_chain, viewport(130.0, 140.0), &theme, &shaper).unwrap();
    assert!(too_many_stages.scene.primitives.is_empty());
    assert!(too_many_stages.scene.sankey.is_none());
    assert!(
        too_many_stages
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall && d.message.contains("stages")),
        "{:?}",
        too_many_stages.diagnostics
    );
    assert!(
        too_many_stages
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph),
        "stage header missing glyph must fire before too-many-stages exit"
    );

    // 3. Too many nodes in one stage for `min_node_gap`: 40 nodes in 65pt compact height (`39 * 1.5 = 58.5 >= 57`).
    let tall_nodes: Vec<SankeyNodeInput> = (0..40)
        .map(|i| {
            node(
                &format!("n{i}"),
                if i == 0 { "First \u{6587}" } else { "X" },
            )
        })
        .collect();
    let tall_links: Vec<SankeyLinkInput> = (0..40)
        .map(|i| link("src", &format!("n{i}"), 1.0))
        .collect();
    let tall_stage = SankeyInput {
        stages: vec![stage(None, vec![node("src", "S")]), stage(None, tall_nodes)],
        links: tall_links,
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::Name,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let too_many_nodes =
        render_sankey(&tall_stage, viewport(240.0, 65.0), &theme, &shaper).unwrap();
    assert!(too_many_nodes.scene.primitives.is_empty());
    assert!(too_many_nodes.scene.sankey.is_none());
    assert!(
        too_many_nodes
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall),
        "{:?}",
        too_many_nodes.diagnostics
    );
    assert!(
        too_many_nodes
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph),
        "node label missing glyph must fire before too-many-nodes exit"
    );
}

#[test]
fn label_modes_headers_when_none_and_unanchored_mid_stage_nodes() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. All 5 `SankeyNodeLabelMode` variants + header anchor flip when `node_labels == None`.
    for mode in [
        SankeyNodeLabelMode::NameAndValue,
        SankeyNodeLabelMode::NameAndPercent,
        SankeyNodeLabelMode::NameValueAndPercent,
        SankeyNodeLabelMode::Name,
        SankeyNodeLabelMode::None,
    ] {
        let input = SankeyInput {
            stages: vec![
                stage(Some("Start"), vec![node("a", "Alpha")]),
                stage(Some("Finish"), vec![node("b", "Beta")]),
            ],
            links: vec![link("a", "b", 125.0)],
            value_fmt: Some(ValueFormatSpec::parse("${:.0f}").unwrap()),
            percent_fmt: Some(ValueFormatSpec::parse("{:.1%}").unwrap()),
            node_labels: mode,
            link_color_mode: SankeyLinkColorMode::Source,
            fill_opacity: None,
        };
        let out = render_sankey(&input, viewport(420.0, 200.0), &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "mode {mode:?}: {:?}",
            out.diagnostics
        );
        let texts = text_primitives(&out.scene.primitives);
        let start_hdr = find_text(&out.scene.primitives, "Start");
        let finish_hdr = find_text(&out.scene.primitives, "Finish");
        assert_eq!(start_hdr.baseline, ChartTextBaseline::CapCenter);
        assert_eq!(start_hdr.weight, 600);

        match mode {
            SankeyNodeLabelMode::None => {
                assert_eq!(texts.len(), 2, "only stage headers should emit under None");
                assert_eq!(start_hdr.anchor, ChartTextAnchor::Start);
                assert_eq!(finish_hdr.anchor, ChartTextAnchor::End);
                assert!((out.scene.plot_box.x().get() - 6.0).abs() < 1e-2);
                // Compact viewport uses `pad_outer = 4.0`.
                let out_compact =
                    render_sankey(&input, viewport(420.0, 180.0), &theme, &shaper).unwrap();
                assert!(out_compact.diagnostics.is_empty());
                assert!((out_compact.scene.plot_box.x().get() - 4.0).abs() < 1e-2);
            }
            SankeyNodeLabelMode::Name => {
                assert_eq!(texts.len(), 4);
                assert_eq!(start_hdr.anchor, ChartTextAnchor::End);
                assert_eq!(finish_hdr.anchor, ChartTextAnchor::Start);
            }
            SankeyNodeLabelMode::NameAndValue => {
                assert_eq!(texts.len(), 6);
                find_text(&out.scene.primitives, "$125");
            }
            SankeyNodeLabelMode::NameAndPercent => {
                assert_eq!(texts.len(), 6);
                find_text(&out.scene.primitives, "100.0%");
            }
            SankeyNodeLabelMode::NameValueAndPercent => {
                assert_eq!(texts.len(), 6);
                find_text(&out.scene.primitives, "$125 (100.0%)");
            }
        }
    }

    // 2. Mid-stage unanchored nodes: leading, interior, trailing, and all-unanchored stages.
    let unanchored = SankeyInput {
        stages: vec![
            stage(None, vec![node("s0", "S0")]),
            // Stage 1: leading unanchored (`u_lead`), anchored (`a1`), interior unanchored (`u_mid`),
            // anchored (`a2`), trailing unanchored (`u_trail`).
            stage(
                None,
                vec![
                    node("u_lead", "Lead"),
                    node("a1", "Anch1"),
                    node("u_mid", "Mid"),
                    node("a2", "Anch2"),
                    node("u_trail", "Trail"),
                ],
            ),
            // Stage 2: all nodes unanchored (`in_degree == 0`, only outgoing to stage 3).
            stage(None, vec![node("u_all_1", "All1"), node("u_all_2", "All2")]),
            stage(None, vec![node("end", "Sink")]),
        ],
        links: vec![
            link("s0", "a1", 30.0),
            link("s0", "a2", 30.0),
            link("u_lead", "end", 15.0),
            link("a1", "end", 30.0),
            link("u_mid", "end", 15.0),
            link("a2", "end", 30.0),
            link("u_trail", "end", 15.0),
            link("u_all_1", "end", 20.0),
            link("u_all_2", "end", 20.0),
        ],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::None,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let out_u = render_sankey(&unanchored, viewport(480.0, 240.0), &theme, &shaper).unwrap();
    assert!(out_u.diagnostics.is_empty(), "{:?}", out_u.diagnostics);
    let bars = node_bar_rects(&out_u.scene.primitives);
    // Stage 1 bars (indices 1..=5) preserve strict top-to-bottom non-overlapping order inside plot_box.
    let plot_top = out_u.scene.plot_box.y().get();
    let plot_bot = plot_top + out_u.scene.plot_box.height().get();
    for pair in bars[1..=5].windows(2) {
        let prev_bot = pair[0].0.y().get() + pair[0].0.height().get();
        let next_top = pair[1].0.y().get();
        assert!(
            next_top > prev_bot,
            "stage-1 bars must stay non-overlapping: prev_bot={prev_bot}, next_top={next_top}"
        );
    }
    for (r, _) in &bars[1..=5] {
        assert!(r.y().get() >= plot_top - 0.1 && r.y().get() + r.height().get() <= plot_bot + 0.1);
    }
    // Stage 2 (all-unanchored: indices 6, 7) is vertically centered in plot_box.
    let s2_top = bars[6].0.y().get();
    let s2_bot = bars[7].0.y().get() + bars[7].0.height().get();
    let s2_mid = 0.5 * (s2_top + s2_bot);
    let plot_mid = 0.5 * (plot_top + plot_bot);
    assert!(
        (s2_mid - plot_mid).abs() < 0.5,
        "all-unanchored mid-stage should pack centered: s2_mid={s2_mid}, plot_mid={plot_mid}"
    );
}

#[test]
fn direct_api_render_sankey_validates_inputs_strictly() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = viewport(400.0, 200.0);

    let base = SankeyInput {
        stages: vec![
            stage(None, vec![node("a", "A")]),
            stage(None, vec![node("b", "B")]),
        ],
        links: vec![link("a", "b", 10.0)],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameAndValue,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };

    // Bad fill_opacity.
    let mut bad_op = base.clone();
    bad_op.fill_opacity = Some(1.5);
    assert!(matches!(
        render_sankey(&bad_op, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "fill_opacity",
            ..
        })
    ));

    // Control char (`\r`) and blank line (`\n\n`) in multi-line stage label.
    for bad_label in ["A\rB", "A\n\nB"] {
        let mut bad_hdr = base.clone();
        bad_hdr.stages[0].label = Some(bad_label.to_owned());
        assert!(matches!(
            render_sankey(&bad_hdr, vp, &theme, &shaper),
            Err(ChartError::InvalidInput {
                field: "stages",
                ..
            })
        ));
    }

    // Blank node id.
    let mut blank_id = base.clone();
    blank_id.stages[0].nodes[0].id = "  ".to_owned();
    assert!(matches!(
        render_sankey(&blank_id, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "stages",
            ..
        })
    ));

    // Backward link.
    let mut backward = base.clone();
    backward.links = vec![link("b", "a", 10.0)];
    assert!(matches!(
        render_sankey(&backward, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "links", .. })
    ));

    // Isolated node.
    let mut isolated = base.clone();
    isolated.stages[0].nodes.push(node("iso", "Orphan"));
    assert!(matches!(
        render_sankey(&isolated, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "stages",
            ..
        })
    ));

    // Explicit value below flow.
    let mut low_val = base;
    low_val.stages[0].nodes[0].value = Some(5.0);
    assert!(matches!(
        render_sankey(&low_val, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "stages",
            ..
        })
    ));
}

#[test]
fn regression_extreme_magnitude_scales_tiny_subnormal_and_huge_render_cleanly() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // Pass-1-valid tiny normal (1e-307), subnormal (1e-320), and huge (1e307) scales must all
    // render with zero diagnostics and exact proportional bar heights and ribbon thicknesses.
    for &(label, scale) in &[
        ("tiny-1e-307", 1.0e-307_f64),
        ("subnormal-1e-320", 1.0e-320_f64),
        ("huge-1e307", 1.0e307_f64),
    ] {
        let v_hi = 0.7 * scale;
        let v_lo = 0.3 * scale;
        let input = SankeyInput {
            stages: vec![
                stage(None, vec![node("src", "Source")]),
                stage(None, vec![node("hi", "Major"), node("lo", "Minor")]),
            ],
            links: vec![link("src", "hi", v_hi), link("src", "lo", v_lo)],
            value_fmt: None,
            percent_fmt: None,
            node_labels: SankeyNodeLabelMode::NameAndPercent,
            link_color_mode: SankeyLinkColorMode::Source,
            fill_opacity: None,
        };

        let out = render_sankey(&input, viewport(420.0, 200.0), &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "{label}: expected zero diagnostics, got {:?}",
            out.diagnostics
        );
        let stats = out
            .scene
            .sankey
            .unwrap_or_else(|| panic!("{label}: missing sankey telemetry"));
        assert_eq!(stats.stages(), 2, "{label}: stages");
        assert_eq!(stats.nodes(), 3, "{label}: nodes");
        assert_eq!(stats.links(), 2, "{label}: links");
        assert!(stats.col_gap().is_positive(), "{label}: col_gap");
        assert!(
            stats.min_node_height().is_positive(),
            "{label}: min_node_height"
        );
        let disp = stats
            .displaced_labels()
            .unwrap_or_else(|| panic!("{label}: expected displaced_labels"));
        assert_eq!(
            disp.min_interior_gap(),
            None,
            "{label}: 2-stage has no interior gap"
        );
        assert_eq!(
            stats.skip_occlusions(),
            0,
            "{label}: 2-stage skip_occlusions"
        );

        let bars = node_bar_rects(&out.scene.primitives);
        let ribbons = ribbon_paths(&out.scene.primitives);
        assert_eq!(bars.len(), 3, "{label}: expected 3 node bars");
        assert_eq!(ribbons.len(), 2, "{label}: expected 2 ribbons");

        let h_src = bars[0].0.height().get();
        let h_hi = bars[1].0.height().get();
        let h_lo = bars[2].0.height().get();
        assert!(
            h_src > 100.0,
            "{label}: expected full-scale source bar height, got {h_src}"
        );
        assert!(
            ((h_hi / h_src) - 0.7).abs() < 2e-2,
            "{label}: expected 0.7 height ratio, got {}",
            h_hi / h_src
        );
        assert!(
            ((h_lo / h_src) - 0.3).abs() < 2e-2,
            "{label}: expected 0.3 height ratio, got {}",
            h_lo / h_src
        );

        // Ribbons (sorted descending: hi then lo) match exact target bar heights at both endpoints.
        for ((cmds, _), expected_h) in ribbons.iter().zip([h_hi, h_lo]) {
            let (
                PathCommand::MoveTo(p0),
                PathCommand::CubicTo { to: p1, .. },
                PathCommand::LineTo(p2),
                PathCommand::CubicTo { to: p3, .. },
                PathCommand::Close,
            ) = (&cmds[0], &cmds[1], &cmds[2], &cmds[3], &cmds[4])
            else {
                panic!("{label}: unexpected ribbon path commands");
            };
            let t_start = p3.y.get() - p0.y.get();
            let t_end = p2.y.get() - p1.y.get();
            assert!(
                (t_start - expected_h).abs() < 1e-2,
                "{label}: start={t_start} vs {expected_h}"
            );
            assert!(
                (t_end - expected_h).abs() < 1e-2,
                "{label}: end={t_end} vs {expected_h}"
            );
        }

        find_text(&out.scene.primitives, "100%");
        find_text(&out.scene.primitives, "70%");
        find_text(&out.scene.primitives, "30%");
    }
}

#[test]
fn regression_chart_too_small_floors_sub_threshold_width_and_height() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. Width near-boundary: 10 stages in compact viewport 141.98x160pt ->
    //    `raw_plot_w = 133.98 < min_req_w = 134.0` must format as `133.9pt`, never `134pt`.
    let mut ten_stages = Vec::new();
    let mut nine_links = Vec::new();
    for s in 0..10 {
        ten_stages.push(stage(None, vec![node(&format!("s{s}"), &format!("N{s}"))]));
        if s > 0 {
            nine_links.push(link(&format!("s{}", s - 1), &format!("s{s}"), 10.0));
        }
    }
    let width_spec = SankeyInput {
        stages: ten_stages,
        links: nine_links,
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::None,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let out_w = render_sankey(&width_spec, viewport(141.98, 160.0), &theme, &shaper).unwrap();
    assert!(out_w.scene.primitives.is_empty());
    assert!(out_w.scene.sankey.is_none());
    let diag_w = out_w
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartTooSmall)
        .expect("expected CHART_TOO_SMALL for near-boundary width");
    assert_eq!(
        diag_w.message,
        "sankey plot width 133.9pt below minimum 134pt for 10 stages"
    );

    // 2. Height near-boundary: 40 nodes in compact viewport 240x66.48pt ->
    //    `raw_plot_h = 58.48 < min_req_gaps_h = 39 * 1.5 = 58.5` must floor to `58.4pt`, never `58.5pt`.
    let forty_nodes: Vec<SankeyNodeInput> = (0..40).map(|i| node(&format!("n{i}"), "X")).collect();
    let forty_links: Vec<SankeyLinkInput> = (0..40)
        .map(|i| link("src", &format!("n{i}"), 1.0))
        .collect();
    let height_spec = SankeyInput {
        stages: vec![
            stage(None, vec![node("src", "S")]),
            stage(None, forty_nodes),
        ],
        links: forty_links,
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::None,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let out_h = render_sankey(&height_spec, viewport(240.0, 66.48), &theme, &shaper).unwrap();
    assert!(out_h.scene.primitives.is_empty());
    assert!(out_h.scene.sankey.is_none());
    let diag_h = out_h
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartTooSmall)
        .expect("expected CHART_TOO_SMALL for near-boundary height");
    assert_eq!(
        diag_h.message,
        "sankey plot height 58.4pt insufficient for 40 nodes with minimum gap 1.5pt"
    );
}

#[test]
fn telemetry_sankey_solved_stats_skip_occlusions_and_named_collisions() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. 3-stage Sankey with skip-stage ribbon crossing an intermediate node bar + PAV-displaced labels.
    let skip_and_disp = SankeyInput {
        stages: vec![
            stage(
                Some("Sources"),
                vec![
                    node("a", "Source A"),
                    node("b", "Source B"),
                    node("c", "Source C"),
                ],
            ),
            stage(
                Some("Middle"),
                vec![
                    node("m_top", "Mid Top"),
                    node("m_mid", "Mid Blocker"),
                    node("m_tiny1", "Tiny 1"),
                    node("m_tiny2", "Tiny 2"),
                    node("m_tiny3", "Tiny 3"),
                ],
            ),
            stage(
                Some("End"),
                vec![node("d_top", "Dest Top"), node("d_bot", "Dest Bot")],
            ),
        ],
        links: vec![
            // Skip ribbon from top source `a` down to bottom dest `d_bot`, crossing `m_mid`.
            link("a", "d_bot", 20.0),
            link("a", "m_top", 25.0),
            link("b", "m_mid", 40.0),
            link("c", "m_tiny1", 1.0),
            link("c", "m_tiny2", 1.0),
            link("c", "m_tiny3", 1.0),
            link("m_top", "d_top", 25.0),
            link("m_mid", "d_top", 40.0),
            link("m_tiny1", "d_bot", 1.0),
            link("m_tiny2", "d_bot", 1.0),
            link("m_tiny3", "d_bot", 1.0),
        ],
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameAndValue,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let out = render_sankey(&skip_and_disp, viewport(440.0, 175.0), &theme, &shaper).unwrap();
    let stats: ChartSankeyStats = out.scene.sankey.expect("expected sankey stats");
    assert_eq!(stats.stages(), 3);
    assert_eq!(stats.nodes(), 10);
    assert_eq!(stats.links(), 11);
    assert!(stats.col_gap().is_positive());
    assert!(stats.min_node_height().is_positive());
    let disp: ChartSankeyDisplacedStats = stats
        .displaced_labels()
        .expect("expected displaced_labels with NameAndValue");
    assert!(
        disp.displaced() > 0 && disp.max_shift().is_positive(),
        "expected PAV-displaced labels on crowded 5-node middle stage: {disp:?}"
    );
    assert!(
        disp.min_interior_gap().is_some(),
        "3-stage Sankey must populate min_interior_gap"
    );
    assert!(
        stats.skip_occlusions() >= 1,
        "expected skip ribbon from stage 0->2 to cross stage 1 bar, got {stats:?}"
    );

    // Invisible ribbons (`fill_opacity: Some(0.0)`) must emit zero skip occlusions.
    let mut invisible_skip = skip_and_disp.clone();
    invisible_skip.fill_opacity = Some(0.0);
    let out_invis =
        render_sankey(&invisible_skip, viewport(440.0, 175.0), &theme, &shaper).unwrap();
    assert_eq!(out_invis.scene.sankey.unwrap().skip_occlusions(), 0);

    // `nodeLabels: None` omits `displaced_labels` while preserving `col_gap`, `min_node_height`, `skip_occlusions`.
    let mut no_labels = skip_and_disp;
    no_labels.node_labels = SankeyNodeLabelMode::None;
    let out_none = render_sankey(&no_labels, viewport(440.0, 175.0), &theme, &shaper).unwrap();
    let none_stats = out_none.scene.sankey.unwrap();
    assert_eq!(none_stats.displaced_labels(), None);
    assert!(none_stats.skip_occlusions() >= 1);

    // 2. Interior label overlapping next-stage bar emits named `"..." (stage 1) -> stage 2` culprit
    //    and strictly negative `min_interior_gap`, capped at 3 + `, +<rest> more` for >3 culprits.
    let bar_collide = SankeyInput {
        stages: vec![
            stage(Some("S0"), vec![node("s0", "Start")]),
            stage(
                Some("S1"),
                vec![
                    node("m0", "Very Wide Interior Alpha Label"),
                    node("m1", "Very Wide Interior Beta Label"),
                    node("m2", "Very Wide Interior Gamma Label"),
                    node("m3", "Very Wide Interior Delta Label"),
                ],
            ),
            stage(Some("S2"), vec![node("e0", "End")]),
        ],
        links: vec![
            link("s0", "m0", 25.0),
            link("s0", "m1", 25.0),
            link("s0", "m2", 25.0),
            link("s0", "m3", 25.0),
            link("m0", "e0", 25.0),
            link("m1", "e0", 25.0),
            link("m2", "e0", 25.0),
            link("m3", "e0", 25.0),
        ],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::Name,
        link_color_mode: SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let out_col = render_sankey(&bar_collide, viewport(240.0, 180.0), &theme, &shaper).unwrap();
    let col_stats = out_col.scene.sankey.unwrap();
    let min_gap = col_stats
        .displaced_labels()
        .unwrap()
        .min_interior_gap()
        .unwrap();
    assert!(
        min_gap.get() < 0.0,
        "colliding interior labels must yield negative min_interior_gap, got {min_gap:?}"
    );
    let col_diag = out_col
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on narrow Sankey interior bar overlap");
    assert!(
        col_diag
            .message
            .contains("4 node labels overlapping node bars [")
            && col_diag
                .message
                .contains("\"Very Wide Interior Alpha...\" (stage 1) -> stage 2")
            && col_diag.message.contains(", +1 more]"),
        "expected capped named stage-1->stage-2 bar culprits, got: {}",
        col_diag.message
    );
}
