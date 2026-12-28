//! Pure-Rust `treemap` and `groupedTreemap` chart renderer unit tests (Scenarios 1–7).

use std::num::NonZeroUsize;

use crate::charts::marks::Aabb;
use crate::charts::tests::{
    RecordingMeasurer, bundled_latin_fonts, measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::theme::choose_contrasting_color;
use crate::charts::{
    ChartClipState, ChartError, ChartExternalLegendLoc, ChartLegendStats, ChartPrimitive,
    ChartRenderSpec, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline, ChartTheme,
    ChartTreemapOmittedLabel, ChartTreemapStats, ChartViewport, GroupedTreemapInput,
    TreemapGroupInput, TreemapInput, TreemapItemInput, TreemapLabelMode, TreemapLegendLoc,
    TreemapSort, render_chart, render_grouped_treemap, render_treemap,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::TextShaper;

fn dark_theme() -> ChartTheme {
    let mut theme = sample_theme();
    theme.series = vec![
        rgb(56, 189, 248), // bright sky -> dark ink
        rgb(30, 58, 138),  // deep navy -> light ink
        rgb(250, 204, 21), // bright yellow -> dark ink
        rgb(153, 27, 27),  // deep crimson -> light ink
    ];
    theme.label_color = rgb(248, 250, 252);
    theme.muted_label_color = rgb(148, 163, 184);
    theme.marker_halo_color = rgb(15, 23, 42);
    theme.grid_color = rgb(51, 65, 85);
    theme.forecast_zone_fill = Rgba {
        r: 30,
        g: 41,
        b: 59,
        a: 220,
    };
    theme
}

fn item(label: &str, value: f64) -> TreemapItemInput {
    TreemapItemInput {
        label: label.to_owned(),
        value,
        color: None,
    }
}

fn item_colored(label: &str, value: f64, color: Rgba) -> TreemapItemInput {
    TreemapItemInput {
        label: label.to_owned(),
        value,
        color: Some(color),
    }
}

fn group(label: &str, items: Vec<TreemapItemInput>) -> TreemapGroupInput {
    TreemapGroupInput {
        label: label.to_owned(),
        items,
        color: None,
    }
}

fn group_colored(label: &str, items: Vec<TreemapItemInput>, color: Rgba) -> TreemapGroupInput {
    TreemapGroupInput {
        label: label.to_owned(),
        items,
        color: Some(color),
    }
}

fn sample_treemap(items: Vec<TreemapItemInput>) -> TreemapInput {
    TreemapInput {
        items,
        sort: TreemapSort::Descending,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        legend_loc: None,
        legend_ncol: None,
    }
}

fn sample_grouped_treemap(groups: Vec<TreemapGroupInput>) -> GroupedTreemapInput {
    GroupedTreemapInput {
        tiling: crate::spec::TreemapTiling::Squarified,
        tile_percent_base: crate::spec::TreemapPercentBase::Total,
        show_group_totals: false,
        groups,
        sort: TreemapSort::Descending,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        group_labels: TreemapLabelMode::Name,
        legend_loc: None,
        legend_ncol: None,
    }
}

fn collect_rects(
    primitives: &[ChartPrimitive],
) -> Vec<(Rect, Pt, Option<Rgba>, Option<ChartStroke>)> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill,
                stroke,
            } => Some((*rect, *radius, *fill, *stroke)),
            ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Tagged { .. }
            | ChartPrimitive::Text(_) => None,
        })
        .collect()
}

fn collect_texts(primitives: &[ChartPrimitive]) -> Vec<&ChartText> {
    ChartPrimitive::iter_leaves(primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t),
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Tagged { .. } => None,
        })
        .collect()
}

fn rect_area(r: Rect) -> f64 {
    f64::from(r.width().get()) * f64::from(r.height().get())
}

#[test]
fn scenario_1_nominal_treemap_squarified_packing_geometry_and_dispatch() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    let items = vec![
        item("Cloud", 280.0),
        item("Enterprise", 210.0),
        item("Payments", 150.0),
        item("Analytics", 120.0),
        item("Security", 90.0),
        item("Mobile", 70.0),
        item("Support", 50.0),
        item("Other", 30.0),
    ];
    let spec = sample_treemap(items);

    let out = render_treemap(&spec, vp, &theme, &shaper).unwrap();
    let dispatched =
        render_chart(&ChartRenderSpec::Treemap(spec.clone()), vp, &theme, &shaper).unwrap();
    assert_eq!(out, dispatched);
    assert_eq!(ChartRenderSpec::Treemap(spec).preset_name(), "treemap");

    assert!(
        out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diagnostics
    );
    assert_eq!(out.scene.domains, None);
    assert_eq!(out.scene.clip_state, ChartClipState::Unclipped);
    assert_eq!(out.scene.segment_labels, None);
    assert_eq!(out.scene.polar, None);
    assert_eq!(out.scene.sankey, None);

    let stats = out.scene.treemap.expect("expected ChartTreemapStats");
    assert_eq!(stats.groups(), None);
    assert_eq!(stats.groups_drawn(), None);
    assert_eq!(stats.tiles(), 8);
    assert_eq!(stats.tiles_drawn(), 8);
    assert_eq!(stats.group_labels(), None);
    let fitted = stats.tile_labels().expect("tile labels enabled").fitted();
    assert!(
        (6..=8).contains(&fitted),
        "expected most tiles fitted, got {fitted}"
    );
    assert!(stats.min_tile_dim().is_some_and(Pt::is_positive));

    // Paint order: all 8 tile Rects strictly precede all Text primitives (no legend swatches).
    let leaves: Vec<_> = ChartPrimitive::iter_leaves(&out.scene.primitives).collect();
    let first_text_idx = leaves
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(_)))
        .expect("expected tile texts");
    assert_eq!(first_text_idx, 8, "all 8 tile rects must come before texts");
    assert!(
        leaves[first_text_idx..]
            .iter()
            .all(|p| matches!(p, ChartPrimitive::Text(_))),
        "no rects or legend primitives should follow tile texts when legendLoc is omitted"
    );

    let rects = collect_rects(&out.scene.primitives);
    assert_eq!(rects.len(), 8);

    let pb = out.scene.plot_box;
    let pb_aabb = Aabb::from_rect(pb);
    let mut min_l = f64::INFINITY;
    let mut min_t = f64::INFINITY;
    let mut max_r = f64::NEG_INFINITY;
    let mut max_b = f64::NEG_INFINITY;

    let mut tile_aabbs = Vec::with_capacity(8);
    for &(r, radius, fill, stroke) in &rects {
        assert_eq!(radius, Pt::ZERO, "treemap tile must have radius 0pt");
        assert!(stroke.is_none(), "treemap tile must have zero stroke");
        assert!(fill.is_some());
        let aabb = Aabb::from_rect(r);
        assert!(
            !aabb.exceeds(pb_aabb),
            "tile {aabb:?} must stay strictly inside plotBox {pb_aabb:?}"
        );
        min_l = min_l.min(aabb.left);
        min_t = min_t.min(aabb.top);
        max_r = max_r.max(aabb.right);
        max_b = max_b.max(aabb.bottom);
        tile_aabbs.push(aabb);
    }

    // Outer edges flush with plotBox.
    assert!((min_l - pb_aabb.left).abs() < 1e-3);
    assert!((min_t - pb_aabb.top).abs() < 1e-3);
    assert!((max_r - pb_aabb.right).abs() < 1e-3);
    assert!((max_b - pb_aabb.bottom).abs() < 1e-3);

    // Zero pairwise tile overlap, and adjacent interior tiles are separated by ~1.5pt gutter.
    for i in 0..tile_aabbs.len() {
        for j in (i + 1)..tile_aabbs.len() {
            assert!(
                !tile_aabbs[i].overlaps(tile_aabbs[j]),
                "tiles {i} and {j} must not overlap: {:?} vs {:?}",
                tile_aabbs[i],
                tile_aabbs[j]
            );
        }
    }

    // Largest tile ("Cloud", 28%) sits top-left and has proportional area.
    let largest = rects[0].0;
    assert_eq!(largest.x(), pb.x());
    assert_eq!(largest.y(), pb.y());
    let total_plot_area = rect_area(pb);
    let expected_shares = [0.28, 0.21, 0.15, 0.12, 0.09, 0.07, 0.05, 0.03];
    for (idx, (&(r, _, _, _), &exp_share)) in rects.iter().zip(&expected_shares).enumerate() {
        let actual_ratio = rect_area(r) / total_plot_area;
        assert!(
            (actual_ratio - exp_share).abs() < 0.025,
            "tile {idx} area ratio {actual_ratio:.4} drifted from expected {exp_share:.4}"
        );
    }
}

#[test]
fn scenario_2_grouped_treemap_hierarchy_grand_total_shares_and_color_inheritance() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(520.0), pt(300.0)).unwrap();

    let tech_color = rgb(37, 99, 235);
    let fin_color = rgb(16, 185, 129);
    let dual_override = rgb(220, 38, 38);

    // Grand total = 500 + 300 + 200 = 1000.
    let spec = GroupedTreemapInput {
        tiling: crate::spec::TreemapTiling::Squarified,
        tile_percent_base: crate::spec::TreemapPercentBase::Total,
        show_group_totals: false,
        groups: vec![
            group_colored(
                "Tech",
                vec![
                    item("Cloud", 250.0),                     // 25% of grand total (50% of Tech)
                    item_colored("AI", 150.0, dual_override), // dual-encoded override, 15% of grand
                    item("Core", 60.0),                       // 6% of grand
                    item("Labs", 40.0),                       // 4% of grand
                ],
                tech_color,
            ),
            group_colored(
                "Finance",
                vec![
                    item("Payments", 160.0), // 16% of grand
                    item("Treasury", 90.0),  // 9% of grand
                    item("Risk", 50.0),      // 5% of grand
                ],
                fin_color,
            ),
            group(
                "Ops",
                vec![
                    item("Supply", 110.0), // 11% of grand
                    item("Support", 60.0), // 6% of grand
                    item("Admin", 30.0),   // 3% of grand
                ],
            ),
        ],
        sort: TreemapSort::Descending,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameValueAndPercent,
        group_labels: TreemapLabelMode::NameAndPercent,
        legend_loc: None,
        legend_ncol: None,
    };

    let out = render_grouped_treemap(&spec, vp, &theme, &shaper).unwrap();
    let dispatched = render_chart(
        &ChartRenderSpec::GroupedTreemap(spec.clone()),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert_eq!(out, dispatched);
    assert_eq!(
        ChartRenderSpec::GroupedTreemap(spec).preset_name(),
        "groupedTreemap"
    );
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let stats = out.scene.treemap.expect("expected stats");
    assert_eq!(stats.groups(), Some(3));
    assert_eq!(stats.groups_drawn(), Some(3));
    assert_eq!(stats.tiles(), 10);
    assert_eq!(stats.tiles_drawn(), 10);
    assert_eq!(
        stats.group_labels().expect("group labels enabled").fitted(),
        3
    );
    assert!(stats.tile_labels().expect("tile labels enabled").fitted() >= 8);
    assert!(stats.min_tile_dim().is_some_and(Pt::is_positive));

    // 3 group cards (stroked with grid_color 0.5pt, filled with forecast_zone_fill) + 10 child tiles (unstroked).
    let rects = collect_rects(&out.scene.primitives);
    assert_eq!(rects.len(), 13);

    let group_cards: Vec<(Rect, Option<Rgba>, Option<ChartStroke>)> = rects
        .iter()
        .filter(|(_, _, _, stroke)| stroke.is_some())
        .map(|&(r, rad, fill, stroke)| {
            assert_eq!(rad, Pt::ZERO);
            (r, fill, stroke)
        })
        .collect();
    assert_eq!(group_cards.len(), 3);
    for &(_, fill, stroke) in &group_cards {
        assert_eq!(fill, Some(theme.forecast_zone_fill));
        let st = stroke.unwrap();
        assert_eq!(st.color, theme.grid_color);
        assert_eq!(st.width, pt(0.5));
        assert_eq!(st.style, StrokeStyle::Solid);
    }

    // Group cards are separated by wider group_gap (4pt) + 0.5pt inset border = ~4.5pt between card rects.
    let g0 = Aabb::from_rect(group_cards[0].0);
    let g1 = Aabb::from_rect(group_cards[1].0);
    assert!(!g0.overlaps(g1));
    // Group 0 (Tech, 50% of 1000) takes the left half, group 1 (Finance, 30%) right-top.
    let gap_between_g0_g1 = g1.left - g0.right;
    assert!(
        (4.0..=4.6).contains(&gap_between_g0_g1),
        "expected ~4.5pt between stroked card rects (4pt group_gap + 2*0.25pt border inset), got {gap_between_g0_g1}"
    );

    // Child tiles inherit group color except dual-encoded "AI" override; group 2 ("Ops") gets theme.series[2].
    let tile_fills: Vec<Rgba> = rects
        .iter()
        .filter(|(_, _, _, stroke)| stroke.is_none())
        .map(|&(_, _, fill, _)| fill.unwrap())
        .collect();
    assert_eq!(tile_fills.len(), 10);
    assert_eq!(tile_fills.iter().filter(|&&c| c == tech_color).count(), 3);
    assert_eq!(
        tile_fills.iter().filter(|&&c| c == dual_override).count(),
        1
    );
    assert_eq!(tile_fills.iter().filter(|&&c| c == fin_color).count(), 3);
    assert_eq!(
        tile_fills.iter().filter(|&&c| c == theme.series[2]).count(),
        3
    );

    // Paint order: all 13 rects precede group headers (weight 600), which precede tile labels (weight 500/400).
    let texts = collect_texts(&out.scene.primitives);
    let first_text_pos = ChartPrimitive::iter_leaves(&out.scene.primitives)
        .position(|p| matches!(p, ChartPrimitive::Text(_)))
        .unwrap();
    assert_eq!(first_text_pos, 13);

    // First 3 texts are group headers with grand-total percentages (50%, 30%, 20%).
    let hdr_texts: Vec<&str> = texts[..3].iter().map(|t| t.content.as_str()).collect();
    assert_eq!(hdr_texts, vec!["Tech 50%", "Finance 30%", "Ops 20%"]);
    for hdr in &texts[..3] {
        assert_eq!(hdr.weight, 600);
        assert!(hdr.tnum);
        assert_eq!(hdr.size, theme.typography.regular.tick_size);
    }

    // Child tile labels report grand-total percentages (e.g., Cloud = $250M (25%), NOT 50%!).
    let tile_contents: Vec<&str> = texts[3..].iter().map(|t| t.content.as_str()).collect();
    assert!(
        tile_contents.contains(&"$250M (25%)"),
        "expected Cloud grand-total metric `$250M (25%)`, got {tile_contents:?}"
    );
    assert!(
        tile_contents.contains(&"$150M (15%)"),
        "expected AI grand-total metric `$150M (15%)`, got {tile_contents:?}"
    );
    assert!(
        tile_contents.contains(&"$160M (16%)"),
        "expected Payments grand-total metric `$160M (16%)`, got {tile_contents:?}"
    );
    assert!(
        tile_contents.contains(&"$110M (11%)"),
        "expected Supply grand-total metric `$110M (11%)`, got {tile_contents:?}"
    );
}

#[test]
fn scenario_3_sort_descending_vs_none_tie_breaking_and_declaration_color_stability() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.series = vec![
        rgb(10, 20, 30),
        rgb(40, 50, 60),
        rgb(70, 80, 90),
        rgb(100, 110, 120),
        rgb(130, 140, 150),
    ];
    let vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();

    // Unsorted with equal-value tie at decl_idx 2 ("TieA") and decl_idx 3 ("TieB").
    let items = vec![
        item("Small", 10.0), // decl 0 -> series[0]
        item("Huge", 50.0),  // decl 1 -> series[1]
        item("TieA", 30.0),  // decl 2 -> series[2]
        item("TieB", 30.0),  // decl 3 -> series[3]
        item("Mid", 20.0),   // decl 4 -> series[4]
    ];

    let mut desc_spec = sample_treemap(items.clone());
    desc_spec.sort = TreemapSort::Descending;
    desc_spec.legend_loc = Some(TreemapLegendLoc::Top);

    let mut none_spec = sample_treemap(items);
    none_spec.sort = TreemapSort::None;
    none_spec.legend_loc = Some(TreemapLegendLoc::Top);

    let desc_out = render_treemap(&desc_spec, vp, &theme, &shaper).unwrap();
    let none_out = render_treemap(&none_spec, vp, &theme, &shaper).unwrap();
    assert!(desc_out.diagnostics.is_empty());
    assert!(none_out.diagnostics.is_empty());

    // First 5 rects are tiles in spatial layout order; last 5 rects are legend swatches in declaration order.
    let desc_rects = collect_rects(&desc_out.scene.primitives);
    let none_rects = collect_rects(&none_out.scene.primitives);
    assert_eq!(desc_rects.len(), 10);
    assert_eq!(none_rects.len(), 10);

    // Descending spatial order: Huge (decl 1), TieA (decl 2), TieB (decl 3), Mid (decl 4), Small (decl 0).
    let desc_tile_colors: Vec<Rgba> = desc_rects[..5].iter().map(|r| r.2.unwrap()).collect();
    assert_eq!(
        desc_tile_colors,
        vec![
            theme.series[1],
            theme.series[2],
            theme.series[3],
            theme.series[4],
            theme.series[0],
        ]
    );

    // Sort::None spatial order: strict declaration order [0, 1, 2, 3, 4].
    let none_tile_colors: Vec<Rgba> = none_rects[..5].iter().map(|r| r.2.unwrap()).collect();
    assert_eq!(none_tile_colors, theme.series);

    // Legend swatches & labels remain strictly declaration order in BOTH modes.
    let desc_legend_colors: Vec<Rgba> = desc_rects[5..].iter().map(|r| r.2.unwrap()).collect();
    let none_legend_colors: Vec<Rgba> = none_rects[5..].iter().map(|r| r.2.unwrap()).collect();
    assert_eq!(desc_legend_colors, theme.series);
    assert_eq!(none_legend_colors, theme.series);

    let desc_texts = collect_texts(&desc_out.scene.primitives);
    let none_texts = collect_texts(&none_out.scene.primitives);
    let desc_legend_labels: Vec<&str> = desc_texts[desc_texts.len() - 5..]
        .iter()
        .map(|t| t.content.as_str())
        .collect();
    let none_legend_labels: Vec<&str> = none_texts[none_texts.len() - 5..]
        .iter()
        .map(|t| t.content.as_str())
        .collect();
    assert_eq!(
        desc_legend_labels,
        vec!["Small", "Huge", "TieA", "TieB", "Mid"]
    );
    assert_eq!(none_legend_labels, desc_legend_labels);
}

#[test]
fn scenario_4_progressive_fit_fallback_wcag_contrast_group_header_and_border_omission() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);

    // Construct tiles deliberately triggering all 4 tiers in `sort: None`:
    // On 320x110 (plotBox ~312x102):
    // - "Alpha" (600): large -> stacked 2-line ("Alpha" + "60%")
    // - "Beta" (260), "G" (75), "TinyTile" (5):
    //   Let's also check explicit wide-short, narrow, and tiny geometries cleanly.
    for (name, theme) in [("light", sample_theme()), ("dark", dark_theme())] {
        let mut themed = theme.clone();
        themed.series = vec![
            rgb(250, 204, 21), // bright yellow (dark ink contrasts best)
            rgb(30, 58, 138),  // deep navy (light ink contrasts best)
            rgb(56, 189, 248), // bright sky
            rgb(153, 27, 27),  // deep crimson
        ];

        // 1. Wide short viewport (320 x 72 -> compact, plotBox ~312 x 64):
        //    - Large ("Core", 700): tall enough (~64pt) -> 2-line stacked ("Core" + "70%")
        //    - Medium-short ("Mid", 220) + ("Short", 55) + ("Micro", 25): exercises inline, name-only, and silent omit.
        let spec = TreemapInput {
            items: vec![
                item("Core", 700.0),
                item("Mid", 120.0),
                item("WideShort", 90.0),
                item("X", 85.0),
                item("VanishTinyLabel", 5.0),
            ],
            sort: TreemapSort::Descending,
            value_fmt: None,
            percent_fmt: None,
            tile_labels: TreemapLabelMode::NameAndPercent,
            legend_loc: None,
            legend_ncol: None,
        };
        let vp = ChartViewport::new(pt(360.0), pt(84.0)).unwrap();
        let out = render_treemap(&spec, vp, &themed, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "[{name}] tiny omitted tile must NOT emit CHART_LABEL_COLLISION: {:?}",
            out.diagnostics
        );

        let rects = collect_rects(&out.scene.primitives);
        let texts = collect_texts(&out.scene.primitives);
        // "Core" (largest, ~70% of 352x76) fits 2-line stacked.
        assert!(
            texts
                .iter()
                .any(|t| t.content == "Core" && !t.tnum && t.weight == 500)
        );
        assert!(
            texts
                .iter()
                .any(|t| t.content == "70%" && t.tnum && t.weight == 400)
        );
        // "VanishTinyLabel" (0.5%) is silently omitted.
        assert!(!texts.iter().any(|t| t.content.contains("VanishTinyLabel")));
        let stats = out.scene.treemap.unwrap();
        assert!(stats.tile_labels().unwrap().fitted() < 5);

        // Verify every emitted tile text stays strictly inside its tile rect AND selects exact WCAG contrast ink.
        for txt in &texts {
            assert_eq!(txt.anchor, ChartTextAnchor::Start);
            assert_eq!(txt.baseline, ChartTextBaseline::CapCenter);
            let txt_aabb =
                Aabb::from_rect(measure_chart_text_aabb(&shaper, &themed.font_families, txt));
            let host = rects
                .iter()
                .find(|&&(r, _, _, _)| !txt_aabb.exceeds(Aabb::from_rect(r)))
                .unwrap_or_else(|| {
                    panic!(
                        "[{name}] text {:?} not strictly inside any tile rect",
                        txt.content
                    )
                });
            let expected_ink = choose_contrasting_color(
                host.2.unwrap(),
                themed.marker_halo_color,
                themed.label_color,
                themed.marker_halo_color,
            );
            assert_eq!(
                txt.color, expected_ink,
                "[{name}] text {:?} ink mismatch against tile fill {:?}",
                txt.content, host.2
            );
        }
    }

    // Explicit tier isolation test:
    // (a) Single-line inline fallback (wide enough for "Alpha 100%", too short for 2 stacked lines: height ~16pt)
    let mut short_theme = sample_theme();
    short_theme.min_plot_size.height = pt(10.0);
    let inline_vp = ChartViewport::new(pt(240.0), pt(24.0)).unwrap(); // compact, plotBox ~232x16
    let inline_spec = sample_treemap(vec![item("Alpha", 100.0)]);
    let inline_out = render_treemap(&inline_spec, inline_vp, &short_theme, &shaper).unwrap();
    let inline_texts = collect_texts(&inline_out.scene.primitives);
    assert_eq!(inline_texts.len(), 1);
    assert_eq!(inline_texts[0].content, "Alpha 100%");
    assert!(inline_texts[0].tnum);
    assert_eq!(inline_texts[0].weight, 500);

    // (b) Single-line name-only fallback (narrow enough that "Alpha 100%" overflows width, "Alpha" fits; too short for 2 lines)
    let mut narrow_theme = sample_theme();
    narrow_theme.min_plot_size.width = pt(20.0);
    narrow_theme.min_plot_size.height = pt(10.0);
    let name_vp = ChartViewport::new(pt(40.0), pt(24.0)).unwrap(); // compact, plotBox ~32x16
    let name_out = render_treemap(&inline_spec, name_vp, &narrow_theme, &shaper).unwrap();
    let name_texts = collect_texts(&name_out.scene.primitives);
    assert_eq!(name_texts.len(), 1);
    assert_eq!(name_texts[0].content, "Alpha");
    assert!(!name_texts[0].tnum);
    assert_eq!(name_texts[0].weight, 500);

    // (c) `groupedTreemap`:
    //     - large group fits full `"{label} {pct}"` header
    //     - medium group falls back from `"{label} {pct}"` to name-only `"{label}"`
    //     - small narrow group omits header cleanly to preserve child tile space
    //     - sliver group (`h < 2pt`) omits ONLY the 0.5pt border stroke and emits fill-only card rect
    let gtm_spec = GroupedTreemapInput {
        tiling: crate::spec::TreemapTiling::Squarified,
        tile_percent_base: crate::spec::TreemapPercentBase::Total,
        show_group_totals: false,
        groups: vec![
            group("Primary", vec![item("P1", 860.0)]),
            group("Growth", vec![item("G1", 120.0)]), // ~38pt wide: "Growth 12%" overflows width, "Growth" fits!
            group("NarrowGroupName", vec![item("M1", 19.9)]), // header cannot fit -> omitted cleanly
            group("Sliver", vec![item("S1", 0.1)]), // h < 2pt -> fill-only un-inset card rect
        ],
        sort: TreemapSort::Descending,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        group_labels: TreemapLabelMode::NameAndPercent,
        legend_loc: None,
        legend_ncol: None,
    };
    let gtm_vp = ChartViewport::new(pt(320.0), pt(180.0)).unwrap();
    let theme = sample_theme();
    let gtm_out = render_grouped_treemap(&gtm_spec, gtm_vp, &theme, &shaper).unwrap();
    assert!(gtm_out.diagnostics.is_empty(), "{:?}", gtm_out.diagnostics);
    let gtm_stats = gtm_out.scene.treemap.unwrap();
    assert_eq!(gtm_stats.groups(), Some(4));
    assert_eq!(gtm_stats.groups_drawn(), Some(4));
    assert_eq!(gtm_stats.tiles(), 4);
    assert_eq!(gtm_stats.group_labels().unwrap().fitted(), 2);
    assert_eq!(gtm_stats.group_labels().unwrap().full(), 1);
    assert_eq!(gtm_stats.group_labels().unwrap().name_only(), 1);
    assert_eq!(gtm_stats.group_labels().unwrap().omitted_total(), 2);
    let hdr_texts: Vec<(&str, bool)> = collect_texts(&gtm_out.scene.primitives)
        .into_iter()
        .filter(|t| t.weight == 600)
        .map(|t| (t.content.as_str(), t.tnum))
        .collect();
    assert_eq!(hdr_texts, vec![("Primary 86%", true), ("Growth", false)]);

    // Check that the sliver group card (`fill == forecast_zone_fill`) has `stroke == None` when w < 2pt || h < 2pt.
    let card_rects: Vec<(Rect, Option<ChartStroke>)> = collect_rects(&gtm_out.scene.primitives)
        .into_iter()
        .filter(|(_, _, fill, _)| *fill == Some(theme.forecast_zone_fill))
        .map(|(r, _, _, st)| (r, st))
        .collect();
    assert_eq!(card_rects.len(), 4);
    let tiny_card = card_rects
        .iter()
        .find(|(r, _)| f64::from(r.width().get()) < 2.0 || f64::from(r.height().get()) < 2.0)
        .expect("expected sliver group card with w < 2pt or h < 2pt");
    assert!(
        tiny_card.1.is_none(),
        "group card with w < 2pt || h < 2pt must omit 0.5pt border stroke and emit fill-only rect"
    );

    // Check group header ink uses WCAG contrast over forecast_zone_fill on dark theme too.
    let dark = dark_theme();
    let dark_gtm = render_grouped_treemap(&gtm_spec, gtm_vp, &dark, &shaper).unwrap();
    let dark_hdr = collect_texts(&dark_gtm.scene.primitives)
        .into_iter()
        .find(|t| t.weight == 600)
        .expect("expected dark group header");
    let expected_dark_hdr_ink = choose_contrasting_color(
        dark.forecast_zone_fill,
        dark.marker_halo_color,
        dark.label_color,
        dark.marker_halo_color,
    );
    assert_eq!(dark_hdr.color, expected_dark_hdr_ink);
}

#[test]
fn scenario_5_single_item_extreme_f64_scales_high_ratios_and_direct_validation() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 1. Single-item flat treemap fills exact plotBox with zero gutters and "100%".
    let single = sample_treemap(vec![item("Solo", 42.0)]);
    let single_out = render_treemap(&single, vp, &theme, &shaper).unwrap();
    assert!(single_out.diagnostics.is_empty());
    let single_rects = collect_rects(&single_out.scene.primitives);
    assert_eq!(single_rects.len(), 1);
    assert_eq!(single_rects[0].0, single_out.scene.plot_box);
    let single_texts = collect_texts(&single_out.scene.primitives);
    assert!(single_texts.iter().any(|t| t.content == "Solo"));
    assert!(single_texts.iter().any(|t| t.content == "100%"));
    let single_stats = single_out
        .scene
        .treemap
        .expect("expected single treemap stats");
    assert_eq!(single_stats.groups(), None);
    assert_eq!(single_stats.groups_drawn(), None);
    assert_eq!(single_stats.tiles(), 1);
    assert_eq!(single_stats.tiles_drawn(), 1);
    assert_eq!(single_stats.group_labels(), None);
    assert_eq!(
        single_stats
            .tile_labels()
            .map(|b| (b.full(), b.name_only(), b.omitted_total())),
        Some((1, 0, 0))
    );
    assert_eq!(
        single_stats.min_tile_dim(),
        Some(
            single_out
                .scene
                .plot_box
                .width()
                .min(single_out.scene.plot_box.height())
        )
    );

    // 2. Single-group 1-item groupedTreemap fills exact plotBox (inset 0.25pt for border) and "100%".
    let single_g = sample_grouped_treemap(vec![group("OnlyGroup", vec![item("OnlyItem", 99.0)])]);
    let single_g_out = render_grouped_treemap(&single_g, vp, &theme, &shaper).unwrap();
    assert!(single_g_out.diagnostics.is_empty());
    let single_g_stats = single_g_out
        .scene
        .treemap
        .expect("expected single grouped treemap stats");
    assert_eq!(single_g_stats.groups(), Some(1));
    assert_eq!(single_g_stats.groups_drawn(), Some(1));
    assert_eq!(single_g_stats.tiles(), 1);
    assert_eq!(single_g_stats.tiles_drawn(), 1);
    assert_eq!(
        single_g_stats
            .group_labels()
            .map(|b| (b.full(), b.name_only(), b.omitted_total())),
        Some((1, 0, 0))
    );
    assert_eq!(
        single_g_stats
            .tile_labels()
            .map(|b| (b.full(), b.name_only(), b.omitted_total())),
        Some((1, 0, 0))
    );
    assert!(single_g_stats.min_tile_dim().is_some_and(Pt::is_positive));
    let sg_texts = collect_texts(&single_g_out.scene.primitives);
    assert!(
        sg_texts
            .iter()
            .any(|t| t.content == "OnlyGroup" && t.weight == 600)
    );
    assert!(sg_texts.iter().any(|t| t.content == "OnlyItem"));
    assert!(sg_texts.iter().any(|t| t.content == "100%"));

    // 3. Extreme f64 scale `[1e200, 1e200]` -> clean 50/50 split without R^2 overflow.
    let big_pair = sample_treemap(vec![item("A", 1e200), item("B", 1e200)]);
    let big_out = render_treemap(&big_pair, vp, &theme, &shaper).unwrap();
    assert!(big_out.diagnostics.is_empty());
    let big_rects = collect_rects(&big_out.scene.primitives);
    assert_eq!(big_rects.len(), 2);
    assert!((rect_area(big_rects[0].0) - rect_area(big_rects[1].0)).abs() < 1.0);

    // 4. Extreme f64 near f64::MAX `[f64::MAX, 0.99e292, 0.99e292]` -> finite left-to-right sum,
    //    no suffix-sum overflow, no panic, all emitted rects inside plotBox.
    let near_max = sample_treemap(vec![
        item("Giant", f64::MAX),
        item("Dust1", 0.99e292),
        item("Dust2", 0.99e292),
    ]);
    let near_max_out = render_treemap(&near_max, vp, &theme, &shaper).unwrap();
    assert!(near_max_out.diagnostics.is_empty());
    assert_eq!(near_max_out.scene.treemap.unwrap().tiles(), 3);
    let near_max_rects = collect_rects(&near_max_out.scene.primitives);
    assert!(!near_max_rects.is_empty());
    let pb_aabb = Aabb::from_rect(near_max_out.scene.plot_box);
    for (r, _, _, _) in &near_max_rects {
        assert!(!Aabb::from_rect(*r).exceeds(pb_aabb));
    }

    // 5. High ratio `[1e6, 1.0]` -> tiny visible tile emitted strictly inside plotBox without overlap.
    let ratio_1e6 = sample_treemap(vec![item("Big", 1e6), item("Small", 1.0)]);
    let r6_out = render_treemap(&ratio_1e6, vp, &theme, &shaper).unwrap();
    assert!(r6_out.diagnostics.is_empty());
    let r6_rects = collect_rects(&r6_out.scene.primitives);
    assert_eq!(
        r6_rects.len(),
        2,
        "1e6:1 ratio on 408pt width should remain visible (~0.0004pt > f32 ULP)"
    );
    let a0 = Aabb::from_rect(r6_rects[0].0);
    let a1 = Aabb::from_rect(r6_rects[1].0);
    assert!(!a0.overlaps(a1));
    assert!(!a0.exceeds(Aabb::from_rect(r6_out.scene.plot_box)));
    assert!(!a1.exceeds(Aabb::from_rect(r6_out.scene.plot_box)));

    // 6. Extreme ratio `[1e10, 1.0]` -> sub-f32 tile omits primitive cleanly while keeping tiles == 2.
    let ratio_1e10 = sample_treemap(vec![item("Dominant", 1e10), item("SubF32", 1.0)]);
    let r10_out = render_treemap(&ratio_1e10, vp, &theme, &shaper).unwrap();
    assert!(r10_out.diagnostics.is_empty());
    let r10_rects = collect_rects(&r10_out.scene.primitives);
    assert_eq!(
        r10_rects.len(),
        1,
        "sub-f32 tile must omit primitive cleanly"
    );
    assert_eq!(r10_out.scene.treemap.unwrap().tiles(), 2);

    // 7. Grouped extreme ratio `[1e10, 1.0]` -> sub-f32 group omits cleanly while preserving stats.
    let g_ratio_1e10 = sample_grouped_treemap(vec![
        group("Main", vec![item("M1", 1e10)]),
        group("SubF32Group", vec![item("G1", 1.0)]),
    ]);
    let gr10_out = render_grouped_treemap(&g_ratio_1e10, vp, &theme, &shaper).unwrap();
    assert!(gr10_out.diagnostics.is_empty());
    let gr10_stats = gr10_out.scene.treemap.as_ref().unwrap();
    assert_eq!(gr10_stats.groups(), Some(2));
    assert_eq!(gr10_stats.tiles(), 2);
    // Only 1 group card + 1 child tile emitted.
    assert_eq!(collect_rects(&gr10_out.scene.primitives).len(), 2);

    // 7b. Leading subnormal-share item under `sort: None` must not collapse subsequent normal items
    //     into one extreme strip via `f64::INFINITY <= f64::INFINITY`.
    let mut subnormal_items = vec![item("Dust", 1e-310)];
    for i in 1..=10 {
        subnormal_items.push(item(&format!("Item {i}"), 100.0));
    }
    let subnormal_none = TreemapInput {
        items: subnormal_items,
        sort: TreemapSort::None,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::None,
        legend_loc: None,
        legend_ncol: None,
    };
    let sub_vp = ChartViewport::new(pt(412.0), pt(252.0)).unwrap();
    let sub_out = render_treemap(&subnormal_none, sub_vp, &theme, &shaper).unwrap();
    assert!(sub_out.diagnostics.is_empty());
    assert_eq!(sub_out.scene.treemap.unwrap().tiles(), 11);
    let sub_rects = collect_rects(&sub_out.scene.primitives);
    assert_eq!(sub_rects.len(), 10);
    let max_aspect = sub_rects
        .iter()
        .map(|&(r, _, _, _)| {
            let w = f64::from(r.width().get());
            let h = f64::from(r.height().get());
            (w / h).max(h / w)
        })
        .fold(0.0_f64, f64::max);
    assert!(
        max_aspect < 2.5,
        "leading subnormal share under sort:None must not collapse remaining tiles into one strip (got max_aspect={max_aspect:.2})"
    );

    // 8. Direct renderer fail-fast validation parity.
    for bad in [
        sample_treemap(vec![]),
        sample_treemap(vec![item("   ", 10.0)]),
        sample_treemap(vec![item("Bad\rLine", 10.0)]),
        sample_treemap(vec![item("Bad\n\nLine", 10.0)]),
        sample_treemap(vec![item("Zero", 0.0)]),
        sample_treemap(vec![item("Neg", -5.0)]),
        sample_treemap(vec![item("NaN", f64::NAN)]),
        sample_treemap(vec![item("A", f64::MAX), item("B", f64::MAX)]),
        sample_treemap(vec![item("A", 1e308), item("B", 1e-300)]),
    ] {
        assert!(matches!(
            render_treemap(&bad, vp, &theme, &shaper),
            Err(ChartError::InvalidInput { .. })
        ));
    }
    for bad_g in [
        sample_grouped_treemap(vec![]),
        sample_grouped_treemap(vec![group("Empty", vec![])]),
        sample_grouped_treemap(vec![group("Bad\nG", vec![item("A", 1.0)])]),
        sample_grouped_treemap(vec![group("G", vec![item("A", 0.0)])]),
        sample_grouped_treemap(vec![
            group("G1", vec![item("A", f64::MAX)]),
            group("G2", vec![item("B", f64::MAX)]),
        ]),
        sample_grouped_treemap(vec![
            group("G1", vec![item("A", 1e308)]),
            group("G2", vec![item("B", 1e-300)]),
        ]),
    ] {
        assert!(matches!(
            render_grouped_treemap(&bad_g, vp, &theme, &shaper),
            Err(ChartError::InvalidInput { .. })
        ));
    }
}

#[test]
fn scenario_6_external_legend_positions_ncol_collision_and_too_small() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // 1. Top / Bottom / Right legends reserve exact margins on treemap & groupedTreemap.
    let base = sample_treemap(vec![
        item("Equities", 50.0),
        item("Bonds", 30.0),
        item("Cash", 20.0),
    ]);
    let none_out = render_treemap(&base, vp, &theme, &shaper).unwrap();
    for loc in [
        TreemapLegendLoc::Top,
        TreemapLegendLoc::Bottom,
        TreemapLegendLoc::Right,
    ] {
        let mut with_leg = base.clone();
        with_leg.legend_loc = Some(loc);
        with_leg.legend_ncol = NonZeroUsize::new(2);
        let out = render_treemap(&with_leg, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "loc {loc:?}: {:?}",
            out.diagnostics
        );
        match loc {
            TreemapLegendLoc::Top => {
                assert!(out.scene.plot_box.y() > none_out.scene.plot_box.y());
                assert!(out.scene.plot_box.height() < none_out.scene.plot_box.height());
            }
            TreemapLegendLoc::Bottom => {
                assert_eq!(out.scene.plot_box.y(), none_out.scene.plot_box.y());
                assert!(out.scene.plot_box.height() < none_out.scene.plot_box.height());
            }
            TreemapLegendLoc::Right => {
                assert!(out.scene.plot_box.width() < none_out.scene.plot_box.width());
                assert_eq!(
                    out.scene.plot_box.height(),
                    none_out.scene.plot_box.height()
                );
            }
            TreemapLegendLoc::None => unreachable!(),
        }
        // 3 tiles + 3 legend swatches = 6 rects.
        assert_eq!(collect_rects(&out.scene.primitives).len(), 6);
    }

    // Grouped treemap legend uses group swatches (2 groups, 4 items -> 2 cards + 4 tiles + 2 legend swatches = 8 rects).
    let mut g_leg = sample_grouped_treemap(vec![
        group("Growth", vec![item("A", 60.0), item("B", 40.0)]),
        group("Value", vec![item("C", 50.0), item("D", 50.0)]),
    ]);
    g_leg.legend_loc = Some(TreemapLegendLoc::Right);
    let g_leg_out = render_grouped_treemap(&g_leg, vp, &theme, &shaper).unwrap();
    assert!(g_leg_out.diagnostics.is_empty());
    assert_eq!(collect_rects(&g_leg_out.scene.primitives).len(), 8);

    // 2. Overflowing top/bottom legend emits CHART_LABEL_COLLISION.
    let mut wide_leg = sample_treemap(vec![
        item(
            "AnExtraordinarilyLongLegendEntryThatExceedsNarrowViewportWidth",
            60.0,
        ),
        item("Other", 40.0),
    ]);
    wide_leg.legend_loc = Some(TreemapLegendLoc::Top);
    let narrow_vp = ChartViewport::new(pt(140.0), pt(160.0)).unwrap();
    let col_out = render_treemap(&wide_leg, narrow_vp, &theme, &shaper).unwrap();
    assert!(
        col_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error),
        "expected CHART_LABEL_COLLISION for overflowing top legend, got {:?}",
        col_out.diagnostics
    );

    // 3. Too-tall right legend emits CHART_TOO_SMALL with empty primitives & treemap == None.
    let many_items: Vec<TreemapItemInput> = (1..=14)
        .map(|i| item(&format!("Segment {i}"), 10.0))
        .collect();
    let mut tall_leg = sample_treemap(many_items);
    tall_leg.legend_loc = Some(TreemapLegendLoc::Right);
    let short_vp = ChartViewport::new(pt(360.0), pt(90.0)).unwrap();
    let tall_out = render_treemap(&tall_leg, short_vp, &theme, &shaper).unwrap();
    assert_eq!(tall_out.diagnostics.len(), 1);
    assert_eq!(tall_out.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert!(tall_out.scene.primitives.is_empty());
    assert_eq!(tall_out.scene.treemap, None);

    // 4. Tiny viewport below minPlotSize emits CHART_TOO_SMALL with empty primitives & treemap == None.
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();
    let tiny_out = render_treemap(&base, tiny_vp, &theme, &shaper).unwrap();
    assert_eq!(tiny_out.diagnostics.len(), 1);
    assert_eq!(tiny_out.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert!(tiny_out.scene.primitives.is_empty());
    assert_eq!(tiny_out.scene.treemap, None);
}

#[test]
fn scenario_7_missing_glyph_premeasurement_parity_and_none_mode_silence() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let readable_vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();
    let tiny_vp = ChartViewport::new(pt(50.0), pt(35.0)).unwrap();

    // Unmapped glyphs in:
    // - tiny omitted tile ("\u{6D4B}")
    // - omitted tiny group header ("\u{4E2D}")
    // - visible legend entry (same group label "\u{4E2D}" plus primary group "\u{6587}")
    let spec = GroupedTreemapInput {
        tiling: crate::spec::TreemapTiling::Squarified,
        tile_percent_base: crate::spec::TreemapPercentBase::Total,
        show_group_totals: false,
        groups: vec![
            group("Core \u{6587}", vec![item("Main", 1_000_000.0)]),
            group("Mini \u{4E2D}", vec![item("Tiny \u{6D4B}", 1.0)]),
        ],
        sort: TreemapSort::Descending,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        group_labels: TreemapLabelMode::Name,
        legend_loc: Some(TreemapLegendLoc::Top),
        legend_ncol: None,
    };

    let readable = render_grouped_treemap(&spec, readable_vp, &theme, &shaper).unwrap();
    let too_small = render_grouped_treemap(&spec, tiny_vp, &theme, &shaper).unwrap();

    let readable_mg = readable
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("readable must report MISSING_GLYPH including omitted tiny tile/group");
    let too_small_mg = too_small
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("CHART_TOO_SMALL must report identical MISSING_GLYPH");
    assert!(
        too_small
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert_eq!(readable_mg.message, too_small_mg.message);
    assert!(readable_mg.message.contains("U+6587"));
    assert!(readable_mg.message.contains("U+4E2D"));
    assert!(readable_mg.message.contains("U+6D4B"));

    // Disabled ("none") modes measure ZERO strings and emit ZERO MISSING_GLYPH diagnostics.
    let mut silent_spec = spec;
    silent_spec.tile_labels = TreemapLabelMode::None;
    silent_spec.group_labels = TreemapLabelMode::None;
    silent_spec.legend_loc = Some(TreemapLegendLoc::None);

    let recorder = RecordingMeasurer::new(&shaper);
    let silent_out = render_grouped_treemap(&silent_spec, readable_vp, &theme, &recorder).unwrap();
    assert!(
        silent_out.diagnostics.is_empty(),
        "{:?}",
        silent_out.diagnostics
    );
    assert!(
        recorder.queries.borrow().is_empty(),
        "disabled none modes must measure zero strings, got {:?}",
        recorder.queries.borrow()
    );
    let silent_stats = silent_out
        .scene
        .treemap
        .expect("expected silent treemap stats");
    assert_eq!(silent_stats.groups(), Some(2));
    assert_eq!(silent_stats.groups_drawn(), Some(2));
    assert_eq!(silent_stats.tiles(), 2);
    assert_eq!(silent_stats.tiles_drawn(), 2);
    assert_eq!(silent_stats.group_labels(), None);
    assert_eq!(silent_stats.tile_labels(), None);
    assert!(silent_stats.min_tile_dim().is_some_and(Pt::is_positive));
}

#[test]
fn telemetry_treemap_tiers_omitted_sorting_vanished_tiles_and_legend_culprits() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. Progressive tiers + TreemapLabelMode::Name counts strictly as `full` (never `name_only`).
    let mut name_mode_spec = sample_treemap(vec![
        item("Alpha", 60.0),
        item("Beta", 30.0),
        item("Gamma", 10.0),
    ]);
    name_mode_spec.tile_labels = TreemapLabelMode::Name;
    name_mode_spec.legend_loc = Some(TreemapLegendLoc::Bottom);
    let name_out = render_treemap(
        &name_mode_spec,
        ChartViewport::new(pt(360.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(name_out.diagnostics.is_empty());
    assert_eq!(
        name_out.scene.legend,
        Some(ChartLegendStats::External {
            loc: ChartExternalLegendLoc::Bottom,
            rows: NonZeroUsize::new(1).unwrap(),
        })
    );
    let name_stats: ChartTreemapStats = name_out.scene.treemap.unwrap();
    let name_bd = name_stats.tile_labels().unwrap();
    assert_eq!(name_bd.full(), 3);
    assert_eq!(name_bd.name_only(), 0);
    assert_eq!(name_bd.omitted_total(), 0);

    // 2. Omitted sorting by descending share with ascending declaration tie-break and cap at 3.
    let omitted_spec = TreemapInput {
        items: vec![
            item("Dominant", 980.0),
            item("Omit Tie First Long Name", 3.0),
            item("Omit Biggest Long Name", 6.0),
            item("Omit Tie Second Long Name", 3.0),
            item("Omit Smallest Long Name", 2.0),
            item("Omit Medium Long Name", 4.0),
        ],
        sort: TreemapSort::Descending,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        legend_loc: None,
        legend_ncol: None,
    };
    let omitted_out = render_treemap(
        &omitted_spec,
        ChartViewport::new(pt(300.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let om_bd = omitted_out
        .scene
        .treemap
        .unwrap()
        .tile_labels()
        .unwrap()
        .clone();
    assert_eq!(
        om_bd.omitted_total(),
        5,
        "expected all 5 small tiles omitted: {om_bd:?}"
    );
    let top: &[ChartTreemapOmittedLabel] = om_bd.top_omitted();
    assert_eq!(top.len(), 3);
    assert_eq!(top[0].label(), "Omit Biggest Long Name");
    assert_eq!(top[1].label(), "Omit Medium Long Name");
    assert_eq!(
        top[2].label(),
        "Omit Tie First Long Name",
        "equal-share tie must break by ascending declaration order"
    );

    // 3. Extreme-skew vanished tile (`quantize_rect_inward == None`) -> `tiles_drawn < tiles` and counted omitted.
    let vanished_spec = sample_treemap(vec![item("Giant", 1e12), item("Tiny", 1.0)]);
    let vanished_out = render_treemap(
        &vanished_spec,
        ChartViewport::new(pt(360.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(vanished_out.diagnostics.is_empty());
    let v_stats = vanished_out.scene.treemap.unwrap();
    assert_eq!(v_stats.tiles(), 2);
    assert_eq!(v_stats.tiles_drawn(), 1);
    let v_bd = v_stats.tile_labels().unwrap();
    assert_eq!(v_bd.fitted(), 1);
    assert_eq!(v_bd.omitted_total(), 1);
    assert_eq!(v_bd.top_omitted()[0].label(), "Tiny");
    assert!(v_bd.top_omitted()[0].share() < 1e-4);

    // 4. Extreme-skew vanished group on groupedTreemap counts both vanished group and its tiles as omitted.
    let vanished_group_spec = GroupedTreemapInput {
        tiling: crate::spec::TreemapTiling::Squarified,
        tile_percent_base: crate::spec::TreemapPercentBase::Total,
        show_group_totals: false,
        groups: vec![
            group("Huge Group", vec![item("Core A", 1e12)]),
            group(
                "Vanished Group",
                vec![item("Lost X", 0.5), item("Lost Y", 0.5)],
            ),
        ],
        sort: TreemapSort::Descending,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        group_labels: TreemapLabelMode::NameAndPercent,
        legend_loc: None,
        legend_ncol: None,
    };
    let vg_out = render_grouped_treemap(
        &vanished_group_spec,
        ChartViewport::new(pt(360.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let vg_stats = vg_out.scene.treemap.unwrap();
    assert_eq!(vg_stats.groups(), Some(2));
    assert_eq!(vg_stats.groups_drawn(), Some(1));
    assert_eq!(vg_stats.tiles(), 3);
    assert_eq!(vg_stats.tiles_drawn(), 1);
    assert_eq!(vg_stats.group_labels().unwrap().omitted_total(), 1);
    assert_eq!(
        vg_stats.group_labels().unwrap().top_omitted()[0].label(),
        "Vanished Group"
    );
    assert_eq!(vg_stats.tile_labels().unwrap().omitted_total(), 2);

    // 5. Overflowing external legend entries report named culprit labels.
    let mut oob_leg = sample_treemap(vec![
        item("Extremely Long Overflowing Legend Entry Alpha", 50.0),
        item("Extremely Long Overflowing Legend Entry Beta", 50.0),
    ]);
    oob_leg.legend_loc = Some(TreemapLegendLoc::Bottom);
    oob_leg.legend_ncol = Some(NonZeroUsize::new(1).unwrap());
    let oob_out = render_treemap(
        &oob_leg,
        ChartViewport::new(pt(140.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let leg_diag = oob_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION for overflowing treemap legend");
    assert!(
        leg_diag
            .message
            .contains("2 legend entries outside chart bounds [")
            && leg_diag.message.contains("\"Extremely Long Overflowi...\""),
        "expected named legend culprits, got: {}",
        leg_diag.message
    );
}

#[test]
fn wrapped_tile_labels_scenario_1_tall_narrow_name_and_split_metric() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    // Regular density (468 >= 300, 202 >= 190): plotBox = 456x190pt.
    // "Freight Rail" gets ~47.1x190pt (inner_w ~39.1pt):
    // - "Freight Rail" (44.61pt) > 39.1pt -> wraps to "Freight" (28.67pt) + "Rail" (14.26pt)
    // - "$20.5B" (28.04pt) fits on 1 line
    // - "$20.5B (10.5%)" (~56pt) > 39.1pt -> splits to "$20.5B" (28.04pt) + "(10.5%)" (~26pt)
    let vp = ChartViewport::new(pt(468.0), pt(202.0)).unwrap();

    // 1a. Wrapped name + 1-line metric under `NameAndValue`.
    let spec_val = TreemapInput {
        items: vec![
            item("Core Infrastructure", 174.5),
            item("Freight Rail", 20.5),
        ],
        sort: TreemapSort::Descending,
        value_fmt: Some(ValueFormatSpec::parse("${:.1f}B").unwrap()),
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
    };
    let out_val = render_treemap(&spec_val, vp, &theme, &shaper).unwrap();
    assert!(out_val.diagnostics.is_empty(), "{:?}", out_val.diagnostics);
    let stats_val = out_val.scene.treemap.as_ref().unwrap();
    let bd_val = stats_val.tile_labels().unwrap();
    assert_eq!(
        (bd_val.full(), bd_val.name_only(), bd_val.omitted_total()),
        (2, 0, 0)
    );

    let rects_val = collect_rects(&out_val.scene.primitives);
    let freight_rect = rects_val[1].0;
    let freight_inner = Aabb::from_ltrb(
        f64::from(freight_rect.x().get()) + 4.0,
        f64::from(freight_rect.y().get()) + 3.0,
        f64::from(freight_rect.x().get()) + f64::from(freight_rect.width().get()) - 4.0,
        f64::from(freight_rect.y().get()) + f64::from(freight_rect.height().get()) - 3.0,
    );
    let freight_texts_val: Vec<&ChartText> = collect_texts(&out_val.scene.primitives)
        .into_iter()
        .filter(|t| {
            !Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, t))
                .exceeds(freight_inner)
        })
        .collect();
    let val_contents: Vec<&str> = freight_texts_val
        .iter()
        .map(|t| t.content.as_str())
        .collect();
    assert_eq!(val_contents, vec!["Freight", "Rail", "$20.5B"]);
    assert_eq!(freight_texts_val[0].weight, 500);
    assert!(!freight_texts_val[0].tnum);
    assert_eq!(freight_texts_val[1].weight, 500);
    assert!(!freight_texts_val[1].tnum);
    assert_eq!(freight_texts_val[2].weight, 400);
    assert!(freight_texts_val[2].tnum);

    // Verify grouped vertical rhythm: tile_wrap_gap (0.5pt) within name, tile_line_gap (1.5pt) before metric.
    let a0 = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        freight_texts_val[0],
    ));
    let a1 = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        freight_texts_val[1],
    ));
    let a2 = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        freight_texts_val[2],
    ));
    let intra_name_gap = a1.top - a0.bottom;
    let name_to_metric_gap = a2.top - a1.bottom;
    assert!(
        (0.49..=0.53).contains(&intra_name_gap),
        "expected ~0.51pt intra-name wrap gap, got {intra_name_gap:.4}"
    );
    assert!(
        (1.49..=1.53).contains(&name_to_metric_gap),
        "expected ~1.51pt name-to-metric gap, got {name_to_metric_gap:.4}"
    );

    // 1b. Wrapped name + 2-line split composite metric under `NameValueAndPercent`.
    let spec_vp = TreemapInput {
        items: vec![
            item("Core Infrastructure", 174.5),
            item("Freight Rail", 20.5),
        ],
        sort: TreemapSort::Descending,
        value_fmt: Some(ValueFormatSpec::parse("${:.1f}B").unwrap()),
        percent_fmt: Some(ValueFormatSpec::parse("{:.1%}").unwrap()),
        tile_labels: TreemapLabelMode::NameValueAndPercent,
        legend_loc: None,
        legend_ncol: None,
    };
    let out_vp = render_treemap(&spec_vp, vp, &theme, &shaper).unwrap();
    assert!(out_vp.diagnostics.is_empty(), "{:?}", out_vp.diagnostics);
    let bd_vp = out_vp
        .scene
        .treemap
        .as_ref()
        .unwrap()
        .tile_labels()
        .unwrap();
    assert_eq!(
        (bd_vp.full(), bd_vp.name_only(), bd_vp.omitted_total()),
        (2, 0, 0)
    );

    let freight_texts_vp: Vec<&ChartText> = collect_texts(&out_vp.scene.primitives)
        .into_iter()
        .filter(|t| {
            !Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, t))
                .exceeds(freight_inner)
        })
        .collect();
    let vp_contents: Vec<&str> = freight_texts_vp
        .iter()
        .map(|t| t.content.as_str())
        .collect();
    assert_eq!(vp_contents, vec!["Freight", "Rail", "$20.5B", "(10.5%)"]);
    assert_eq!(freight_texts_vp[2].weight, 400);
    assert!(freight_texts_vp[2].tnum);
    assert_eq!(freight_texts_vp[3].weight, 400);
    assert!(freight_texts_vp[3].tnum);

    let m0 = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        freight_texts_vp[2],
    ));
    let m1 = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        freight_texts_vp[3],
    ));
    let intra_metric_gap = m1.top - m0.bottom;
    assert!(
        (0.49..=0.53).contains(&intra_metric_gap),
        "expected ~0.51pt intra-metric wrap gap, got {intra_metric_gap:.4}"
    );

    // 1c. 1-line short name + 2-line split metric (must NOT invoke wrap_text).
    let recorder = RecordingMeasurer::new(&shaper);
    let spec_short = TreemapInput {
        items: vec![item("Core", 174.5), item("Capex", 20.5)],
        sort: TreemapSort::Descending,
        value_fmt: Some(ValueFormatSpec::parse("${:.1f}B").unwrap()),
        percent_fmt: Some(ValueFormatSpec::parse("{:.1%}").unwrap()),
        tile_labels: TreemapLabelMode::NameValueAndPercent,
        legend_loc: None,
        legend_ncol: None,
    };
    let out_short = render_treemap(&spec_short, vp, &theme, &recorder).unwrap();
    let bd_short = out_short
        .scene
        .treemap
        .as_ref()
        .unwrap()
        .tile_labels()
        .unwrap();
    assert_eq!(
        (
            bd_short.full(),
            bd_short.name_only(),
            bd_short.omitted_total()
        ),
        (2, 0, 0)
    );
    let capex_texts: Vec<&str> = collect_texts(&out_short.scene.primitives)
        .into_iter()
        .filter(|t| {
            !Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, t))
                .exceeds(freight_inner)
        })
        .map(|t| t.content.as_str())
        .collect();
    assert_eq!(capex_texts, vec!["Capex", "$20.5B", "(10.5%)"]);
    // "Capex" appears only once with tnum=false (pre-measure), never wrapped.
    let capex_name_queries = recorder
        .queries
        .borrow()
        .iter()
        .filter(|(text, tnum)| text == "Capex" && !tnum)
        .count();
    assert_eq!(
        capex_name_queries, 1,
        "1-line fitting name must not call wrap_text"
    );

    // 1d. Same behavior inside `groupedTreemap`: "Freight Rail" group (~47pt wide) wraps name & splits metric.
    let grouped_spec = GroupedTreemapInput {
        tiling: crate::spec::TreemapTiling::Squarified,
        tile_percent_base: crate::spec::TreemapPercentBase::Total,
        show_group_totals: false,
        groups: vec![
            group("Primary", vec![item("Core Assets", 895.0)]),
            group("Rail", vec![item("Freight Rail", 105.0)]),
        ],
        sort: TreemapSort::Descending,
        value_fmt: Some(ValueFormatSpec::parse("${:.1f}B").unwrap()),
        percent_fmt: Some(ValueFormatSpec::parse("{:.1%}").unwrap()),
        tile_labels: TreemapLabelMode::NameValueAndPercent,
        group_labels: TreemapLabelMode::Name,
        legend_loc: None,
        legend_ncol: None,
    };
    let g_out = render_grouped_treemap(&grouped_spec, vp, &theme, &shaper).unwrap();
    assert!(g_out.diagnostics.is_empty(), "{:?}", g_out.diagnostics);
    let g_texts: Vec<&str> = collect_texts(&g_out.scene.primitives)
        .into_iter()
        .map(|t| t.content.as_str())
        .collect();
    assert!(
        g_texts.contains(&"Freight")
            && g_texts.contains(&"Rail")
            && g_texts.contains(&"$105.0B")
            && g_texts.contains(&"(10.5%)"),
        "expected groupedTreemap wrapped name + split metric, got {g_texts:?}"
    );
}

#[test]
fn wrapped_tile_labels_scenario_2_wrapped_name_only_degradation_and_name_mode() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.min_plot_size.width = pt(40.0);
    theme.min_plot_size.height = pt(30.0);
    // Compact viewport (70x48 -> plotBox 62x40, inner ~56x36):
    // "Global Investment Banking" wraps into 3 lines at 7pt (3 * 8.54 + 2 * 0.26 = 26.14pt <= 36pt),
    // but adding metric (+ 1.01 + 8.54 = 35.69pt) or 2-line split metric fails cleanly!
    // Use 70x42 (plotBox 62x34, inner 56x30 -> fits 3 lines = 26.14pt, rejects 4th line = 35.69pt).
    let vp = ChartViewport::new(pt(70.0), pt(42.0)).unwrap();

    for mode in [
        TreemapLabelMode::NameAndValue,
        TreemapLabelMode::NameValueAndPercent,
    ] {
        let spec = TreemapInput {
            items: vec![item("Global Investment Banking", 74.0)],
            sort: TreemapSort::Descending,
            value_fmt: Some(ValueFormatSpec::parse("${:.1f}B").unwrap()),
            percent_fmt: Some(ValueFormatSpec::parse("{:.1%}").unwrap()),
            tile_labels: mode,
            legend_loc: None,
            legend_ncol: None,
        };
        let out = render_treemap(&spec, vp, &theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let bd = out.scene.treemap.as_ref().unwrap().tile_labels().unwrap();
        assert_eq!(
            (bd.full(), bd.name_only(), bd.omitted_total()),
            (0, 1, 0),
            "mode {mode:?} should degrade to wrapped NameOnly"
        );
        let texts = collect_texts(&out.scene.primitives);
        let contents: Vec<&str> = texts.iter().map(|t| t.content.as_str()).collect();
        assert_eq!(contents, vec!["Global", "Investment", "Banking"]);
        let tile = collect_rects(&out.scene.primitives)[0].0;
        let inner_box = Aabb::from_ltrb(
            f64::from(tile.x().get()) + 3.0,
            f64::from(tile.y().get()) + 2.0,
            f64::from(tile.x().get()) + f64::from(tile.width().get()) - 3.0,
            f64::from(tile.y().get()) + f64::from(tile.height().get()) - 2.0,
        );
        let aabbs: Vec<Aabb> = texts
            .iter()
            .map(|txt| Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, txt)))
            .collect();
        for txt_aabb in &aabbs {
            assert!(!txt_aabb.exceeds(inner_box));
        }
        // Compact density uses tile_wrap_gap = 0.25pt (+ 0.01pt quant margin).
        for pair in aabbs.windows(2) {
            let wrap_gap = pair[1].top - pair[0].bottom;
            assert!(
                (0.24..=0.28).contains(&wrap_gap),
                "expected ~0.26pt compact intra-name wrap gap, got {wrap_gap:.4}"
            );
        }
    }

    // In `Name` mode, the same wrapped 3-line label counts as `Full` (never `NameOnly`).
    let name_spec = TreemapInput {
        items: vec![item("Global Investment Banking", 74.0)],
        sort: TreemapSort::Descending,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::Name,
        legend_loc: None,
        legend_ncol: None,
    };
    let name_out = render_treemap(&name_spec, vp, &theme, &shaper).unwrap();
    let name_bd = name_out
        .scene
        .treemap
        .as_ref()
        .unwrap()
        .tile_labels()
        .unwrap();
    assert_eq!(
        (name_bd.full(), name_bd.name_only(), name_bd.omitted_total()),
        (1, 0, 0)
    );
    assert_eq!(
        collect_texts(&name_out.scene.primitives)
            .into_iter()
            .map(|t| t.content.as_str())
            .collect::<Vec<_>>(),
        vec!["Global", "Investment", "Banking"]
    );
}

#[test]
fn wrapped_tile_labels_scenario_3_unbreakable_over_cap_leading_space_and_kerning_containment() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.min_plot_size.width = pt(20.0);
    theme.min_plot_size.height = pt(20.0);

    // 3a. Unbreakable long token wider than inner_w -> cleanly omitted.
    let narrow_vp = ChartViewport::new(pt(48.0), pt(160.0)).unwrap();
    let unbreak_out = render_treemap(
        &sample_treemap(vec![item("Supercalifragilistic", 100.0)]),
        narrow_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(unbreak_out.diagnostics.is_empty());
    assert!(collect_texts(&unbreak_out.scene.primitives).is_empty());
    assert_eq!(
        unbreak_out
            .scene
            .treemap
            .unwrap()
            .tile_labels()
            .unwrap()
            .omitted_total(),
        1
    );

    // 3b. Label wrapping into 4 lines (> MAX_WRAPPED_NAME_LINES = 3) -> cleanly omitted.
    let four_line_vp = ChartViewport::new(pt(44.0), pt(160.0)).unwrap();
    let four_line_out = render_treemap(
        &sample_treemap(vec![item("Alpha Beta Gamma Delta", 100.0)]),
        four_line_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(four_line_out.diagnostics.is_empty());
    assert!(collect_texts(&four_line_out.scene.primitives).is_empty());
    assert_eq!(
        four_line_out
            .scene
            .treemap
            .unwrap()
            .tile_labels()
            .unwrap()
            .omitted_total(),
        1
    );

    // 3c. Leading-space single word whose parley soft break produces `["", "Freight"]` -> cleanly omitted.
    let lead_vp = ChartViewport::new(pt(40.0), pt(160.0)).unwrap(); // plotBox 32x152, inner_w = 26pt
    let lead_out = render_treemap(
        &sample_treemap(vec![item("   Freight", 100.0)]),
        lead_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(lead_out.diagnostics.is_empty());
    assert!(
        collect_texts(&lead_out.scene.primitives).is_empty(),
        "leading-space soft break must not emit blank first line"
    );

    // 3d. Cross-break kerning containment on "Tax/WC" at 7.0pt compact:
    //     parley pre-break kerned width of "Tax/" is 14.301pt, while standalone "Tax/" is 14.455pt.
    //     Compact plotBox = vp_w - 8, inner_w = plotBox_w - 6 = vp_w - 14.
    //     At vp_w = 28.40pt -> inner_w = 14.40pt (strictly between 14.301pt and 14.455pt):
    //     standalone re-measurement MUST reject it rather than overflowing inner_box!
    let tight_kern_vp = ChartViewport::new(pt(28.40), pt(120.0)).unwrap();
    let tight_out = render_treemap(
        &sample_treemap(vec![item("Tax/WC", 100.0)]),
        tight_kern_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(tight_out.diagnostics.is_empty());
    assert!(
        collect_texts(&tight_out.scene.primitives).is_empty(),
        "Tax/ (standalone 14.455pt) must not leak into 14.40pt inner_w via kerned 14.301pt advance"
    );

    //     At vp_w = 29.20pt -> inner_w = 15.20pt (> 14.455pt): "Tax/" and "WC" both emit strictly inside inner_box.
    let fit_kern_vp = ChartViewport::new(pt(29.20), pt(120.0)).unwrap();
    let fit_out = render_treemap(
        &sample_treemap(vec![item("Tax/WC", 100.0)]),
        fit_kern_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(fit_out.diagnostics.is_empty());
    let fit_texts = collect_texts(&fit_out.scene.primitives);
    assert_eq!(
        fit_texts
            .iter()
            .map(|t| t.content.as_str())
            .collect::<Vec<_>>(),
        vec!["Tax/", "WC"]
    );
    let fit_tile = collect_rects(&fit_out.scene.primitives)[0].0;
    let fit_inner = Aabb::from_ltrb(
        f64::from(fit_tile.x().get()) + 3.0,
        f64::from(fit_tile.y().get()) + 2.0,
        f64::from(fit_tile.x().get()) + f64::from(fit_tile.width().get()) - 3.0,
        f64::from(fit_tile.y().get()) + f64::from(fit_tile.height().get()) - 2.0,
    );
    for txt in fit_texts {
        let txt_aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, txt));
        assert!(
            !txt_aabb.exceeds(fit_inner),
            "standalone measured {:?} exceeded inner_box {:?}",
            txt.content,
            fit_inner
        );
    }
}

#[test]
fn wrapped_tile_labels_scenario_4_short_wide_inline_and_wide_tile_zero_wrap_calls() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.min_plot_size.height = pt(10.0);

    // Short-wide tile (140x24 compact -> plotBox 132x16): "Edge Optics 100%" fits inline on 1 line,
    // stacked lines exceed inner_h -> Tier 2 emits single inline text with zero wrap_text calls.
    let short_vp = ChartViewport::new(pt(140.0), pt(24.0)).unwrap();
    let recorder = RecordingMeasurer::new(&shaper);
    let spec = sample_treemap(vec![item("Edge Optics", 100.0)]);
    let out = render_treemap(&spec, short_vp, &theme, &recorder).unwrap();
    assert!(out.diagnostics.is_empty());
    let texts = collect_texts(&out.scene.primitives);
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].content, "Edge Optics 100%");
    assert!(texts[0].tnum);
    assert_eq!(texts[0].weight, 500);
    // Only pre-measure queried "Edge Optics" (tnum=false) once; wrap_text was never called.
    let name_queries = recorder
        .queries
        .borrow()
        .iter()
        .filter(|(text, tnum)| text == "Edge Optics" && !tnum)
        .count();
    assert_eq!(name_queries, 1);
}

#[test]
fn wrapped_tile_labels_scenario_5_cjk_and_rtl_wrapping_strict_containment() {
    use crate::fonts::FontSet;
    use crate::test_support::font_fixtures::{
        build_format4_cmap, build_sfnt, build_synthetic_cjk_font, build_utf16_name_table,
        read_sfnt_tables, strip_variation_tables,
    };

    let mut fonts: FontSet = bundled_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();

    let (version, mut tables) = read_sfnt_tables(f10_fonts::DEFAULT_LATIN_FONTS[2].bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
    tables.push((
        *b"name",
        build_utf16_name_table("Test Arabic", "Regular", "TestArabic-Regular"),
    ));
    tables.push((
        *b"cmap",
        build_format4_cmap(&[
            (0x0020, 3), // space
            (0x0627, 4), // ا
            (0x0628, 5), // ب
            (0x062A, 6), // ت
        ]),
    ));
    fonts.register(build_sfnt(version, tables)).unwrap();

    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.font_families = vec![
        "Instrument Sans".to_owned(),
        "Test CJK".to_owned(),
        "Test Arabic".to_owned(),
    ];
    theme.min_plot_size.width = pt(20.0);

    // Narrow tall tile forcing CJK character wrap and Arabic word wrap.
    let vp = ChartViewport::new(pt(40.0), pt(140.0)).unwrap();

    let cjk_spec = TreemapInput {
        items: vec![item(
            "\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}",
            100.0,
        )],
        sort: TreemapSort::Descending,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        legend_loc: None,
        legend_ncol: None,
    };
    let cjk_out_a = render_treemap(&cjk_spec, vp, &theme, &shaper).unwrap();
    let cjk_out_b = render_treemap(&cjk_spec, vp, &theme, &shaper).unwrap();
    assert_eq!(cjk_out_a, cjk_out_b);
    assert!(
        cjk_out_a.diagnostics.is_empty(),
        "{:?}",
        cjk_out_a.diagnostics
    );
    let cjk_texts = collect_texts(&cjk_out_a.scene.primitives);
    assert!(
        cjk_texts.len() >= 3,
        "expected wrapped CJK name lines + 100% metric, got {:?}",
        cjk_texts.iter().map(|t| &t.content).collect::<Vec<_>>()
    );
    assert_eq!(cjk_texts.last().unwrap().content, "100%");
    let cjk_tile = collect_rects(&cjk_out_a.scene.primitives)[0].0;
    let cjk_inner = Aabb::from_ltrb(
        f64::from(cjk_tile.x().get()) + 3.0,
        f64::from(cjk_tile.y().get()) + 2.0,
        f64::from(cjk_tile.x().get()) + f64::from(cjk_tile.width().get()) - 3.0,
        f64::from(cjk_tile.y().get()) + f64::from(cjk_tile.height().get()) - 2.0,
    );
    for txt in &cjk_texts {
        let aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, txt));
        assert!(!aabb.exceeds(cjk_inner));
    }

    let rtl_spec = TreemapInput {
        items: vec![item(
            "\u{0627}\u{0628} \u{062A}\u{0627} \u{0628}\u{062A}",
            100.0,
        )],
        sort: TreemapSort::Descending,
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        legend_loc: None,
        legend_ncol: None,
    };
    let rtl_out_a = render_treemap(&rtl_spec, vp, &theme, &shaper).unwrap();
    let rtl_out_b = render_treemap(&rtl_spec, vp, &theme, &shaper).unwrap();
    assert_eq!(rtl_out_a, rtl_out_b);
    assert!(
        rtl_out_a.diagnostics.is_empty(),
        "{:?}",
        rtl_out_a.diagnostics
    );
    let rtl_texts = collect_texts(&rtl_out_a.scene.primitives);
    assert!(
        rtl_texts.len() >= 3,
        "expected wrapped Arabic name lines + 100% metric, got {:?}",
        rtl_texts.iter().map(|t| &t.content).collect::<Vec<_>>()
    );
    assert_eq!(rtl_texts.last().unwrap().content, "100%");
    let rtl_tile = collect_rects(&rtl_out_a.scene.primitives)[0].0;
    let rtl_inner = Aabb::from_ltrb(
        f64::from(rtl_tile.x().get()) + 3.0,
        f64::from(rtl_tile.y().get()) + 2.0,
        f64::from(rtl_tile.x().get()) + f64::from(rtl_tile.width().get()) - 3.0,
        f64::from(rtl_tile.y().get()) + f64::from(rtl_tile.height().get()) - 2.0,
    );
    for txt in &rtl_texts {
        let aabb = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, txt));
        assert!(!aabb.exceeds(rtl_inner));
    }
}
